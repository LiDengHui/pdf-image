<script setup lang="ts">
import { computed } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Search, Star, StarFilled } from "@element-plus/icons-vue";
import { ElMessage } from "element-plus";
import { navSections, findNavItem } from "../utils/nav";
import type { NavItem } from "../utils/nav";
import { favorites, isFavorite, toggleFavorite } from "../utils/favorites";
import { emit } from "../utils/bus";

const route = useRoute();
const router = useRouter();

const activePath = computed(() => route.path);

const favoriteItems = computed(() =>
  favorites.value
    .map((path) => findNavItem(path))
    .filter((item): item is NavItem => !!item),
);

const homeItem: NavItem = {
  path: "/",
  label: "开始",
  icon: Search,
  keywords: ["首页", "开始", "home"],
};

const sectionLabel = (item: NavItem) =>
  navSections.find((section) =>
    section.items.some((entry) => entry.path === item.path),
  )?.label ?? "";

function go(item: NavItem) {
  void router.push(item.path);
}

function star(item: NavItem, event: MouseEvent) {
  event.preventDefault();
  event.stopPropagation();
  const added = toggleFavorite(item.path);
  ElMessage.success(
    added ? `已收藏「${item.label}」` : `已取消收藏「${item.label}」`,
  );
}

function openPalette() {
  emit("open-palette");
}

const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
</script>

<template>
  <div class="sidebar-body">
    <button
      type="button"
      class="nav-item home-item"
      :class="{ active: activePath === '/' }"
      @click="go(homeItem)"
    >
      <el-icon class="nav-icon"><component :is="homeItem.icon" /></el-icon>
      <span class="nav-text">开始</span>
    </button>

    <button class="sidebar-search" type="button" @click="openPalette">
      <el-icon><Search /></el-icon>
      <span>搜索功能</span>
      <kbd>{{ isMac ? "⌘K" : "Ctrl K" }}</kbd>
    </button>

    <div v-if="favoriteItems.length" class="nav-section">
      <div class="nav-section-label">
        <el-icon class="star-mark"><StarFilled /></el-icon>
        收藏
      </div>
      <button
        v-for="item in favoriteItems"
        :key="item.path"
        type="button"
        class="nav-item"
        :class="{ active: activePath === item.path }"
        @click="go(item)"
      >
        <el-icon class="nav-icon"><component :is="item.icon" /></el-icon>
        <span class="nav-text">{{ item.label }}</span>
        <span
          class="nav-star on"
          role="button"
          tabindex="0"
          title="取消收藏"
          @click="star(item, $event)"
          @keydown.enter.prevent="star(item, $event as any)"
        >
          <el-icon><StarFilled /></el-icon>
        </span>
      </button>
    </div>

    <div v-for="section in navSections" :key="section.key" class="nav-section">
      <div class="nav-section-label">{{ section.label }}</div>
      <button
        v-for="item in section.items"
        :key="item.path"
        type="button"
        class="nav-item"
        :class="{ active: activePath === item.path }"
        @click="go(item)"
      >
        <el-icon class="nav-icon"><component :is="item.icon" /></el-icon>
        <span class="nav-text">{{ item.label }}</span>
        <span
          class="nav-star"
          :class="{ on: isFavorite(item.path) }"
          role="button"
          tabindex="0"
          :title="isFavorite(item.path) ? '取消收藏' : '收藏到侧栏顶部'"
          @click="star(item, $event)"
          @keydown.enter.prevent="star(item, $event as any)"
        >
          <el-icon>
            <StarFilled v-if="isFavorite(item.path)" />
            <Star v-else />
          </el-icon>
        </span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.sidebar-body {
  padding: 8px 12px 16px;
  overflow-y: auto;
}
.home-item {
  margin-bottom: 8px;
}
.sidebar-search {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 12px;
  margin-bottom: 12px;
  border: 1px solid var(--glass-edge);
  border-radius: var(--radius-sm);
  background: var(--form-fill);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  color: var(--muted);
  font-size: 12.5px;
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    color 0.12s ease;
}
.sidebar-search:hover {
  border-color: var(--border-strong);
  color: var(--text);
}
.sidebar-search span {
  flex: 1;
  text-align: left;
}
.sidebar-search kbd {
  font-family: inherit;
  font-size: 10.5px;
  padding: 4px 8px;
  border-radius: var(--radius-xs);
  background: var(--surface-subtle);
  border: 1px solid var(--border);
}
.nav-section + .nav-section {
  margin-top: 12px;
}
.nav-section-label {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 8px 12px 4px;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--muted);
}
.star-mark {
  font-size: 10px;
  color: #e8a33d;
}
.nav-item {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  height: 28px;
  padding: 0 12px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
  transition:
    background 0.12s ease,
    color 0.12s ease;
}
.nav-item:hover {
  background: var(--nav-hover);
}
.nav-item.active {
  background: var(--nav-active);
  box-shadow: inset 0 1px 0 var(--glass-highlight);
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
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.nav-star {
  display: inline-flex;
  padding: 4px;
  border-radius: var(--radius-xs);
  color: var(--faint);
  opacity: 0;
  transition:
    opacity 0.12s ease,
    color 0.12s ease;
}
.nav-item:hover .nav-star,
.nav-item:focus-within .nav-star,
.nav-star.on {
  opacity: 1;
}
.nav-star.on {
  color: #e8a33d;
}
@media (prefers-reduced-transparency: reduce) {
  .sidebar-search {
    background: var(--gray-50);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}
</style>
