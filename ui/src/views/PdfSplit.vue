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

const splitInputs = useSessionState<string[]>("pdfSplit.inputs", []);
const splitOutput = useSessionState("pdfSplit.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("pdfSplit.inputs");
const splitPages = useSessionState("pdfSplit.pages", "");

const { previewItems, previewLoading, previewError, refreshPreview } =
  useOperationPreview();

function previewSplit() {
  if (!splitInputs.value.length) return;
  void refreshPreview({
    kind: "pdf_split",
    input: splitInputs.value[0],
    pages: splitPages.value || null,
  });
}

async function onPickSplitFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "pdf" });
  if (paths) splitInputs.value = [...splitInputs.value, ...paths];
}

async function onPickSplitFolder() {
  const p = await invoke<string | null>("select_folder");
  if (p) splitOutput.value = p;
}

function onSplitDrop(files: string[]) {
  const pdfs = files.filter((f) => f.toLowerCase().endsWith(".pdf"));
  splitInputs.value = [...splitInputs.value, ...pdfs];
}

// 后端命令为单文件入参，这里逐个文件顺序执行
async function runSplit() {
  for (const file of splitInputs.value) {
    await runCommand("pdf_split", {
      input: file,
      output: splitOutput.value,
      pages: splitPages.value || null,
    });
  }
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="splitInputs.length > 0"
      title="导入待拆分 PDF"
      hint="拖入一个或多个 PDF 文件，或使用下方按钮选择。"
      :chips="['多个 PDF', '按页拆分']"
      @drop="onSplitDrop"
    />

    <el-card shadow="never" class="form-card">
      <template #header>文件与设置</template>
      <div class="form-row-btns">
        <el-button @click="onPickSplitFiles">添加 PDF</el-button>
        <el-button @click="splitInputs = []">清空</el-button>
      </div>
      <SortableFileList v-model="splitInputs" />
      <el-form label-width="80px" style="margin-top: var(--space-3)">
        <el-form-item label="页码标记">
          <el-input
            v-model="splitPages"
            placeholder="例如 1,3,5（留空逐页拆分）"
            clearable
          />
        </el-form-item>
        <el-form-item label="输出目录">
          <el-input
            v-model="splitOutput"
            placeholder="选择输出目录"
            clearable
          />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickSplitFolder"
          >
            选择目录
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <div class="action-bar">
      <div class="muted-text">
        页码留空时默认逐页拆分；多个文件将按列表顺序逐个执行。
      </div>
      <div class="form-row-btns">
        <el-button
          :disabled="splitInputs.length === 0"
          :loading="previewLoading"
          @click="previewSplit"
        >
          预览结果
        </el-button>
        <el-button
          type="primary"
          :loading="running"
          :disabled="splitInputs.length === 0"
          @click="runSplit"
        >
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
      title="拆分结果预览"
      @refresh="previewSplit"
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
