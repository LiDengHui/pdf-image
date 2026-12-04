<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import {
  Document,
  DocumentCopy,
  Files,
  Picture,
  Collection,
  Crop,
  Setting,
  Monitor,
  AlarmClock,
  Notebook,
  MagicStick,
  Printer,
  Connection,
  DocumentAdd,
  EditPen,
  EditPen as MarkdownIcon,
} from "@element-plus/icons-vue";

interface NavItem {
  path: string;
  label: string;
  icon: unknown;
}

interface NavSection {
  key: string;
  label: string;
  items: NavItem[];
}

const sections: NavSection[] = [
  {
    key: "pdf",
    label: "PDF",
    items: [
      { path: "/pdf/to-image", label: "转图片", icon: Document },
      { path: "/pdf/merge", label: "合并", icon: DocumentCopy },
      { path: "/pdf/split", label: "拆分", icon: Files },
      { path: "/pdf/compose", label: "页面编辑", icon: DocumentAdd },
      { path: "/pdf/print", label: "打印", icon: Printer },
    ],
  },
  {
    key: "image",
    label: "图片",
    items: [
      { path: "/image/to-pdf", label: "转 PDF", icon: Picture },
      { path: "/image/merge", label: "合并", icon: Collection },
      { path: "/image/crop", label: "裁剪", icon: Crop },
      { path: "/image/crop2", label: "剪裁二", icon: Crop },
    ],
  },
  {
    key: "doc",
    label: "文档",
    items: [
      { path: "/word/to-pdf", label: "Word 转 PDF", icon: Document },
      { path: "/md/to-docx", label: "Markdown 转 Word", icon: MarkdownIcon },
      { path: "/md/to-pdf", label: "Markdown 转 PDF", icon: EditPen },
    ],
  },
  {
    key: "system",
    label: "系统",
    items: [
      { path: "/system", label: "环境配置", icon: Setting },
      { path: "/system/process", label: "进程管理", icon: Monitor },
      { path: "/system/schedule", label: "作息时间表", icon: AlarmClock },
      { path: "/system/network-split", label: "网络分流", icon: Connection },
    ],
  },
  {
    key: "other",
    label: "其他",
    items: [
      { path: "/leave", label: "请假登记", icon: Notebook },
      { path: "/demo/dialog", label: "弹框示例", icon: MagicStick },
    ],
  },
];

const route = useRoute();
const activePath = computed(() => route.path);
</script>

<template>
  <nav class="app-sidebar">
    <div v-for="section in sections" :key="section.key" class="nav-section">
      <div class="nav-section-label">{{ section.label }}</div>
      <router-link
        v-for="item in section.items"
        :key="item.path"
        :to="item.path"
        class="nav-item"
        :class="{ active: activePath === item.path }"
      >
        <el-icon class="nav-icon"><component :is="item.icon" /></el-icon>
        <span class="nav-text">{{ item.label }}</span>
      </router-link>
    </div>
  </nav>
</template>

<style scoped>
.app-sidebar {
  width: 208px;
  flex-shrink: 0;
  padding: 6px 10px 16px;
  overflow-y: auto;
  background: transparent;
}
.nav-section + .nav-section {
  margin-top: 14px;
}
.nav-section-label {
  padding: 6px 10px 4px;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--muted);
}
.nav-item {
  display: flex;
  align-items: center;
  gap: 9px;
  height: 28px;
  padding: 0 10px;
  border-radius: 7px;
  color: var(--text);
  text-decoration: none;
  font-size: 13px;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}
.nav-item:hover {
  background: rgba(0, 0, 0, 0.045);
}
.nav-item.active {
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}
.nav-icon {
  font-size: 15px;
  color: var(--muted);
  flex-shrink: 0;
}
.nav-item.active .nav-icon {
  color: var(--accent);
}
.nav-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
