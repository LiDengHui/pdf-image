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
import { ElMessage } from "element-plus";
import {
  Delete,
  DocumentAdd,
  Plus,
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
}

interface DocState {
  path: string;
  label: string;
  sizes: PageSizeDto[];
}

interface OrderItem {
  id: number;
  doc: number;
  page: number;
}

const THUMB_WIDTH = 400;
const PREVIEW_MAX_WIDTH = 2400;
const COLUMNS = 5;

const docs = ref<DocState[]>([]);
const thumbs = ref<Map<string, string>>(new Map());
const inFlight = new Set<string>();
const output = useSessionState("pdfCompose.output", "");
// 从首页带入的待编辑文档：第 1 个作主文档，第 2 个作参考文档。
const pending = useSessionState<string[]>("pdfCompose.pending", []);
const order = ref<OrderItem[]>([]);
const busy = ref(false);
const activeDoc = ref(0);

const previewSrc = ref("");
const previewLabel = ref("");
const previewLoading = ref(false);
const previewZoom = ref(1);
const previewBox = ref<HTMLDivElement | null>(null);
let nextId = 1;

const selectedOrderIds = ref<Set<number>>(new Set());
const previewVisible = ref(false);

const thumbKey = (doc: number, page: number) => `${doc}:${page}`;
const thumbSrc = (doc: number, page: number) =>
  thumbs.value.get(thumbKey(doc, page)) || "";
const aspectOf = (doc: number, page: number) => {
  const size = docs.value[doc]?.sizes[page - 1];
  if (!size || !size.width) return 0.707;
  return size.height / size.width;
};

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
    const label = path.split(/[\\/]/).pop() || path;
    const state: DocState = { path, label, sizes };
    const next = docs.value.slice();
    next[index] = state;
    docs.value = next;
    if (index === 1) rebuildOrderFromDocs();
    else resetOrderToDoc0();
    activeDoc.value = index;
    void ensureThumb(index, 1);
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    busy.value = false;
  }
}

function resetOrderToDoc0() {
  order.value = (docs.value[0]?.sizes || []).map((_, i) => ({
    id: nextId++,
    doc: 0,
    page: i + 1,
  }));
  selectedOrderIds.value = new Set();
}

function rebuildOrderFromDocs() {
  if (order.value.length > 0) return;
  resetOrderToDoc0();
}

async function ensureThumb(doc: number, page: number) {
  const key = thumbKey(doc, page);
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
    next.set(key, convertFileSrc(rendered.path));
    thumbs.value = next;
  } catch {
    // 单页失败不影响其他缩略图
  } finally {
    inFlight.delete(key);
  }
}

async function showPreview(doc: number, page: number) {
  const state = docs.value[doc];
  if (!state) return;
  previewLabel.value = `${state.label} · 第 ${page} 页`;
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
  try {
    const rendered = await invoke<RenderedPageDto>("pdf_print_render_page", {
      input: state.path,
      page,
      width,
      quality: "preview",
    });
    previewSrc.value = convertFileSrc(rendered.path);
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    previewLoading.value = false;
  }
}

function addPage(doc: number, page: number) {
  order.value = [...order.value, { id: nextId++, doc, page }];
}

