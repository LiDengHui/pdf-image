<script setup lang="ts">
import { ref, watch, nextTick, computed, inject } from "vue";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { ElMessage } from "element-plus";
import { FolderOpened } from "@element-plus/icons-vue";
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

const logBoxRef = ref<HTMLDivElement | null>(null);
const pushLog = inject<((message: string) => void) | null>("pushLog", null);

const statusType = computed(() => {
  switch (props.tone) {
    case "running":
      return "primary";
    case "success":
      return "success";
    case "error":
      return "danger";
    default:
      return "info";
  }
});

const percentage = computed(() => {
  if (props.progress?.progress != null) {
    return Math.round(props.progress.progress * 1000) / 10;
  }
  return props.running ? 100 : 0;
});

const progressIndeterminate = computed(
  () => props.running && props.progress?.progress == null,
);

watch(
  () => props.logs.length,
  async () => {
    await nextTick();
    if (!logBoxRef.value) return;
    // 挂了 v-scrollbar 后实际滚动发生在 overlay 视口元素上
    const viewport: HTMLElement =
      (logBoxRef.value as any).__os?.elements().viewport ?? logBoxRef.value;
    viewport.scrollTop = viewport.scrollHeight;
  },
);

async function openOutput() {
  if (!props.lastOutput) return;
  try {
    // reveal_item_in_dir 在资源管理器中定位该文件；open_path 未被 opener:default 授权
    await revealItemInDir(props.lastOutput);
  } catch (e: any) {
    const msg = typeof e === "string" ? e : e?.message || String(e);
    pushLog?.(`打开输出位置失败: ${msg}`);
    ElMessage.error(`打开输出位置失败：${msg}`);
  }
}
</script>

<template>
  <el-card shadow="never">
    <template #header>
      <div class="status-header">
        <el-tag :type="statusType" effect="dark" size="small" round>
          {{ title }}
        </el-tag>
      </div>
    </template>
    <div class="status-detail">{{ detail }}</div>
    <el-progress
      v-if="running || progress"
      :percentage="percentage"
      :indeterminate="progressIndeterminate"
      :status="
        tone === 'error'
          ? 'exception'
          : tone === 'success'
            ? 'success'
            : undefined
      "
      style="margin-top: 10px"
    >
      <span class="progress-text">
        {{ progress ? `${progress.stage} ${progress.detail}` : "处理中..." }}
      </span>
    </el-progress>
  </el-card>

  <el-card shadow="never">
    <template #header>最近输出</template>
    <template v-if="lastOutput">
      <div class="output-name">{{ lastOutput.split(/[\\/]/).pop() }}</div>
      <div class="output-path">{{ lastOutput }}</div>
      <el-button
        v-if="tone === 'success'"
        size="small"
        :icon="FolderOpened"
        @click="openOutput"
      >
        打开输出位置
      </el-button>
    </template>
    <div v-else class="muted-text">还没有成功输出记录。</div>
  </el-card>

  <el-card shadow="never" class="log-card">
    <template #header>提示 / 日志</template>
    <div v-scrollbar ref="logBoxRef" class="log-box">
      <div v-if="logs.length === 0" class="muted-text">
        等待任务开始后显示日志...
      </div>
      <div v-for="(log, i) in logs" :key="i" class="log-entry">{{ log }}</div>
    </div>
  </el-card>
</template>
