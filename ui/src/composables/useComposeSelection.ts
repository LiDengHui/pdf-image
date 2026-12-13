import { ref, type Ref, watch } from "vue";
import { ElMessageBox } from "element-plus";
import type { PanelPage } from "../types/pageList";
import type { ComposeDocs } from "./useComposeDocs";
import type { ComposeSave } from "./useComposeSave";

export interface ComposeSelection {
  selection: Ref<[number[], number[]]>;
  toggleSelect: (doc: number, index: number, additive: boolean) => void;
  clearSelection: (doc: number) => void;
  firstSelected: (doc: 0 | 1) => number | null;
  previewSelected: (doc: 0 | 1) => void;
  moveSelected: (doc: 0 | 1, delta: number) => void;
  removeSelected: (doc: 0 | 1) => Promise<void>;
}

export function useComposeSelection(
  core: ComposeDocs,
  save: ComposeSave,
): ComposeSelection {
  const docs = core.docs;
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
    if (item) save.previewItem(item);
  }

  function moveSelected(doc: 0 | 1, delta: number) {
    const index = firstSelected(doc);
    if (index === null) return;
    save.movePage(doc, index, delta);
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
    save.showUndo(doc, removed, state.dirty, `已删除 ${indices.size} 页`);
  }

  return {
    selection,
    toggleSelect,
    clearSelection,
    firstSelected,
    previewSelected,
    moveSelected,
    removeSelected,
  };
}
