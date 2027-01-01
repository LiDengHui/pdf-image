<script setup lang="ts">
import { computed, ref } from "vue";
import AppIcon from "./AppIcon.vue";
import { toast } from "../utils/feedback";
import { confirmAction } from "../utils/confirm";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  activeTask,
  cancelTask,
  queuedCount,
  recentTasks,
  removeTask,
  runningCount,
  tasks,
  type Task,
} from "../utils/tasks";

const open = ref(false);

const current = computed(() => activeTask.value);
const summary = computed(() => {
  if (current.value) {
    const { stage, detail, progress } = current.value;
    const text = [stage, detail].filter(Boolean).join(" ");
    return text || "处理中…";
  }
  if (queuedCount.value > 0) return `排队中 ${queuedCount.value} 个任务`;
  const last = recentTasks.value[0];
  if (last?.status === "success") return `最近完成：${last.kind}`;
  if (last?.status === "error") return `最近失败：${last.kind}`;
  return "准备就绪";
});

const tone = computed(() => {
  if (current.value) return "running";
  if (recentTasks.value[0]?.status === "error") return "error";
  if (recentTasks.value[0]?.status === "success") return "success";
  return "neutral";
});

const percent = computed(() => {
  const task = current.value;
  if (!task || typeof task.progress !== "number") return null;
  return Math.round(task.progress * 100);
});

const finished = computed(() =>
  recentTasks.value.filter(
    (task) => task.status !== "running" && task.status !== "queued",
  ),
);

const statusIcon = (task: Task) => {
  if (task.status === "success") return "CircleCheck";
  if (task.status === "error") return "CircleClose";
  if (task.status === "queued") return "Clock";
  return "Loading";
};

const statusClass = (task: Task) => `task-${task.status}`;

async function stopCurrent() {
  const task = activeTask.value;
  if (!task) return;
  await cancelTask(task.id);
}

async function stopTask(task: Task) {
  await cancelTask(task.id);
}

async function reveal(path: string) {
  try {
    await revealItemInDir(path);
  } catch (error: any) {
    toast.error(`打开输出位置失败：${error?.message || error}`);
  }
}

async function clearFinished() {
  const ok = await confirmAction({
    title: "清空记录",
    content: "清空已结束的任务记录？运行中的任务不受影响。",
    confirmText: "清空",
    cancelText: "取消",
    type: "info",
  });
  if (!ok) return;
  const ids = finished.value.map((task) => task.id);
  ids.forEach((id) => removeTask(id));
}
</script>

