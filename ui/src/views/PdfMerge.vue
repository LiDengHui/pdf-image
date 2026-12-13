<script setup lang="ts">
import { inject } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import FileDropZone from "../components/FileDropZone.vue";
import SortableFileList from "../components/SortableFileList.vue";
import OperationPreview from "../components/OperationPreview.vue";
import { useSessionState } from "../utils/sessionState";
import { useHandoffNotice } from "../utils/useHandoffNotice";
import { useOperationPreview } from "../utils/useOperationPreview";

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const running = inject<Ref<boolean>>("running")!;

const mergeInputs = useSessionState<string[]>("pdfMerge.inputs", []);
const mergeOutput = useSessionState("pdfMerge.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("pdfMerge.inputs");

const { previewItems, previewLoading, previewError, refreshPreview } =
  useOperationPreview();

function previewMerge() {
  if (!mergeInputs.value.length) return;
  void refreshPreview({ kind: "pdf_merge", inputs: mergeInputs.value });
}

async function pickFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "pdf" });
  if (paths) mergeInputs.value = [...mergeInputs.value, ...paths];
}

async function onPickMergeSave() {
  const p = await invoke<string | null>("select_save_file", {
    filter: "pdf",
    defaultName: "merged.pdf",
  });
  if (p) mergeOutput.value = p;
}

function onMergeDrop(files: string[]) {
  const pdfs = files.filter((f) => f.toLowerCase().endsWith(".pdf"));
  mergeInputs.value = [...mergeInputs.value, ...pdfs];
}

function runMerge() {
  runCommand("pdf_merge", {
    inputs: mergeInputs.value,
    output: mergeOutput.value,
  });
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="mergeInputs.length > 0"
      title="导入待合并 PDF"
      hint="拖入一个或多个 PDF 文件，列表顺序将直接影响最终合并顺序。"
      :chips="['多个 PDF', '顺序可调整']"
      @drop="onMergeDrop"
    />

    <el-card shadow="never" class="form-card">
      <template #header>合并文件</template>
      <div class="form-row-btns">
        <el-button @click="pickFiles">添加 PDF</el-button>
        <el-button @click="mergeInputs = []">清空</el-button>
      </div>
      <SortableFileList v-model="mergeInputs" />
      <el-form label-width="80px" style="margin-top: var(--space-3)">
        <el-form-item label="输出 PDF">
          <el-input
            v-model="mergeOutput"
            placeholder="选择保存位置"
            clearable
          />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickMergeSave"
          >
            保存为
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <div class="action-bar">
      <div class="muted-text">确认顺序无误后开始合并。</div>
      <div class="form-row-btns">
        <el-button
          :disabled="mergeInputs.length === 0"
          :loading="previewLoading"
          @click="previewMerge"
        >
          预览结果
        </el-button>
        <el-button type="primary" :loading="running" @click="runMerge">
          {{ running ? "执行中..." : "开始执行" }}
        </el-button>
      </div>
    </div>

    <div v-if="previewError" class="preview-error muted-text">
      预览失败：{{ previewError }}
    </div>
    <OperationPreview
      :items="previewItems"
      :loading="previewLoading"
      title="合并结果预览"
      @refresh="previewMerge"
    />
  </div>
</template>

<style scoped>
.preview-error {
  margin-top: var(--space-2);
  font-size: var(--font-xs);
  color: var(--danger);
}
</style>
