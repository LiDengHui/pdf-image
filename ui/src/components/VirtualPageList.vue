<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import PageThumb from "./PageThumb.vue";

export interface PageSizeInfo {
  width: number;
  height: number;
  rotation?: number;
}

export type PanelPage =
  | { id: number; kind: "pdf"; sourceDoc: 0 | 1; page: number }
  | { id: number; kind: "image"; path: string };

export type DropMode = "before" | "after" | "replace";
export interface DropTarget {
  doc: number;
  index: number;
  mode: DropMode;
}

const props = defineProps<{
  doc: 0 | 1;
  pages: PanelPage[];
  sizesOf: (sourceDoc: number, page: number) => PageSizeInfo | undefined;
  thumbSrc: (item: PanelPage) => string;
  label?: string;
  dropTarget: DropTarget | null;
  dragging: boolean;
}>();

const emit = defineEmits<{
  pointerStart: [doc: number, index: number, event: PointerEvent];
  preview: [doc: number, item: PanelPage];
  removePage: [doc: number, index: number];
  movePage: [doc: number, index: number, delta: number];
  visible: [doc: number, items: PanelPage[]];
}>();

const CONTENT_WIDTH = 130;
const ROW_PADDING = 28;
const MIN_ROW = 96;
const MAX_ROW = 260;
const OVERSCAN = 3;

const viewport = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewportHeight = ref(480);
const contentWidth = ref(CONTENT_WIDTH);
let observer: ResizeObserver | null = null;

function onScroll() {
  if (viewport.value) scrollTop.value = viewport.value.scrollTop;
}

function aspectOf(item: PanelPage): number {
  if (item.kind === "image") return 210 / 297;
  const size = props.sizesOf(item.sourceDoc, item.page);
  return size?.height ? size.width / size.height : 210 / 297;
}

const rowHeights = computed(() =>
  props.pages.map((item) => {
    const widthOverHeight = aspectOf(item) || 210 / 297;
    return Math.min(
      MAX_ROW,
      Math.max(
        MIN_ROW,
        Math.round(contentWidth.value / widthOverHeight + ROW_PADDING),
      ),
    );
  }),
);

const offsets = computed(() => {
  const out = [0];
  for (const height of rowHeights.value) out.push(out[out.length - 1] + height);
  return out;
});

const totalHeight = computed(() => offsets.value[props.pages.length] ?? 0);

function firstVisibleAt(y: number) {
  const offs = offsets.value;
  const total = props.pages.length;
  let lo = 0;
  let hi = total;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (offs[mid + 1] <= y) lo = mid + 1;
    else hi = mid;
  }
  return Math.min(lo, Math.max(0, total - 1));
}

const range = computed(() => {
  const total = props.pages.length;
  if (total === 0) return { start: 0, end: 0, offsetTop: 0, totalHeight: 0 };
  const offs = offsets.value;
  const maxScroll = Math.max(
    0,
    totalHeight.value - Math.max(1, viewportHeight.value),
  );
  const top = Math.min(Math.max(0, scrollTop.value), maxScroll);
  const first = firstVisibleAt(top);
  const bottom = Math.min(totalHeight.value, top + viewportHeight.value);
  let last = firstVisibleAt(bottom);
  if (last < total) last += 1;
  const start = Math.max(0, first - OVERSCAN);
  const end = Math.min(total, last + OVERSCAN);
  return {
    start,
    end: Math.max(start, end),
    offsetTop: offs[start],
    totalHeight: totalHeight.value,
  };
});

const visibleRows = computed(() => {
  const out: { item: PanelPage; index: number; height: number }[] = [];
  for (let i = range.value.start; i < range.value.end; i += 1) {
    out.push({ item: props.pages[i], index: i, height: rowHeights.value[i] });
  }
  return out;
});

watch(
  visibleRows,
  (rows) =>
    emit(
      "visible",
      props.doc,
      rows.map((row) => row.item),
    ),
  { immediate: true },
);

function isDrop(index: number, mode: DropMode) {
  const target = props.dropTarget;
  return (
    target?.doc === props.doc && target.index === index && target.mode === mode
  );
}

function sourceLabel(item: PanelPage) {
  if (item.kind === "image") return "图片";
  return item.sourceDoc === props.doc
    ? "本页"
    : item.sourceDoc === 0
      ? "左"
      : "右";
}

function pageLabel(item: PanelPage, index: number) {
  if (item.kind === "image") return item.path.split(/[\\/]/).pop() || "图片";
  return `第 ${item.page} 页 · 位置 ${index + 1}`;
}

