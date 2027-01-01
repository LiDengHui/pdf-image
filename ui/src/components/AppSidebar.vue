<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import type { GlassMenuItem, GlassMenuKey } from "@dhlx/glass-ui";
import AppIcon from "./AppIcon.vue";
import { emit } from "../utils/bus";
import { favorites } from "../utils/favorites";
import { menuIcon } from "../utils/icons";
import { navSections, findNavItem } from "../utils/nav";
import type { NavItem } from "../utils/nav";

const route = useRoute();
const router = useRouter();

const activePath = computed(() => route.path);

const favoriteItems = computed(() =>
  favorites.value
    .map((path) => findNavItem(path))
    .filter((item): item is NavItem => !!item),
);

const menuItems = computed<GlassMenuItem[]>(() => {
  const items: GlassMenuItem[] = [
    { key: "/", label: "开始", icon: menuIcon("Search") },
  ];
  if (favoriteItems.value.length) {
    items.push({
      key: "group:favorites",
      label: "收藏",
      icon: "ep:star-filled",
      children: favoriteItems.value.map((item) => ({
        key: item.path,
        label: item.label,
        icon: menuIcon(item.icon),
      })),
    });
  }
  for (const section of navSections) {
    items.push({
      key: `group:${section.key}`,
      label: section.label,
      children: section.items.map((item) => ({
        key: item.path,
        label: item.label,
        icon: menuIcon(item.icon),
      })),
    });
  }
  return items;
});

const groupKeys = computed(() =>
  menuItems.value
    .filter((item) => item.children?.length)
    .map((item) => String(item.key)),
);

const openKeys = ref<GlassMenuKey[]>([...groupKeys.value]);

watch(groupKeys, (keys) => {
  const known = new Set(keys);
  const next = openKeys.value.filter((key) => known.has(String(key)));
  for (const key of keys) {
    if (!next.some((item) => String(item) === key)) next.push(key);
  }
  if (
    next.length !== openKeys.value.length ||
    next.some((key, index) => key !== openKeys.value[index])
  ) {
    openKeys.value = next;
  }
});

function onSelect(key: GlassMenuKey) {
  const path = String(key);
  if (!path.startsWith("/")) return;
  void router.push(path);
}

function openPalette() {
  emit("open-palette");
}

const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
</script>

<template>
  <div class="sidebar-body">
    <GlassButton type="info" class="sidebar-search" @click="openPalette">
      <AppIcon name="Search" />
      <span class="sidebar-search-label">搜索功能</span>
      <kbd>{{ isMac ? "⌘K" : "Ctrl K" }}</kbd>
    </GlassButton>
    <GlassMenu
      :items="menuItems"
      :model-value="activePath"
      v-model:open-keys="openKeys"
      @select="onSelect"
    />
  </div>
</template>

<style scoped>
.sidebar-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 8px 12px 16px;
  overflow-y: auto;
}
.sidebar-body .gu-button.sidebar-search {
  justify-content: flex-start;
  width: 100%;
  height: auto;
  min-height: 0;
  padding: 8px 12px;
  border: 1px solid var(--glass-edge);
  border-radius: var(--radius-sm);
  background: var(--form-fill);
  box-shadow: none;
  color: var(--muted);
  font-size: 12.5px;
  font-weight: 400;
  transform: none;
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  transition:
    border-color 0.12s ease,
    color 0.12s ease;
}
.sidebar-body .gu-button.sidebar-search:hover:not(.is-disabled),
.sidebar-body .gu-button.sidebar-search:active:not(.is-disabled) {
  border-color: var(--border-strong);
  background: var(--form-fill);
  color: var(--text);
  transform: none;
}
.sidebar-body .gu-button.sidebar-search::before,
.sidebar-body .gu-button.sidebar-search::after {
  display: none;
}
.sidebar-body .gu-button.sidebar-search :deep(.gu-button__content) {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
}
.sidebar-search-label {
  flex: 1;
  min-width: 0;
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
.sidebar-body :deep(.gu-menu) {
  display: block;
  width: 100%;
  padding: 0;
  border: none;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
}
.sidebar-body :deep(.gu-menu::before),
.sidebar-body :deep(.gu-menu::after) {
  display: none;
}
@media (prefers-reduced-transparency: reduce) {
  .sidebar-body .gu-button.sidebar-search {
    background: var(--gray-50);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}
</style>
