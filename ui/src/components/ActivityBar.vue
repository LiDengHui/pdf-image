<script setup lang="ts">
import { computed, ref } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  CircleCheck,
  CircleClose,
  Clock,
  FolderOpened,
  Loading,
  Remove,
} from "@element-plus/icons-vue";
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
  if (task.status === "success") return CircleCheck;
  if (task.status === "error") return CircleClose;
  if (task.status === "queued") return Clock;
  return Loading;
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
    ElMessage.error(`打开输出位置失败：${error?.message || error}`);
  }
}

async function clearFinished() {
  try {
    await ElMessageBox.confirm(
      "清空已结束的任务记录？运行中的任务不受影响。",
      "清空记录",
      {
        confirmButtonText: "清空",
        cancelButtonText: "取消",
        type: "info",
      },
    );
  } catch {
    return;
  }
  const ids = finished.value.map((task) => task.id);
  ids.forEach((id) => removeTask(id));
}
</script>

<template>
  <div class="activity-bar" :class="[tone, { open }]">
    <button class="activity-summary" type="button" @click="open = !open">
      <el-icon class="activity-icon" :class="{ spin: tone === 'running' }">
        <Loading v-if="tone === 'running'" />
        <CircleCheck v-else-if="tone === 'success'" />
        <CircleClose v-else-if="tone === 'error'" />
        <Clock v-else />
      </el-icon>
      <span class="activity-text">{{ summary }}</span>
      <span v-if="percent !== null" class="activity-percent"
        >{{ percent }}%</span
      >
      <span v-else-if="runningCount > 0" class="activity-percent">…</span>
      <span
        v-if="current"
        class="activity-stop"
        role="button"
        tabindex="0"
        title="取消当前任务"
        @click.stop="stopCurrent"
        @keydown.enter.stop.prevent="stopCurrent"
      >
        取消
      </span>
      <span class="activity-toggle">{{ open ? "收起" : "详情" }}</span>
    </button>

    <el-progress
      v-if="tone === 'running'"
      class="activity-progress"
      :percentage="percent ?? 100"
      :indeterminate="percent === null"
      :show-text="false"
      :status="tone === 'error' ? 'exception' : undefined"
    />

    <transition name="activity-slide">
      <div v-if="open" class="activity-detail">
        <div v-if="finished.length" class="task-list">
          <div class="task-list-head">
            <span class="task-list-title">任务记录</span>
            <el-button text size="small" @click="clearFinished"
              >清空已完成</el-button
            >
          </div>
          <div
            v-for="task in finished"
            :key="task.id"
            class="task-row"
            :class="statusClass(task)"
          >
            <el-icon class="task-icon"
              ><component :is="statusIcon(task)"
            /></el-icon>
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
              <el-button
                v-if="task.output && task.status === 'success'"
                text
                size="small"
                :icon="FolderOpened"
                @click.stop="reveal(task.output)"
              >
                显示
              </el-button>
              <el-button
                text
                size="small"
                :icon="Remove"
                @click.stop="removeTask(task.id)"
              />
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
.activity-summary {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 12px 16px;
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
.activity-stop {
  color: var(--danger);
  font-size: 12px;
  padding: 4px 8px;
  border-radius: var(--radius-pill);
  background: var(--danger-soft);
  flex-shrink: 0;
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
