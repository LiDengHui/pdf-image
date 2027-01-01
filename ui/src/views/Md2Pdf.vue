<script setup lang="ts">
import { computed, inject } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import FileDropZone from "../components/FileDropZone.vue";
import SortableFileList from "../components/SortableFileList.vue";
import { useSessionState } from "../utils/sessionState";
import { useHandoffNotice } from "../utils/useHandoffNotice";

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const running = inject<Ref<boolean>>("running")!;

const inputs = useSessionState<string[]>("md2pdf.inputs", []);
const output = useSessionState("md2pdf.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("md2pdf.inputs");
const pageSize = useSessionState("md2pdf.pageSize", "a4");
const margin = useSessionState("md2pdf.margin", "18");

const canRun = computed(() => inputs.value.length > 0);

function isSupported(path: string) {
  return /\.(md|markdown|txt|docx|png|jpg|jpeg)$/i.test(path);
}

async function addFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "md2pdf" });
  if (paths) inputs.value = [...inputs.value, ...paths];
}

async function useDir() {
  const path = await invoke<string | null>("select_folder");
  if (path) inputs.value = [path];
}

async function pickSave() {
  const base = inputs.value[0]?.split(/[\\/]/).pop() || "output.md";
  const defaultName = base.replace(/\.[^.]+$/, "") + ".pdf";
  const path = await invoke<string | null>("select_save_file", {
    filter: "pdf",
    defaultName: defaultName,
  });
  if (path) output.value = path;
}

function onDrop(files: string[]) {
  const supported = files.filter(isSupported);
  inputs.value = [...inputs.value, ...supported];
}

// 所有输入合并为一个 PDF：MD 引用的图片、Word 内的图片都会内嵌进来
// 输出留空时由后端推导：第一个输入所在目录 + 同名 .pdf
function run() {
  runCommand("md2pdf", {
    inputs: inputs.value,
    output: output.value.trim() || null,
    page_size: pageSize.value,
    margin: parseFloat(margin.value) || 18,
  });
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="inputs.length > 0"
      title="导入 MD / Word / 图片"
      hint="拖入 .md、.docx 或图片，也可以拖入一个目录。当前列表顺序就是 PDF 中的先后顺序。"
      :chips="['MD', 'Word', '图片', '合并为一个 PDF']"
      @drop="onDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>输入列表</template>
      <div class="form-row-btns">
        <GlassButton type="info" @click="addFiles">添加文件</GlassButton>
        <GlassButton type="info" @click="useDir">使用目录</GlassButton>
        <GlassButton type="info" @click="inputs = []">清空</GlassButton>
      </div>
      <SortableFileList v-model="inputs" />
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>参数与输出</template>
      <div class="form-inline">
        <div class="form-item">
          <span class="form-label">纸张</span>
          <GlassSegmented
            v-model="pageSize"
            :options="[
              { label: 'A4', value: 'a4' },
              { label: 'Letter', value: 'letter' },
            ]"
          />
        </div>
        <div class="form-item">
          <span class="form-label">页边距</span>
          <GlassInput v-model="margin" style="width: 110px">
            <template #append>mm</template>
          </GlassInput>
        </div>
      </div>
      <GlassForm label-width="80px">
        <GlassFormItem label="输出 PDF">
          <GlassInput
            v-model="output"
            placeholder="留空则输出到第一个输入所在目录，文件名相同、后缀为 .pdf"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="pickSave"
          >
            保存为
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <div class="action-bar">
      <div class="muted-text">
        全部输入按列表顺序合并成一个 PDF，每个输入从新页开始。
      </div>
      <GlassButton
        type="primary"
        :loading="running"
        :disabled="!canRun"
        @click="run"
      >
        {{ running ? "执行中..." : "开始转换" }}
      </GlassButton>
    </div>
  </div>
</template>
