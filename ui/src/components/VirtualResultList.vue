<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import PageThumb from "./PageThumb.vue";

export type ResultItem =
  | { id: number; kind: "pdf"; doc: number; page: number }
  | { id: number; kind: "image"; path: string };

interface SizeInfo {
  width: number;
  height: number;
}

const props = defineProps<{
  items: ResultItem[];
  thumbSrc: (item: ResultItem) => string;
  aspect: (item: ResultItem) => number;
  label: (item: ResultItem) => string;
  selectedId: number | null;
  dropIndex: number | null;
  sizes?: SizeInfo[];
}>();

const emit = defineEmits<{
  select: [id: number, event: MouseEvent];
  preview: [item: ResultItem];
  remove: [id: number];
  move: [id: number, delta: number];
  visible: [ids: number[]];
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

const rowHeights = computed(() =>
  props.items.map((item) => {
    const widthOverHeight = props.aspect(item) || 210 / 297;
    const height = contentWidth.value / widthOverHeight;
    return Math.min(
      MAX_ROW,
      Math.max(MIN_ROW, Math.round(height + ROW_PADDING)),
    );
  }),
);

const offsets = computed(() => {
  const out = [0];
  for (const h of rowHeights.value) out.push(out[out.length - 1] + h);
  return out;
});

const totalHeight = computed(() => offsets.value[props.items.length] ?? 0);

function firstVisibleAt(y: number) {
  const offs = offsets.value;
  const total = props.items.length;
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
  const total = props.items.length;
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
  const out: { item: ResultItem; index: number; height: number }[] = [];
  for (let i = range.value.start; i < range.value.end; i += 1) {
    out.push({ item: props.items[i], index: i, height: rowHeights.value[i] });
  }
  return out;
});

watch(
  visibleRows,
  (rows) =>
    emit(
      "visible",
      rows.map((row) => row.item.id),
    ),
  { immediate: true },
);

function sourceTag(item: ResultItem) {
  if (item.kind === "image") return "图片";
  return item.doc === 0 ? "左" : "右";
}

onMounted(() => {
  const el = viewport.value;
  if (!el) return;
  const measure = () => {
    const thumb = el.querySelector<HTMLElement>(".result-thumb");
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
  <div ref="viewport" class="result-viewport" @scroll.passive="onScroll">
    <div class="result-spacer" :style="{ height: `${range.totalHeight}px` }">
      <div
        class="result-window"
        :style="{ transform: `translateY(${range.offsetTop}px)` }"
      >
        <div
          v-for="row in visibleRows"
          :key="row.item.id"
          class="result-row"
          :class="{
            active: selectedId === row.item.id,
            'drop-before': dropIndex === row.index,
            'drop-after': dropIndex === row.index + 1,
          }"
          :style="{ height: `${row.height}px` }"
          @click="emit('select', row.item.id, $event)"
        >
          <div class="result-index">{{ row.index + 1 }}</div>
          <div class="result-thumb">
            <PageThumb
              :page="row.index + 1"
              :selected="selectedId === row.item.id"
              :aspect="aspect(row.item)"
              :src="thumbSrc(row.item)"
              :loading="false"
              @toggle="emit('select', row.item.id, $event)"
              @preview="emit('preview', row.item)"
            />
          </div>
          <div class="result-info">
            <div class="result-title">{{ label(row.item) }}</div>
            <el-tag size="small" effect="plain">{{
              sourceTag(row.item)
            }}</el-tag>
            <div class="result-actions">
              <el-button
                text
                size="small"
                :disabled="row.index === 0"
                @click.stop="emit('move', row.item.id, -1)"
              >
                上移
              </el-button>
              <el-button
                text
                size="small"
                :disabled="row.index === items.length - 1"
                @click.stop="emit('move', row.item.id, 1)"
              >
                下移
              </el-button>
              <el-button
                text
                size="small"
                @click.stop="emit('preview', row.item)"
                >预览</el-button
              >
              <el-button
                text
                size="small"
                type="danger"
                @click.stop="emit('remove', row.item.id)"
                >删除</el-button
              >
            </div>
          </div>
        </div>
      </div>
    </div>
    <div v-if="items.length === 0" class="result-empty muted-text">
      结果为空。先在左右面板点选页面，再使用上方「插入到选中页之前」或「替换选中页」。
    </div>
  </div>
</template>

<style scoped>
.result-viewport {
  position: relative;
  height: 480px;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 4px;
  background: var(--surface-subtle);
  border-radius: var(--radius-md);
}
.result-spacer {
  position: relative;
  width: 100%;
}
.result-window {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  will-change: transform;
}
.result-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-radius: var(--radius-md);
  cursor: pointer;
  box-sizing: border-box;
  transition: background 0.12s ease;
}
.result-row:hover {
  background: var(--canvas);
}
.result-row.active {
  background: var(--accent-soft);
  box-shadow: inset 3px 0 0 var(--accent);
}
.result-row.drop-before::before,
.result-row.drop-after::after {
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
.result-row.drop-before::before {
  top: 0;
}
.result-row.drop-after::after {
  bottom: 0;
}
.result-index {
  width: 28px;
  flex-shrink: 0;
  text-align: center;
  font-size: var(--font-xs);
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.result-thumb {
  width: 130px;
  flex-shrink: 0;
}
.result-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  align-items: flex-start;
}
.result-title {
  font-size: var(--font-sm);
  font-weight: 500;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 100%;
}
.result-actions {
  display: flex;
  gap: 2px;
  flex-wrap: wrap;
  opacity: 0;
  transition: opacity 0.12s ease;
}
.result-row:hover .result-actions,
.result-row.active .result-actions,
.result-row:focus-within .result-actions {
  opacity: 1;
}
@media (hover: none) {
  .result-actions {
    opacity: 1;
  }
}
.result-empty {
  position: absolute;
  inset: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 16px;
}
</style>
