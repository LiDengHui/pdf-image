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

const mergeInputs = useSessionState<string[]>("imgMerge.inputs", []);
const mergeOutput = useSessionState("imgMerge.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("imgMerge.inputs");

const { previewItems, previewLoading, previewError, refreshPreview } =
  useOperationPreview();

function previewMerge() {
  if (!mergeInputs.value.length) return;
  void refreshPreview({ kind: "image_merge", inputs: mergeInputs.value });
}

async function pickImages() {
  const paths = await invoke<string[]>("select_files", { filter: "images" });
  if (paths) mergeInputs.value = [...mergeInputs.value, ...paths];
}

async function useDir() {
  const path = await invoke<string | null>("select_folder");
  if (path) mergeInputs.value = [path];
}

async function onPickMergeSave() {
  const p = await invoke<string | null>("select_save_file", {
    filter: "png",
    defaultName: "merged.png",
  });
  if (p) mergeOutput.value = p;
}

function onMergeDrop(files: string[]) {
  const imgs = files.filter((f) => /\.(png|jpg|jpeg)$/i.test(f));
  mergeInputs.value = [...mergeInputs.value, ...imgs];
}

function runMerge() {
  runCommand("image_merge", {
    inputs: mergeInputs.value,
    output: mergeOutput.value,
  });
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="mergeInputs.length > 0"
      title="导入待拼接图片"
      hint="拖入多张图片，或拖入一个目录。列表顺序将直接决定拼接顺序。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onMergeDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>拼接图片</template>
      <div class="form-row-btns">
        <GlassButton type="info" :disabled="running" @click="pickImages"
          >添加图片</GlassButton
        >
        <GlassButton type="info" :disabled="running" @click="useDir"
          >使用目录</GlassButton
        >
        <GlassButton type="info" :disabled="running" @click="mergeInputs = []"
          >清空</GlassButton
        >
      </div>
      <SortableFileList v-model="mergeInputs" />
      <GlassForm label-width="80px" style="margin-top: var(--space-3)">
        <GlassFormItem label="输出图片">
          <GlassInput
            v-model="mergeOutput"
            placeholder="选择保存位置"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickMergeSave"
          >
            保存为
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <div class="action-bar">
      <div class="muted-text">确认顺序无误后开始拼接。</div>
      <div class="form-row-btns">
        <GlassButton
          type="info"
          :disabled="mergeInputs.length === 0"
          :loading="previewLoading"
          @click="previewMerge"
        >
          预览结果
        </GlassButton>
        <GlassButton type="primary" :loading="running" @click="runMerge">
          {{ running ? "执行中..." : "开始执行" }}
        </GlassButton>
      </div>
    </div>

    <OperationPreview
      :items="previewItems"
      :loading="previewLoading"
      :error="previewError"
      title="拼接结果预览"
      @refresh="previewMerge"
    />
  </div>
</template>
