<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { toast } from "../utils/feedback";
import PageThumb from "./PageThumb.vue";
import type {
  DropMode,
  DropTarget,
  PageSizeInfo,
  PanelPage,
} from "../types/pageList";

export type {
  DropMode,
  DropTarget,
  PageSizeInfo,
  PanelPage,
} from "../types/pageList";

const props = defineProps<{
  doc: 0 | 1;
  pages: PanelPage[];
  sizesOf: (sourceDoc: number, page: number) => PageSizeInfo | undefined;
  thumbSrc: (item: PanelPage) => string;
  label?: string;
  dropTarget: DropTarget | null;
  dragging: boolean;
  dragSource?: { doc: number; index: number } | null;
  empty?: boolean;
  selected?: number[];
  dense?: boolean;
}>();

const emit = defineEmits<{
  pointerStart: [doc: number, index: number, event: PointerEvent];
  visible: [doc: number, items: PanelPage[]];
}>();

const ROW_PADDING = 10;
const MIN_ROW = 64;
const MAX_ROW = 900;
const OVERSCAN = 3;

const viewport = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewportHeight = ref(480);
const contentWidth = ref(150);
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

function dropHint(index: number): string {
  if (isDrop(index, "before")) return "插入到此处";
  if (isDrop(index, "after")) return "插入到此处";
  return "";
}

function isDragSource(index: number) {
  return (
    props.dragging &&
    props.dragSource?.doc === props.doc &&
    props.dragSource?.index === index
  );
}

function isSelected(index: number) {
  return props.selected?.includes(index) ?? false;
}

const jumpPage = ref<number | null>(null);

function scrollToPage() {
  const page = jumpPage.value;
  if (
    page === null ||
    !Number.isFinite(page) ||
    page < 1 ||
    page > props.pages.length
  ) {
    toast.warning(`页码需在 1–${props.pages.length} 之间`);
    return;
  }
  const target = offsets.value[page - 1] ?? 0;
  if (viewport.value) viewport.value.scrollTop = target;
  scrollTop.value = target;
  jumpPage.value = null;
}

function measureViewport() {
  const el = viewport.value;
  if (!el) return;
  const h = el.clientHeight || 480;
  // 仅当数值真正变化时才写入，避免观察者回调反复触发自身
  if (viewportHeight.value !== h) viewportHeight.value = h;
  const thumb = el.querySelector<HTMLElement>(".virtual-thumb");
  if (thumb?.clientWidth && contentWidth.value !== thumb.clientWidth) {
    contentWidth.value = thumb.clientWidth;
  }
}

let measureFrame = 0;
function scheduleMeasure() {
  if (measureFrame) cancelAnimationFrame(measureFrame);
  measureFrame = requestAnimationFrame(() => {
    measureFrame = 0;
    measureViewport();
  });
}

watch(
  () => [props.pages.length, props.dense],
  () => scheduleMeasure(),
);

onMounted(() => {
  const el = viewport.value;
  if (!el) return;
  measureViewport();
  observer = new ResizeObserver(scheduleMeasure);
  observer.observe(el);
});

onBeforeUnmount(() => {
  observer?.disconnect();
  if (measureFrame) cancelAnimationFrame(measureFrame);
});
</script>

