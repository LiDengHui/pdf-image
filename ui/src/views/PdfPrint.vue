<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import { invoke } from "@tauri-apps/api/core";
import { convertFileSrc } from "@tauri-apps/api/core";
import { ElMessage } from "element-plus";
import {
  Printer,
  RefreshLeft,
  RefreshRight,
  ZoomIn,
  ZoomOut,
} from "@element-plus/icons-vue";
import FileDropZone from "../components/FileDropZone.vue";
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
  cached: boolean;
}

interface PrintResultDto {
  printed_pages: number;
  printer: string | null;
  silent: boolean;
  hint: string | null;
}

const COLUMNS = 5;
const THUMB_WIDTH = 400;
const PREVIEW_MAX_WIDTH = 2400;

const input = useSessionState("pdfPrint.input", "");
const printer = useSessionState("pdfPrint.printer", "");
const copies = useSessionState("pdfPrint.copies", "1");
const pageText = ref("");

const sizes = ref<PageSizeDto[]>([]);
const loadingDoc = ref(false);
const selecting = ref(false);
const printing = ref(false);
const lastResult = ref<PrintResultDto | null>(null);

const selected = ref<Set<number>>(new Set());
const thumbs = ref<Map<number, string>>(new Map());
const thumbInFlight = new Set<number>();

const previewPage = ref(1);
const previewSrc = ref("");
const previewLoading = ref(false);
const previewZoom = ref(1);
const previewBox = ref<HTMLDivElement | null>(null);

const printers = ref<string[]>([]);
const gridBox = ref<HTMLDivElement | null>(null);
const scrollTop = ref(0);
const viewportHeight = ref(600);
const containerWidth = ref(900);
let resizeObserver: ResizeObserver | null = null;
let thumbTimer: number | null = null;
let previewTimer: number | null = null;

const pageCount = computed(() => sizes.value.length);
const selectedCount = computed(() => selected.value.size);

const aspectOf = (page: number) => {
  const size = sizes.value[page - 1];
  if (!size || !size.height) return 210 / 297;
  return size.width / size.height;
};

const cellWidth = computed(() =>
  Math.max(96, Math.floor((containerWidth.value - 24) / COLUMNS) - 10),
);
const rowHeight = computed(() => {
  const first = sizes.value[0];
  const aspect = first && first.width ? first.height / first.width : 1.414;
  return cellWidth.value * aspect + 34;
});

const firstVisibleRow = computed(() =>
  Math.max(0, Math.floor(scrollTop.value / rowHeight.value) - 1),
);
const visibleRows = computed(
  () => Math.ceil(viewportHeight.value / rowHeight.value) + 3,
);
const visibleStart = computed(() => firstVisibleRow.value * COLUMNS + 1);
const visibleEnd = computed(() =>
  Math.min(
    pageCount.value,
    (firstVisibleRow.value + visibleRows.value) * COLUMNS,
  ),
);
const visiblePages = computed(() => {
  const start = visibleStart.value;
  const end = visibleEnd.value;
  const pages: number[] = [];
  for (let page = start; page <= end; page += 1) pages.push(page);
  return pages;
});
const gridHeight = computed(() => {
  const rows = Math.ceil(pageCount.value / COLUMNS);
  return rows * rowHeight.value;
});

const selectedText = computed(() => {
  if (selected.value.size === 0) return "";
  if (selected.value.size === pageCount.value) return "全部";
  const pages = Array.from(selected.value).sort((a, b) => a - b);
  const parts: string[] = [];
  let start = pages[0];
  let prev = pages[0];
  const push = (from: number, to: number) =>
    parts.push(from === to ? `${from}` : `${from}-${to}`);
  for (const page of pages.slice(1)) {
    if (page === prev + 1) {
      prev = page;
      continue;
    }
    push(start, prev);
    start = page;
    prev = page;
  }
  push(start, prev);
  return parts.join(",");
});

watch(selectedText, (text) => {
  if (!selecting.value) pageText.value = text;
});

async function pickFile() {
  const paths = await invoke<string[]>("select_files", { filter: "pdf" });
  if (paths?.length) await openFile(paths[0]);
}

async function openFile(path: string) {
  if (!path) return;
  input.value = path;
  loadingDoc.value = true;
  selected.value = new Set();
  thumbs.value = new Map();
  thumbInFlight.clear();
  previewSrc.value = "";
  pageText.value = "";
  lastResult.value = null;
  try {
    sizes.value = await invoke<PageSizeDto[]>("pdf_print_page_sizes", {
      input: path,
    });
    previewPage.value = 1;
    if (sizes.value.length > 0) await ensurePreview(1);
  } catch (error) {
    ElMessage.error(String(error));
    sizes.value = [];
  } finally {
    loadingDoc.value = false;
  }
}

