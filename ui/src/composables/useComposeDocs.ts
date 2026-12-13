import { computed, ref, type ComputedRef, type Ref } from "vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { ElMessage } from "element-plus";
import type { PageSizeInfo, PanelPage } from "../types/pageList";
import {
  THUMB_WIDTH,
  type DocState,
  type FileSignature,
  type RenderedPageDto,
} from "../types/compose";

export interface ComposeDocs {
  docs: Ref<DocState[]>;
  thumbs: Ref<Map<string, string>>;
  inFlight: Set<string>;
  busy: Ref<boolean>;
  sessionId: string;
  inTauri: boolean;
  nextId: { value: number };
  asset: (path: string) => string;
  isImagePath: (path: string) => boolean;
  isPdfPath: (path: string) => boolean;
  hasDocs: ComputedRef<boolean>;
  dirtyPanels: ComputedRef<("左" | "右")[]>;
  pageCacheKey: (sourceDoc: number, page: number) => string;
  sizesOf: (sourceDoc: number, page: number) => PageSizeInfo | undefined;
  thumbSrc: (item: PanelPage) => string;
  labelOf: (item: PanelPage, index: number) => string;
  stageFile: (path: string, slot: string) => Promise<string>;
  pickDoc: (index: 0 | 1) => Promise<void>;
  loadDoc: (index: 0 | 1, path: string) => Promise<void>;
  ensureDoc: (index: 0 | 1) => Promise<void>;
  ensureThumb: (sourceDoc: number, page: number) => Promise<void>;
  loadVisibleThumbs: (doc: number, items: PanelPage[]) => void;
  setDirty: (doc: 0 | 1) => void;
}

export function useComposeDocs(): ComposeDocs {
  const inTauri = "__TAURI_INTERNALS__" in window;
  const busy = ref(false);
  const docs = ref<DocState[]>([]);
  const thumbs = ref<Map<string, string>>(new Map());
  const inFlight = new Set<string>();
  const sessionId = `compose-${Date.now()}-${Math.random()
    .toString(36)
    .slice(2, 8)}`;
  const nextId = { value: 1 };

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
      .filter((value): value is "左" | "右" => value !== null),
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

  async function stageFile(path: string, slot: string) {
    return invoke<string>("stage_compose_file", {
      payload: { source: path, session: sessionId, slot },
    });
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
          id: nextId.value++,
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

  function loadVisibleThumbs(_doc: number, items: PanelPage[]) {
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

  return {
    docs,
    thumbs,
    inFlight,
    busy,
    sessionId,
    inTauri,
    nextId,
    asset,
    isImagePath,
    isPdfPath,
    hasDocs,
    dirtyPanels,
    pageCacheKey,
    sizesOf,
    thumbSrc,
    labelOf,
    stageFile,
    pickDoc,
    loadDoc,
    ensureDoc,
    ensureThumb,
    loadVisibleThumbs,
    setDirty,
  };
}
