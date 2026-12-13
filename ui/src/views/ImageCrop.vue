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

const cropInputs = useSessionState<string[]>("imgCrop.inputs", []);
const cropOutput = useSessionState("imgCrop.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("imgCrop.inputs");
const cropType = useSessionState("imgCrop.type", "rect");
const cropX = useSessionState("imgCrop.x", "0");
const cropY = useSessionState("imgCrop.y", "0");
const cropW = useSessionState("imgCrop.w", "100");
const cropH = useSessionState("imgCrop.h", "100");

const { previewItems, previewLoading, previewError, refreshPreview } =
  useOperationPreview();

function previewCrop() {
  if (!cropInputs.value.length) return;
  void refreshPreview({
    kind: "image_crop",
    input: cropInputs.value[0],
    crop_type: cropType.value,
    x: parseInt(cropX.value) || 0,
    y: parseInt(cropY.value) || 0,
    w: parseInt(cropW.value) || 100,
    h: parseInt(cropH.value) || 100,
  });
}

async function onPickCropFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "images" });
  if (paths) cropInputs.value = [...cropInputs.value, ...paths];
}

async function onPickCropSave() {
  const p = await invoke<string | null>("select_save_file", {
    filter: "png",
    defaultName: "cropped.png",
  });
  if (p) cropOutput.value = p;
}

function onCropDrop(files: string[]) {
  const imgs = files.filter((f) => /\.(png|jpg|jpeg)$/i.test(f));
  cropInputs.value = [...cropInputs.value, ...imgs];
}

// 多文件时在各自原文件旁生成 <原名>_cropped.png
function derivedOutput(file: string) {
  const sep = file.includes("\\") ? "\\" : "/";
  const dirEnd = Math.max(file.lastIndexOf("\\"), file.lastIndexOf("/"));
  const dir = dirEnd >= 0 ? file.slice(0, dirEnd) : ".";
  const base = (file.split(/[\\/]/).pop() || "image").replace(/\.[^.]+$/, "");
  return `${dir}${sep}${base}_cropped.png`;
}

// 后端命令为单文件入参，这里逐个文件顺序执行；
// 指定输出仅对单个文件生效
async function runCrop() {
  const single = cropInputs.value.length === 1;
  for (const file of cropInputs.value) {
    await runCommand("image_crop", {
      input: file,
      output:
        single && cropOutput.value ? cropOutput.value : derivedOutput(file),
      crop_type: cropType.value,
      x: parseInt(cropX.value) || 0,
      y: parseInt(cropY.value) || 0,
      w: parseInt(cropW.value) || 100,
      h: parseInt(cropH.value) || 100,
    });
  }
}
</script>

<template>
  <div>
    <FileDropZone
      title="导入待裁剪图片"
      hint="拖入一张或多张图片文件，或使用下方按钮选择。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onCropDrop"
    />

    <el-card shadow="never" class="form-card">
      <template #header>文件</template>
      <div class="form-row-btns">
        <el-button @click="onPickCropFiles">添加图片</el-button>
        <el-button @click="cropInputs = []">清空</el-button>
      </div>
      <SortableFileList v-model="cropInputs" />
      <el-form label-width="80px" style="margin-top: var(--space-3)">
        <el-form-item label="输出图片">
          <el-input
            v-model="cropOutput"
            placeholder="仅单文件时生效；多文件各自生成 <原名>_cropped.png"
            clearable
          />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickCropSave"
          >
            保存为
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>参数设置</template>
      <el-form label-width="70px">
        <el-form-item label="裁剪形状">
          <el-radio-group v-model="cropType">
            <el-radio-button value="rect">矩形</el-radio-button>
            <el-radio-button value="circle">圆形</el-radio-button>
            <el-radio-button value="ellipse">椭圆</el-radio-button>
          </el-radio-group>
        </el-form-item>
      </el-form>
      <el-form inline label-width="auto">
        <el-form-item label="x">
          <el-input v-model="cropX" style="width: 90px" />
        </el-form-item>
        <el-form-item label="y">
          <el-input v-model="cropY" style="width: 90px" />
        </el-form-item>
        <el-form-item label="w">
          <el-input v-model="cropW" style="width: 90px" />
        </el-form-item>
        <el-form-item label="h">
          <el-input v-model="cropH" style="width: 90px" />
        </el-form-item>
      </el-form>
    </el-card>

    <div class="action-bar">
      <div class="muted-text">同一组裁剪参数将应用到列表中的每张图片。</div>
      <div class="form-row-btns">
        <el-button
          :disabled="cropInputs.length === 0"
          :loading="previewLoading"
          @click="previewCrop"
        >
          预览结果
        </el-button>
        <el-button
          type="primary"
          :loading="running"
          :disabled="cropInputs.length === 0"
          @click="runCrop"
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
      title="裁剪结果预览"
      @refresh="previewCrop"
    />
  </div>
</template>

<style scoped>
.preview-error {
  margin-top: 8px;
  font-size: var(--font-xs);
  color: var(--danger);
}
</style>