async function loadPrinters() {
  try {
    printers.value = await invoke<string[]>("pdf_print_list_printers");
  } catch {
    printers.value = [];
  }
}

async function ensureThumb(page: number) {
  if (thumbs.value.has(page) || thumbInFlight.has(page)) return;
  thumbInFlight.add(page);
  try {
    const rendered = await invoke<RenderedPageDto>("pdf_print_render_page", {
      input: input.value,
      page,
      width: THUMB_WIDTH,
      quality: "thumb",
    });
    const next = new Map(thumbs.value);
    next.set(page, convertFileSrc(rendered.path));
    thumbs.value = next;
  } catch {
    // 单页失败不阻塞其他页
  } finally {
    thumbInFlight.delete(page);
  }
}

function scheduleThumbs() {
  if (thumbTimer != null) window.clearTimeout(thumbTimer);
  thumbTimer = window.setTimeout(() => {
    for (const page of visiblePages.value) void ensureThumb(page);
  }, 80);
}

watch([visiblePages], scheduleThumbs, { immediate: true });

async function ensurePreview(page: number) {
  if (!input.value || page < 1 || page > pageCount.value) return;
  previewPage.value = page;
  previewLoading.value = true;
  const box = previewBox.value;
  const targetWidth = Math.min(
    PREVIEW_MAX_WIDTH,
    Math.max(
      600,
      Math.round(
        (box?.clientWidth || 900) * window.devicePixelRatio * previewZoom.value,
      ),
    ),
  );
  try {
    const rendered = await invoke<RenderedPageDto>("pdf_print_render_page", {
      input: input.value,
      page,
      width: targetWidth,
      quality: "preview",
    });
    if (previewPage.value === page)
      previewSrc.value = convertFileSrc(rendered.path);
    void prefetchNeighbors(page);
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    previewLoading.value = false;
  }
}

async function prefetchNeighbors(page: number) {
  const box = previewBox.value;
  const width = Math.min(
    PREVIEW_MAX_WIDTH,
    Math.max(
      600,
      Math.round((box?.clientWidth || 900) * window.devicePixelRatio),
    ),
  );
  for (const neighbor of [page - 1, page + 1]) {
    if (neighbor < 1 || neighbor > pageCount.value) continue;
    invoke("pdf_print_render_page", {
      input: input.value,
      page: neighbor,
      width,
      quality: "preview",
    }).catch(() => undefined);
  }
}

function togglePage(page: number, shift: boolean) {
  const next = new Set(selected.value);
  if (shift && next.size > 0) {
    const anchor = previewPage.value;
    const [low, high] = anchor <= page ? [anchor, page] : [page, anchor];
    for (let i = low; i <= high; i += 1) next.add(i);
  } else if (next.has(page)) {
    next.delete(page);
  } else {
    next.add(page);
  }
  selected.value = next;
}

function selectAll() {
  selected.value = new Set(
    Array.from({ length: pageCount.value }, (_, i) => i + 1),
  );
}

function clearSelection() {
  selected.value = new Set();
}

function selectParity(odd: boolean) {
  const next = new Set<number>();
  for (let page = 1; page <= pageCount.value; page += 1) {
    if (page % 2 === (odd ? 1 : 0)) next.add(page);
  }
  selected.value = next;
}

function applyPageText() {
  if (!pageText.value.trim()) {
    selected.value = new Set();
    return;
  }
  const next = new Set<number>();
  for (const token of pageText.value.split(",")) {
    const part = token.trim();
    if (!part) continue;
    const [from, to] = part.split("-");
    const start = Number(from);
    const end = to === undefined ? start : Number(to);
    if (!Number.isFinite(start) || !Number.isFinite(end)) continue;
    const [low, high] = start <= end ? [start, end] : [end, start];
    for (
      let page = Math.max(1, low);
      page <= Math.min(pageCount.value, high);
      page += 1
    ) {
      next.add(page);
    }
  }
  selected.value = next;
}

function onScroll(event: Event) {
  const el = event.target as HTMLElement;
  scrollTop.value = el.scrollTop;
  viewportHeight.value = el.clientHeight;
  scheduleThumbs();
}

