import { ref, type ComputedRef, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ElMessage, ElMessageBox } from "element-plus";
import type { PanelPage } from "../types/pageList";
import { type FileSignature } from "../types/compose";
import type { ComposeDocs } from "./useComposeDocs";
import { useComposePreview } from "./useComposePreview";

export interface ComposeSave {
  busy: Ref<boolean>;
  saveStatus: Ref<string>;
  saveChoiceVisible: Ref<boolean>;
  saveTarget: Ref<0 | 1>;
  lastFileName: Ref<string>;
  undo: Ref<{
    doc: 0 | 1;
    entries: { index: number; page: PanelPage }[];
    dirtyBefore: boolean;
    label: string;
  } | null>;
  previewSrc: Ref<string>;
  previewLabel: Ref<string>;
  previewLoading: Ref<boolean>;
  previewZoom: Ref<number>;
  previewZoomPercent: ComputedRef<number>;
  previewBox: Ref<HTMLDivElement | null>;
  previewVisible: Ref<boolean>;
  previewItem: (item: PanelPage) => void;
  zoom: (delta: number) => void;
  revertChanges: () => void;
  setDirty: (doc: 0 | 1) => void;
  removePage: (doc: 0 | 1, index: number) => void;
  movePage: (doc: 0 | 1, index: number, delta: number) => void;
  save: (index: 0 | 1) => Promise<void>;
  confirmSave: (mode: "overwrite" | "newcopy") => Promise<void>;
  showUndo: (
    doc: 0 | 1,
    entries: { index: number; page: PanelPage }[],
    dirtyBefore: boolean,
    label: string,
  ) => void;
  applyUndo: () => void;
  clearUndoTimer: () => void;
}

