<script setup lang="ts">
import { inject, watch } from "vue";
import type { Ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import FileDropZone from "../components/FileDropZone.vue";
import SortableFileList from "../components/SortableFileList.vue";
import { useSessionState } from "../utils/sessionState";
import { useHandoffNotice } from "../utils/useHandoffNotice";

const route = useRoute();
const router = useRouter();

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const setStatus =
  inject<(tone: any, title: string, detail: string) => void>("setStatus")!;
const running = inject<Ref<boolean>>("running")!;

const inputs = useSessionState<string[]>("p2i.inputs", []);
const output = useSessionState("p2i.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("p2i.inputs");
const mode = useSessionState("p2i.mode", "grid");
const columns = useSessionState("p2i.columns", "1");
const dpi = useSessionState("p2i.dpi", "200");
const threads = useSessionState("p2i.threads", "auto");

// URL query 参数优先（外部指定时覆盖缓存值）
if (route.query.mode) mode.value = route.query.mode as string;
if (route.query.columns) columns.value = route.query.columns as string;
if (route.query.dpi) dpi.value = route.query.dpi as string;
if (route.query.threads) threads.value = route.query.threads as string;

// 参数变化时同步到 URL query（替换当前历史，不新增）
watch([mode, columns, dpi, threads], () => {
  router.replace({
    query: {
      ...route.query,
      mode: mode.value,
      columns: columns.value,
      dpi: dpi.value,
      threads: threads.value,
    },
  });
});

async function pickFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "pdf" });
  if (paths) inputs.value = [...inputs.value, ...paths];
}

async function pickFolder() {
  const path = await invoke<string | null>("select_folder");
  if (path) output.value = path;
}

function onDrop(files: string[]) {
  const pdfs = files.filter((f) => f.toLowerCase().endsWith(".pdf"));
  if (pdfs.length) {
    inputs.value = [...inputs.value, ...pdfs];
    setStatus(
      "neutral",
      "已接收 PDF",
      `已加入 ${pdfs.length} 个 PDF，可以继续设置参数并执行。`,
    );
  }
}

// 后端命令为单文件入参，这里逐个文件顺序执行
async function run() {
  for (const file of inputs.value) {
    await runCommand("pdf2image", {
      input: file,
      output: output.value || null,
      mode: mode.value,
      columns: parseInt(columns.value) || 1,
      dpi: parseFloat(dpi.value) || 200,
      threads: threads.value,
    });
  }
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="inputs.length > 0"
      title="导入 PDF 文件"
      hint="拖入一个或多个 PDF，或使用下方按钮选择文件。"
      :chips="['多个 PDF', '拖拽导入']"
      @drop="onDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>文件</template>
      <div class="form-row-btns">
        <GlassButton type="info" @click="pickFiles">添加 PDF</GlassButton>
        <GlassButton type="info" @click="inputs = []">清空</GlassButton>
      </div>
      <SortableFileList v-model="inputs" />
      <GlassForm label-width="80px" style="margin-top: var(--space-3)">
        <GlassFormItem label="输出目录">
          <GlassInput
            v-model="output"
            placeholder="留空则在原文件旁创建输出目录"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="pickFolder"
          >
            选择目录
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>参数设置</template>
      <GlassForm label-width="70px">
        <GlassFormItem label="输出模式">
          <GlassSegmented
            v-model="mode"
            :options="[
              { label: '网格图', value: 'grid' },
              { label: '分页图片', value: 'pages' },
            ]"
          />
        </GlassFormItem>
      </GlassForm>
      <div class="form-inline">
        <div class="form-item">
          <span class="form-label">DPI</span>
          <GlassInput v-model="dpi" style="width: 110px" />
        </div>
        <div class="form-item">
          <span class="form-label">列数</span>
          <GlassInput v-model="columns" style="width: 110px" />
        </div>
        <div class="form-item">
          <span class="form-label">线程数</span>
          <GlassInput
            v-model="threads"
            placeholder="auto"
            style="width: 110px"
          />
        </div>
      </div>
    </GlassCard>

    <div class="action-bar">
      <div>
        <div class="action-title">执行准备</div>
        <div class="muted-text">多个文件将按列表顺序逐个执行。</div>
      </div>
      <GlassButton
        type="primary"
        :loading="running"
        :disabled="inputs.length === 0"
        @click="run"
      >
        {{ running ? "执行中..." : "开始执行" }}
      </GlassButton>
    </div>
  </div>
</template>
