<script setup lang="ts">
import { computed, ref, provide, onMounted } from "vue";
import { useRoute } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import zhCn from "element-plus/es/locale/lang/zh-cn";
import { ElNotification } from "element-plus";
import { setRouteGuards } from "./router";
import AppSidebar from "./components/AppSidebar.vue";
import ActivityBar from "./components/ActivityBar.vue";

export interface ProgressPayload {
  stage: string;
  detail: string;
  progress?: number;
}

const route = useRoute();

const running = ref(false);
const statusTone = ref<"neutral" | "running" | "success" | "error">("neutral");
const statusTitle = ref("准备就绪");
const statusDetail = ref(
  "选择一个功能后，可以用按钮选择文件，也可以把文件拖到左侧投放区。",
);
const progress = ref<ProgressPayload | null>(null);
const logs = ref<string[]>([]);
const lastOutput = ref<string | null>(null);

function setStatus(
  tone: "neutral" | "running" | "success" | "error",
  title: string,
  detail: string,
) {
  statusTone.value = tone;
  statusTitle.value = title;
  statusDetail.value = detail;
}

function pushLog(msg: string) {
  logs.value.push(msg);
  if (logs.value.length > 50) logs.value.shift();
}

async function runCommand(command: string, payload: unknown) {
  if (running.value) return;
  running.value = true;
  progress.value = null;
  logs.value = [];
  setStatus("running", "正在执行", "任务已开始，请等待...");
  pushLog(`开始执行 ${command}`);

  try {
    const result = await invoke(command, { payload });
    setStatus("success", "执行完成", "任务已执行成功。");
    pushLog("执行完成");
    const p = payload as any;
    if (typeof result === "string" && result) lastOutput.value = result;
    else if (p?.output) lastOutput.value = p.output;
    else if (p?.inputs?.length === 1 && typeof p.inputs[0] === "string") {
      lastOutput.value = p.inputs[0];
    }
  } catch (e: any) {
    const msg = typeof e === "string" ? e : e?.message || String(e);
    setStatus("error", "执行失败", msg);
    pushLog(`执行失败: ${msg}`);
  } finally {
    running.value = false;
  }
}

// 仅在 Tauri 桌面环境中监听进度事件；浏览器预览时跳过，避免控制台报错
if ("__TAURI_INTERNALS__" in window) {
  listen<ProgressPayload>("progress", (event) => {
    progress.value = event.payload;
    const msg = event.payload.detail
      ? `${event.payload.stage} ${event.payload.detail}`
      : event.payload.stage;
    pushLog(msg);
  });

  // 作息时间表到点提醒：任意页面都弹应用内通知，并记录到右侧日志
  listen<{ time: string; label: string }>("schedule-reminder", (event) => {
    const { time, label } = event.payload;
    ElNotification({
      title: `作息提醒 · ${time}`,
      message: label,
      type: "warning",
      duration: 8000,
      position: "bottom-right",
    });
    pushLog(`作息提醒 ${time}：${label}`);
  });
}

provide("runCommand", runCommand);
provide("running", running);
provide("setStatus", setStatus);
provide("pushLog", pushLog);
provide("lastOutput", lastOutput);

onMounted(() => {
  setRouteGuards(
    () => running.value,
    (tone, title, detail) => setStatus(tone, title, detail),
  );
});

const currentLabel = computed(
  () => (route.meta.label as string | undefined) ?? "工作区",
);
</script>

<template>
  <el-config-provider :locale="zhCn" size="small" :z-index="3000">
    <div class="app">
      <header class="app-titlebar">
        <span class="app-name">dhlr</span>
        <span class="app-divider">/</span>
        <span class="app-current">{{ currentLabel }}</span>
      </header>
      <div class="app-body">
        <nav class="app-nav">
          <AppSidebar />
        </nav>
        <main v-scrollbar class="main-area">
          <div class="page-head">
            <h2 class="page-title">{{ route.meta.label }}</h2>
            <p v-if="route.meta.desc" class="page-desc">
              {{ route.meta.desc }}
            </p>
          </div>
          <router-view />
        </main>
      </div>
      <ActivityBar
        :running="running"
        :tone="statusTone"
        :title="statusTitle"
        :detail="statusDetail"
        :progress="progress"
        :logs="logs"
        :last-output="lastOutput"
      />
    </div>
  </el-config-provider>
</template>
