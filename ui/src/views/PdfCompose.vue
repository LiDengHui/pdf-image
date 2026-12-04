<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { registerFileDrop, setActiveFileDrop } from "../utils/fileDrop";
import { ElMessage, ElMessageBox } from "element-plus";
import { ZoomIn, ZoomOut } from "@element-plus/icons-vue";
import VirtualPageList from "../components/VirtualPageList.vue";
import type {
  DropMode,
  DropTarget,
  PageSizeInfo,
  PanelPage,
} from "../components/VirtualPageList.vue";
import { useSessionState } from "../utils/sessionState";

interface DocState {
  path: string;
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
const busy = ref(false);
let nextId = 1;

const panelHover = ref<number | null>(null);
const dropTarget = ref<DropTarget | null>(null);
const dragState = ref<{
  fromDoc: 0 | 1;
  fromIndex: number;
  startX: number;
  startY: number;
  active: boolean;
} | null>(null);
const ghost = ref<{ x: number; y: number; label: string } | null>(null);

const previewSrc = ref("");
const previewLabel = ref("");
const previewLoading = ref(false);
const previewZoom = ref(1);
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
    const sizes = await invoke<PageSizeInfo[]>("pdf_print_page_sizes", {
      input: path,
    });
    const next = docs.value.slice();
    next[index] = {
      path,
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
    void loadVisibleThumbs(index, next[index].pages.slice(0, 8));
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
      input: state.path,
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
  const next = docs.value.slice();
  next[doc] = {
    ...next[doc],
    pages: next[doc].pages.filter((_, i) => i !== index),
    dirty: true,
  };
  docs.value = next;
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
    input: state.path,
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

function panelPlan(index: 0 | 1, output?: string) {
  const state = docs.value[index];
  if (!state?.dirty && !output) return null;
  return {
    source_path: state.path,
    items: state.pages.map((item) =>
      item.kind === "pdf"
        ? { kind: "pdf", doc: item.sourceDoc, page: item.page }
        : { kind: "image", path: item.path },
    ),
    output: output ?? null,
  };
}

async function save(replaceOriginal: boolean) {
  const left = docs.value[0];
  const right = docs.value[1];
  if (!left && !right) {
    ElMessage.warning("请先载入文档");
    return;
  }
  if (!replaceOriginal) {
    // 另存为：只保存左侧（主编辑对象），保持行为简单可预期
    if (!left) return;
    const picked = await invoke<string | null>("select_save_file", {
      filter: "pdf",
      default_name: "edited-left.pdf",
    });
    if (!picked) return;
    await runSave(panelPlan(0, picked), null, [picked]);
    return;
  }

  const targets = dirtyPanels.value;
  if (!targets.length) {
    ElMessage.info("没有未保存的修改");
    return;
  }
  try {
    await ElMessageBox.confirm(
      `将覆盖 ${targets.join(" / ")} 文档的原文件，此操作不可撤销。建议先另存为备份。`,
      "确认覆盖原 PDF",
      {
        type: "warning",
        confirmButtonText: "覆盖保存",
        cancelButtonText: "取消",
      },
    );
  } catch {
    return;
  }
  await runSave(panelPlan(0), panelPlan(1), []);
}

async function runSave(
  left: ReturnType<typeof panelPlan>,
  right: ReturnType<typeof panelPlan>,
  writtenHint: string[],
) {
  busy.value = true;
  try {
    const result = await invoke<{ written: string[] }>("pdf_compose_save", {
      payload: {
        left,
        right,
        left_source: docs.value[0]?.path ?? "",
        right_source: docs.value[1]?.path ?? "",
      },
    });
    const written = result.written.length ? result.written : writtenHint;
    ElMessage.success(`已保存 ${written.length} 个 PDF`);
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
    ElMessage.error(String(error));
  } finally {
    busy.value = false;
  }
}

/* ===== 外部文件拖入：Tauri 窗口级事件 ===== */

function panelFromPosition(physicalX: number, physicalY: number) {
  const scale = window.devicePixelRatio || 1;
  const x = physicalX / scale;
  const y = physicalY / scale;
  const cards = [...document.querySelectorAll<HTMLElement>(".doc-card")];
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

function handleGlobalDrop(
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
    void loadDoc((targetPanel ?? 0) as 0 | 1, pdf);
  }
  if (images.length) {
    const slot = (targetPanel ?? 0) as 0 | 1;
    const state = docs.value[slot];
    if (!state) {
      ElMessage.warning("请先载入一个 PDF 文档");
      return;
    }
    const pages = state.pages.slice();
    for (const path of images) {
      pages.push({ id: nextId++, kind: "image", path });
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
  if (ratio < 0.25) return "before";
  if (ratio > 0.75) return "after";
  return "replace";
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
  };
}

function findRowAt(x: number, y: number) {
  const el = document.elementFromPoint(x, y) as HTMLElement | null;
  const row = el?.closest<HTMLElement>(".virtual-row");
  if (!row) return null;
  const doc = Number(row.dataset.doc);
  const index = Number(row.dataset.index);
  if (!Number.isFinite(doc) || !Number.isFinite(index)) return null;
  return {
    row,
    doc: doc as 0 | 1,
    index,
    mode: dropModeAt(y, row.getBoundingClientRect()),
  };
}

function onPointerMove(event: PointerEvent) {
  const drag = dragState.value;
  if (!drag) return;
  if (!drag.active) {
    const distance = Math.hypot(
      event.clientX - drag.startX,
      event.clientY - drag.startY,
    );
    if (distance < 6) return;
    drag.active = true;
  }
  event.preventDefault();
  const hit = findRowAt(event.clientX, event.clientY);
  dropTarget.value = hit
    ? { doc: hit.doc, index: hit.index, mode: hit.mode }
    : null;
  const source = docs.value[drag.fromDoc]?.pages[drag.fromIndex];
  ghost.value = {
    x: event.clientX,
    y: event.clientY,
    label: source?.kind === "pdf" ? `第 ${source.page} 页` : "图片页",
  };
}

function onPointerUp() {
  const drag = dragState.value;
  const target = dropTarget.value;
  dragState.value = null;
  dropTarget.value = null;
  ghost.value = null;
  if (!drag?.active || !target) return;

  const source = docs.value[drag.fromDoc]?.pages[drag.fromIndex];
  if (!source) return;
  const copy: PanelPage =
    source.kind === "pdf"
      ? {
          id: nextId++,
          kind: "pdf",
          sourceDoc: source.sourceDoc,
          page: source.page,
        }
      : { id: nextId++, kind: "image", path: source.path };

  const next = docs.value.slice();
  const dest = next[target.doc];
  const pages = dest.pages.slice();
  if (target.mode === "replace") {
    pages.splice(target.index, 1, copy);
  } else {
    let at = target.mode === "before" ? target.index : target.index + 1;
    if (drag.fromDoc === target.doc) {
      if (drag.fromIndex < at) at -= 1;
      pages.splice(drag.fromIndex, 1);
    }
    pages.splice(at, 0, copy);
  }
  next[target.doc] = { ...dest, pages, dirty: true };
  docs.value = next;

  const action = target.mode === "replace" ? "替换" : "插入";
  ElMessage.success(
    `已${action}到${target.doc === 0 ? "左" : "右"}文档第 ${target.index + 1} 页位置`,
  );
}

function onPointerCancel() {
  dragState.value = null;
  dropTarget.value = null;
  ghost.value = null;
}

onMounted(async () => {
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", onPointerUp);
  window.addEventListener("pointercancel", onPointerCancel);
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
  disposeDrop();
  thumbs.value.clear();
});
</script>

<template>
  <div class="compose-page">
    <div class="compose-toolbar">
      <div class="toolbar-status">
        <span class="toolbar-title">左右文档直接编辑</span>
        <span class="muted-text">
          拖拽页面到另一面板：上/下边缘插入，页面中央替换。编辑完成后覆盖原文件。
        </span>
        <span v-if="dirtyPanels.length" class="dirty-hint">
          {{ dirtyPanels.join(" / ") }} 文档有未保存修改
        </span>
      </div>
      <div class="toolbar-actions">
        <el-button
          size="small"
          :disabled="!dirtyPanels.length"
          @click="revertChanges"
        >
          撤销更改
        </el-button>
        <el-button size="small" :disabled="!hasDocs" @click="save(false)">
          另存为…
        </el-button>
        <el-button
          size="small"
          type="primary"
          :loading="busy"
          :disabled="!dirtyPanels.length"
          @click="save(true)"
        >
          保存并替换
        </el-button>
      </div>
    </div>

    <div class="doc-row">
      <el-card
        v-for="(slot, index) in 2"
        :key="index"
        shadow="never"
        class="form-card doc-card"
        :class="{ 'doc-drop': panelHover === index }"
        @dragover="onPanelDragOver(index, $event)"
      >
        <template #header>
          <div class="doc-head">
            <span>{{ index === 0 ? "左文档" : "右文档" }}</span>
            <span v-if="docs[index]?.dirty" class="dirty-dot" title="未保存" />
          </div>
        </template>

        <div class="toolbar">
          <el-button @click="pickDoc(index as 0 | 1)">
            {{ docs[index] ? "更换" : "选择 PDF" }}
          </el-button>
          <span class="file-name" :title="docs[index]?.path">
            {{ docs[index]?.label || "拖入 PDF 到这里" }}
          </span>
        </div>

        <div v-if="docs[index]" class="doc-meta">
          <span class="muted-text">共 {{ docs[index].pages.length }} 页</span>
          <span class="muted-text">原始 {{ docs[index].sizes.length }} 页</span>
        </div>

        <VirtualPageList
          :doc="index as 0 | 1"
          :pages="docs[index]?.pages ?? []"
          :sizes-of="sizesOf"
          :thumb-src="thumbSrc"
          :drop-target="dropTarget"
          :dragging="!!dragState?.active"
          @pointer-start="onPointerStart"
          @preview="(_doc, item) => previewItem(item)"
          @remove-page="removePage"
          @move-page="movePage"
          @visible="loadVisibleThumbs"
        />
      </el-card>
    </div>

    <div
      v-if="ghost"
      class="drag-ghost"
      :style="{ left: `${ghost.x}px`, top: `${ghost.y}px` }"
    >
      {{ ghost.label }}
    </div>

    <el-dialog v-model="previewVisible" width="70%" top="4vh">
      <template #header>{{ previewLabel }}</template>
      <div class="preview-nav">
        <el-button
          text
          :icon="ZoomOut"
          :disabled="previewZoom <= 1"
          @click="zoom(-0.25)"
        />
        <span class="muted-text">{{ Math.round(previewZoom * 100) }}%</span>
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
}
.compose-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  padding: 10px 14px;
  background: var(--canvas);
  border-radius: var(--radius-lg);
  box-shadow: var(--elevation-1);
}
.toolbar-status {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.toolbar-title {
  font-size: var(--font-base);
  font-weight: 600;
}
.toolbar-actions {
  display: flex;
  gap: 6px;
  flex-shrink: 0;
}
.dirty-hint {
  font-size: var(--font-xs);
  color: var(--warning);
  font-weight: 600;
}
.doc-row {
  display: flex;
  gap: 12px;
  container-type: inline-size;
  container-name: docrow;
}
.doc-card {
  flex: 1;
  min-width: 0;
  transition:
    border-color 0.12s ease,
    box-shadow 0.12s ease;
}
.doc-card.doc-drop {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.doc-head {
  display: flex;
  align-items: center;
  gap: 6px;
}
.dirty-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--warning);
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
}
.file-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--muted);
  font-size: var(--font-sm);
}
.doc-meta {
  display: flex;
  justify-content: space-between;
  margin: 6px 0;
}
@container docrow (max-width: 680px) {
  .doc-row {
    flex-direction: column;
  }
}
.drag-ghost {
  position: fixed;
  z-index: 5000;
  pointer-events: none;
  transform: translate(12px, 12px);
  padding: 6px 10px;
  border-radius: var(--radius-md);
  background: var(--canvas);
  border: 1px solid var(--accent);
  box-shadow: var(--elevation-3);
  font-size: var(--font-xs);
  color: var(--accent);
}
.preview-nav {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  margin-bottom: 8px;
}
.preview-canvas {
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
</style>
