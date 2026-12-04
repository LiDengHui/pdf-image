<script setup lang="ts">
import { computed, ref, watch } from "vue";

const props = defineProps<{
  page: number;
  selected: boolean;
  aspect: number;
  src: string;
  loading: boolean;
}>();

const emit = defineEmits<{
  toggle: [page: number, shift: boolean];
  preview: [page: number];
}>();

const hovered = ref(false);

const style = computed(() => ({
  aspectRatio: `${props.aspect || 0.707}`,
}));

function onClick(event: MouseEvent) {
  if (event.shiftKey) {
    emit("toggle", props.page, true);
    return;
  }
  emit("toggle", props.page, false);
  emit("preview", props.page);
}

function onDblClick() {
  emit("preview", props.page);
}
</script>

<template>
  <div
    class="thumb"
    :class="{ selected }"
    @mouseenter="hovered = true"
    @mouseleave="hovered = false"
    @click="onClick"
    @dblclick="onDblClick"
  >
    <div class="thumb-canvas" :style="style">
      <img v-if="src" :src="src" alt="" draggable="false" />
      <div v-else class="thumb-placeholder">
        <span>{{ loading ? "加载中…" : page }}</span>
      </div>
      <div v-if="hovered && src" class="thumb-hint">双击查看大图</div>
    </div>
    <div class="thumb-label">{{ page }}</div>
  </div>
</template>

<style scoped>
.thumb {
  cursor: pointer;
  border-radius: var(--radius-md);
  padding: 4px;
  border: 2px solid transparent;
  background: var(--surface-subtle);
  transition:
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}
.thumb:hover {
  border-color: var(--blue-200);
}
.thumb.selected {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}
.thumb-canvas {
  position: relative;
  width: 100%;
  background: #fff;
  border: 1px solid var(--border);
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}
.thumb-canvas img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}
.thumb-placeholder {
  color: var(--muted);
  font-size: var(--font-sm);
}
.thumb-hint {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  font-size: var(--font-xs);
  color: #fff;
  background: rgba(0, 0, 0, 0.45);
  padding: 2px 0;
  text-align: center;
}
.thumb-label {
  text-align: center;
  font-size: var(--font-xs);
  color: var(--muted);
  padding-top: 4px;
}
.thumb.selected .thumb-label {
  color: var(--accent);
  font-weight: 600;
}
</style>
