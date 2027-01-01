<script setup lang="ts">
import { ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "./AppIcon.vue";
import type { PreviewItem } from "../utils/useOperationPreview";

defineProps<{
  items: PreviewItem[];
  loading?: boolean;
  error?: string;
  title?: string;
}>();

const emit = defineEmits<{
  refresh: [];
}>();

const inTauri = "__TAURI_INTERNALS__" in window;
const previewVisible = ref(false);
const activeIndex = ref(0);
const zoom = ref(1);

function asset(path: string) {
  return inTauri ? convertFileSrc(path) : "";
}

function openAt(index: number) {
  activeIndex.value = index;
  zoom.value = 1;
  previewVisible.value = true;
}

function step(delta: number) {
  const next = activeIndex.value + delta;
  if (next >= 0 && next < items.length) {
    activeIndex.value = next;
    zoom.value = 1;
  }
}

function onZoom(delta: number) {
  zoom.value = Math.min(
    4,
    Math.max(0.5, Number((zoom.value + delta).toFixed(2))),
  );
}
</script>

<template>
  <GlassCard
    v-if="items.length || loading || error"
    shadow="never"
    class="preview-card"
  >
    <template #header>
      <div class="preview-head">
        <span>{{ title || "结果预览" }}</span>
        <span class="muted-text preview-count">{{ items.length }} 项</span>
        <GlassButton
          type="info"
          class="btn-text"
          size="small"
          :loading="loading"
          @click="emit('refresh')"
        >
          刷新预览
        </GlassButton>
      </div>
    </template>

    <div v-if="error" class="preview-error muted-text">
      预览失败：{{ error }}
    </div>
    <div v-if="loading && !items.length" class="preview-empty muted-text">
      正在生成预览…
    </div>
    <div v-else class="preview-grid">
      <GlassButton
        v-for="(item, index) in items"
        :key="item.path"
        type="info"
        class="preview-tile"
        :title="item.label"
        @click="openAt(index)"
      >
        <div class="preview-thumb">
          <img :src="asset(item.path)" :alt="item.label" />
          <span class="preview-page">{{ index + 1 }}</span>
        </div>
        <span class="preview-label">{{ item.label }}</span>
      </GlassButton>
    </div>
  </GlassCard>

  <GlassDialog v-model="previewVisible" fullscreen :show-close="false">
    <template #header>
      <div class="dialog-head">
        <span>{{ items[activeIndex]?.label }}</span>
        <div class="dialog-tools">
          <GlassButton
            type="info"
            class="btn-text"
            :disabled="zoom <= 0.5"
            @click="onZoom(-0.25)"
          >
            <AppIcon name="ZoomOut" />
          </GlassButton>
          <span class="muted-text">{{ Math.round(zoom * 100) }}%</span>
          <GlassButton
            type="info"
            class="btn-text"
            :disabled="zoom >= 4"
            @click="onZoom(0.25)"
          >
            <AppIcon name="ZoomIn" />
          </GlassButton>
          <GlassButton
            type="info"
            class="btn-text"
            @click="step(-1)"
            :disabled="activeIndex === 0"
            >上一页</GlassButton
          >
          <GlassButton
            type="info"
            class="btn-text"
            @click="step(1)"
            :disabled="activeIndex === items.length - 1"
            >下一页</GlassButton
          >
          <GlassButton
            type="info"
            class="btn-text"
            @click="previewVisible = false"
            >关闭</GlassButton
          >
        </div>
      </div>
    </template>
    <div class="dialog-canvas">
      <img
        v-if="items[activeIndex]"
        :src="asset(items[activeIndex].path)"
        :alt="items[activeIndex].label"
        :style="{ transform: `scale(${zoom})` }"
      />
    </div>
  </GlassDialog>
</template>

<style scoped>
.preview-card {
  margin-bottom: 12px;
}
.preview-head {
  display: flex;
  align-items: center;
  gap: 12px;
  font-weight: 600;
}
.preview-count {
  margin-left: auto;
  font-size: var(--font-xs);
  font-weight: 400;
}
.preview-empty {
  padding: 24px;
  text-align: center;
}
.preview-error {
  margin-bottom: 8px;
  font-size: var(--font-xs);
  color: var(--danger);
}
.preview-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 12px;
  max-height: 340px;
  overflow-y: auto;
}
.preview-grid .gu-button.preview-tile {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  justify-content: flex-start;
  gap: 4px;
  width: 100%;
  height: auto;
  min-height: 0;
  padding: 8px;
  border: 1px solid var(--glass-edge);
  border-radius: var(--radius-md);
  background: var(--form-fill);
  box-shadow: none;
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  color: var(--text);
  text-align: left;
  white-space: normal;
  cursor: pointer;
  transform: none;
  transition: border-color 0.12s ease;
}
.preview-grid .gu-button.preview-tile::before,
.preview-grid .gu-button.preview-tile::after {
  display: none;
}
.preview-grid .gu-button.preview-tile :deep(.gu-button__content) {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 4px;
  width: 100%;
  min-width: 0;
}
.preview-grid .gu-button.preview-tile:hover:not(.is-disabled),
.preview-grid .gu-button.preview-tile:active:not(.is-disabled) {
  border-color: var(--accent);
  background: var(--form-fill);
  box-shadow: none;
  transform: none;
}
.preview-thumb {
  position: relative;
  width: 100%;
  aspect-ratio: 1;
  background: #fff;
  border-radius: var(--radius-sm);
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}
.preview-thumb img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
}
.preview-page {
  position: absolute;
  bottom: 4px;
  right: 4px;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--font-xs);
  color: #fff;
  background: rgba(0, 0, 0, 0.55);
  border-radius: var(--radius-pill);
}
.preview-label {
  font-size: var(--font-xs);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.dialog-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.dialog-tools {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--font-xs);
}
.dialog-canvas {
  width: 100%;
  height: calc(100vh - 120px);
  overflow: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--surface-subtle);
}
.dialog-canvas img {
  max-width: 90%;
  max-height: 90%;
  object-fit: contain;
  transition: transform 0.15s ease;
}
@media (prefers-reduced-motion: reduce) {
  .dialog-canvas img {
    transition: none;
  }
}
</style>
