<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import PageThumb from "./PageThumb.vue";

interface PageSize {
  width: number;
  height: number;
  rotation: number;
}

const props = defineProps<{
  doc: number;
  sizes: PageSize[];
  thumbSrc: (doc: number, page: number) => string;
  label?: string;
}>();

const emit = defineEmits<{
  add: [doc: number, page: number];
  preview: [doc: number, page: number];
  dragStart: [doc: number, page: number, event: DragEvent];
  dragEnd: [];
  visible: [doc: number, pages: number[]];
}>();

/** 缩略图内容宽度（CSS 与这里必须一致） */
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

/** 行高按该页真实宽高比计算：横版矮、竖版高，和 PDF 阅读器一致。 */
const rowHeights = computed(() =>
  props.sizes.map((size) => {
    const width = size.width || 1;
    const heightOverWidth = size.height / width;
    return Math.min(
      MAX_ROW,
      Math.max(
        MIN_ROW,
        Math.round(contentWidth.value * heightOverWidth + ROW_PADDING),
      ),
    );
  }),
);

/** 前缀和：offset[i] = 前 i 页累计高度 */
const offsets = computed(() => {
  const out = [0];
  for (const height of rowHeights.value) out.push(out[out.length - 1] + height);
  return out;
});

const totalHeight = computed(() => offsets.value[props.sizes.length] ?? 0);

function firstVisibleAt(y: number): number {
  const offs = offsets.value;
  const total = props.sizes.length;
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
  const total = props.sizes.length;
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
  const out: { page: number; height: number }[] = [];
  for (let i = range.value.start; i < range.value.end; i += 1) {
    out.push({ page: i + 1, height: rowHeights.value[i] });
  }
  return out;
});

function aspect(page: number) {
  const size = props.sizes[page - 1];
  if (!size || !size.height) return 0.707;
  return size.width / size.height;
}

watch(
  visibleRows,
  (rows) =>
    emit(
      "visible",
      props.doc,
      rows.map((row) => row.page),
    ),
  { immediate: true },
);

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
          :key="row.page"
          class="virtual-row"
          :style="{ height: `${row.height}px` }"
          draggable="true"
          @dragstart="emit('dragStart', doc, row.page, $event)"
          @dragend="emit('dragEnd')"
        >
          <div class="virtual-page-index">{{ row.page }}</div>
          <div class="virtual-thumb">
            <PageThumb
              :page="row.page"
              :selected="false"
              :aspect="aspect(row.page)"
              :src="thumbSrc(doc, row.page)"
              :loading="false"
              @toggle="emit('add', doc, row.page)"
              @preview="emit('preview', doc, row.page)"
            />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.virtual-viewport {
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
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 4px;
  cursor: grab;
  border-radius: var(--radius-md);
  box-sizing: border-box;
}
.virtual-row:active {
  cursor: grabbing;
  opacity: 0.6;
}
.virtual-row:hover {
  box-shadow: 0 0 0 2px var(--accent-soft);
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
  /* 1 列：宽度固定，高度由 aspectRatio 决定，和 PDF 阅读器一致 */
  width: 130px;
  flex-shrink: 0;
}
</style>