function goPreview(delta: number) {
  const next = previewPage.value + delta;
  if (next < 1 || next > pageCount.value) return;
  void ensurePreview(next);
}

function zoom(delta: number) {
  previewZoom.value = Math.min(
    3,
    Math.max(1, Number((previewZoom.value + delta).toFixed(2))),
  );
  if (previewTimer != null) window.clearTimeout(previewTimer);
  previewTimer = window.setTimeout(
    () => void ensurePreview(previewPage.value),
    200,
  );
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowLeft") {
    event.preventDefault();
    goPreview(-1);
  } else if (event.key === "ArrowRight") {
    event.preventDefault();
    goPreview(1);
  } else if (
    (event.metaKey || event.ctrlKey) &&
    event.key.toLowerCase() === "a"
  ) {
    event.preventDefault();
    selectAll();
  }
}

async function printSelected() {
  if (selected.value.size === 0) {
    ElMessage.warning("请先选择要打印的页码");
    return;
  }
  printing.value = true;
  lastResult.value = null;
  try {
    const result = await invoke<PrintResultDto>("pdf_print", {
      payload: {
        input: input.value,
        pages: selectedText.value,
        printer: printer.value || null,
        copies: Number(copies.value) || 1,
      },
    });
    lastResult.value = result;
    if (result.silent) {
      ElMessage.success(`已发送 ${result.printed_pages} 页到打印机`);
    } else {
      ElMessage.info(result.hint || "已打开系统打印窗口");
    }
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    printing.value = false;
  }
}

function onDrop(files: string[]) {
  const pdf = files.find((file) => file.toLowerCase().endsWith(".pdf"));
  if (pdf) void openFile(pdf);
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  await loadPrinters();
  if (input.value) await openFile(input.value);
  await nextTick();
  const box = gridBox.value;
  if (box) {
    containerWidth.value = box.clientWidth;
    viewportHeight.value = box.clientHeight;
    resizeObserver = new ResizeObserver(() => {
      containerWidth.value = box.clientWidth;
      viewportHeight.value = box.clientHeight;
    });
    resizeObserver.observe(box);
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  resizeObserver?.disconnect();
  if (thumbTimer != null) window.clearTimeout(thumbTimer);
  if (previewTimer != null) window.clearTimeout(previewTimer);
});
</script>

