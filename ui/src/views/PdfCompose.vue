<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useSessionState } from "../utils/sessionState";
import VirtualPageList from "../components/VirtualPageList.vue";
import type {
  DropMode,
  DropTarget,
  PageSizeInfo,
  PanelPage,
} from "../components/VirtualPageList.vue";
import AppIcon from "../components/AppIcon.vue";
import { useComposeDocs } from "../composables/useComposeDocs";
import { useComposeSave } from "../composables/useComposeSave";
import { useComposeSelection } from "../composables/useComposeSelection";
import { useComposeDrag } from "../composables/useComposeDrag";

const pending = useSessionState<string[]>("pdfCompose.pending", []);

const docsCtl = useComposeDocs();
const saveCtl = useComposeSave(docsCtl);
const selCtl = useComposeSelection(docsCtl, saveCtl);
const dragCtl = useComposeDrag(docsCtl, saveCtl, selCtl);

const { docs, busy, sizesOf, thumbSrc, pickDoc, dirtyPanels } = docsCtl;
const {
  saveStatus,
  saveChoiceVisible,
  saveTarget,
  save,
  confirmSave,
  revertChanges,
  previewSrc,
  previewLabel,
  previewLoading,
  previewZoom,
  previewZoomPercent,
  previewBox,
  previewVisible,
  previewItem,
  zoom,
  undo,
  applyUndo,
  clearUndoTimer,
} = saveCtl;
const {
  selection,
  previewSelected,
  moveSelected,
  removeSelected,
  clearSelection,
} = selCtl;
const {
  panelHover,
  dropTarget,
  dragState,
  ghost,
  dense,
  onPanelDragOver,
  onPointerStart,
  loadVisibleThumbs,
  disposeDrop,
  attachListeners,
  detachListeners,
} = dragCtl;

onMounted(async () => {
  attachListeners();
  await nextTick();
  const [left, right] = pending.value ?? [];
  if (left) await docsCtl.loadDoc(0, left);
  if (right) await docsCtl.loadDoc(1, right);
  if (left) pending.value = [];
});