function addAllFromDoc(doc: number) {
  const state = docs.value[doc];
  if (!state) return;
  const items = state.sizes.map((_, i) => ({ id: nextId++, doc, page: i + 1 }));
  order.value = [...order.value, ...items];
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
    ElMessage.warning("请先选择主文档");
    return;
  }
  if (order.value.length === 0) {
    ElMessage.warning("文档中没有可保存的页面");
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
        order: order.value.map((item) => ({ doc: item.doc, page: item.page })),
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

function onDrop(files: string[]) {
  const pdf = files.find((file) => file.toLowerCase().endsWith(".pdf"));
  if (!pdf) return;
  if (!docs.value[0]) void loadDoc(0, pdf);
  else void loadDoc(1, pdf);
}

watch(
  order,
  () => {
    for (const item of order.value) void ensureThumb(item.doc, item.page);
  },
  { deep: false },
);

onMounted(async () => {
  await nextTick();
  const [primary, secondary] = pending.value ?? [];
  if (primary) await loadDoc(0, primary);
  if (secondary) await loadDoc(1, secondary);
  if (primary) pending.value = [];
});

onBeforeUnmount(() => {
  thumbs.value.clear();
});
</script>

<template>
  <div class="compose-page">
    <FileDropZone
      :compact="docs.length > 0"
      title="导入两个 PDF 进行页面编辑"
      hint="先拖入主文档，再拖入参考文档；可把参考文档的任意页插入主文档、调整顺序或删除。"
      :chips="['两文档', '插入页面', '删除页面']"
      @drop="onDrop"
    />

    <div class="doc-row">
      <el-card
        v-for="(slot, index) in 2"
        :key="index"
        shadow="never"
        class="form-card doc-card"
      >
        <template #header>{{ index === 0 ? "主文档" : "参考文档" }}</template>
        <div class="toolbar">
          <el-button @click="pickDoc(index)">
            {{ docs[index] ? "更换" : "选择 PDF" }}
          </el-button>
          <span class="file-name" :title="docs[index]?.path">
            {{ docs[index]?.label || "尚未选择" }}
          </span>
        </div>
        <div v-if="docs[index]" class="doc-meta">
          <span class="muted-text">共 {{ docs[index].sizes.length }} 页</span>
          <el-button text size="small" @click="addAllFromDoc(index)"
            >全部追加</el-button
          >
        </div>
        <div class="doc-grid">
          <PageThumb
            v-for="page in docs[index]?.sizes.length || 0"
            :key="page"
            :page="page"
            :selected="false"
            :aspect="aspectOf(index, page)"
            :src="thumbSrc(index, page)"
            :loading="false"
            @toggle="() => addPage(index, page)"
            @preview="() => showPreview(index, page)"
          />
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
            <el-button size="small" :disabled="!hasDocs" @click="pickOutput"
              >选择输出</el-button
            >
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

      <div v-if="totalPages === 0" class="empty muted-text">
        从上方文档点击页面即可加入结果，点击缩略图查看详情。
      </div>
      <div v-else class="order-grid">
        <div
          v-for="(item, index) in order"
          :key="item.id"
          class="order-cell"
          :class="{ selected: selectedOrderIds.has(item.id) }"
          @click="toggleItem(item.id, $event)"
        >
          <div
            class="order-canvas"
            :style="{ aspectRatio: aspectOf(item.doc, item.page) }"
          >
            <img
              :src="thumbSrc(item.doc, item.page)"
              alt=""
              draggable="false"
            />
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
              <el-button
                text
                size="small"
                @click.stop="showPreview(item.doc, item.page)"
              >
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
            <el-tag size="small" effect="plain">{{
              item.doc === 0 ? "主" : "参考"
            }}</el-tag>
            <span>第 {{ item.page }} 页</span>
          </div>
        </div>
      </div>
      <div v-if="output" class="result-line muted-text">输出：{{ output }}</div>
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

@container docrow (max-width: 680px) {
  .doc-row {
    flex-direction: column;
  }
  .doc-grid {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    max-height: 200px;
  }
}
.doc-card {
  flex: 1;
  min-width: 0;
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
.doc-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  max-height: 260px;
  overflow-y: auto;
  padding: 4px;
  background: var(--surface-subtle);
  border-radius: var(--radius-md);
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
.order-cell {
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
.order-canvas {
  position: relative;
  /* 纸张保持真实白色，深色主题下也不反色 */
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
  transition: opacity 0.15s ease;
}
.order-cell:hover .order-tools {
  opacity: 1;
}
.order-label {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: var(--font-xs);
  color: var(--muted);
  padding-top: 4px;
}
.empty {
  padding: 24px 0;
  text-align: center;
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
  /* 纸张保持真实白色，深色主题下也不反色 */
  background: #fff;
}
.preview-canvas img {
  height: auto;
  max-width: none;
}
.result-line {
  margin-top: 8px;
}
</style>
