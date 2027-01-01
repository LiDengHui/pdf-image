<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { useRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import AppIcon from "../components/AppIcon.vue";
import { toast } from "../utils/feedback";
import { favorites, recentPages } from "../utils/favorites";
import { handoff, kindOf } from "../utils/handoff";
import { findNavItem } from "../utils/nav";
import {
  pathsFromDataTransfer,
  registerFileDrop,
  setActiveFileDrop,
} from "../utils/fileDrop";
import type { NavItem } from "../utils/nav";

const router = useRouter();
const dragging = ref(false);

const recentItems = computed(() =>
  recentPages.value
    .map((path) => findNavItem(path))
    .filter((item): item is NavItem => !!item),
);

const favoriteItems = computed(() =>
  favorites.value
    .map((path) => findNavItem(path))
    .filter((item): item is NavItem => !!item),
);

const detectPaths = ref<string[]>([]);

const fileKinds = computed(() => {
  const kinds = new Set<string>();
  for (const path of detectPaths.value) kinds.add(kindOf(path));
  return kinds;
});

const suggestions = computed(() => {
  const kinds = fileKinds.value;
  const out: { icon: string; label: string; desc: string; to: string }[] = [];
  if (kinds.has("pdf")) {
    out.push(
      {
        icon: "Document",
        label: "PDF 转图片",
        desc: "导出成网格长图或逐页 PNG",
        to: "/pdf/to-image",
      },
      {
        icon: "Files",
        label: "PDF 拆分",
        desc: "按页码把文档拆成多份",
        to: "/pdf/split",
      },
      {
        icon: "DocumentCopy",
        label: "PDF 合并",
        desc: "与其他 PDF 合并成一个文件",
        to: "/pdf/merge",
      },
      {
        icon: "Printer",
        label: "PDF 打印",
        desc: "勾选页面后打印选中页",
        to: "/pdf/print",
      },
    );
  }
  if (kinds.has("word")) {
    out.push({
      icon: "Document",
      label: "Word 转 PDF",
      desc: "同名同目录输出 PDF",
      to: "/word/to-pdf",
    });
  }
  if (kinds.has("markdown")) {
    out.push(
      {
        icon: "EditPen",
        label: "MD 转 PDF",
        desc: "排版后输出 PDF",
        to: "/md/to-pdf",
      },
      {
        icon: "EditPen",
        label: "MD 转 Word",
        desc: "转成 docx 保留公式与图",
        to: "/md/to-docx",
      },
    );
  }
  if (kinds.has("image")) {
    out.push(
      {
        icon: "Picture",
        label: "图片转 PDF",
        desc: "合成一个 PDF",
        to: "/image/to-pdf",
      },
      {
        icon: "Picture",
        label: "图片合并",
        desc: "纵向拼成一张长图",
        to: "/image/merge",
      },
    );
  }
  return out;
});

async function pickFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "all" });
  if (!paths?.length) return;
  detectPaths.value = paths;
  const first = suggestions.value[0];
  if (first) {
    toast.success(`检测到 ${paths.length} 个文件，推荐：${first.label}`);
  }
}

async function pickFolder() {
  const path = await invoke<string | null>("select_folder");
  if (!path) return;
  detectPaths.value = [path];
  const first = suggestions.value[0];
  if (first) toast.success(`已选择目录，推荐：${first.label}`);
}

function onDragOver(event: DragEvent) {
  event.preventDefault();
  dragging.value = true;
}

function onDragLeave() {
  dragging.value = false;
}

function acceptFiles(files: string[]) {
  if (!files.length) return;
  detectPaths.value = files;
  const first = suggestions.value[0];
  if (first)
    toast.success(`检测到 ${files.length} 个文件，推荐：${first.label}`);
}

function onDrop(event: DragEvent) {
  event.preventDefault();
  dragging.value = false;
  acceptFiles(pathsFromDataTransfer(event));
}

// Tauri 的窗口级拖放（真实路径），组件卸载时注销
const disposeDrop = registerFileDrop(
  "/",
  (paths) => acceptFiles(paths),
  (active) => {
    dragging.value = active;
  },
  undefined,
  "HomeView",
);
setActiveFileDrop("/");
onBeforeUnmount(disposeDrop);

function go(path: string) {
  const files = detectPaths.value;
  if (files.length) handoff(path, files);
  void router.push(path);
}
</script>

