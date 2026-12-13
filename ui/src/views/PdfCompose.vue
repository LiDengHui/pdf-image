<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { registerFileDrop, setActiveFileDrop } from "../utils/fileDrop";
import { ElMessage, ElMessageBox } from "element-plus";
import {
  ArrowDown,
  ArrowUp,
  Close,
  Delete,
  ZoomIn,
  ZoomOut,
} from "@element-plus/icons-vue";
import VirtualPageList from "../components/VirtualPageList.vue";
import type {
  DropMode,
  DropTarget,
  PageSizeInfo,
  PanelPage,
} from "../components/VirtualPageList.vue";
import { useSessionState } from "../utils/sessionState";
import { flyPageBetween } from "../utils/motion";

interface FileSignature {
  mtime: number;
  size: number;
}

interface DocState {
  path: string;
  workPath: string;
  signature: FileSignature | null;
  label: string;
  sizes: PageSizeInfo[];
  pages: PanelPage[];
  dirty: boolean;
}

interface RenderedPageDto {
  path: string;
  width: number;
  height: number;
}

const THUMB_WIDTH = 400;
const PREVIEW_MAX_WIDTH = 2400;

const docs = ref<DocState[]>([]);
const thumbs = ref<Map<string, string>>(new Map());
const inFlight = new Set<string>();
const pending = useSessionState<string[]>("pdfCompose.pending", []);
const lastFileName = useSessionState<string>(
  "pdfCompose.lastFileName",
  "新建文档.pdf",
);
const busy = ref(false);
const saveStatus = ref("");
const dense = ref(false);
const saveChoiceVisible = ref(false);
const saveTarget = ref<0 | 1>(0);
let nextId = 1;
const sessionId = `compose-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;

async function stageFile(path: string, slot: string) {
  return invoke<string>("stage_compose_file", {
    payload: { source: path, session: sessionId, slot },
  });
}

const panelHover = ref<number | null>(null);
const dropTarget = ref<DropTarget | null>(null);
const dragState = ref<{
  fromDoc: 0 | 1;
  fromIndex: number;
  startX: number;
  startY: number;
  active: boolean;
  additive: boolean;
} | null>(null);
const ghost = ref<{
  x: number;
  y: number;
  label: string;
  invalid?: boolean;
} | null>(null);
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
const selection = ref<[number[], number[]]>([[], []]);

function toggleSelect(doc: number, index: number, additive: boolean) {
  const next = selection.value.map((indices) => indices.slice()) as [
    number[],
    number[],
  ];
  const list = next[doc];
  const at = list.indexOf(index);
  if (additive) {
    if (at >= 0) list.splice(at, 1);
    else list.push(index);
  } else {
    next[doc] = at >= 0 ? [] : [index];
  }
  selection.value = next;
}

function clearSelection(doc: number) {
  const next = selection.value.map((indices) => indices.slice()) as [
    number[],
    number[],
  ];
  next[doc] = [];
  selection.value = next;
}

// 浮动操作条：对选中页执行操作
function firstSelected(doc: 0 | 1): number | null {
  const list = selection.value[doc];
  return list.length ? Math.min(...list) : null;
}

function previewSelected(doc: 0 | 1) {
  const index = firstSelected(doc);
  if (index === null) return;
  const item = docs.value[doc]?.pages[index];
  if (item) previewItem(item);
}

function moveSelected(doc: 0 | 1, delta: number) {
  const index = firstSelected(doc);
  if (index === null) return;
  movePage(doc, index, delta);
  const next = selection.value.map((v) => v.slice()) as [number[], number[]];
  next[doc] = [index + delta];
  selection.value = next;
}

// 页数变化后清理越界的选中索引，避免出现指向不存在页的选中项
watch(
  () => docs.value.map((doc) => doc?.pages.length ?? 0),
  (lengths) => {
    const next = selection.value.map((indices, doc) =>
      indices.filter((index) => index < lengths[doc]),
    ) as [number[], number[]];
    if (
      next[0].length !== selection.value[0].length ||
      next[1].length !== selection.value[1].length
    ) {
      selection.value = next;
    }
  },
);

async function removeSelected(doc: 0 | 1) {
  const indices = new Set(selection.value[doc]);
  if (!indices.size) return;
  const state = docs.value[doc];
  if (!state) return;
  if (indices.size > 1) {
    try {
      await ElMessageBox.confirm(
        `将从${doc === 0 ? "左" : "右"}文档删除选中的 ${indices.size} 页，可通过「撤销」恢复。`,
        "批量删除页面",
        {
          type: "warning",
          confirmButtonText: "删除",
          cancelButtonText: "取消",
        },
      );
    } catch {
      return;
    }
  }
  const removed = [...indices]
    .sort((a, b) => a - b)
    .map((index) => ({ index, page: state.pages[index] }))
    .filter(
      (entry): entry is { index: number; page: PanelPage } => !!entry.page,
    );
  const next = docs.value.slice();
  next[doc] = {
    ...state,
    pages: state.pages.filter((_, i) => !indices.has(i)),
    dirty: true,
  };
  docs.value = next;
  clearSelection(doc);
  showUndo(doc, removed, state.dirty, `已删除 ${indices.size} 页`);
}

const previewSrc = ref("");
const previewLabel = ref("");
const previewLoading = ref(false);
const previewZoom = ref(1);
const previewZoomPercent = computed({
  get: () => Math.round(previewZoom.value * 100),
  set: (value: number) => {
    previewZoom.value = Math.min(3, Math.max(1, value / 100));
  },
});
const previewBox = ref<HTMLDivElement | null>(null);
const previewVisible = ref(false);

const inTauri = "__TAURI_INTERNALS__" in window;
const isImagePath = (path: string) => /\.(png|jpe?g)$/i.test(path);
const isPdfPath = (path: string) => path.toLowerCase().endsWith(".pdf");

function asset(path: string) {
  if (!inTauri) return "";
  try {
    return convertFileSrc(path);
  } catch {
    return "";
  }
}

const hasDocs = computed(() => docs.value.length > 0);
const dirtyPanels = computed(() =>
  docs.value
    .map((doc, index) => (doc?.dirty ? (index === 0 ? "左" : "右") : null))
    .filter((value): value is string => !!value),
);

function pageCacheKey(sourceDoc: number, page: number) {
  return `${sourceDoc}:${page}`;
}

function sizesOf(sourceDoc: number, page: number) {
  return docs.value[sourceDoc]?.sizes[page - 1];
}

function thumbSrc(item: PanelPage) {
  if (item.kind === "image") return asset(item.path);
  return thumbs.value.get(pageCacheKey(item.sourceDoc, item.page)) || "";
}

function labelOf(item: PanelPage, index: number) {
  if (item.kind === "image") return item.path.split(/[\\/]/).pop() || "图片";
  return `${item.sourceDoc === 0 ? "左" : "右"} 第 ${item.page} 页 · 位置 ${index + 1}`;
}

async function pickDoc(index: 0 | 1) {
  const paths = await invoke<string[]>("select_files", { filter: "pdf" });
  if (paths?.length) await loadDoc(index, paths[0]);
}

async function loadDoc(index: 0 | 1, path: string) {
  busy.value = true;
  try {
    const workPath = await stageFile(path, index === 0 ? "left" : "right");
    const sizes = await invoke<PageSizeInfo[]>("pdf_print_page_sizes", {
      input: workPath,
    });
    let signature: FileSignature | null = null;
    try {
      signature = await invoke<FileSignature>("file_signature", { path });
    } catch {
      // 元数据读取失败不影响编辑，仅跳过变更检测
    }
    const next = docs.value.slice();
    next[index] = {
      path,
      workPath,
      signature,
      label: path.split(/[\\/]/).pop() || path,
      sizes,
      pages: sizes.map((_, pageIndex) => ({
        id: nextId++,
        kind: "pdf" as const,
        sourceDoc: index,
        page: pageIndex + 1,
      })),
      dirty: false,
    };
    docs.value = next;
    const cleared = new Map(
      [...thumbs.value].filter(([key]) => !key.startsWith(`${index}:`)),
    );
    thumbs.value = cleared;
    void loadVisibleThumbs(index, next[index].pages.slice(0, 8));
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    busy.value = false;
  }
}

/** 空面板首次接收拖入页时，创建一个只有空白工作副本的新文档。 */
async function ensureDoc(index: 0 | 1) {
  if (docs.value[index]) return;
  busy.value = true;
  try {
    const workPath = await invoke<string>("ensure_compose_doc", {
      session: sessionId,
      slot: index === 0 ? "left" : "right",
    });
    const sizes = await invoke<PageSizeInfo[]>("pdf_print_page_sizes", {
      input: workPath,
    });
    const next = docs.value.slice();
    next[index] = {
      path: "",
      workPath,
      signature: null,
      label: `新建文档 ${index === 0 ? "左" : "右"}`,
      sizes,
      pages: [],
      dirty: true,
    };
    docs.value = next;
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    busy.value = false;
  }
}

async function ensureThumb(sourceDoc: number, page: number) {
  const key = pageCacheKey(sourceDoc, page);
  if (thumbs.value.has(key) || inFlight.has(key)) return;
  const state = docs.value[sourceDoc];
  if (!state) return;
  inFlight.add(key);
  try {
    const rendered = await invoke<RenderedPageDto>("pdf_print_render_page", {
      input: state.workPath,
      page,
      width: THUMB_WIDTH,
      quality: "thumb",
    });
    const next = new Map(thumbs.value);
    next.set(key, asset(rendered.path));
    thumbs.value = next;
  } catch {
    // 单页失败不影响其他缩略图
  } finally {
    inFlight.delete(key);
  }
}

function loadVisibleThumbs(doc: number, items: PanelPage[]) {
  for (const item of items) {
    if (item.kind === "pdf") void ensureThumb(item.sourceDoc, item.page);
  }
}

function setDirty(doc: 0 | 1) {
  const next = docs.value.slice();
  if (!next[doc]) return;
  next[doc] = { ...next[doc], dirty: true };
  docs.value = next;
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

function previewItem(item: PanelPage) {
  if (item.kind === "image") {
    previewLabel.value = labelOf(item, 0);
    previewSrc.value = asset(item.path);
    previewVisible.value = true;
    return;
  }
  const state = docs.value[item.sourceDoc];
  if (!state) return;
  previewLabel.value = `${state.label} · 第 ${item.page} 页`;
  previewVisible.value = true;
  previewLoading.value = true;
  const width = Math.min(
    PREVIEW_MAX_WIDTH,
    Math.max(
      600,
      Math.round(
        (previewBox.value?.clientWidth || 900) *
          window.devicePixelRatio *
          previewZoom.value,
      ),
    ),
  );
  invoke<RenderedPageDto>("pdf_print_render_page", {
    input: state.workPath,
    page: item.page,
    width,
    quality: "preview",
  })
    .then((rendered) => {
      previewSrc.value = asset(rendered.path);
    })
    .catch((error) => ElMessage.error(String(error)))
    .finally(() => {
      previewLoading.value = false;
    });
}

function zoom(delta: number) {
  previewZoom.value = Math.min(
    3,
    Math.max(1, Number((previewZoom.value + delta).toFixed(2))),
  );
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
        id: nextId++,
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
      if (index >= 0) await loadDoc(index as 0 | 1, path);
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

/* ===== 外部文件拖入：Tauri 窗口级事件 ===== */

function panelFromPosition(physicalX: number, physicalY: number) {
  const scale = window.devicePixelRatio || 1;
  const x = physicalX / scale;
  const y = physicalY / scale;
  const cards = [...document.querySelectorAll<HTMLElement>(".doc-panel")];
  for (let i = 0; i < cards.length; i += 1) {
    const r = cards[i].getBoundingClientRect();
    if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return i;
  }
  return null;
}

function onPanelDragOver(index: number, event: DragEvent) {
  event.preventDefault();
  panelHover.value = index;
}

async function handleGlobalDrop(
  paths: string[],
  position?: { x: number; y: number },
) {
  const targetPanel = position
    ? panelFromPosition(position.x, position.y)
    : panelHover.value;
  panelHover.value = null;
  const pdfs = paths.filter(isPdfPath);
  const images = paths.filter(isImagePath).sort((a, b) => a.localeCompare(b));

  for (const pdf of pdfs) {
    await loadDoc((targetPanel ?? 0) as 0 | 1, pdf);
  }
  if (images.length) {
    const slot = (targetPanel ?? 0) as 0 | 1;
    if (!docs.value[slot]) await ensureDoc(slot);
    const state = docs.value[slot];
    if (!state) return;
    const pages = state.pages.slice();
    for (const path of images) {
      try {
        const staged = await stageFile(path, `img-${nextId}`);
        pages.push({ id: nextId++, kind: "image", path: staged });
      } catch (error) {
        ElMessage.error(String(error));
      }
    }
    const next = docs.value.slice();
    next[slot] = { ...state, pages, dirty: true };
    docs.value = next;
    ElMessage.success(
      `已向${slot === 0 ? "左" : "右"}文档插入 ${images.length} 张图片`,
    );
  }
  if (paths.length && !pdfs.length && !images.length) {
    ElMessage.warning("仅支持 PDF 或 PNG/JPG 图片");
  }
}

const disposeDrop = registerFileDrop(
  "/pdf/compose",
  (paths, position) => handleGlobalDrop(paths, position),
  (active) => {
    if (!active) panelHover.value = null;
  },
  undefined,
  "PdfCompose",
);
setActiveFileDrop("/pdf/compose");

/* ===== 面板间拖页：pointer events 自实现 ===== */

function dropModeAt(clientY: number, rect: DOMRect): DropMode {
  const ratio = (clientY - rect.top) / Math.max(1, rect.height);
  return ratio < 0.5 ? "before" : "after";
}

function onPointerStart(doc: number, index: number, event: PointerEvent) {
  if (event.button !== 0) return;
  const state = docs.value[doc];
  if (!state?.pages[index]) return;
  dragState.value = {
    fromDoc: doc as 0 | 1,
    fromIndex: index,
    startX: event.clientX,
    startY: event.clientY,
    active: false,
    additive: event.metaKey || event.ctrlKey,
  };
}

function findRowAt(x: number, y: number) {
  const el = document.elementFromPoint(x, y) as HTMLElement | null;
  const row = el?.closest<HTMLElement>(".virtual-row");
  if (row) {
    const doc = Number(row.dataset.doc);
    const index = Number(row.dataset.index);
    if (!Number.isFinite(doc) || !Number.isFinite(index)) return null;
    return {
      doc: doc as 0 | 1,
      index,
      mode: dropModeAt(y, row.getBoundingClientRect()),
    };
  }
  // 空面板：整块区域作为落点，插入到第 1 页位置
  const panel = el?.closest<HTMLElement>(".doc-panel");
  if (panel) {
    const doc = Number(panel.dataset.panel);
    if (doc === 0 || doc === 1)
      return { doc, index: 0, mode: "after" as DropMode };
  }
  return null;
}

function onPointerMove(event: PointerEvent) {
  const drag = dragState.value;
  if (!drag) return;
  if (!drag.active) {
    const distance = Math.hypot(
      event.clientX - drag.startX,
      event.clientY - drag.startY,
    );
    // 8px 阈值，避免单击缩略图预览时误触发拖拽
    if (distance < 8) return;
    drag.active = true;
  }
  event.preventDefault();
  const hit = findRowAt(event.clientX, event.clientY);
  dropTarget.value = hit
    ? { doc: hit.doc, index: hit.index, mode: hit.mode }
    : null;
  const source = docs.value[drag.fromDoc]?.pages[drag.fromIndex];
  const cross = hit ? hit.doc !== drag.fromDoc : false;
  const base = source?.kind === "pdf" ? `第 ${source.page} 页` : "图片页";
  const action = !hit
    ? "拖到页面行上以放置"
    : cross
      ? `复制到${hit.doc === 0 ? "左" : "右"}文档`
      : "移动此页";
  ghost.value = {
    x: event.clientX,
    y: event.clientY,
    label: `${base} · ${action}`,
    invalid: !hit,
  };
}

async function onPointerUp() {
  const drag = dragState.value;
  const target = dropTarget.value;
  const flightSource = drag?.active
    ? document.querySelector<HTMLElement>(
        `.virtual-row[data-doc="${drag.fromDoc}"][data-index="${drag.fromIndex}"] .thumb-canvas`,
      )
    : null;
  const flightTarget = target
    ? document.querySelector<HTMLElement>(
        `.virtual-row[data-doc="${target.doc}"][data-index="${target.index}"] .thumb-canvas`,
      ) ||
      document.querySelector<HTMLElement>(
        `.doc-panel[data-panel="${target.doc}"] .virtual-viewport`,
      )
    : null;
  dragState.value = null;
  dropTarget.value = null;
  ghost.value = null;
  if (!drag) return;
  // 未移动视为点击整页：切换选中
  if (!drag.active) {
    toggleSelect(drag.fromDoc, drag.fromIndex, drag.additive);
    return;
  }
  if (!target) return;

  const sourceState = docs.value[drag.fromDoc];
  if (!sourceState?.pages[drag.fromIndex]) return;

  // 若拖动的页在选中集合里，整批一起操作；否则只操作单页
  const selectedHere = selection.value[drag.fromDoc];
  const indices =
    selectedHere.includes(drag.fromIndex) && selectedHere.length > 1
      ? selectedHere.slice().sort((a, b) => a - b)
      : [drag.fromIndex];

  const copies: PanelPage[] = indices
    .map((index) => sourceState.pages[index])
    .filter((item): item is PanelPage => !!item)
    .map((item) =>
      item.kind === "pdf"
        ? {
            id: nextId++,
            kind: "pdf" as const,
            sourceDoc: item.sourceDoc,
            page: item.page,
          }
        : { id: nextId++, kind: "image" as const, path: item.path },
    );
  if (!copies.length) return;

  // 目标面板为空时先创建一个空白工作副本
  if (!docs.value[target.doc]) await ensureDoc(target.doc);

  const next = docs.value.slice();
  const dest = next[target.doc];
  if (!dest) return;
  const pages = dest.pages.slice();
  const sameDoc = drag.fromDoc === target.doc;

  // 同面板操作时先移除源页（从后往前），并换算落点索引
  let at = target.mode === "before" ? target.index : target.index + 1;
  if (sameDoc) {
    for (const index of indices.slice().sort((a, b) => b - a)) {
      pages.splice(index, 1);
    }
    at -= indices.filter((index) => index < at).length;
  }

  pages.splice(Math.max(0, at), 0, ...copies);
  next[target.doc] = { ...dest, pages, dirty: true };
  docs.value = next;

  if (sameDoc) clearSelection(target.doc);
  else flyPageBetween(flightSource, flightTarget);
  ElMessage.success(
    `已插入 ${copies.length} 页到${target.doc === 0 ? "左" : "右"}文档第 ${target.index + 1} 页位置`,
  );
}

function onPointerCancel() {
  dragState.value = null;
  dropTarget.value = null;
  ghost.value = null;
}

function onKeyDown(event: KeyboardEvent) {
  const target = event.target as HTMLElement;
  if (
    target.tagName === "INPUT" ||
    target.tagName === "TEXTAREA" ||
    target.isContentEditable
  ) {
    return;
  }
  const mod = event.metaKey || event.ctrlKey;

  if (mod && event.key.toLowerCase() === "s") {
    event.preventDefault();
    // 保存第一个已载入的面板（左优先）
    const index = docs.value[0] ? 0 : docs.value[1] ? 1 : null;
    if (index !== null) void save(index);
    return;
  }
  if (mod && event.key.toLowerCase() === "z") {
    event.preventDefault();
    if (dirtyPanels.value.length) revertChanges();
    return;
  }

  const sel = selection.value[0].length
    ? 0
    : selection.value[1].length
      ? 1
      : -1;
  if (sel < 0) return;

  if (event.key === "Delete" || event.key === "Backspace") {
    event.preventDefault();
    removeSelected(sel as 0 | 1);
  } else if (mod && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
    event.preventDefault();
    const indices = selection.value[sel].slice();
    if (indices.length !== 1) return;
    const index = indices[0];
    const delta = event.key === "ArrowUp" ? -1 : 1;
    const state = docs.value[sel];
    if (!state) return;
    const target = index + delta;
    if (target < 0 || target >= state.pages.length) return;
    movePage(sel as 0 | 1, index, delta);
    const next = selection.value.map((v) => v.slice()) as [number[], number[]];
    next[sel] = [target];
    selection.value = next;
  }
}

onMounted(async () => {
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", onPointerUp);
  window.addEventListener("pointercancel", onPointerCancel);
  window.addEventListener("keydown", onKeyDown);
  await nextTick();
  const [left, right] = pending.value ?? [];
  if (left) await loadDoc(0, left);
  if (right) await loadDoc(1, right);
  if (left) pending.value = [];
});

onBeforeUnmount(() => {
  window.removeEventListener("pointermove", onPointerMove);
  window.removeEventListener("pointerup", onPointerUp);
  window.removeEventListener("pointercancel", onPointerCancel);
  window.removeEventListener("keydown", onKeyDown);
  if (undoTimer) clearTimeout(undoTimer);
  disposeDrop();
  thumbs.value.clear();
  if (inTauri) {
    void invoke("cleanup_compose_session", { session: sessionId }).catch(
      () => undefined,
    );
  }
});
</script>

<template>
  <div class="compose-page">
    <div class="compose-toolbar">
      <div class="toolbar-status">
        <span class="toolbar-title">页面编辑</span>
        <span v-if="saveStatus" class="save-status">
          <span class="spinner" />{{ saveStatus }}
        </span>
        <span v-else-if="dirtyPanels.length" class="dirty-hint">
          · {{ dirtyPanels.join(" / ") }} 有未保存修改
        </span>
      </div>
      <div class="toolbar-actions">
        <el-button
          text
          size="small"
          :title="dense ? '切换到舒适视图' : '切换到紧凑视图'"
          @click="dense = !dense"
        >
          {{ dense ? "舒适" : "紧凑" }}
        </el-button>
        <el-button
          text
          size="small"
          :disabled="!dirtyPanels.length"
          @click="revertChanges"
        >
          撤销全部
        </el-button>
      </div>
    </div>

    <div v-if="dragState?.active" class="drop-legend">
      拖到页面上半部 = 插入到前面 · 下半部 = 插入到后面 · 跨面板 =
      复制（源页保留）
    </div>
    <div v-else-if="docs.some((d) => d)" class="shortcut-hint muted-text">
      <span class="temp-badge">编辑副本</span>
      原文件未改动，保存后才覆盖 · ⌘S 保存左侧 · ⌘Z 撤销 · 选中页 Delete 删除
    </div>

    <div class="doc-row">
      <section
        v-for="(slot, index) in 2"
        :key="index"
        class="doc-panel"
        :data-panel="index"
        :class="{ 'doc-drop': panelHover === index }"
        @dragover="onPanelDragOver(index, $event)"
      >
        <header class="doc-head">
          <div class="doc-head-title">
            <span class="doc-label">{{ index === 0 ? "左" : "右" }}</span>
            <span class="file-name" :title="docs[index]?.path">
              {{ docs[index]?.label || "拖入 PDF" }}
            </span>
            <span v-if="docs[index]?.dirty" class="dirty-badge">未保存</span>
          </div>
          <div class="doc-head-actions">
            <span v-if="docs[index]" class="muted-text page-count">
              {{ docs[index].pages.length }} 页
            </span>
            <el-button
              v-if="docs[index]"
              size="small"
              type="primary"
              :loading="busy && saveTarget === index"
              @click="save(index as 0 | 1)"
            >
              保存
            </el-button>
            <el-button text size="small" @click="pickDoc(index as 0 | 1)">
              {{ docs[index] ? "更换" : "选择" }}
            </el-button>
          </div>
        </header>

        <VirtualPageList
          :doc="index as 0 | 1"
          :pages="docs[index]?.pages ?? []"
          :sizes-of="sizesOf"
          :thumb-src="thumbSrc"
          :drop-target="dropTarget"
          :dragging="!!dragState?.active"
          :drag-source="
            dragState?.active
              ? { doc: dragState.fromDoc, index: dragState.fromIndex }
              : null
          "
          :empty="!docs[index]"
          :selected="selection[index]"
          :dense="dense"
          @pointer-start="onPointerStart"
          @visible="loadVisibleThumbs"
        />

        <div v-if="selection[index].length" class="float-actions">
          <span class="float-count">{{ selection[index].length }} 页</span>
          <el-button
            text
            size="small"
            :icon="ZoomIn"
            title="预览选中页"
            @click="previewSelected(index as 0 | 1)"
          />
          <el-button
            text
            size="small"
            :icon="ArrowUp"
            :disabled="Math.min(...selection[index]) === 0"
            title="上移"
            @click="moveSelected(index as 0 | 1, -1)"
          />
          <el-button
            text
            size="small"
            :icon="ArrowDown"
            :disabled="
              Math.min(...selection[index]) ===
              (docs[index]?.pages.length ?? 0) - 1
            "
            title="下移"
            @click="moveSelected(index as 0 | 1, 1)"
          />
          <el-button
            text
            size="small"
            type="danger"
            :icon="Delete"
            title="删除选中"
            @click="removeSelected(index as 0 | 1)"
          />
          <el-button
            text
            size="small"
            :icon="Close"
            title="取消选择"
            @click="clearSelection(index)"
          />
        </div>
      </section>
    </div>

    <div
      v-if="ghost"
      class="drag-ghost"
      :class="{ invalid: ghost.invalid }"
      :style="{ left: `${ghost.x}px`, top: `${ghost.y}px` }"
    >
      {{ ghost.label }}
    </div>

    <div v-if="undo" class="undo-bar">
      <span>{{ undo.label }}</span>
      <el-button text size="small" type="primary" @click="applyUndo">
        撤销
      </el-button>
    </div>

    <el-dialog
      v-model="saveChoiceVisible"
      width="min(92vw, 440px)"
      title="保存编辑结果"
      align-center
    >
      <p class="save-choice-desc">
        正在保存「{{ saveTarget === 0 ? "左" : "右" }}」文档，请选择保存方式：
      </p>
      <div class="save-choice-list">
        <button class="save-choice" @click="confirmSave('overwrite')">
          <span class="choice-title">覆盖原文件</span>
          <span class="choice-desc">替换原 PDF，自动生成带时间戳的备份</span>
        </button>
        <button class="save-choice" @click="confirmSave('newcopy')">
          <span class="choice-title">另存为新文件</span>
          <span class="choice-desc">原文件不变，生成同名后缀 +1 的新 PDF</span>
        </button>
      </div>
      <template #footer>
        <el-button text @click="saveChoiceVisible = false">取消</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="previewVisible"
      class="liquid-preview-dialog"
      transition="liquid-preview"
      width="70%"
      top="4vh"
    >
      <template #header>{{ previewLabel }}</template>
      <div class="preview-nav">
        <el-button
          text
          :icon="ZoomOut"
          :disabled="previewZoom <= 1"
          @click="zoom(-0.25)"
        />
        <input
          v-model.number="previewZoomPercent"
          class="preview-zoom-slider"
          type="range"
          min="100"
          max="300"
          step="25"
          aria-label="预览缩放比例"
        />
        <span class="muted-text preview-zoom-value"
          >{{ previewZoomPercent }}%</span
        >
        <el-button
          text
          :icon="ZoomIn"
          :disabled="previewZoom >= 3"
          @click="zoom(0.25)"
        />
      </div>
      <div ref="previewBox" v-loading="previewLoading" class="preview-canvas">
        <img
          v-if="previewSrc"
          :src="previewSrc"
          :style="{ width: `${previewZoom * 100}%` }"
          alt=""
        />
      </div>
    </el-dialog>
  </div>
</template>

<style scoped>
.compose-page {
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: 1;
  min-height: 0;
}
.compose-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-shrink: 0;
  padding: 0 2px;
}
.toolbar-status {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}
.toolbar-title {
  font-size: var(--font-md);
  font-weight: 600;
}
.toolbar-actions {
  display: flex;
  gap: 4px;
  flex-shrink: 0;
}
.save-status {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: var(--font-xs);
  color: var(--accent);
  font-weight: 600;
}
.spinner {
  width: 12px;
  height: 12px;
  border: 2px solid var(--accent-soft);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .spinner {
    animation: none;
  }
}
.dirty-hint {
  font-size: var(--font-xs);
  color: var(--warning);
  background: var(--warning-soft);
  padding: 4px 8px;
  border-radius: var(--radius-pill);
  font-weight: 600;
}
.drop-legend {
  flex-shrink: 0;
  font-size: var(--font-xs);
  color: var(--accent);
  background: var(--accent-soft);
  padding: 8px 12px;
  border-radius: var(--radius-md);
  text-align: center;
}
.shortcut-hint {
  flex-shrink: 0;
  font-size: var(--font-xs);
  text-align: center;
  padding: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}
.temp-badge {
  color: var(--accent);
  background: var(--accent-soft);
  padding: 4px 8px;
  border-radius: var(--radius-pill);
  font-weight: 600;
  flex-shrink: 0;
}
.doc-row {
  position: relative;
  isolation: isolate;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  flex: 1;
  min-height: 0;
}
.doc-row::before {
  content: "";
  position: absolute;
  inset: 6% -2% -2%;
  z-index: 0;
  background: var(--core-light);
  filter: blur(46px);
  pointer-events: none;
}
.doc-panel {
  position: relative;
  z-index: 1;
  isolation: isolate;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background:
    var(--glass-fill) padding-box,
    var(--core-edge) border-box;
  backdrop-filter: saturate(155%) blur(24px);
  -webkit-backdrop-filter: saturate(155%) blur(24px);
  border: 1px solid transparent;
  border-radius: var(--radius-lg);
  box-shadow:
    inset 0 1px 0 var(--glass-highlight),
    var(--glass-shadow);
  overflow: hidden;
  transition:
    box-shadow 0.12s ease,
    outline-color 0.12s ease;
  outline: 2px solid transparent;
  outline-offset: -2px;
}
.doc-panel::after {
  content: "";
  position: absolute;
  inset: 0;
  z-index: 0;
  border-radius: inherit;
  background: radial-gradient(
    circle at 12% 0%,
    rgba(255, 255, 255, 0.58),
    transparent 38%,
    rgba(126, 159, 223, 0.16) 76%,
    rgba(183, 144, 218, 0.2)
  );
  mix-blend-mode: soft-light;
  pointer-events: none;
}
.doc-head,
.virtual-root {
  position: relative;
  z-index: 1;
}
.float-actions {
  position: absolute;
  right: 12px;
  bottom: 12px;
  z-index: 40;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  border-radius: var(--radius-lg);
  background: var(--glass-fill);
  backdrop-filter: saturate(165%) blur(22px);
  -webkit-backdrop-filter: saturate(165%) blur(22px);
  border: 1px solid var(--glass-highlight);
  box-shadow: var(--glass-shadow);
}
.float-count {
  font-size: var(--font-xs);
  font-weight: 600;
  color: var(--accent);
  padding: 0 8px;
  font-variant-numeric: tabular-nums;
}
.doc-panel.doc-drop {
  outline-color: var(--accent);
}
.doc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-shrink: 0;
  padding: 12px;
  background: var(--core-head);
  border-bottom: 1px solid var(--border-subtle);
}
.doc-head-title {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1;
}
.doc-label {
  flex-shrink: 0;
  font-size: var(--font-xs);
  font-weight: 600;
  color: var(--accent);
  background: var(--accent-soft);
  padding: 4px 8px;
  border-radius: var(--radius-pill);
}
.file-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-secondary);
  font-size: var(--font-sm);
}
.doc-head-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.page-count {
  font-size: var(--font-xs);
  font-variant-numeric: tabular-nums;
}
.dirty-badge {
  flex-shrink: 0;
  font-size: var(--font-xs);
  font-weight: 600;
  color: var(--warning);
  background: var(--warning-soft);
  padding: 4px 8px;
  border-radius: var(--radius-pill);
}
@media (max-width: 900px) {
  .doc-row {
    grid-template-columns: 1fr;
    grid-template-rows: 1fr 1fr;
  }
}
.drag-ghost {
  position: fixed;
  z-index: 5000;
  pointer-events: none;
  transform: translate(12px, 12px);
  padding: 8px 12px;
  border-radius: var(--radius-md);
  background: var(--canvas);
  border: 1px solid var(--accent);
  box-shadow: var(--elevation-3);
  font-size: var(--font-xs);
  color: var(--accent);
}
.drag-ghost.invalid {
  border-color: var(--border-strong);
  color: var(--muted);
  background: var(--surface-subtle);
}
.undo-bar {
  position: fixed;
  bottom: var(--layout-bottom-safe);
  left: 50%;
  transform: translateX(-50%);
  z-index: 4000;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 16px;
  border-radius: var(--radius-lg);
  background: var(--canvas);
  border: 1px solid var(--border);
  box-shadow: var(--elevation-3);
  font-size: var(--font-sm);
  color: var(--text-secondary);
}
.preview-nav {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  margin-bottom: 8px;
}
.preview-zoom-value {
  min-width: 42px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
@media (prefers-reduced-transparency: reduce) {
  .doc-panel,
  .float-actions {
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
  .doc-panel,
  .float-actions {
    background: var(--gray-50);
    border-color: var(--border);
  }
  .doc-row::before,
  .doc-panel::after {
    display: none;
  }
}
.preview-canvas {
  min-height: 160px;
  max-height: 72vh;
  overflow: auto;
  display: flex;
  justify-content: center;
  background: #fff;
}
.preview-canvas img {
  height: auto;
  max-width: none;
}
.save-choice-desc {
  font-size: var(--font-sm);
  color: var(--muted);
  margin-bottom: 12px;
}
.save-choice-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.save-choice {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
  width: 100%;
  padding: 16px;
  text-align: left;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--canvas);
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    background 0.12s ease;
}
.save-choice:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.choice-title {
  font-size: var(--font-base);
  font-weight: 600;
  color: var(--text);
}
.choice-desc {
  font-size: var(--font-xs);
  color: var(--muted);
}
</style>