onBeforeUnmount(() => {
  detachListeners();
  clearUndoTimer();
  disposeDrop();
  docsCtl.thumbs.value.clear();
  if (docsCtl.inTauri) {
    void invoke("cleanup_compose_session", {
      session: docsCtl.sessionId,
    }).catch(() => undefined);
  }
});
</script>
<template>
  <div class="compose-page">
    <div class="compose-toolbar">
      <div class="toolbar-status">
        <span class="toolbar-title">页面编辑</span>
        <span v-if="saveStatus" class="save-status">
          <span class="spinner" />{{ saveStatus }}
        </span>
        <span v-else-if="dirtyPanels.length" class="dirty-hint">
          · {{ dirtyPanels.join(" / ") }} 有未保存修改
        </span>
      </div>
      <div class="toolbar-actions">
        <GlassButton
          type="info"
          class="btn-text"
          size="small"
          :title="dense ? '切换到舒适视图' : '切换到紧凑视图'"
          @click="dense = !dense"
        >
          {{ dense ? "舒适" : "紧凑" }}
        </GlassButton>
        <GlassButton
          type="info"
          class="btn-text"
          size="small"
          :disabled="!dirtyPanels.length"
          @click="revertChanges"
        >
          撤销全部
        </GlassButton>
      </div>
    </div>

    <div v-if="dragState?.active" class="drop-legend">
      拖到页面上半部 = 插入到前面 · 下半部 = 插入到后面 · 跨面板 =
      复制（源页保留）
    </div>
    <div v-else-if="docs.some((d) => d)" class="shortcut-hint muted-text">
      <span class="temp-badge">编辑副本</span>
      原文件未改动，保存后才覆盖 · ⌘S 保存左侧 · ⌘Z 撤销 · 选中页 Delete 删除
    </div>

    <div class="doc-row">
      <section
        v-for="(slot, index) in 2"
        :key="index"
        class="doc-panel"
        :data-panel="index"
        :class="{ 'doc-drop': panelHover === index }"
        @dragover="onPanelDragOver(index, $event)"
      >
        <header class="doc-head">
          <div class="doc-head-title">
            <span class="doc-label">{{ index === 0 ? "左" : "右" }}</span>
            <span class="file-name" :title="docs[index]?.path">
              {{ docs[index]?.label || "拖入 PDF" }}
            </span>
            <span v-if="docs[index]?.dirty" class="dirty-badge">未保存</span>
          </div>
          <div class="doc-head-actions">
            <span v-if="docs[index]" class="muted-text page-count">
              {{ docs[index].pages.length }} 页
            </span>
            <GlassButton
              v-if="docs[index]"
              size="small"
              type="primary"
              :loading="busy && saveTarget === index"
              @click="save(index as 0 | 1)"
            >
              保存
            </GlassButton>
            <GlassButton
              type="info"
              class="btn-text"
              size="small"
              @click="pickDoc(index as 0 | 1)"
            >
              {{ docs[index] ? "更换" : "选择" }}
            </GlassButton>
          </div>
        </header>

        <VirtualPageList
          :doc="index as 0 | 1"
          :pages="docs[index]?.pages ?? []"
          :sizes-of="sizesOf"
          :thumb-src="thumbSrc"
          :drop-target="dropTarget"
          :dragging="!!dragState?.active"
          :drag-source="
            dragState?.active
              ? { doc: dragState.fromDoc, index: dragState.fromIndex }
              : null
          "
          :empty="!docs[index]"
          :selected="selection[index]"
          :dense="dense"
          @pointer-start="onPointerStart"
          @visible="loadVisibleThumbs"
        />

        <div v-if="selection[index].length" class="float-actions">
          <span class="float-count">{{ selection[index].length }} 页</span>
          <GlassButton
            type="info"
            class="btn-text"
            size="small"
            title="预览选中页"
            @click="previewSelected(index as 0 | 1)"
          >
            <AppIcon name="ZoomIn" />
          </GlassButton>
          <GlassButton
            type="info"
            class="btn-text"
            size="small"
            :disabled="Math.min(...selection[index]) === 0"
            title="上移"
            @click="moveSelected(index as 0 | 1, -1)"
          >
            <AppIcon name="ArrowUp" />
          </GlassButton>
          <GlassButton
            type="info"
            class="btn-text"
            size="small"
            :disabled="
              Math.min(...selection[index]) ===
              (docs[index]?.pages.length ?? 0) - 1
            "
            title="下移"
            @click="moveSelected(index as 0 | 1, 1)"
          >
            <AppIcon name="ArrowDown" />
          </GlassButton>
          <GlassButton
            type="danger"
            class="btn-text"
            size="small"
            title="删除选中"
            @click="removeSelected(index as 0 | 1)"
          >
            <AppIcon name="Delete" />
          </GlassButton>
          <GlassButton
            type="info"
            class="btn-text"
            size="small"
            title="取消选择"
            @click="clearSelection(index)"
          >
            <AppIcon name="Close" />
          </GlassButton>
        </div>
      </section>
    </div>

    <div
      v-if="ghost"
      class="drag-ghost"
      :class="{ invalid: ghost.invalid }"
      :style="{ left: `${ghost.x}px`, top: `${ghost.y}px` }"
    >
      {{ ghost.label }}
    </div>

    <div v-if="undo" class="undo-bar">
      <span>{{ undo.label }}</span>
      <GlassButton
        type="primary"
        class="btn-text"
        size="small"
        @click="applyUndo"
      >
        撤销
      </GlassButton>
    </div>

    <GlassDialog
      v-model="saveChoiceVisible"
      width="min(92vw, 440px)"
      title="保存编辑结果"
    >
      <p class="save-choice-desc">
        正在保存「{{ saveTarget === 0 ? "左" : "右" }}」文档，请选择保存方式：
      </p>
      <div class="save-choice-list">
        <GlassButton
          type="info"
          class="save-choice"
          @click="confirmSave('overwrite')"
        >
          <span class="choice-title">覆盖原文件</span>
          <span class="choice-desc">替换原 PDF，自动生成带时间戳的备份</span>
        </GlassButton>
        <GlassButton
          type="info"
          class="save-choice"
          @click="confirmSave('newcopy')"
        >
          <span class="choice-title">另存为新文件</span>
          <span class="choice-desc">原文件不变，生成同名后缀 +1 的新 PDF</span>
        </GlassButton>
      </div>
      <template #footer="{ close }">
        <GlassButton type="info" class="btn-text" @click="close"
          >取消</GlassButton
        >
      </template>
    </GlassDialog>

    <div id="liquid-preview-host" class="liquid-preview-host"></div>
    <GlassDialog
      v-model="previewVisible"
      teleport-to="#liquid-preview-host"
      :title="previewLabel"
      width="70%"
    >
      <div class="preview-nav">
        <GlassButton
          type="info"
          class="btn-text"
          :disabled="previewZoom <= 1"
          @click="zoom(-0.25)"
        >
          <AppIcon name="ZoomOut" />
        </GlassButton>
        <GlassFormItem label="预览缩放比例" class="preview-zoom-field">
          <GlassSlider
            v-model="previewZoomPercent"
            class="preview-zoom-slider"
            :min="100"
            :max="300"
            :step="25"
          />
        </GlassFormItem>
        <span class="muted-text preview-zoom-value"
          >{{ previewZoomPercent }}%</span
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
        <GlassLoading v-if="previewLoading" :loading="true" />
      </div>
    </GlassDialog>
  </div>
</template>

<style scoped src="../assets/pdf-compose.css"></style>
