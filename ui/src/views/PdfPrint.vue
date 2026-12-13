<script setup lang="ts">
import {
  Printer,
  RefreshLeft,
  RefreshRight,
  ZoomIn,
  ZoomOut,
} from "@element-plus/icons-vue";
import FileDropZone from "../components/FileDropZone.vue";
import PageThumb from "../components/PageThumb.vue";
import { usePdfPrint } from "../composables/usePdfPrint";

const {
  applyPageText,
  aspectOf,
  cellWidth,
  clearSelection,
  COLUMNS,
  containerWidth,
  copies,
  ensurePreview,
  ensureThumb,
  firstVisibleRow,
  goPreview,
  gridBox,
  gridHeight,
  input,
  lastResult,
  loadingDoc,
  onDrop,
  onScroll,
  openFile,
  pageCount,
  pageText,
  pickFile,
  previewBox,
  previewLoading,
  previewPage,
  previewSrc,
  previewZoom,
  printer,
  printers,
  printing,
  printSelected,
  rowHeight,
  scrollTop,
  selectAll,
  selected,
  selectedCount,
  selectedText,
  selecting,
  selectParity,
  sizes,
  thumbs,
  thumbInFlight,
  togglePage,
  viewportHeight,
  visibleEnd,
  visiblePages,
  visibleRows,
  visibleStart,
  zoom,
} = usePdfPrint();
</script>
<template>
  <div class="print-page">
    <FileDropZone
      :compact="!!input"
      title="导入要打印的 PDF"
      hint="拖入 PDF，或使用下方按钮选择；缩略图按需加载，大文档也不会卡顿。"
      :chips="['选页预览', '只打印选中页']"
      @drop="onDrop"
    />

    <el-card shadow="never" class="form-card">
      <template #header>文件与打印设置</template>
      <div class="toolbar">
        <el-button @click="pickFile">选择 PDF</el-button>
        <span class="file-name" :title="input">{{
          input || "尚未选择文件"
        }}</span>
        <el-button :disabled="!input" @click="openFile(input)"
          >重新载入</el-button
        >
      </div>
      <el-form inline label-width="auto" style="margin-top: var(--space-2)">
        <el-form-item label="打印机">
          <el-select
            v-model="printer"
            clearable
            placeholder="系统默认打印机"
            style="width: 220px"
          >
            <el-option
              v-for="item in printers"
              :key="item"
              :label="item"
              :value="item"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="份数">
          <el-input v-model="copies" style="width: 90px" />
        </el-form-item>
        <el-form-item label="页码">
          <el-input
            v-model="pageText"
            placeholder="例如 1-3,5"
            style="width: 200px"
            @blur="applyPageText"
            @keyup.enter="applyPageText"
          />
        </el-form-item>
      </el-form>
    </el-card>

    <el-card v-if="pageCount" shadow="never" class="form-card">
      <div class="print-workspace-wrap">
        <div class="workspace">
          <div class="list-pane">
            <div class="list-head">
              <span class="muted-text">
                共 {{ pageCount }} 页，已选 {{ selectedCount }} 页
              </span>
              <div class="list-actions">
                <el-button text size="small" @click="selectAll">全选</el-button>
                <el-button text size="small" @click="selectParity(true)"
                  >奇数页</el-button
                >
                <el-button text size="small" @click="selectParity(false)"
                  >偶数页</el-button
                >
                <el-button text size="small" @click="clearSelection"
                  >清空</el-button
                >
              </div>
            </div>
            <div ref="gridBox" class="thumb-grid" @scroll="onScroll">
              <div :style="{ height: `${gridHeight}px`, position: 'relative' }">
                <div
                  class="thumb-window"
                  :style="{
                    position: 'absolute',
                    left: 0,
                    right: 0,
                    top: `${firstVisibleRow * rowHeight}px`,
                  }"
                >
                  <PageThumb
                    v-for="page in visiblePages"
                    :key="page"
                    :page="page"
                    :selected="selected.has(page)"
                    :aspect="aspectOf(page)"
                    :src="thumbs.get(page) || ''"
                    :loading="thumbInFlight.has(page)"
                    @toggle="togglePage"
                    @preview="ensurePreview"
                  />
                </div>
              </div>
            </div>
          </div>

          <div class="preview-pane">
            <div class="preview-head">
              <div class="preview-nav">
                <el-button
                  text
                  :icon="RefreshLeft"
                  :disabled="previewPage <= 1"
                  @click="goPreview(-1)"
                />
                <span class="preview-title"
                  >第 {{ previewPage }} / {{ pageCount }} 页</span
                >
                <el-button
                  text
                  :icon="RefreshRight"
                  :disabled="previewPage >= pageCount"
                  @click="goPreview(1)"
                />
              </div>
              <div class="preview-nav">
                <el-button
                  text
                  :icon="ZoomOut"
                  :disabled="previewZoom <= 1"
                  @click="zoom(-0.25)"
                />
                <span class="muted-text"
                  >{{ Math.round(previewZoom * 100) }}%</span
                >
                <el-button
                  text
                  :icon="ZoomIn"
                  :disabled="previewZoom >= 3"
                  @click="zoom(0.25)"
                />
              </div>
            </div>
            <div
              ref="previewBox"
              v-loading="previewLoading"
              class="preview-canvas"
            >
              <img
                v-if="previewSrc"
                :src="previewSrc"
                :style="{ width: `${previewZoom * 100}%` }"
                alt=""
              />
              <div v-else class="muted-text">选择左侧缩略图查看完整页面</div>
            </div>
          </div>
        </div>
      </div>

      <div class="action-bar">
        <div>
          <div class="action-title">打印准备</div>
          <div class="muted-text">
            仅打印选中页；打印走原始矢量内容，与预览清晰度无关。
          </div>
        </div>
        <el-button
          type="primary"
          :icon="Printer"
          :loading="printing"
          :disabled="selectedCount === 0"
          @click="printSelected"
        >
          {{ printing ? "发送中..." : `打印 ${selectedCount} 页` }}
        </el-button>
      </div>
      <div v-if="lastResult" class="result-line muted-text">
        已发送 {{ lastResult.printed_pages }} 页
        <template v-if="lastResult.printer"
          >到 {{ lastResult.printer }}</template
        >
        <template v-else>到默认打印机</template>
      </div>
    </el-card>
  </div>
</template>

<style scoped src="../assets/pdf-print.css"></style>
