<script setup lang="ts">
import { computed, ref } from "vue";
import { ElMessage } from "element-plus";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  Bell,
  CircleCheck,
  CircleClose,
  FolderOpened,
  Loading,
} from "@element-plus/icons-vue";
import type { ProgressPayload } from "../App.vue";

const props = defineProps<{
  running: boolean;
  tone: "neutral" | "running" | "success" | "error";
  title: string;
  detail: string;
  progress: ProgressPayload | null;
  logs: string[];
  lastOutput: string | null;
}>();

const open = ref(false);

const percentage = computed(() => {
  if (props.progress?.progress != null) {
    return Math.round(props.progress.progress * 100);
  }
  return props.running ? null : 0;
});

const summary = computed(() => {
  if (props.tone === "running") {
    return props.progress
      ? `${props.progress.stage} ${props.progress.detail}`
      : "处理中…";
  }
  return props.title;
});

const fileName = computed(() => props.lastOutput?.split(/[\\/]/).pop() || "");

async function openOutput() {
  if (!props.lastOutput) return;
  try {
    await revealItemInDir(props.lastOutput);
  } catch (error: any) {
    ElMessage.error(`打开输出位置失败：${error?.message || error}`);
  }
}
</script>

<template>
  <div class="activity-bar" :class="[tone, { open }]">
    <button class="activity-summary" type="button" @click="open = !open">
      <el-icon class="activity-icon">
        <Loading v-if="tone === 'running'" class="spin" />
        <CircleCheck v-else-if="tone === 'success'" />
        <CircleClose v-else-if="tone === 'error'" />
        <Bell v-else />
      </el-icon>
      <span class="activity-text">{{ summary }}</span>
      <span v-if="running && percentage !== null" class="activity-percent"
        >{{ percentage }}%</span
      >
      <span class="activity-toggle">{{ open ? "收起" : "详情" }}</span>
    </button>

    <el-progress
      v-if="running"
      class="activity-progress"
      :percentage="percentage ?? 100"
      :indeterminate="percentage === null"
      :show-text="false"
      :status="tone === 'error' ? 'exception' : undefined"
    />

    <transition name="activity-slide">
      <div v-if="open" class="activity-detail">
        <div v-if="detail" class="activity-hint">{{ detail }}</div>

        <div v-if="lastOutput" class="activity-output">
          <div class="activity-output-name">{{ fileName }}</div>
          <div class="activity-output-path">{{ lastOutput }}</div>
          <el-button
            v-if="tone === 'success'"
            size="small"
            :icon="FolderOpened"
            @click="openOutput"
          >
            显示位置
          </el-button>
        </div>

        <div class="activity-logs">
          <div v-if="logs.length === 0" class="activity-empty">暂无日志</div>
          <div v-for="(log, i) in logs" :key="i" class="activity-log">
            {{ log }}
          </div>
        </div>
      </div>
    </transition>
  </div>
</template>

<style scoped>
.activity-bar {
  position: fixed;
  left: 50%;
  bottom: 14px;
  transform: translateX(-50%);
  width: min(720px, calc(100vw - 48px));
  z-index: 60;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.82);
  backdrop-filter: saturate(180%) blur(20px);
  -webkit-backdrop-filter: saturate(180%) blur(20px);
  border: 1px solid rgba(0, 0, 0, 0.07);
  box-shadow:
    0 1px 2px rgba(0, 0, 0, 0.04),
    0 8px 28px rgba(0, 0, 0, 0.1);
  overflow: hidden;
}
.activity-summary {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 9px 14px;
  border: none;
  background: transparent;
  cursor: pointer;
  font-size: 12.5px;
  color: var(--text);
  text-align: left;
}
.activity-icon {
  font-size: 15px;
  flex-shrink: 0;
}
.activity-bar.running .activity-icon {
  color: var(--accent);
}
.activity-bar.success .activity-icon {
  color: #34a853;
}
.activity-bar.error .activity-icon {
  color: #d93025;
}
.activity-bar.neutral .activity-icon {
  color: var(--muted);
}
.activity-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.activity-percent {
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.activity-toggle {
  color: var(--accent);
  font-size: 12px;
  flex-shrink: 0;
}
.activity-progress {
  padding: 0 14px 8px;
}
.activity-progress :deep(.el-progress-bar__outer) {
  background: rgba(0, 0, 0, 0.06);
}
.activity-detail {
  max-height: 300px;
  overflow-y: auto;
  padding: 2px 14px 12px;
  border-top: 1px solid rgba(0, 0, 0, 0.06);
}
.activity-hint {
  padding: 8px 0 6px;
  font-size: 12px;
  color: var(--muted);
}
.activity-output {
  padding: 8px 0;
  border-top: 1px dashed rgba(0, 0, 0, 0.07);
}
.activity-output-name {
  font-size: 12.5px;
  font-weight: 600;
}
.activity-output-path {
  font-size: 11px;
  color: var(--muted);
  word-break: break-all;
  margin: 2px 0 6px;
}
.activity-logs {
  max-height: 150px;
  overflow-y: auto;
  border-top: 1px dashed rgba(0, 0, 0, 0.07);
  padding-top: 6px;
}
.activity-log {
  font-size: 11.5px;
  color: var(--muted);
  line-height: 1.65;
  word-break: break-all;
}
.activity-empty {
  font-size: 11.5px;
  color: var(--muted);
}
.spin {
  animation: spin 1s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
.activity-slide-enter-active,
.activity-slide-leave-active {
  transition:
    opacity 0.16s ease,
    transform 0.16s ease;
}
.activity-slide-enter-from,
.activity-slide-leave-to {
  opacity: 0;
  transform: translateY(4px);
}
</style>