<template>
  <div class="home">
    <section
      class="home-hero"
      :class="{ dragging }"
      @dragover="onDragOver"
      @dragleave="onDragLeave"
      @drop="onDrop"
    >
      <AppIcon name="UploadFilled" class="home-hero-icon" />
      <h1 class="home-hero-title">拖入文件开始</h1>
      <p class="home-hero-hint">
        PDF、Word、图片都可以；也可以直接选择文件或目录，我们会推荐合适的处理方式。
      </p>
      <div class="home-hero-actions">
        <GlassButton type="info" @click="pickFiles">选择文件</GlassButton>
        <GlassButton type="info" @click="pickFolder">选择目录</GlassButton>
        <GlassButton type="info" class="btn-text" @click="go('/pdf/to-image')"
          >直接浏览功能</GlassButton
        >
      </div>
    </section>

    <section v-if="suggestions.length" class="home-block">
      <div class="home-block-title">根据你的文件</div>
      <div class="home-cards">
        <GlassButton
          v-for="item in suggestions"
          :key="item.to + item.label"
          type="info"
          class="home-card"
          @click="go(item.to)"
        >
          <AppIcon :name="item.icon" class="home-card-icon" />
          <div class="home-card-body">
            <div class="home-card-label">{{ item.label }}</div>
            <div class="home-card-desc">{{ item.desc }}</div>
          </div>
          <span class="home-card-arrow">→</span>
        </GlassButton>
      </div>
    </section>

    <section v-if="recentItems.length" class="home-block">
      <div class="home-block-title">最近使用</div>
      <div class="home-cards">
        <GlassButton
          v-for="item in recentItems"
          :key="item.path"
          type="info"
          class="home-card"
          @click="go(item.path)"
        >
          <AppIcon :name="item.icon" class="home-card-icon" />
          <div class="home-card-body">
            <div class="home-card-label">{{ item.label }}</div>
          </div>
          <span class="home-card-arrow">→</span>
        </GlassButton>
      </div>
    </section>

    <section v-if="favoriteItems.length" class="home-block">
      <div class="home-block-title">收藏</div>
      <div class="home-cards">
        <GlassButton
          v-for="item in favoriteItems"
          :key="item.path"
          type="info"
          class="home-card"
          @click="go(item.path)"
        >
          <AppIcon :name="item.icon" class="home-card-icon" />
          <div class="home-card-body">
            <div class="home-card-label">{{ item.label }}</div>
          </div>
          <span class="home-card-arrow">→</span>
        </GlassButton>
      </div>
    </section>
  </div>
</template>

<style scoped>
.home {
  display: flex;
  flex-direction: column;
  gap: 24px;
}
.home-hero {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 8px;
  padding: 48px 24px;
  border: 1.5px dashed transparent;
  border-radius: var(--radius-xl);
  background:
    var(--glass-fill) padding-box,
    var(--core-edge) border-box;
  backdrop-filter: saturate(150%) blur(20px);
  -webkit-backdrop-filter: saturate(150%) blur(20px);
  box-shadow:
    inset 0 1px 0 var(--glass-highlight),
    var(--glass-shadow);
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}
.home-hero.dragging {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.home-hero-icon {
  font-size: 30px;
  color: var(--accent);
}
.home-hero-title {
  font-size: 19px;
  font-weight: 600;
  letter-spacing: -0.02em;
}
.home-hero-hint {
  max-width: 42ch;
  font-size: 12.5px;
  color: var(--muted);
  line-height: 1.6;
}
.home-hero-actions {
  display: flex;
  gap: 8px;
  margin-top: 12px;
  flex-wrap: wrap;
  justify-content: center;
}
.home-block-title {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--muted);
  margin-bottom: 8px;
}
.home-cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 8px;
}
.home-cards .gu-button.home-card {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  height: auto;
  min-height: 0;
  padding: 16px;
  cursor: pointer;
  border: 1px solid transparent;
  border-radius: var(--radius-lg);
  background:
    var(--form-fill) padding-box,
    var(--core-edge) border-box;
  color: var(--text);
  text-align: left;
  box-shadow: none;
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  transform: none;
  transition:
    border-color 0.12s ease,
    box-shadow 0.12s ease,
    transform 0.12s ease;
}
.home-cards .gu-button.home-card::before,
.home-cards .gu-button.home-card::after {
  display: none;
}
.home-cards .gu-button.home-card :deep(.gu-button__content) {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  min-width: 0;
  text-align: left;
}
.home-cards .gu-button.home-card:hover:not(.is-disabled),
.home-cards .gu-button.home-card:active:not(.is-disabled) {
  border-color: var(--border-strong);
  background:
    var(--form-fill) padding-box,
    var(--core-edge) border-box;
  box-shadow: var(--shadow-sm);
  transform: none;
}
.home-cards .gu-button.home-card:active:not(.is-disabled) {
  transform: scale(0.995);
}
@media (prefers-reduced-motion: reduce) {
  .home-cards .gu-button.home-card {
    transition:
      border-color 0.12s ease,
      box-shadow 0.12s ease;
  }
  .home-cards .gu-button.home-card:active:not(.is-disabled) {
    transform: none;
  }
}
@media (prefers-reduced-transparency: reduce) {
  .home-hero,
  .home-cards .gu-button.home-card {
    background: var(--gray-50);
    border-color: var(--border);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}
.home-card-icon {
  font-size: 17px;
  color: var(--accent);
  flex-shrink: 0;
}
.home-card-body {
  flex: 1;
  min-width: 0;
}
.home-card-label {
  font-size: 13px;
  font-weight: 500;
}
.home-card-desc {
  font-size: 11.5px;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.home-card-arrow {
  color: var(--faint);
  font-size: 13px;
}
</style>
