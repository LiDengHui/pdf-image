import { ref, type Ref } from "vue";
import { ElMessage } from "element-plus";
import { registerFileDrop, setActiveFileDrop } from "../utils/fileDrop";
import { flyPageBetween } from "../utils/motion";
import type { DropMode, DropTarget, PanelPage } from "../types/pageList";
import type { ComposeDocs } from "./useComposeDocs";
import type { ComposeSave } from "./useComposeSave";
import type { ComposeSelection } from "./useComposeSelection";

export interface ComposeDrag {
  panelHover: Ref<number | null>;
  dropTarget: Ref<DropTarget | null>;
  dragState: Ref<{
    fromDoc: 0 | 1;
    fromIndex: number;
    startX: number;
    startY: number;
    active: boolean;
    additive: boolean;
  } | null>;
  ghost: Ref<{
    x: number;
    y: number;
    label: string;
    invalid?: boolean;
  } | null>;
  dense: Ref<boolean>;
  onPanelDragOver: (index: number, event: DragEvent) => void;
  onPointerStart: (doc: number, index: number, event: PointerEvent) => void;
  loadVisibleThumbs: (doc: number, items: PanelPage[]) => void;
  disposeDrop: () => void;
  attachListeners: () => void;
  detachListeners: () => void;
}

export function useComposeDrag(
  core: ComposeDocs,
  save: ComposeSave,
  selection: ComposeSelection,
): ComposeDrag {
  const docs = core.docs;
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
  const dense = ref(false);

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
    const pdfs = paths.filter(core.isPdfPath);
    const images = paths
      .filter(core.isImagePath)
      .sort((a, b) => a.localeCompare(b));

    for (const pdf of pdfs) {
      await core.loadDoc((targetPanel ?? 0) as 0 | 1, pdf);
    }
    if (images.length) {
      const slot = (targetPanel ?? 0) as 0 | 1;
      if (!docs.value[slot]) await core.ensureDoc(slot);
      const state = docs.value[slot];
      if (!state) return;
      const pages = state.pages.slice();
      for (const path of images) {
        try {
          const staged = await core.stageFile(path, `img-${core.nextId.value}`);
          pages.push({ id: core.nextId.value++, kind: "image", path: staged });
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
      selection.toggleSelect(drag.fromDoc, drag.fromIndex, drag.additive);
      return;
    }
    if (!target) return;

    const sourceState = docs.value[drag.fromDoc];
    if (!sourceState?.pages[drag.fromIndex]) return;

    // 若拖动的页在选中集合里，整批一起操作；否则只操作单页
    const selectedHere = selection.selection.value[drag.fromDoc];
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
              id: core.nextId.value++,
              kind: "pdf" as const,
              sourceDoc: item.sourceDoc,
              page: item.page,
            }
          : {
              id: core.nextId.value++,
              kind: "image" as const,
              path: item.path,
            },
      );
    if (!copies.length) return;

    // 目标面板为空时先创建一个空白工作副本
    if (!docs.value[target.doc]) await core.ensureDoc(target.doc as 0 | 1);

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

    if (sameDoc) selection.clearSelection(target.doc);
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
      if (index !== null) void save.save(index);
      return;
    }
    if (mod && event.key.toLowerCase() === "z") {
      event.preventDefault();
      if (core.dirtyPanels.value.length) save.revertChanges();
      return;
    }

    const sel: 0 | 1 | -1 = selection.selection.value[0].length
      ? 0
      : selection.selection.value[1].length
        ? 1
        : -1;
    if (sel === -1) return;

    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      void selection.removeSelected(sel as 0 | 1);
    } else if (mod && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      event.preventDefault();
      const indices = selection.selection.value[sel].slice();
      if (indices.length !== 1) return;
      const index = indices[0];
      const delta = event.key === "ArrowUp" ? -1 : 1;
      const state = docs.value[sel];
      if (!state) return;
      const target = index + delta;
      if (target < 0 || target >= state.pages.length) return;
      save.movePage(sel as 0 | 1, index, delta);
      const next = selection.selection.value.map((v) => v.slice()) as [
        number[],
        number[],
      ];
      next[sel] = [target];
      selection.selection.value = next;
    }
  }

  function attachListeners() {
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
    window.addEventListener("keydown", onKeyDown);
  }

  function detachListeners() {
    window.removeEventListener("pointermove", onPointerMove);
    window.removeEventListener("pointerup", onPointerUp);
    window.removeEventListener("pointercancel", onPointerCancel);
    window.removeEventListener("keydown", onKeyDown);
  }

  return {
    panelHover,
    dropTarget,
    dragState,
    ghost,
    dense,
    onPanelDragOver,
    onPointerStart,
    loadVisibleThumbs: core.loadVisibleThumbs,
    disposeDrop,
    attachListeners,
    detachListeners,
  };
}
