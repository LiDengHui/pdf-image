<script setup lang="ts">
import { inject, watch } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import FileDropZone from "../components/FileDropZone.vue";
import SortableFileList from "../components/SortableFileList.vue";
import OperationPreview from "../components/OperationPreview.vue";
import { useSessionState } from "../utils/sessionState";
import { derivedOutputPath } from "../utils/paths";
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
const cropSquare = useSessionState<boolean>("imgCrop.square", false);
const cropTypeOptions = [
  { label: "矩形", value: "rect" },
  { label: "圆形", value: "circle" },
  { label: "椭圆", value: "ellipse" },
];

watch(cropW, (value) => {
  if (cropSquare.value) cropH.value = value;
});
watch(cropH, (value) => {
  if (cropSquare.value) cropW.value = value;
});
watch(cropSquare, (on) => {
  if (on) cropH.value = cropW.value;
});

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

// 后端命令为单文件入参，这里逐个文件顺序执行；
// 指定输出仅对单个文件生效
async function runCrop() {
  const single = cropInputs.value.length === 1;
  for (const file of cropInputs.value) {
    await runCommand("image_crop", {
      input: file,
      output:
        single && cropOutput.value ? cropOutput.value : derivedOutputPath(file),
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
      hint="拖入图片、直接 Ctrl/⌘+V 粘贴，或使用下方按钮选择。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onCropDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>文件</template>
      <div class="form-row-btns">
        <GlassButton type="info" @click="onPickCropFiles">添加图片</GlassButton>
        <GlassButton type="info" @click="cropInputs = []">清空</GlassButton>
      </div>
      <SortableFileList v-model="cropInputs" />
      <GlassForm label-width="80px" style="margin-top: var(--space-3)">
        <GlassFormItem label="输出图片">
          <GlassInput
            v-model="cropOutput"
            placeholder="仅单文件时生效；多文件各自生成 <原名>_cropped.png"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickCropSave"
          >
            保存为
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>参数设置</template>
      <GlassForm label-width="70px">
        <GlassFormItem label="裁剪形状">
          <GlassSegmented v-model="cropType" :options="cropTypeOptions" />
        </GlassFormItem>
        <GlassFormItem label="正方形">
          <GlassSwitch v-model="cropSquare" />
          <span class="muted-text" style="margin-left: var(--space-2)"
            >w = h（1:1）</span
          >
        </GlassFormItem>
      </GlassForm>
      <div class="form-inline">
        <label class="form-item">
          <span class="form-label">x</span>
          <GlassInput v-model="cropX" style="width: 90px" />
        </label>
        <label class="form-item">
          <span class="form-label">y</span>
          <GlassInput v-model="cropY" style="width: 90px" />
        </label>
        <label class="form-item">
          <span class="form-label">w</span>
          <GlassInput v-model="cropW" style="width: 90px" />
        </label>
        <label class="form-item">
          <span class="form-label">h</span>
          <GlassInput v-model="cropH" style="width: 90px" />
        </label>
      </div>
    </GlassCard>

    <div class="action-bar">
      <div class="muted-text">同一组裁剪参数将应用到列表中的每张图片。</div>
      <div class="form-row-btns">
        <GlassButton
          type="info"
          :disabled="cropInputs.length === 0"
          :loading="previewLoading"
          @click="previewCrop"
        >
          预览结果
        </GlassButton>
        <GlassButton
          type="primary"
          :loading="running"
          :disabled="cropInputs.length === 0"
          @click="runCrop"
        >
          {{ running ? "执行中..." : "开始执行" }}
        </GlassButton>
      </div>
    </div>

    <OperationPreview
      :items="previewItems"
      :loading="previewLoading"
      :error="previewError"
      title="裁剪结果预览"
      @refresh="previewCrop"
    />
  </div>
</template>
