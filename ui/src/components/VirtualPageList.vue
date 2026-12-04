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
  aspect: (doc: number, page: number) => number;
  label?: string;
}>();

const emit = defineEmits<{
  add: [doc: number, page: number];
  preview: [doc: number, page: number];
  dragStart: [doc: number, page: number, event: DragEvent];
  dragEnd: [];
  visible: [doc: number, pages: number[]];
}>();

const ROW_HEIGHT = 172;
const OVERSCAN = 3;
const viewport = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewportHeight = ref(480);

let observer: ResizeObserver | null = null;

function onScroll() {
  if (viewport.value) scrollTop.value = viewport.value.scrollTop;
}

const range = computed(() => {
  const total = props.sizes.length;
  if (total === 0) {
    return { start: 0, end: 0, offsetTop: 0, totalHeight: 0 };
  }
  const totalHeight = total * ROW_HEIGHT;
  const maxScroll = Math.max(
    0,
    totalHeight - Math.max(1, viewportHeight.value),
  );
  const top = Math.min(Math.max(0, scrollTop.value), maxScroll);
  const first = Math.floor(top / ROW_HEIGHT);
  const visible = Math.ceil(Math.max(1, viewportHeight.value) / ROW_HEIGHT);
  const start = Math.min(Math.max(0, first - OVERSCAN), Math.max(0, total - 1));
  const end = Math.min(total, first + visible + OVERSCAN);
  return {
    start,
    end: Math.max(start, end),
    offsetTop: start * ROW_HEIGHT,
    totalHeight,
  };
});

const visiblePages = computed(() => {
  const out: number[] = [];
  for (let page = range.value.start + 1; page <= range.value.end; page += 1) {
    out.push(page);
  }
  return out;
});

function aspect(page: number) {
  return props.aspect(props.doc, page);
}

watch(visiblePages, (pages) => emit("visible", props.doc, [...pages]), {
  immediate: true,
});

onMounted(() => {
  const el = viewport.value;
  if (!el) return;
  viewportHeight.value = el.clientHeight || 480;
  observer = new ResizeObserver(() => {
    viewportHeight.value = el.clientHeight || 480;
  });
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
          v-for="page in visiblePages"
          :key="page"
          class="virtual-row"
          draggable="true"
          @dragstart="emit('dragStart', doc, page, $event)"
          @dragend="emit('dragEnd')"
        >
          <div class="virtual-page-index">{{ page }}</div>
          <div class="virtual-thumb">
            <PageThumb
              :page="page"
              :selected="false"
              :aspect="aspect(page)"
              :src="thumbSrc(doc, page)"
              :loading="false"
              @toggle="emit('add', doc, page)"
              @preview="emit('preview', doc, page)"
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
  height: 172px;
  padding: 6px 4px;
  cursor: grab;
  border-radius: var(--radius-md);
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
  flex: 1;
  min-width: 0;
  max-width: 130px;
}
</style>