<template>
  <div class="activity-bar" :class="[tone, { open }]">
    <div class="activity-head">
      <GlassButton type="info" class="activity-summary" @click="open = !open">
        <AppIcon
          class="activity-icon"
          :name="
            tone === 'running'
              ? 'Loading'
              : tone === 'success'
                ? 'CircleCheck'
                : tone === 'error'
                  ? 'CircleClose'
                  : 'Clock'
          "
          :spin="tone === 'running'"
        />
        <span class="activity-text">{{ summary }}</span>
        <span v-if="percent !== null" class="activity-percent"
          >{{ percent }}%</span
        >
        <span v-else-if="runningCount > 0" class="activity-percent">…</span>
        <span class="activity-toggle">{{ open ? "收起" : "详情" }}</span>
      </GlassButton>
      <GlassButton
        v-if="current"
        type="info"
        size="small"
        class="activity-stop"
        title="取消当前任务"
        @click.stop="stopCurrent"
      >
        取消
      </GlassButton>
    </div>

    <GlassProgress
      v-if="tone === 'running'"
      class="activity-progress"
      :percentage="percent ?? 100"
      :show-text="false"
    />

    <transition name="activity-slide">
      <div v-if="open" class="activity-detail">
        <div v-if="finished.length" class="task-list">
          <div class="task-list-head">
            <span class="task-list-title">任务记录</span>
            <GlassButton
              type="info"
              class="btn-text"
              size="small"
              @click="clearFinished"
              >清空已完成</GlassButton
            >
          </div>
          <div
            v-for="task in finished"
            :key="task.id"
            class="task-row"
            :class="statusClass(task)"
          >
            <AppIcon
              class="task-icon"
              :name="statusIcon(task)"
              :spin="task.status === 'running'"
            />
            <div class="task-body">
              <div class="task-title">{{ task.kind }}</div>
              <div v-if="task.error" class="task-error">{{ task.error }}</div>
              <div
                v-else-if="task.output"
                class="task-output"
                :title="task.output"
              >
                {{ task.output }}
              </div>
            </div>
            <div class="task-actions">
              <GlassButton
                v-if="task.output && task.status === 'success'"
                type="info"
                class="btn-text"
                size="small"
                @click.stop="reveal(task.output)"
              >
                <AppIcon name="FolderOpened" />
                显示
              </GlassButton>
              <GlassButton
                type="info"
                class="btn-text"
                size="small"
                aria-label="移除记录"
                @click.stop="removeTask(task.id)"
              >
                <AppIcon name="Remove" />
              </GlassButton>
            </div>
          </div>
        </div>
        <div v-else class="task-empty">暂无已完成任务</div>

        <div v-if="tasks.length === 0" class="task-empty">还没有任务记录</div>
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
  width: min(760px, calc(100vw - 48px));
  z-index: 60;
  border-radius: var(--radius-md);
  background:
    var(--glass-fill) padding-box,
    var(--core-edge) border-box;
  backdrop-filter: saturate(165%) blur(22px);
  -webkit-backdrop-filter: saturate(165%) blur(22px);
  border: 1px solid transparent;
  box-shadow:
    inset 0 1px 0 var(--glass-highlight),
    var(--glass-shadow);
  overflow: hidden;
}
.activity-head {
  display: flex;
  align-items: center;
}
.activity-bar .gu-button.activity-summary {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: flex-start;
  min-width: 0;
  height: auto;
  min-height: 0;
  padding: 12px 16px;
  border: none;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  color: var(--text);
  font-size: 12.5px;
  font-weight: 400;
  line-height: 1.5;
  text-align: left;
  cursor: pointer;
  transform: none;
  transition: none;
}
.activity-bar .gu-button.activity-summary::before,
.activity-bar .gu-button.activity-summary::after {
  display: none;
}
.activity-bar .gu-button.activity-summary :deep(.gu-button__content) {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 8px;
  width: 100%;
  min-width: 0;
}
.activity-bar .gu-button.activity-summary:hover:not(.is-disabled),
.activity-bar .gu-button.activity-summary:active:not(.is-disabled) {
  background: transparent;
  border: none;
  box-shadow: none;
  transform: none;
}
.activity-icon {
  font-size: 15px;
  flex-shrink: 0;
  color: var(--muted);
}
.activity-bar.running .activity-icon {
  color: var(--accent);
}
.activity-bar.success .activity-icon {
  color: var(--success);
}
.activity-bar.error .activity-icon {
  color: var(--danger);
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
.activity-bar .gu-button.activity-stop {
  flex-shrink: 0;
  height: auto;
  min-height: 0;
  margin-right: 8px;
  padding: 4px 8px;
  color: var(--danger);
  font-size: 12px;
  font-weight: 500;
  border: none;
  border-radius: var(--radius-pill);
  background: var(--danger-soft);
  box-shadow: none;
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  transform: none;
}
.activity-bar .gu-button.activity-stop:hover:not(.is-disabled),
.activity-bar .gu-button.activity-stop:active:not(.is-disabled) {
  color: var(--danger);
  border: none;
  background: var(--danger-soft);
  box-shadow: none;
  transform: none;
}
.activity-toggle {
  color: var(--accent);
  font-size: 12px;
  flex-shrink: 0;
}
.activity-progress {
  padding: 0 14px 8px;
}
.activity-detail {
  max-height: 320px;
  overflow-y: auto;
  padding: 4px 16px 12px;
  border-top: 1px solid var(--border);
}
.task-list-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 0 4px;
}
.task-list-title {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--muted);
}
.task-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 8px 0;
  border-top: 1px solid var(--border-subtle);
}
.task-row:first-of-type {
  border-top: none;
}
.task-icon {
  font-size: 14px;
  margin-top: 0;
  flex-shrink: 0;
}
.task-cancelled .task-icon {
  color: var(--muted);
}
.task-success .task-icon {
  color: var(--success);
}
.task-error .task-icon {
  color: var(--danger);
}
.task-body {
  flex: 1;
  min-width: 0;
}
.task-title {
  font-size: 12.5px;
  font-weight: 500;
}
.task-output,
.task-error {
  font-size: 11px;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.task-error {
  color: var(--danger);
}
.task-actions {
  display: flex;
  gap: 4px;
  flex-shrink: 0;
  opacity: 0;
  transition: opacity 0.12s ease;
}
.task-row:hover .task-actions,
.task-row:focus-within .task-actions {
  opacity: 1;
}
@media (hover: none) {
  .task-actions {
    opacity: 1;
  }
}
.task-empty {
  padding: 12px 0;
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
@media (prefers-reduced-transparency: reduce) {
  .activity-bar {
    background: var(--gray-50);
    border-color: var(--border);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}
@media (prefers-reduced-motion: reduce) {
  .spin {
    animation: none;
  }
  .activity-slide-enter-active,
  .activity-slide-leave-active {
    transition: opacity 0.16s ease;
  }
  .activity-slide-enter-from,
  .activity-slide-leave-to {
    transform: none;
  }
}
</style>
