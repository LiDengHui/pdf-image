<script setup lang="ts">
import { ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "./AppIcon.vue";

const props = defineProps<{
  modelValue: string[];
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string[]];
}>();

const dragIndex = ref<number | null>(null);

function remove(index: number) {
  const next = [...props.modelValue];
  next.splice(index, 1);
  emit("update:modelValue", next);
}

function moveUp(index: number) {
  if (index <= 0) return;
  const next = [...props.modelValue];
  [next[index - 1], next[index]] = [next[index], next[index - 1]];
  emit("update:modelValue", next);
}

function moveDown(index: number) {
  if (index >= props.modelValue.length - 1) return;
  const next = [...props.modelValue];
  [next[index], next[index + 1]] = [next[index + 1], next[index]];
  emit("update:modelValue", next);
}

function onDragStart(index: number) {
  dragIndex.value = index;
}
function onDragEnd() {
  dragIndex.value = null;
}
function onDragOver(e: DragEvent, index: number) {
  e.preventDefault();
  if (dragIndex.value == null || dragIndex.value === index) return;
  const next = [...props.modelValue];
  const item = next.splice(dragIndex.value, 1)[0];
  next.splice(index, 0, item);
  dragIndex.value = index;
  emit("update:modelValue", next);
}

function isImage(path: string) {
  return /\.(png|jpg|jpeg)$/i.test(path);
}
</script>

<template>
  <div class="sortable-file-list">
    <GlassEmpty
      v-if="modelValue.length === 0"
      description="尚未添加文件，拖入文件或使用上方按钮添加"
      size="small"
    />
    <template v-else>
      <div class="file-list-hint">
        已选择 {{ modelValue.length }} 项，可拖拽左侧手柄调整顺序。
      </div>
      <div class="file-list">
        <div
          v-for="(path, index) in modelValue"
          :key="path + index"
          class="file-item"
          draggable="true"
          :class="{ dragging: dragIndex === index }"
          @dragstart="onDragStart(index)"
          @dragend="onDragEnd"
          @dragover="onDragOver($event, index)"
        >
          <AppIcon name="Rank" class="file-handle" />
          <div class="file-preview">
            <img
              v-if="isImage(path)"
              :src="convertFileSrc(path)"
              alt="preview"
            />
            <span v-else>{{
              path.split(".").pop()?.toUpperCase() || "FILE"
            }}</span>
          </div>
          <div class="file-info">
            <div class="file-name">{{ path.split(/[\\/]/).pop() }}</div>
            <div class="file-path">{{ path }}</div>
          </div>
          <div class="file-actions">
            <GlassButton
              size="small"
              round
              aria-label="上移"
              @click="moveUp(index)"
            >
              <AppIcon name="Top" />
            </GlassButton>
            <GlassButton
              size="small"
              round
              aria-label="下移"
              @click="moveDown(index)"
            >
              <AppIcon name="Bottom" />
            </GlassButton>
            <GlassButton
              size="small"
              type="danger"
              round
              aria-label="删除"
              @click="remove(index)"
            >
              <AppIcon name="Delete" />
            </GlassButton>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>
