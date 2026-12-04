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
import {
  registerFileDrop,
  setActiveFileDrop,
  setFileDropLogger,
} from "../utils/fileDrop";
import { ElMessage } from "element-plus";
import {
  Delete,
  RefreshLeft,
  RefreshRight,
  ZoomIn,
  ZoomOut,
} from "@element-plus/icons-vue";
import PageThumb from "../components/PageThumb.vue";
import { useSessionState } from "../utils/sessionState";

interface PageSizeDto {
  width: number;
  height: number;
  rotation: number;
}

interface RenderedPageDto {
  path: string;
  width: number;
  height: number;
}

interface DocState {
  path: string;
  label: string;
  sizes: PageSizeDto[];
}

type OrderItem =
  | { id: number; kind: "pdf"; doc: number; page: number }
  | { id: number; kind: "image"; path: string };

const THUMB_WIDTH = 400;
const PREVIEW_MAX_WIDTH = 2400;

const docs = ref<DocState[]>([]);
const thumbs = ref<Map<string, string>>(new Map());
const inFlight = new Set<string>();
const output = useSessionState("pdfCompose.output", "");
const pending = useSessionState<string[]>("pdfCompose.pending", []);
const order = ref<OrderItem[]>([]);
const busy = ref(false);
let nextId = 1;

const selectedOrderIds = ref<Set<number>>(new Set());
const dropIndex = ref<number | null>(null);
const panelHover = ref<number | null>(null);
const draggingThumb = ref<{ doc: number; page: number } | null>(null);
const gridRef = ref<HTMLElement | null>(null);

const previewSrc = ref("");
const previewLabel = ref("");
const previewLoading = ref(false);
const previewZoom = ref(1);
const previewBox = ref<HTMLDivElement | null>(null);
const previewVisible = ref(false);
const dndLogs = ref<string[]>([]);

function pushDndLog(message: string, data?: unknown) {
  const detail = data === undefined ? "" : ` ${JSON.stringify(data)}`;
  dndLogs.value.push(`${message}${detail}`);
  if (dndLogs.value.length > 80) dndLogs.value.shift();
}
setFileDropLogger(pushDndLog);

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

const pdfThumbKey = (doc: number, page: number) => `${doc}:${page}`;

function thumbSrc(item: OrderItem) {
  if (item.kind === "image") return asset(item.path);
  return thumbs.value.get(pdfThumbKey(item.doc, item.page)) || "";
}

function panelThumbSrc(doc: number, page: number) {
  return thumbs.value.get(pdfThumbKey(doc, page)) || "";
}

function aspectOf(item: OrderItem) {
  if (item.kind === "image") return 1.414;
  const size = docs.value[item.doc]?.sizes[item.page - 1];
  return size?.width ? size.height / size.width : 1.414;
}

function labelOf(item: OrderItem) {
  if (item.kind === "image") return item.path.split(/[\\/]/).pop() || "图片";
  return `${item.doc === 0 ? "左" : "右"} · 第 ${item.page} 页`;
}

const totalPages = computed(() => order.value.length);
const hasDocs = computed(() => docs.value.length > 0);

async function pickDoc(index: number) {
  const paths = await invoke<string[]>("select_files", { filter: "pdf" });
  if (paths?.length) await loadDoc(index, paths[0]);
}

async function loadDoc(index: number, path: string) {
  busy.value = true;
  try {
    const sizes = await invoke<PageSizeDto[]>("pdf_print_page_sizes", {
      input: path,
    });
    const next = docs.value.slice();
    next[index] = {
      path,
      label: path.split(/[\\/]/).pop() || path,
      sizes,
    };
    docs.value = next;
    if (index === 0 && order.value.length === 0) {
      order.value = sizes.map((_, i) => ({
        id: nextId++,
        kind: "pdf" as const,
        doc: 0,
        page: i + 1,
      }));
    }
    void ensureThumb(index, 1);
  } catch (error) {
    pushDndLog("compose: load pdf FAILED", { path, error: String(error) });
    void import("@tauri-apps/api/core").then(({ invoke }) =>
      invoke("dnd_log", {
        message: "compose: load pdf FAILED",
        data: { path, error: String(error) },
      }),
    );
    ElMessage.error(String(error));
  } finally {
    busy.value = false;
  }
}