<template>
  <div class="print-page">
    <FileDropZone
      :compact="!!input"
      title="导入要打印的 PDF"
      hint="拖入 PDF，或使用下方按钮选择；缩略图按需加载，大文档也不会卡顿。"
      :chips="['选页预览', '只打印选中页']"
      @drop="onDrop"
    />

    <el-card shadow="never" class="form-card">
      <template #header>文件与打印设置</template>
      <div class="toolbar">
        <el-button @click="pickFile">选择 PDF</el-button>
        <span class="file-name" :title="input">{{
          input || "尚未选择文件"
        }}</span>
        <el-button :disabled="!input" @click="openFile(input)"
          >重新载入</el-button
        >
      </div>
      <el-form inline label-width="auto" style="margin-top: var(--space-2)">
        <el-form-item label="打印机">
          <el-select
            v-model="printer"
            clearable
            placeholder="系统默认打印机"
            style="width: 220px"
          >
            <el-option
              v-for="item in printers"
              :key="item"
              :label="item"
              :value="item"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="份数">
          <el-input v-model="copies" style="width: 90px" />
        </el-form-item>
        <el-form-item label="页码">
          <el-input
            v-model="pageText"
            placeholder="例如 1-3,5"
            style="width: 200px"
            @blur="applyPageText"
            @keyup.enter="applyPageText"
          />
        </el-form-item>
      </el-form>
    </el-card>

    <el-card v-if="pageCount" shadow="never" class="form-card">
      <div class="print-workspace-wrap">
        <div class="workspace">
          <div class="list-pane">
            <div class="list-head">
              <span class="muted-text">
                共 {{ pageCount }} 页，已选 {{ selectedCount }} 页
              </span>
              <div class="list-actions">
                <el-button text size="small" @click="selectAll">全选</el-button>
                <el-button text size="small" @click="selectParity(true)"
                  >奇数页</el-button
                >
                <el-button text size="small" @click="selectParity(false)"
                  >偶数页</el-button
                >
                <el-button text size="small" @click="clearSelection"
                  >清空</el-button
                >
              </div>
            </div>
            <div ref="gridBox" class="thumb-grid" @scroll="onScroll">
              <div :style="{ height: `${gridHeight}px`, position: 'relative' }">
                <div
                  class="thumb-window"
                  :style="{
                    position: 'absolute',
                    left: 0,
                    right: 0,
                    top: `${firstVisibleRow * rowHeight}px`,
                  }"
                >
                  <PageThumb
                    v-for="page in visiblePages"
                    :key="page"
                    :page="page"
                    :selected="selected.has(page)"
                    :aspect="aspectOf(page)"
                    :src="thumbs.get(page) || ''"
                    :loading="thumbInFlight.has(page)"
                    @toggle="togglePage"
                    @preview="ensurePreview"
                  />
                </div>
              </div>
            </div>
          </div>

          <div class="preview-pane">
            <div class="preview-head">
              <div class="preview-nav">
                <el-button
                  text
                  :icon="RefreshLeft"
                  :disabled="previewPage <= 1"
                  @click="goPreview(-1)"
                />
                <span class="preview-title"
                  >第 {{ previewPage }} / {{ pageCount }} 页</span
                >
                <el-button
                  text
                  :icon="RefreshRight"
                  :disabled="previewPage >= pageCount"
                  @click="goPreview(1)"
                />
              </div>
              <div class="preview-nav">
                <el-button
                  text
                  :icon="ZoomOut"
                  :disabled="previewZoom <= 1"
                  @click="zoom(-0.25)"
                />
                <span class="muted-text"
                  >{{ Math.round(previewZoom * 100) }}%</span
                >
                <el-button
                  text
                  :icon="ZoomIn"
                  :disabled="previewZoom >= 3"
                  @click="zoom(0.25)"
                />
              </div>
            </div>
            <div
              ref="previewBox"
              v-loading="previewLoading"
              class="preview-canvas"
            >
              <img
                v-if="previewSrc"
                :src="previewSrc"
                :style="{ width: `${previewZoom * 100}%` }"
                alt=""
              />
              <div v-else class="muted-text">选择左侧缩略图查看完整页面</div>
            </div>
          </div>
        </div>
      </div>

      <div class="action-bar">
        <div>
          <div class="action-title">打印准备</div>
          <div class="muted-text">
            仅打印选中页；打印走原始矢量内容，与预览清晰度无关。
          </div>
        </div>
        <el-button
          type="primary"
          :icon="Printer"
          :loading="printing"
          :disabled="selectedCount === 0"
          @click="printSelected"
        >
          {{ printing ? "发送中..." : `打印 ${selectedCount} 页` }}
        </el-button>
      </div>
      <div v-if="lastResult" class="result-line muted-text">
        已发送 {{ lastResult.printed_pages }} 页
        <template v-if="lastResult.printer"
          >到 {{ lastResult.printer }}</template
        >
        <template v-else>到默认打印机</template>
      </div>
    </el-card>
  </div>
</template>

<style scoped>
.print-page {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 12px;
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
.print-workspace-wrap {
  container-type: inline-size;
  container-name: viewport-workspace;
}
.workspace {
  display: flex;
  gap: 12px;
  min-height: 520px;
}

/* 由容器自身宽度决定列数，而不是窗口宽度：嵌进窄区域也能正确堆叠 */
@container viewport-workspace (max-width: 720px) {
  .workspace {
    flex-direction: column;
    min-height: 0;
  }
  .list-pane,
  .preview-pane {
    flex: 1 1 auto;
    min-width: 0;
  }
  .thumb-grid {
    max-height: 320px;
  }
  .preview-canvas {
    min-height: 300px;
  }
}
.list-pane {
  flex: 1 1 60%;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.list-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}
.list-actions {
  display: flex;
  gap: 4px;
}
.thumb-grid {
  flex: 1;
  overflow-y: auto;
  max-height: 560px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 8px;
  background: var(--surface-subtle);
}
.thumb-window {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 12px;
  align-content: start;
}
.preview-pane {
  flex: 1 1 40%;
  min-width: 320px;
  display: flex;
  flex-direction: column;
}
.preview-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}
.preview-nav {
  display: flex;
  align-items: center;
  gap: 4px;
}
.preview-title {
  font-size: var(--font-sm);
  color: var(--text);
}
.preview-canvas {
  flex: 1;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  /* 纸张保持真实白色，深色主题下也不反色 */
  background: #fff;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding: 12px;
  min-height: 480px;
}
.preview-canvas img {
  height: auto;
  max-width: none;
  box-shadow: 0 1px 6px rgba(0, 0, 0, 0.12);
}
.result-line {
  margin-top: 8px;
}
</style>
