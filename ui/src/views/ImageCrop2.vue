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
</script>
<template>
  <div>
    <FileDropZone
      title="导入待裁剪图片"
      hint="拖入图片、直接 Ctrl/⌘+V 粘贴截图，或点击下方按钮选择，然后在画布上框选裁剪区域。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onDropFiles"
    />

    <el-card shadow="never" class="form-card">
      <el-form label-width="80px">
        <el-form-item label="输入图片">
          <el-input
            v-model="input"
            placeholder="粘贴或选择一个图片文件"
            clearable
          />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickFile"
          >
            选择文件
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card v-if="imgSrc" shadow="never" class="form-card">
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
    </el-card>

    <el-card v-else-if="input && !isTauri" shadow="never" class="form-card">
      <div class="muted-text">
        浏览器预览环境无法加载本地图片，请在桌面应用中使用交互式裁剪。
      </div>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>参数设置</template>
      <el-form label-width="80px">
        <el-form-item label="裁剪形状">
          <el-radio-group v-model="cropType">
            <el-radio-button value="rect">矩形</el-radio-button>
            <el-radio-button value="square">正方形</el-radio-button>
            <el-radio-button value="circle">圆形</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="区域(像素)">
          <span class="muted-text">{{ naturalRectText }}</span>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>输出位置</template>
      <el-form label-width="80px">
        <el-form-item label="输出图片">
          <el-input
            v-model="output"
            placeholder="默认生成 <原名>_cropped.png，可修改保存位置"
            clearable
          />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickSave"
          >
            保存为
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <div class="action-bar">
      <div class="muted-text">
        粘贴或选择图片后框选区域即可裁剪，默认输出到图片同目录。
      </div>
      <el-button
        type="primary"
        :loading="running"
        :disabled="!naturalRect || !input"
        @click="runCrop"
      >
        {{ running ? "执行中..." : "开始执行" }}
      </el-button>
    </div>
  </div>
</template>

<style scoped src="../assets/image-crop2.css"></style>
