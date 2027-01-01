<script setup lang="ts">
import FileDropZone from "../components/FileDropZone.vue";
import { useImageCrop2 } from "../composables/useImageCrop2";

const {
  input,
  running,
  output,
  cropType,
  isTauri,
  imgRef,
  canvasRef,
  imgSrc,
  naturalW,
  naturalH,
  displayW,
  displayH,
  scale,
  sel,
  naturalRect,
  naturalRectText,
  onImgLoad,
  onWindowResize,
  onPointerDown,
  onPointerMove,
  onPointerUp,
  onWheel,
  onPickFile,
  onPickSave,
  onDropFiles,
  runCrop,
} = useImageCrop2();

const cropTypeOptions = [
  { label: "矩形", value: "rect" },
  { label: "正方形", value: "square" },
  { label: "圆形", value: "circle" },
];
</script>
<template>
  <div>
    <FileDropZone
      title="导入待裁剪图片"
      hint="拖入图片、直接 Ctrl/⌘+V 粘贴截图，或点击下方按钮选择，然后在画布上框选裁剪区域。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onDropFiles"
    />

    <GlassCard shadow="never" class="form-card">
      <GlassForm label-width="80px">
        <GlassFormItem label="输入图片">
          <GlassInput
            v-model="input"
            placeholder="粘贴或选择一个图片文件"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickFile"
          >
            选择文件
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard v-if="imgSrc" shadow="never" class="form-card">
      <template #header>
        裁剪区域（空白处拖拽框选，区域内拖动移动，拖动手柄或滚轮缩放；正方形/圆形自动锁定
        1:1）
      </template>
      <div class="crop-stage">
        <div class="crop-canvas-wrap">
          <img ref="imgRef" :src="imgSrc" draggable="false" @load="onImgLoad" />
          <canvas
            ref="canvasRef"
            @pointerdown="onPointerDown"
            @pointermove="onPointerMove"
            @pointerup="onPointerUp"
            @pointercancel="onPointerUp"
            @wheel.prevent="onWheel"
          />
        </div>
      </div>
    </GlassCard>

    <GlassCard v-else-if="input && !isTauri" shadow="never" class="form-card">
      <div class="muted-text">
        浏览器预览环境无法加载本地图片，请在桌面应用中使用交互式裁剪。
      </div>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>参数设置</template>
      <GlassForm label-width="80px">
        <GlassFormItem label="裁剪形状">
          <GlassSegmented v-model="cropType" :options="cropTypeOptions" />
        </GlassFormItem>
        <GlassFormItem label="区域(像素)">
          <span class="muted-text">{{ naturalRectText }}</span>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>输出位置</template>
      <GlassForm label-width="80px">
        <GlassFormItem label="输出图片">
          <GlassInput
            v-model="output"
            placeholder="默认生成 <原名>_cropped.png，可修改保存位置"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickSave"
          >
            保存为
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <div class="action-bar">
      <div class="muted-text">
        粘贴或选择图片后框选区域即可裁剪，默认输出到图片同目录。
      </div>
      <GlassButton
        type="primary"
        :loading="running"
        :disabled="!naturalRect || !input"
        @click="runCrop"
      >
        {{ running ? "执行中..." : "开始执行" }}
      </GlassButton>
    </div>
  </div>
</template>

<style scoped src="../assets/image-crop2.css"></style>
