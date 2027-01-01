<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import { useRouter } from "vue-router";
import type { GlassMenuItem } from "@dhlx/glass-ui";
import AppIcon from "./AppIcon.vue";
import { on } from "../utils/bus";
import { toast } from "../utils/feedback";
import { favorites, isFavorite, toggleFavorite } from "../utils/favorites";
import { menuIcon } from "../utils/icons";
import { searchNav } from "../utils/nav";
import type { NavItem } from "../utils/nav";

const open = ref(false);
const query = ref("");
const cursor = ref(0);
const listRef = ref<HTMLDivElement | null>(null);
const router = useRouter();

const results = computed<NavItem[]>(() => {
  if (!query.value.trim()) {
    const favItems = favorites.value
      .map((path) => searchNav(path).find((item) => item.path === path))
      .filter((item): item is NavItem => !!item);
    return favItems;
  }
  return searchNav(query.value).slice(0, 9);
});

const menuItems = computed<GlassMenuItem[]>(() =>
  results.value.map((item) => ({
    key: item.path,
    label: item.label,
    icon: menuIcon(item.icon),
  })),
);

const currentItem = computed(() => results.value[cursor.value]);
const currentPath = computed(() => currentItem.value?.path ?? "");

const emptyHint = computed(() =>
  query.value.trim() ? "没有匹配的功能" : "输入功能名搜索，或先收藏常用项",
);

function show() {
  open.value = true;
  query.value = "";
  cursor.value = 0;
  focusSearch();
}

function hide() {
  open.value = false;
}

function focusSearch() {
  void nextTick(() => {
    const find = () =>
      document.querySelector<HTMLInputElement>(".palette-input input");
    const el = find();
    if (el) {
      el.focus();
      return;
    }
    requestAnimationFrame(() => find()?.focus());
  });
}

function go(item: NavItem) {
  hide();
  void router.push(item.path);
}

function onSelect(key: string | number) {
  const item = results.value.find((entry) => entry.path === String(key));
  if (item) go(item);
}

function scrollIntoView() {
  void nextTick(() => {
    const el = listRef.value?.querySelector<HTMLElement>(
      ".gu-menu__link.is-active",
    );
    el?.scrollIntoView({ block: "nearest" });
  });
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown") {
    event.preventDefault();
    cursor.value = Math.min(
      cursor.value + 1,
      Math.max(results.value.length - 1, 0),
    );
    scrollIntoView();
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    cursor.value = Math.max(cursor.value - 1, 0);
    scrollIntoView();
  } else if (event.key === "Enter") {
    event.preventDefault();
    const item = currentItem.value;
    if (item) go(item);
  }
}

function toggleItemFavorite(item: GlassMenuItem) {
  const added = toggleFavorite(String(item.key));
  toast.success(added ? "已收藏" : "已取消收藏");
}

function globalKeydown(event: KeyboardEvent) {
  const meta = event.metaKey || event.ctrlKey;
  if (meta && event.key.toLowerCase() === "k") {
    event.preventDefault();
    if (open.value) hide();
    else show();
  }
}

watch(query, () => {
  cursor.value = 0;
});

watch(results, () => {
  cursor.value = Math.min(cursor.value, Math.max(results.value.length - 1, 0));
});

let dispose: (() => void) | null = null;

onMounted(() => {
  window.addEventListener("keydown", globalKeydown);
  dispose = on("open-palette", show);
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", globalKeydown);
  dispose?.();
});
</script>

<template>
  <GlassDialog v-model="open" title="命令面板" :width="620">
    <div class="palette-search">
      <GlassInput
        v-model="query"
        class="palette-input"
        prefix-icon="ep:search"
        placeholder="搜索功能，例如「打印」「word」「合并」"
        clearable
        @keydown="onKeydown"
      />
    </div>
    <div ref="listRef" class="palette-list">
      <GlassEmpty
        v-if="results.length === 0"
        :description="emptyHint"
        size="small"
      />
      <GlassMenu
        v-else
        class="palette-menu"
        :items="menuItems"
        :model-value="currentPath"
        @select="onSelect"
      >
        <template #item-suffix="{ item }">
          <button
            type="button"
            class="palette-favorite"
            :class="{ 'is-starred': isFavorite(String(item.key)) }"
            :aria-label="isFavorite(String(item.key)) ? '取消收藏' : '收藏'"
            :title="isFavorite(String(item.key)) ? '取消收藏' : '收藏'"
            @click.stop="toggleItemFavorite(item)"
          >
            <AppIcon
              :name="isFavorite(String(item.key)) ? 'StarFilled' : 'Star'"
            />
          </button>
        </template>
      </GlassMenu>
    </div>
    <template #footer>
      <div class="palette-foot">
        <span class="palette-keys"><kbd>↑</kbd><kbd>↓</kbd> 选择</span>
        <span class="palette-keys"><kbd>Enter</kbd> 打开</span>
        <span class="palette-keys"><kbd>⌘K</kbd> 开关面板</span>
      </div>
    </template>
  </GlassDialog>
</template>

<style scoped>
.palette-search {
  display: flex;
  align-items: center;
  margin-bottom: 8px;
}
.palette-search .palette-input {
  display: flex;
  width: 100%;
}
.palette-list {
  max-height: 46vh;
  overflow-y: auto;
}
.palette-list :deep(.gu-menu) {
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
.palette-list :deep(.gu-menu::before),
.palette-list :deep(.gu-menu::after) {
  display: none;
}
.palette-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 16px;
  width: 100%;
  font-size: 11px;
  color: var(--muted);
}
.palette-favorite {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.palette-favorite:hover {
  background: var(--surface-subtle);
  color: var(--text);
}
.palette-favorite.is-starred {
  color: var(--accent);
}
.palette-keys {
  white-space: nowrap;
}
.palette-foot kbd {
  font-family: inherit;
  font-size: 10.5px;
  color: var(--muted);
  background: var(--surface-subtle);
  border: 1px solid var(--border);
  border-radius: var(--radius-xs);
  padding: 2px 6px;
  margin-right: 4px;
}
</style>
