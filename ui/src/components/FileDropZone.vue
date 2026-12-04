<script setup lang="ts">
import { ref } from "vue";
import { UploadFilled } from "@element-plus/icons-vue";

withDefaults(
  defineProps<{
    title: string;
    hint: string;
    chips: string[];
    /** 已导入内容时收成一条细条，避免占掉首屏空间 */
    compact?: boolean;
  }>(),
  { compact: false },
);

const emit = defineEmits<{
  drop: [files: string[]];
}>();

const dragover = ref(false);

function onDragOver(e: DragEvent) {
  e.preventDefault();
  dragover.value = true;
}
function onDragLeave() {
  dragover.value = false;
}
function onDrop(e: DragEvent) {
  e.preventDefault();
  dragover.value = false;
  const files = Array.from(e.dataTransfer?.files || [])
    .map((f) => (f as any).path as string)
    .filter(Boolean);
  if (files.length) emit("drop", files);
}
</script>

<template>
  <div
    class="drop-zone"
    :class="{ dragover, compact }"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop="onDrop"
  >
    <el-icon :size="24" class="drop-zone-icon"><UploadFilled /></el-icon>
    <span class="drop-zone-title">{{ title }}</span>
    <span class="drop-zone-hint">{{ hint }}</span>
    <div class="drop-zone-chips">
      <el-tag
        v-for="chip in chips"
        :key="chip"
        size="small"
        type="info"
        effect="plain"
      >
        {{ chip }}
      </el-tag>
    </div>
  </div>
</template>