<template>
  <div class="virtual-root" :class="{ dense }">
    <div v-if="pages.length > 20" class="jump-bar">
      <span class="muted-text">跳至</span>
      <GlassInputNumber
        v-model="jumpPage"
        class="jump-page"
        size="small"
        :min="1"
        :max="pages.length"
        :controls="false"
        clearable
        :placeholder="`1–${pages.length}`"
        @keydown.enter.prevent="scrollToPage"
      />
      <GlassButton
        type="info"
        class="btn-text"
        size="small"
        @click="scrollToPage"
        >前往</GlassButton
      >
    </div>
    <div
      ref="viewport"
      class="virtual-viewport"
      :class="{ 'is-empty': empty || pages.length === 0 }"
      @scroll.passive="onScroll"
    >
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
              'is-drag-source': isDragSource(row.index),
              'is-selected': isSelected(row.index),
            }"
            :style="{ height: `${row.height}px` }"
            :data-doc="doc"
            :data-index="row.index"
            @pointerdown="emit('pointerStart', doc, row.index, $event)"
          >
            <div class="virtual-thumb">
              <PageThumb
                :page="row.index + 1"
                :selected="isSelected(row.index)"
                :aspect="aspectOf(row.item)"
                :src="thumbSrc(row.item)"
                :loading="!thumbSrc(row.item)"
                :show-label="false"
              />
              <span class="page-no">{{ row.index + 1 }}</span>
              <span v-if="isSelected(row.index)" class="page-check">✓</span>
            </div>
            <div
              v-if="dragging && dropHint(row.index)"
              class="drop-hint"
              :class="`drop-hint-${dropTarget?.mode}`"
            >
              {{ dropHint(row.index) }}
            </div>
          </div>
        </div>
      </div>
      <div v-if="pages.length === 0" class="virtual-empty">
        <div class="empty-steps">
          <span class="empty-icon">⇢</span>
          <strong>把 PDF 拖到这里</strong>
          <span class="muted-text">或从另一侧拖一页过来，开始编辑</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.virtual-root {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.jump-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
  padding: 4px 8px 0;
  font-size: var(--font-xs);
}
.virtual-root .jump-bar .gu-input-number {
  width: 72px;
  height: 26px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  background: var(--canvas);
  box-shadow: inset 0 0 0 1px var(--border);
  font-size: var(--font-xs);
}
.virtual-root .jump-bar .gu-input-number :deep(.gu-input-number__input) {
  width: 100%;
  padding: 0;
  font-size: var(--font-xs);
  text-align: left;
}
.virtual-viewport {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 8px;
  background: var(--surface-subtle);
  container-type: inline-size;
}
.virtual-viewport.is-empty {
  flex: 0 0 180px;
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
  justify-content: center;
  padding: 4px 8px;
  border-radius: var(--radius-md);
  box-sizing: border-box;
  cursor: pointer;
  touch-action: none;
  user-select: none;
  transition: background 0.12s ease;
}
.virtual-row:active {
  cursor: grabbing;
}
.virtual-row:hover {
  background: transparent;
}
.virtual-row.is-drag-source {
  opacity: 0.4;
}
.virtual-row.is-selected {
  background: transparent;
}
.drop-hint {
  position: absolute;
  right: 8px;
  bottom: 4px;
  z-index: 3;
  font-size: var(--font-xs);
  font-weight: 600;
  color: var(--accent);
  background: var(--canvas);
  padding: 4px 8px;
  border-radius: var(--radius-pill);
  box-shadow: var(--elevation-1);
  pointer-events: none;
}
.virtual-row.drop-before::before,
.virtual-row.drop-after::after {
  content: "";
  position: absolute;
  left: 8px;
  right: 8px;
  height: 4px;
  border-radius: var(--radius-xs);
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
.virtual-thumb {
  position: relative;
  width: 36cqi;
  max-width: 210px;
  min-width: 120px;
  flex-shrink: 0;
}
.virtual-root.dense .virtual-thumb {
  width: 24cqi;
  max-width: 140px;
  min-width: 90px;
}
.page-no {
  position: absolute;
  top: 8px;
  left: 8px;
  z-index: 3;
  min-width: 24px;
  height: 24px;
  padding: 0 6px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--font-xs);
  font-variant-numeric: tabular-nums;
  color: #fff;
  background: rgba(0, 0, 0, 0.55);
  border-radius: var(--radius-pill);
  pointer-events: none;
}
.page-check {
  position: absolute;
  top: 8px;
  right: 8px;
  z-index: 3;
  width: 24px;
  height: 24px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 13px;
  font-weight: 700;
  color: #fff;
  background: var(--accent);
  border-radius: 50%;
  box-shadow: var(--elevation-1);
  pointer-events: none;
}
.empty-steps {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.empty-steps strong {
  font-size: var(--font-base);
  color: var(--text-secondary);
}
.empty-icon {
  font-size: 22px;
  color: var(--accent);
  line-height: 1;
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
