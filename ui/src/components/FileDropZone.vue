<script setup lang="ts">
import { UploadFilled } from "@element-plus/icons-vue";
import { onBeforeUnmount, ref } from "vue";
import {
  pathsFromDataTransfer,
  registerFileDrop,
  setActiveFileDrop,
} from "../utils/fileDrop";
import { useRoute } from "vue-router";

const route = useRoute();
const props = withDefaults(
  defineProps<{
    title: string;
    hint: string;
    chips: string[];
    /** 已导入内容时收成一条细条，避免占掉首屏空间 */
    compact?: boolean;
    /** Tauri 拖放回调；不传时只用 DOM 兜底 */
    onFiles?: (paths: string[]) => void;
  }>(),
  { compact: false, onFiles: undefined },
);

const emit = defineEmits<{
  drop: [files: string[]];
}>();

const dragover = ref(false);

function handlePaths(paths: string[]) {
  if (!paths.length) return;
  emit("drop", paths);
}

// 全局 Tauri 拖放：拿到真实路径后交给本组件所在页面
let dispose: (() => void) | null = null;
if (!props.external) {
  dispose = registerFileDrop(
    route.path,
    (paths) => handlePaths(paths),
    (active) => {
      dragover.value = active;
    },
    undefined,
    `FileDropZone:${props.title}`,
  );
  setActiveFileDrop(route.path);
}

onBeforeUnmount(() => dispose?.());

// DOM 兜底：浏览器预览或宿主直接提供 file.path 的环境
function onDragOver(event: DragEvent) {
  event.preventDefault();
  dragover.value = true;
}
function onDragLeave() {
  dragover.value = false;
}
function onDrop(event: DragEvent) {
  event.preventDefault();
  dragover.value = false;
  const paths = pathsFromDataTransfer(event);
  if (paths.length) handlePaths(paths);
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
