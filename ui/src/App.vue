<script setup lang="ts">
import { computed, onMounted, provide, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import zhCn from "element-plus/es/locale/lang/zh-cn";
import { ElNotification } from "element-plus";
import { setRouteGuards } from "./router";
import AppSidebar from "./components/AppSidebar.vue";
import ActivityBar from "./components/ActivityBar.vue";
import CommandPalette from "./components/CommandPalette.vue";
import {
  activeTask,
  applyProgress,
  isBusy,
  queuedCount,
  runningCount,
  submitTask,
  taskLog,
  tasks,
} from "./utils/tasks";
import {
  APPEARANCE_LABELS,
  appearance,
  cycleAppearance,
} from "./utils/appearance";
import { chrome, isMac } from "./utils/platform";
import { setActiveFileDrop } from "./utils/fileDrop";
import { describeCommand } from "./utils/describe";
import { recordRecent } from "./utils/favorites";
import whaleGirlBackground from "./assets/whale-girl.webp";

export interface ProgressPayload {
  stage: string;
  detail: string;
  progress?: number;
}

const route = useRoute();

const running = computed(() => isBusy.value);
/** 覆盖式标题栏用 Tauri 的 startDragging 接管拖动（Electron 的 -webkit-app-region 在 Tauri 无效）。 */
async function onTitlebarMouseDown(event: MouseEvent) {
  if (!isMac) return;
  if (event.button !== 0) return;
  const target = event.target as HTMLElement;
  if (target.closest("button")) return;
  if (!("__TAURI_INTERNALS__" in window)) return;
  await invoke("start_drag").catch(() => undefined);
}

// 路由切换时立即把拖放处理器切到新页面，不依赖旧组件何时卸载
watch(
  () => route.path,
  (path) => setActiveFileDrop(path),
  { immediate: true },
);

const currentLabel = computed(
  () => (route.meta.label as string | undefined) ?? "工作区",
);

function outputOf(payload: any, result: unknown): string | null {
  if (typeof result === "string" && result) return result;
  if (payload?.output) return payload.output;
  if (payload?.inputs?.length === 1 && typeof payload.inputs[0] === "string") {
    return payload.inputs[0];
  }
  return null;
}

/** 提交到任务队列；同名命令再提交会排队而不是被拒绝。 */
function runCommand(command: string, payload: unknown) {
  return submitTask({
    kind: command,
    title: describeCommand(command, payload),
    run: async (signal) => {
      const task = activeTask.value;
      if ("__TAURI_INTERNALS__" in window) {
        await invoke("reset_cancel").catch(() => undefined);
      }
      const result = await invoke(command, { payload });
      const output = outputOf(payload, result);
      if (task && output) task.output = output;
      recordRecent(route.path);
      if (signal.cancelled) throw new Error("操作已取消");
      return result;
    },
  });
}

function pushLog(message: string) {
  const task = activeTask.value;
  if (task) taskLog(task, message);
}

/** 供视图上报临时状态提示（如文件选择失败）。 */
function setStatus(
  tone: "success" | "warning" | "error" | "info",
  title: string,
  detail: string,
) {
  ElNotification({
    title,
    message: detail,
    type: tone,
    duration: 5000,
    position: "bottom-right",
  });
}

// 仅在 Tauri 桌面环境中监听事件；浏览器预览时跳过，避免控制台报错
if ("__TAURI_INTERNALS__" in window) {
  listen<ProgressPayload>("progress", (event) => applyProgress(event.payload));

  listen<{ time: string; label: string }>("schedule-reminder", (event) => {
    const { time, label } = event.payload;
    ElNotification({
      title: `作息提醒 · ${time}`,
      message: label,
      type: "warning",
      duration: 8000,
      position: "bottom-right",
    });
  });
}

provide("runCommand", runCommand);
provide("running", running);
provide("pushLog", pushLog);
provide("tasks", tasks);
provide("setStatus", setStatus);

onMounted(() => {
  // 任务改为队列后不再阻止切页，守卫只作为占位保持兼容
  setRouteGuards(
    () => false,
    () => undefined,
  );
});
</script>

<template>
  <el-config-provider :locale="zhCn" size="small" :z-index="3000">
    <div class="app app-shell">
      <div class="app-boot-light" aria-hidden="true"></div>
      <img
        class="app-background-character"
        :src="whaleGirlBackground"
        width="1077"
        height="2048"
        alt=""
        aria-hidden="true"
        decoding="async"
      />
      <header
        class="app-titlebar"
        :class="`titlebar-${chrome}`"
        @mousedown="onTitlebarMouseDown"
      >
        <span class="app-name">dhlr</span>
        <span class="app-divider">/</span>
        <span class="app-current">{{ currentLabel }}</span>
        <span v-if="queuedCount > 0" class="app-queue"
          >排队 {{ queuedCount }}</span
        >
        <span v-else-if="runningCount > 0" class="app-queue running"
          >执行中</span
        >
        <button class="app-theme" type="button" @click="cycleAppearance">
          {{ APPEARANCE_LABELS[appearance] }}
        </button>
      </header>
      <div class="app-body">
        <nav class="app-nav">
          <AppSidebar />
        </nav>
        <main class="main-area">
          <div class="page-head">
            <h2 class="page-title">{{ route.meta.label }}</h2>
            <p v-if="route.meta.desc" class="page-desc">
              {{ route.meta.desc }}
            </p>
          </div>
          <router-view />
        </main>
      </div>
      <ActivityBar />
      <CommandPalette />
    </div>
  </el-config-provider>
</template>
