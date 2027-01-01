<script setup lang="ts">
import { computed } from "vue";
import AppIcon from "../components/AppIcon.vue";
import FileDropZone from "../components/FileDropZone.vue";
import PageThumb from "../components/PageThumb.vue";
import { usePdfPrint } from "../composables/usePdfPrint";

const {
  applyPageText,
  aspectOf,
  cellWidth,
  clearOrientationRules,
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
  margin,
  onDrop,
  onScroll,
  openFile,
  orientationRules,
  pageBadge,
  pageCount,
  pageText,
  paper,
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
  removeOrientationRule,
  rowHeight,
  scale,
  scrollTop,
  selectAll,
  selected,
  selectedCount,
  selectedText,
  selecting,
  selectParity,
  setSelectedOrientation,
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

const printerOptions = computed(() =>
  printers.value.map((item) => ({ label: item, value: item })),
);
const paperOptions = [
  { label: "保持原纸张", value: "auto" },
  { label: "A4", value: "a4" },
  { label: "A3", value: "a3" },
  { label: "Letter", value: "letter" },
];
const scaleOptions = [
  { label: "适应纸张", value: "fit" },
  { label: "仅缩小", value: "shrink" },
  { label: "实际大小", value: "actual" },
];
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

    <GlassCard shadow="never" class="form-card">
      <template #header>文件与打印设置</template>
      <div class="toolbar">
        <GlassButton type="info" @click="pickFile">选择 PDF</GlassButton>
        <span class="file-name" :title="input">{{
          input || "尚未选择文件"
        }}</span>
        <GlassButton type="info" :disabled="!input" @click="openFile(input)"
          >重新载入</GlassButton
        >
      </div>
      <div class="form-inline" style="margin-top: var(--space-2)">
        <div class="form-item">
          <span class="form-label">打印机</span>
          <GlassSelect
            v-model="printer"
            :options="printerOptions"
            clearable
            placeholder="系统默认打印机"
            style="width: 220px"
          />
        </div>
        <div class="form-item">
          <span class="form-label">份数</span>
          <GlassInput v-model="copies" style="width: 90px" />
        </div>
        <div class="form-item">
          <span class="form-label">页码</span>
          <GlassInput
            v-model="pageText"
            placeholder="例如 1-3,5"
            style="width: 200px"
            @blur="applyPageText"
            @keyup.enter="applyPageText"
          />
        </div>
        <div class="form-item">
          <span class="form-label">纸张</span>
          <GlassSelect
            v-model="paper"
            :options="paperOptions"
            style="width: 130px"
          />
        </div>
        <div class="form-item">
          <span class="form-label">缩放</span>
          <GlassSelect
            v-model="scale"
            :options="scaleOptions"
            style="width: 130px"
          />
        </div>
        <div class="form-item">
          <span class="form-label">边距(mm)</span>
          <GlassInput v-model="margin" style="width: 90px" />
        </div>
      </div>
    </GlassCard>

    <GlassCard v-if="pageCount" shadow="never" class="form-card">
      <div class="print-workspace-wrap">
        <div class="workspace">
          <div class="list-pane">
            <div class="list-head">
              <span class="muted-text">
                共 {{ pageCount }} 页，已选 {{ selectedCount }} 页
              </span>
              <div class="list-actions">
                <GlassButton
                  type="info"
                  class="btn-text"
                  size="small"
                  @click="selectAll"
                  >全选</GlassButton
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  size="small"
                  @click="selectParity(true)"
                  >奇数页</GlassButton
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  size="small"
                  @click="selectParity(false)"
                  >偶数页</GlassButton
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  size="small"
                  @click="clearSelection"
                  >清空</GlassButton
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  size="small"
                  :disabled="selectedCount === 0"
                  @click="setSelectedOrientation('portrait')"
                  >选中页竖版</GlassButton
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  size="small"
                  :disabled="selectedCount === 0"
                  @click="setSelectedOrientation('landscape')"
                  >选中页横版</GlassButton
                >
              </div>
            </div>
            <div v-if="orientationRules.length" class="rule-chips">
              <GlassTag
                v-for="(rule, index) in orientationRules"
                :key="`${rule.pages}-${rule.orientation}-${index}`"
                closable
                @close="removeOrientationRule(index)"
              >
                {{ rule.pages }} ·
                {{ rule.orientation === "landscape" ? "横版" : "竖版" }}
              </GlassTag>
              <GlassButton
                type="info"
                class="btn-text"
                size="small"
                @click="clearOrientationRules"
                >清除规则</GlassButton
              >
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
                    :badge="pageBadge(page)"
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
                <GlassButton
                  type="info"
                  class="btn-text"
                  :disabled="previewPage <= 1"
                  @click="goPreview(-1)"
                >
                  <AppIcon name="RefreshLeft" />
                </GlassButton>
                <span class="preview-title"
                  >第 {{ previewPage }} / {{ pageCount }} 页</span
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  :disabled="previewPage >= pageCount"
                  @click="goPreview(1)"
                >
                  <AppIcon name="RefreshRight" />
                </GlassButton>
              </div>
              <div class="preview-nav">
                <GlassButton
                  type="info"
                  class="btn-text"
                  :disabled="previewZoom <= 1"
                  @click="zoom(-0.25)"
                >
                  <AppIcon name="ZoomOut" />
                </GlassButton>
                <span class="muted-text"
                  >{{ Math.round(previewZoom * 100) }}%</span
                >
                <GlassButton
                  type="info"
                  class="btn-text"
                  :disabled="previewZoom >= 3"
                  @click="zoom(0.25)"
                >
                  <AppIcon name="ZoomIn" />
                </GlassButton>
              </div>
            </div>
            <div
              ref="previewBox"
              class="preview-canvas"
              :class="{ 'is-loading': previewLoading }"
            >
              <img
                v-if="previewSrc"
                :src="previewSrc"
                :style="{ width: `${previewZoom * 100}%` }"
                alt=""
              />
              <div v-else class="muted-text">选择左侧缩略图查看完整页面</div>
              <GlassLoading v-if="previewLoading" :loading="true" />
            </div>
          </div>
        </div>
      </div>

      <div class="action-bar">
        <div>
          <div class="action-title">打印准备</div>
          <div class="muted-text">
            仅打印选中页；每页方向按规则独立生效，打印走原始矢量内容。
          </div>
        </div>
        <GlassButton
          type="primary"
          :loading="printing"
          :disabled="selectedCount === 0"
          @click="printSelected"
        >
          <AppIcon name="Printer" />
          {{ printing ? "发送中..." : `打印 ${selectedCount} 页` }}
        </GlassButton>
      </div>
      <div v-if="lastResult" class="result-line muted-text">
        已发送 {{ lastResult.printed_pages }} 页
        <template v-if="lastResult.printer"
          >到 {{ lastResult.printer }}</template
        >
        <template v-else>到默认打印机</template>
      </div>
    </GlassCard>
  </div>
</template>

<style scoped src="../assets/pdf-print.css"></style>