export function useComposeSave(core: ComposeDocs): ComposeSave {
  const docs = core.docs;
  const busy = core.busy;
  const saveStatus = ref("");
  const saveChoiceVisible = ref(false);
  const saveTarget = ref<0 | 1>(0);
  const lastFileName = ref("新建文档.pdf");

  const preview = useComposePreview(core);

  const undo = ref<{
    doc: 0 | 1;
    entries: { index: number; page: PanelPage }[];
    dirtyBefore: boolean;
    label: string;
  } | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | null = null;

  function showUndo(
    doc: 0 | 1,
    entries: { index: number; page: PanelPage }[],
    dirtyBefore: boolean,
    label: string,
  ) {
    undo.value = { doc, entries, dirtyBefore, label };
    if (undoTimer) clearTimeout(undoTimer);
    undoTimer = setTimeout(() => {
      undo.value = null;
    }, 8000);
  }

  function applyUndo() {
    const action = undo.value;
    if (!action) return;
    const state = docs.value[action.doc];
    if (!state) return;
    const pages = state.pages.slice();
    for (const entry of action.entries
      .slice()
      .sort((a, b) => a.index - b.index)) {
      pages.splice(Math.min(entry.index, pages.length), 0, entry.page);
    }
    const next = docs.value.slice();
    next[action.doc] = { ...state, pages, dirty: action.dirtyBefore };
    docs.value = next;
    undo.value = null;
    if (undoTimer) clearTimeout(undoTimer);
    ElMessage.success("已撤销删除");
  }

  function clearUndoTimer() {
    if (undoTimer) clearTimeout(undoTimer);
  }

  function removePage(doc: 0 | 1, index: number) {
    const state = docs.value[doc];
    if (!state?.pages[index]) return;
    const next = docs.value.slice();
    next[doc] = {
      ...state,
      pages: state.pages.filter((_, i) => i !== index),
      dirty: true,
    };
    docs.value = next;
    showUndo(
      doc,
      [{ index, page: state.pages[index] }],
      state.dirty,
      `已删除第 ${index + 1} 页`,
    );
  }

  function movePage(doc: 0 | 1, index: number, delta: number) {
    const state = docs.value[doc];
    const target = index + delta;
    if (!state || target < 0 || target >= state.pages.length) return;
    const pages = state.pages.slice();
    const [item] = pages.splice(index, 1);
    pages.splice(target, 0, item);
    const next = docs.value.slice();
    next[doc] = { ...state, pages, dirty: true };
    docs.value = next;
  }

  function revertChanges() {
    const next = docs.value.slice();
    for (let i = 0; i < 2; i += 1) {
      const state = next[i];
      if (!state) continue;
      if (!state.path) {
        // 新建文档撤销后回到空白状态
        next[i] = { ...state, pages: [], dirty: true };
        continue;
      }
      next[i] = {
        ...state,
        pages: state.sizes.map((_, pageIndex) => ({
          id: core.nextId.value++,
          kind: "pdf" as const,
          sourceDoc: i as 0 | 1,
          page: pageIndex + 1,
        })),
        dirty: false,
      };
    }
    docs.value = next;
    ElMessage.success("已撤销所有未保存修改");
  }

  function panelPlan(index: 0 | 1, output?: string, replaceOriginal = false) {
    const state = docs.value[index];
    if (!state) return null;
    if (replaceOriginal && !state.dirty) return null;
    if (!replaceOriginal && !output && !state.dirty) return null;
    return {
      source_path: state.workPath,
      items: state.pages.map((item) =>
        item.kind === "pdf"
          ? { kind: "pdf", doc: item.sourceDoc, page: item.page }
          : { kind: "image", path: item.path },
      ),
      output: output ?? (replaceOriginal ? state.path : null),
    };
  }

  async function nextVersionPath(path: string): Promise<string> {
    // 新文档没有原文件路径：沿用上次文件名，或随机生成一个
    if (!path) {
      const base = lastFileName.value || "新建文档.pdf";
      const dot = base.lastIndexOf(".");
      const stem = dot > 0 ? base.slice(0, dot) : base;
      const ext = dot > 0 ? base.slice(dot) : ".pdf";
      const picked = await invoke<string | null>("select_save_file", {
        filter: "pdf",
        defaultName: base,
      });
      if (picked) {
        lastFileName.value = picked.split(/[\\/]/).pop() || base;
        return picked;
      }
      const timestamp = Date.now().toString(36);
      return `${stem}-${timestamp}${ext}`;
    }
    const dot = path.lastIndexOf(".");
    const stem = dot > 0 ? path.slice(0, dot) : path;
    const ext = dot > 0 ? path.slice(dot) : "";
    for (let n = 1; n < 1000; n += 1) {
      const candidate = `${stem}${n}${ext}`;
      let exists = false;
      try {
        await invoke<FileSignature>("file_signature", { path: candidate });
        exists = true;
      } catch {
        exists = false;
      }
      if (!exists) return candidate;
    }
    return `${stem}copy${ext}`;
  }

  async function save(index: 0 | 1) {
    if (!docs.value[index]) {
      ElMessage.warning("请先载入文档");
      return;
    }
    saveTarget.value = index;
    saveChoiceVisible.value = true;
  }

  async function confirmSave(mode: "overwrite" | "newcopy") {
    saveChoiceVisible.value = false;
    const index = saveTarget.value;
    const doc = docs.value[index];
    if (!doc) return;

    if (mode === "newcopy") {
      const output = await nextVersionPath(doc.path);
      const left = index === 0 ? panelPlan(0, output) : null;
      const right = index === 1 ? panelPlan(1, output) : null;
      await runSave(left, right, [output], false);
      return;
    }

    // 新建文档或无原路径不能直接覆盖，转为另存为新文件
    if (!doc.path) {
      await confirmSave("newcopy");
      return;
    }

    // 检测原文件是否被外部修改
    if (doc.signature) {
      let changed = false;
      try {
        const current = await invoke<FileSignature>("file_signature", {
          path: doc.path,
        });
        changed =
          current.mtime !== doc.signature.mtime ||
          current.size !== doc.signature.size;
      } catch {
        // 读取失败不阻断保存
      }
      if (changed) {
        try {
          await ElMessageBox.confirm(
            `${index === 0 ? "左" : "右"}侧原文件在编辑期间被外部修改过，直接保存会覆盖这些改动。仍要继续吗？`,
            "原文件已变更",
            {
              type: "error",
              confirmButtonText: "仍要覆盖",
              cancelButtonText: "取消",
            },
          );
        } catch {
          return;
        }
      }
    }

    await runSave(
      index === 0 ? panelPlan(0, undefined, true) : null,
      index === 1 ? panelPlan(1, undefined, true) : null,
      [],
      true,
    );
  }

  async function runSave(
    left: ReturnType<typeof panelPlan>,
    right: ReturnType<typeof panelPlan>,
    writtenHint: string[],
    backup = false,
  ) {
    busy.value = true;
    saveStatus.value = "正在合成 PDF 页面…";
    const newDocTargets: { index: 0 | 1; output: string }[] = [];
    if (left && left.output && docs.value[0] && !docs.value[0].path) {
      newDocTargets.push({ index: 0, output: left.output });
    }
    if (right && right.output && docs.value[1] && !docs.value[1].path) {
      newDocTargets.push({ index: 1, output: right.output });
    }
    try {
      const result = await invoke<{
        written: string[];
        backups?: string[];
      }>("pdf_compose_save", {
        payload: {
          left,
          right,
          left_source: docs.value[0]?.workPath ?? "",
          right_source: docs.value[1]?.workPath ?? "",
          backup,
        },
      });
      const written = result.written.length ? result.written : writtenHint;
      const backupCount = result.backups?.length ?? 0;
      const suffix = backupCount ? `，已备份 ${backupCount} 个原文件` : "";
      saveStatus.value = "正在写入文件…";
      ElMessage.success(`已保存 ${written.length} 个 PDF${suffix}`);
      // 新建文档：保存后把输出路径设为该面板的原文件并重新载入
      for (const { index, output } of newDocTargets) {
        if (docs.value[index] && !docs.value[index].path) {
          const next = docs.value.slice();
          next[index] = { ...next[index], path: output };
          docs.value = next;
        }
      }
      for (const path of written) {
        const index =
          path === docs.value[0]?.path
            ? 0
            : path === docs.value[1]?.path
              ? 1
              : -1;
        if (index >= 0) await core.loadDoc(index as 0 | 1, path);
      }
    } catch (error) {
      const raw = String(error);
      const locked =
        /permission denied|access denied|being used by another process|resource busy|denied|占用|权限/i.test(
          raw,
        );
      const message = locked
        ? `无法覆盖原文件：它可能被其他程序（如 PDF 阅读器）占用。请关闭后重试，或用「另存为」保存到新位置。当前编辑未丢失。`
        : `保存失败：${raw}。原文件与当前编辑均未丢失，可重试或另存为。`;
      ElMessage({ type: "error", message, duration: 6000 });
    } finally {
      busy.value = false;
      saveStatus.value = "";
    }
  }

  return {
    busy,
    saveStatus,
    saveChoiceVisible,
    saveTarget,
    lastFileName,
    undo,
    previewSrc: preview.previewSrc,
    previewLabel: preview.previewLabel,
    previewLoading: preview.previewLoading,
    previewZoom: preview.previewZoom,
    previewZoomPercent: preview.previewZoomPercent,
    previewBox: preview.previewBox,
    previewVisible: preview.previewVisible,
    previewItem: preview.previewItem,
    zoom: preview.zoom,
    revertChanges,
    setDirty: core.setDirty,
    removePage,
    movePage,
    save,
    confirmSave,
    showUndo,
    applyUndo,
    clearUndoTimer,
  };
}