async function ensureThumb(doc: number, page: number) {
  const key = pdfThumbKey(doc, page);
  if (thumbs.value.has(key) || inFlight.has(key)) return;
  const state = docs.value[doc];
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

function addPage(doc: number, page: number) {
  order.value = [...order.value, { id: nextId++, kind: "pdf", doc, page }];
}

function addAllFromDoc(doc: number) {
  const state = docs.value[doc];
  if (!state) return;
  order.value = [
    ...order.value,
    ...state.sizes.map((_, i) => ({
      id: nextId++,
      kind: "pdf" as const,
      doc,
      page: i + 1,
    })),
  ];
}

function removeItem(id: number) {
  order.value = order.value.filter((item) => item.id !== id);
  const next = new Set(selectedOrderIds.value);
  next.delete(id);
  selectedOrderIds.value = next;
}

function removeSelected() {
  const doomed = selectedOrderIds.value;
  order.value = order.value.filter((item) => !doomed.has(item.id));
  selectedOrderIds.value = new Set();
}

function toggleItem(id: number, event: MouseEvent) {
  const next = new Set(
    event.shiftKey ? selectedOrderIds.value : new Set<number>(),
  );
  if (selectedOrderIds.value.has(id) && !event.shiftKey) next.delete(id);
  else next.add(id);
  selectedOrderIds.value = next;
}

function moveItem(id: number, delta: number) {
  const index = order.value.findIndex((item) => item.id === id);
  const target = index + delta;
  if (index < 0 || target < 0 || target >= order.value.length) return;
  const next = order.value.slice();
  const [item] = next.splice(index, 1);
  next.splice(target, 0, item);
  order.value = next;
}

function previewItem(item: OrderItem) {
  if (item.kind === "image") {
    previewLabel.value = labelOf(item);
    previewSrc.value = asset(item.path);
    previewVisible.value = true;
    return;
  }
  const state = docs.value[item.doc];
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

async function pickOutput() {
  const path = await invoke<string | null>("select_save_file", {
    filter: "pdf",
    default_name: "edited.pdf",
  });
  if (path) output.value = path;
}

async function save() {
  if (!docs.value[0]?.path) {
    ElMessage.warning("请先选择左文档");
    return;
  }
  if (order.value.length === 0) {
    ElMessage.warning("结果中没有可保存的页面");
    return;
  }
  let target = output.value;
  if (!target) {
    const picked = await invoke<string | null>("select_save_file", {
      filter: "pdf",
      default_name: "edited.pdf",
    });
    if (!picked) return;
    target = picked;
    output.value = picked;
  }
  busy.value = true;
  try {
    await invoke("pdf_compose", {
      payload: {
        primary: docs.value[0].path,
        extra: docs.value[1]?.path ? [docs.value[1].path] : [],
        order: order.value.map((item) =>
          item.kind === "pdf"
            ? { kind: "pdf", doc: item.doc, page: item.page }
            : { kind: "image", path: item.path },
        ),
        output: target,
      },
    });
    ElMessage.success("已保存编辑后的 PDF");
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    busy.value = false;
  }
}

/* ===== Tauri 原生拖放：按物理坐标判定落在左面板 / 右面板 / 结果区 ===== */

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

function computeDropIndex(physicalX: number, physicalY: number) {
  const grid = gridRef.value;
  if (!grid) return;
  const scale = window.devicePixelRatio || 1;
  const x = physicalX / scale;
  const y = physicalY / scale;
  const rect = grid.getBoundingClientRect();
  if (y < rect.top || y > rect.bottom) return;
  const cells = [...grid.querySelectorAll<HTMLElement>(".order-cell")];
  if (!cells.length) {
    dropIndex.value = 0;
    return;
  }
  for (let i = 0; i < cells.length; i += 1) {
    const box = cells[i].getBoundingClientRect();
    if (y < box.bottom) {
      dropIndex.value = x < box.left + box.width / 2 ? i : i + 1;
      return;
    }
  }
  dropIndex.value = cells.length;
}

function onPanelDragOver(index: number, event: DragEvent) {
  // 浏览器预览时的视觉反馈；真实路径仍由 Tauri 全局事件提供
  event.preventDefault();
  panelHover.value = index;
}

function onThumbDragStart(event: DragEvent, doc: number, page: number) {
  draggingThumb.value = { doc, page };
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = "copy";
    event.dataTransfer.setData("text/plain", `${doc}:${page}`);
  }
}

function onThumbDragEnd() {
  draggingThumb.value = null;
}

function handleGlobalDrop(
  paths: string[],
  position?: { x: number; y: number },
) {
  // 直接走 Rust 日志通道，绕过 UI logger，确认处理器确实进入
  void import("@tauri-apps/api/core").then(({ invoke }) =>
    invoke("dnd_log", {
      message: "compose: handleGlobalDrop ENTER",
      data: { paths },
    }),
  );
  const targetPanel = position
    ? panelFromPosition(position.x, position.y)
    : panelHover.value;
  pushDndLog("compose: drop received", {
    paths,
    targetPanel,
    position,
    dropIndex: dropIndex.value,
    hasThumb: !!draggingThumb.value,
  });
  const at = dropIndex.value;
  const thumb = draggingThumb.value;
  panelHover.value = null;
  dropIndex.value = null;
  draggingThumb.value = null;

  // 面板间拖动缩略图：把该页加入结果
  if (thumb) {
    pushDndLog("compose: thumb drag -> add page", thumb);
    order.value = [
      ...order.value,
      { id: nextId++, kind: "pdf", doc: thumb.doc, page: thumb.page },
    ];
    ElMessage.success(
      `已把${thumb.doc === 0 ? "左" : "右"}文档第 ${thumb.page} 页加入结果`,
    );
    return;
  }

  const pdfs = paths.filter(isPdfPath);
  const images = paths.filter(isImagePath).sort((a, b) => a.localeCompare(b));

  // PDF：落到哪个面板就载入哪个面板；否则自动填空位
  for (const pdf of pdfs) {
    const slot = targetPanel ?? (docs.value[0] ? 1 : 0);
    pushDndLog("compose: load pdf", { slot, pdf });
    void loadDoc(slot, pdf);
  }
  // 图片：作为新页插入到结果区落点
  if (images.length) {
    const items = images.map((path) => ({
      id: nextId++,
      kind: "image" as const,
      path,
    }));
    const position =
      at === null || at < 0 || at > order.value.length
        ? order.value.length
        : at;
    const next = order.value.slice();
    next.splice(position, 0, ...items);
    order.value = next;
    pushDndLog("compose: insert images", { count: items.length, position });
    ElMessage.success(`已插入 ${items.length} 张图片`);
  }
  if (paths.length && !pdfs.length && !images.length) {
    ElMessage.warning("仅支持 PDF 或 PNG/JPG 图片");
  }
}

const disposeDrop = registerFileDrop(
  "/pdf/compose",
  (paths, position) => handleGlobalDrop(paths, position),
  (active) => {
    if (!active) {
      panelHover.value = null;
      dropIndex.value = null;
    }
  },
  (x, y) => {
    const panel = panelFromPosition(x, y);
    panelHover.value = panel;
    if (panel === null) computeDropIndex(x, y);
    else dropIndex.value = null;
  },
  "PdfCompose",
);
setActiveFileDrop("/pdf/compose");
pushDndLog("compose: view mounted, active drop key /pdf/compose");

watch(
  order,
  () => {
    for (const item of order.value) {
      if (item.kind === "pdf") void ensureThumb(item.doc, item.page);
    }
  },
  { deep: false },
);

onMounted(async () => {
  await nextTick();
  const [left, right] = pending.value ?? [];
  if (left) await loadDoc(0, left);
  if (right) await loadDoc(1, right);
  if (left) pending.value = [];
});

onBeforeUnmount(() => {
  setFileDropLogger(null);
  disposeDrop();
  thumbs.value.clear();
});
</script>

<template>
  <div class="compose-page">
    <div class="doc-row">
      <el-card
        v-for="(slot, index) in 2"
        :key="index"
        shadow="never"
        class="form-card doc-card"
        :class="{ 'doc-drop': panelHover === index }"
        @dragover="onPanelDragOver(index, $event)"
      >
        <template #header>{{ index === 0 ? "左文档" : "右文档" }}</template>

        <div class="toolbar">
          <el-button @click="pickDoc(index)">
            {{ docs[index] ? "更换" : "选择 PDF" }}
          </el-button>
          <span class="file-name" :title="docs[index]?.path">
            {{ docs[index]?.label || "拖入 PDF 到这里" }}
          </span>
        </div>

        <div v-if="docs[index]" class="doc-meta">
          <span class="muted-text">共 {{ docs[index].sizes.length }} 页</span>
          <el-button text size="small" @click="addAllFromDoc(index)">
            全部加入结果
          </el-button>
        </div>

        <div v-if="!docs[index]" class="doc-empty muted-text">
          <span>拖入 PDF 或图片到这里</span>
          <span class="doc-empty-sub">或点上方「选择 PDF」</span>
        </div>
        <div v-else class="doc-grid">
          <div
            v-for="page in docs[index].sizes.length"
            :key="page"
            class="doc-thumb-wrap"
            draggable="true"
            @dragstart="onThumbDragStart($event, index, page)"
            @dragend="onThumbDragEnd"
          >
            <PageThumb
              :page="page"
              :selected="false"
              :aspect="aspectOf({ id: -1, kind: 'pdf', doc: index, page })"
              :src="panelThumbSrc(index, page)"
              :loading="false"
              @toggle="() => addPage(index, page)"
              @preview="
                () => previewItem({ id: -1, kind: 'pdf', doc: index, page })
              "
            />
          </div>
        </div>
      </el-card>
    </div>

    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="order-head">
          <span>编辑结果 · 共 {{ totalPages }} 页</span>
          <div class="order-actions">
            <el-button
              size="small"
              :disabled="selectedOrderIds.size === 0"
              @click="removeSelected"
            >
              <el-icon><Delete /></el-icon>
              删除选中
            </el-button>
            <el-button size="small" :disabled="!hasDocs" @click="pickOutput">
              选择输出
            </el-button>
            <el-button
              size="small"
              type="primary"
              :loading="busy"
              :disabled="!hasDocs"
              @click="save"
            >
              保存 PDF
            </el-button>
          </div>
        </div>
      </template>

      <div
        ref="gridRef"
        class="order-grid"
        :class="{ 'empty-grid': totalPages === 0 }"
      >
        <div v-if="totalPages === 0" class="empty muted-text">
          点击左右面板的页面加入结果；也可把 PNG/JPG 图片拖到这里变成新页。
        </div>
        <template v-else>
          <div
            v-for="(item, index) in order"
            :key="item.id"
            class="order-cell"
            :class="{
              selected: selectedOrderIds.has(item.id),
              'drop-before': dropIndex === index,
              'drop-after':
                dropIndex === index + 1 && index === order.length - 1,
            }"
            @click="toggleItem(item.id, $event)"
          >
            <div class="order-canvas" :style="{ aspectRatio: aspectOf(item) }">
              <img :src="thumbSrc(item)" alt="" draggable="false" />
              <div class="order-badge">{{ index + 1 }}</div>
              <div class="order-tools">
                <el-button
                  text
                  size="small"
                  :disabled="index === 0"
                  @click.stop="moveItem(item.id, -1)"
                >
                  <el-icon><RefreshLeft /></el-icon>
                </el-button>
                <el-button text size="small" @click.stop="previewItem(item)">
                  <el-icon><ZoomIn /></el-icon>
                </el-button>
                <el-button
                  text
                  size="small"
                  :disabled="index === order.length - 1"
                  @click.stop="moveItem(item.id, 1)"
                >
                  <el-icon><RefreshRight /></el-icon>
                </el-button>
                <el-button text size="small" @click.stop="removeItem(item.id)">
                  <el-icon><Delete /></el-icon>
                </el-button>
              </div>
            </div>
            <div class="order-label">
              <el-tag size="small" effect="plain">
                {{
                  item.kind === "image" ? "图片" : item.doc === 0 ? "左" : "右"
                }}
              </el-tag>
              <span>{{ labelOf(item) }}</span>
            </div>
          </div>
        </template>
      </div>
      <div v-if="output" class="result-line muted-text">输出：{{ output }}</div>
      <div class="dnd-log">
        <div class="dnd-log-head">
          <span>拖放日志</span>
          <el-button text size="small" @click="dndLogs = []">清空</el-button>
        </div>
        <div v-if="dndLogs.length === 0" class="muted-text">
          尚未收到拖放事件。拖入后这里会显示每一步。
        </div>
        <div v-for="(line, i) in dndLogs" :key="i" class="dnd-log-line">
          {{ line }}
        </div>
      </div>
    </el-card>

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
  align-items: center;
  justify-content: space-between;
  margin: 6px 0;
}
.doc-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-height: 190px;
  border: 1.5px dashed var(--border-strong);
  border-radius: var(--radius-md);
  padding: 12px;
  text-align: center;
}
.doc-empty-sub {
  font-size: var(--font-xs);
  color: var(--faint);
}
.doc-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  max-height: 300px;
  overflow-y: auto;
  padding: 4px;
  background: var(--surface-subtle);
  border-radius: var(--radius-md);
}
.doc-thumb-wrap {
  cursor: grab;
  border-radius: var(--radius-md);
}
.doc-thumb-wrap:active {
  cursor: grabbing;
  opacity: 0.6;
}
.doc-thumb-wrap:hover {
  box-shadow: 0 0 0 2px var(--accent-soft);
}
@container docrow (max-width: 680px) {
  .doc-row {
    flex-direction: column;
  }
  .doc-grid {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    max-height: 200px;
  }
}
.order-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}
.order-actions {
  display: flex;
  gap: 6px;
}
.order-grid {
  container-type: inline-size;
  container-name: ordergrid;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
  gap: 10px;
  max-height: 520px;
  overflow-y: auto;
  padding: 6px;
}
.order-grid.empty-grid {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 120px;
  border: 1.5px dashed var(--border-strong);
  border-radius: var(--radius-md);
  background: transparent;
}
.empty {
  text-align: center;
  padding: 12px;
}
.order-cell {
  position: relative;
  cursor: pointer;
  border: 2px solid transparent;
  border-radius: var(--radius-md);
  padding: 4px;
  background: var(--surface-subtle);
}
.order-cell.selected {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}
.order-cell.drop-before::before,
.order-cell.drop-after::after {
  content: "";
  position: absolute;
  top: 0;
  bottom: 0;
  width: 3px;
  border-radius: 2px;
  background: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
  z-index: 2;
}
.order-cell.drop-before::before {
  left: -5px;
}
.order-cell.drop-after::after {
  right: -5px;
}
.order-canvas {
  position: relative;
  background: #fff;
  border: 1px solid var(--border);
  overflow: hidden;
}
.order-canvas img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}
.order-badge {
  position: absolute;
  top: 4px;
  left: 4px;
  background: var(--accent);
  color: #fff;
  border-radius: 999px;
  font-size: var(--font-xs);
  padding: 1px 6px;
}
.order-tools {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  display: flex;
  justify-content: space-between;
  background: rgba(255, 255, 255, 0.88);
  opacity: 0;
  transition: opacity 0.12s ease;
}
.order-cell:hover .order-tools,
.order-cell:focus-within .order-tools {
  opacity: 1;
}
.order-label {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: var(--font-xs);
  color: var(--muted);
  padding-top: 4px;
  min-width: 0;
}
.order-label span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.result-line {
  margin-top: 8px;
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

<style scoped>
.dnd-log {
  margin-top: 12px;
  padding: 8px 10px;
  border-top: 1px dashed var(--border);
  max-height: 160px;
  overflow-y: auto;
  font-size: var(--font-xs);
  line-height: 1.6;
  color: var(--muted);
}
.dnd-log-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-weight: 600;
  color: var(--text-secondary);
  margin-bottom: 4px;
}
.dnd-log-line {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  word-break: break-all;
}
</style>
