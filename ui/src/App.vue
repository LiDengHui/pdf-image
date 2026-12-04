<script setup lang="ts">
import { ref, provide, onMounted } from "vue";
import { useRoute } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Document,
  DocumentCopy,
  Files,
  Picture,
  Collection,
  Crop,
  Setting,
  Monitor,
  Fold,
  Expand,
  EditPen,
  AlarmClock,
  Calendar,
  Notebook,
  MagicStick,
  Printer,
  Connection,
  DocumentAdd,
} from "@element-plus/icons-vue";
import zhCn from "element-plus/es/locale/lang/zh-cn";
import { ElNotification } from "element-plus";
import { setRouteGuards } from "./router";
import StatusPanel from "./components/StatusPanel.vue";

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

const menuGroups = [
  {
    key: "pdf",
    label: "PDF 工具",
    icon: Document,
    children: [
      { path: "/pdf/to-image", label: "PDF 转图片", icon: Document },
      { path: "/pdf/merge", label: "PDF 合并", icon: DocumentCopy },
      { path: "/pdf/split", label: "PDF 拆分", icon: Files },
      { path: "/pdf/print", label: "PDF 打印", icon: Printer },
      { path: "/pdf/compose", label: "PDF 页面编辑", icon: DocumentAdd },
      { path: "/word/to-pdf", label: "Word 转 PDF", icon: Document },
    ],
  },
  {
    key: "image",
    label: "图片工具",
    icon: Picture,
    children: [
      { path: "/image/to-pdf", label: "图片转 PDF", icon: Picture },
      { path: "/image/merge", label: "图片合并", icon: Collection },
      { path: "/image/crop", label: "图片裁剪", icon: Crop },
      { path: "/image/crop2", label: "图片剪裁二", icon: Crop },
    ],
  },
  {
    key: "markdown",
    label: "Markdown 工具",
    icon: EditPen,
    children: [
      { path: "/md/to-docx", label: "Markdown 转 Word", icon: EditPen },
      { path: "/md/to-pdf", label: "Markdown 转 PDF", icon: Printer },
    ],
  },
  {
    key: "leave",
    label: "假期管理",
    icon: Calendar,
    children: [{ path: "/leave", label: "请假登记", icon: Notebook }],
  },
  {
    key: "system",
    label: "系统",
    icon: Setting,
    children: [
      { path: "/system", label: "环境配置", icon: Setting },
      { path: "/system/process", label: "进程管理", icon: Monitor },
      { path: "/system/schedule", label: "作息时间表", icon: AlarmClock },
      { path: "/system/network-split", label: "网络分流", icon: Connection },
    ],
  },
  {
    key: "demo",
    label: "组件示例",
    icon: MagicStick,
    children: [{ path: "/demo/dialog", label: "弹框示例", icon: MagicStick }],
  },
];

const menuCollapsed = ref(false);
// 默认展开全部分组
const defaultOpeneds = menuGroups.map((g) => g.key);
</script>

<template>
  <el-config-provider :locale="zhCn" size="small" :z-index="3000">
    <div class="app">
      <header class="app-header">
        <h1>dhlr 图形工具</h1>
        <p class="app-subtitle">PDF 与图片转换工具箱</p>
      </header>
      <div class="app-body">
        <nav v-scrollbar class="nav-menu" :class="{ collapsed: menuCollapsed }">
          <div class="nav-toggle">
            <el-button
              text
              :icon="menuCollapsed ? Expand : Fold"
              @click="menuCollapsed = !menuCollapsed"
            />
          </div>
          <el-menu
            :default-active="route.path"
            :default-openeds="defaultOpeneds"
            router
            :collapse="menuCollapsed"
          >
            <el-sub-menu
              v-for="group in menuGroups"
              :key="group.key"
              :index="group.key"
            >
              <template #title>
                <el-icon><component :is="group.icon" /></el-icon>
                <span>{{ group.label }}</span>
              </template>
              <el-menu-item
                v-for="item in group.children"
                :key="item.path"
                :index="item.path"
              >
                <el-icon><component :is="item.icon" /></el-icon>
                <template #title>{{ item.label }}</template>
              </el-menu-item>
            </el-sub-menu>
          </el-menu>
        </nav>
        <main v-scrollbar class="main-area">
          <h2 class="page-title">{{ route.meta.label }}</h2>
          <router-view />
        </main>
        <aside v-scrollbar class="sidebar">
          <StatusPanel
            :running="running"
            :tone="statusTone"
            :title="statusTitle"
            :detail="statusDetail"
            :progress="progress"
            :logs="logs"
            :last-output="lastOutput"
          />
        </aside>
      </div>
    </div>
  </el-config-provider>
</template>
