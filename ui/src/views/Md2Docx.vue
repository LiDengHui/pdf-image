<script setup lang="ts">
import { inject } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import FileDropZone from "../components/FileDropZone.vue";
import SortableFileList from "../components/SortableFileList.vue";
import { useSessionState } from "../utils/sessionState";
import { useHandoffNotice } from "../utils/useHandoffNotice";

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const running = inject<Ref<boolean>>("running")!;

const mdInputs = useSessionState<string[]>("md2docx.inputs", []);
const mdOutput = useSessionState("md2docx.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("md2docx.inputs");

function isMarkdown(path: string) {
  const lower = path.toLowerCase();
  return lower.endsWith(".md") || lower.endsWith(".markdown");
}

async function onPickMdFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "markdown" });
  if (paths) mdInputs.value = [...mdInputs.value, ...paths];
}

async function onPickOutputFile() {
  const base = mdInputs.value[0]?.split(/[\\/]/).pop() || "output.md";
  const defaultName = base.replace(/\.(md|markdown)$/i, "") + ".docx";
  const p = await invoke<string | null>("select_save_file", {
    filter: "docx",
    defaultName: defaultName,
  });
  if (p) mdOutput.value = p;
}

function onMdDrop(files: string[]) {
  const mds = files.filter(isMarkdown);
  mdInputs.value = [...mdInputs.value, ...mds];
}

// 后端命令为单文件入参，这里逐个文件顺序执行；
// 指定输出仅对单个文件生效，多文件时各自输出到同目录同名 .docx
async function runConvert() {
  const single = mdInputs.value.length === 1;
  for (const file of mdInputs.value) {
    await runCommand("md2docx", {
      input: file,
      output: single && mdOutput.value ? mdOutput.value : null,
    });
  }
}
</script>

<template>
  <div>
    <FileDropZone
      title="导入 MD 文件"
      hint="拖入一个或多个 .md 文件，或使用下方按钮选择。"
      :chips="['多个 MD', '转换为 Word']"
      @drop="onMdDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>文件</template>
      <div class="form-row-btns">
        <GlassButton type="info" @click="onPickMdFiles">添加文件</GlassButton>
        <GlassButton type="info" @click="mdInputs = []">清空</GlassButton>
      </div>
      <SortableFileList v-model="mdInputs" />
      <GlassForm label-width="80px" style="margin-top: var(--space-3)">
        <GlassFormItem label="输出文件">
          <GlassInput
            v-model="mdOutput"
            placeholder="仅单文件时生效；多文件各自输出同目录同名 .docx"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickOutputFile"
          >
            选择文件
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <div class="action-bar">
      <div class="muted-text">多个文件将按列表顺序逐个转换。</div>
      <GlassButton
        type="primary"
        :loading="running"
        :disabled="mdInputs.length === 0"
        @click="runConvert"
      >
        {{ running ? "执行中..." : "开始转换" }}
      </GlassButton>
    </div>
  </div>
</template>