onMounted(() => {
  const el = viewport.value;
  if (!el) return;
  const measure = () => {
    const thumb = el.querySelector<HTMLElement>(".virtual-thumb");
    viewportHeight.value = el.clientHeight || 480;
    if (thumb?.clientWidth) contentWidth.value = thumb.clientWidth;
  };
  measure();
  observer = new ResizeObserver(measure);
  observer.observe(el);
});

onBeforeUnmount(() => observer?.disconnect());
</script>

<template>
  <div ref="viewport" class="virtual-viewport" @scroll.passive="onScroll">
    <div class="virtual-spacer" :style="{ height: `${range.totalHeight}px` }">
      <div
        class="virtual-window"
        :style="{ transform: `translateY(${range.offsetTop}px)` }"
      >
        <div
          v-for="row in visibleRows"
          :key="row.item.id"
          class="virtual-row"
          :class="{
            'drop-before': dragging && isDrop(row.index, 'before'),
            'drop-after': dragging && isDrop(row.index, 'after'),
            'drop-replace': dragging && isDrop(row.index, 'replace'),
          }"
          :style="{ height: `${row.height}px` }"
          :data-doc="doc"
          :data-index="row.index"
          @pointerdown="emit('pointerStart', doc, row.index, $event)"
        >
          <div class="virtual-page-index">{{ row.index + 1 }}</div>
          <div class="virtual-thumb">
            <PageThumb
              :page="row.index + 1"
              :selected="false"
              :aspect="aspectOf(row.item)"
              :src="thumbSrc(row.item)"
              :loading="false"
              @toggle="emit('preview', doc, row.item)"
              @preview="emit('preview', doc, row.item)"
            />
          </div>
          <div class="virtual-info">
            <div class="virtual-title">
              {{ pageLabel(row.item, row.index) }}
            </div>
            <el-tag size="small" effect="plain">{{
              sourceLabel(row.item)
            }}</el-tag>
            <div class="virtual-actions">
              <el-button
                text
                size="small"
                :disabled="row.index === 0"
                @click.stop="emit('movePage', doc, row.index, -1)"
              >
                上移
              </el-button>
              <el-button
                text
                size="small"
                :disabled="row.index === pages.length - 1"
                @click.stop="emit('movePage', doc, row.index, 1)"
              >
                下移
              </el-button>
              <el-button
                text
                size="small"
                @click.stop="emit('preview', doc, row.item)"
                >预览</el-button
              >
              <el-button
                text
                size="small"
                type="danger"
                @click.stop="emit('removePage', doc, row.index)"
              >
                删除
              </el-button>
            </div>
            <div v-if="isDrop(row.index, 'replace')" class="replace-hint">
              松开替换此页
            </div>
          </div>
        </div>
      </div>
    </div>
    <div v-if="pages.length === 0" class="virtual-empty muted-text">
      拖入 PDF 或图片到这里，或从另一面板拖一页过来
    </div>
  </div>
</template>

<style scoped>
.virtual-viewport {
  position: relative;
  height: 480px;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 4px;
  background: var(--surface-subtle);
  border-radius: var(--radius-md);
}
.virtual-spacer {
  position: relative;
  width: 100%;
}
.virtual-window {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  will-change: transform;
}
.virtual-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-radius: var(--radius-md);
  box-sizing: border-box;
  cursor: grab;
  transition: background 0.12s ease;
}
.virtual-row:active {
  cursor: grabbing;
}
.virtual-row:hover {
  background: var(--canvas);
}
.virtual-row.drop-replace {
  background: var(--accent-soft);
  box-shadow: inset 3px 0 0 var(--accent);
}
.virtual-row.drop-before::before,
.virtual-row.drop-after::after {
  content: "";
  position: absolute;
  left: 8px;
  right: 8px;
  height: 3px;
  border-radius: 2px;
  background: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
  z-index: 2;
}
.virtual-row.drop-before::before {
  top: 0;
}
.virtual-row.drop-after::after {
  bottom: 0;
}
.virtual-page-index {
  width: 28px;
  flex-shrink: 0;
  text-align: center;
  font-size: var(--font-xs);
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.virtual-thumb {
  width: 130px;
  flex-shrink: 0;
}
.virtual-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
}
.virtual-title {
  font-size: var(--font-sm);
  font-weight: 500;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 100%;
}
.virtual-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  opacity: 0;
  transition: opacity 0.12s ease;
}
.virtual-row:hover .virtual-actions,
.virtual-row:focus-within .virtual-actions {
  opacity: 1;
}
@media (hover: none) {
  .virtual-actions {
    opacity: 1;
  }
}
.replace-hint {
  font-size: var(--font-xs);
  color: var(--accent);
  font-weight: 600;
}
.virtual-empty {
  position: absolute;
  inset: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 16px;
  border: 1.5px dashed var(--border-strong);
  border-radius: var(--radius-md);
}
</style>
