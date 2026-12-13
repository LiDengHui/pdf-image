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
import { ElMessage } from "element-plus";
import { Search, Star, StarFilled } from "@element-plus/icons-vue";
import { searchNav } from "../utils/nav";
import type { NavItem } from "../utils/nav";
import { favorites, isFavorite, toggleFavorite } from "../utils/favorites";
import { on } from "../utils/bus";

const open = ref(false);
const query = ref("");
const cursor = ref(0);
const inputRef = ref<HTMLInputElement | null>(null);
const listRef = ref<HTMLDivElement | null>(null);
const router = useRouter();

const sectionLabel = (item: NavItem) =>
  (item as any).section as string | undefined;

const results = computed(() => {
  if (!query.value.trim()) {
    const favItems = favorites.value
      .map((path) => searchNav(path).find((item) => item.path === path))
      .filter((item): item is NavItem => !!item);
    return favItems;
  }
  return searchNav(query.value).slice(0, 9);
});

const emptyHint = computed(() =>
  query.value.trim() ? "没有匹配的功能" : "输入功能名，或先在侧栏收藏常用项",
);

function show() {
  open.value = true;
  query.value = "";
  cursor.value = 0;
  void nextTick(() => inputRef.value?.focus());
}

function hide() {
  open.value = false;
}

function go(item: NavItem) {
  hide();
  void router.push(item.path);
}

function onKeydown(event: KeyboardEvent) {
  if (!open.value) return;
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
    const item = results.value[cursor.value];
    if (item) go(item);
  } else if (event.key === "Escape") {
    event.preventDefault();
    hide();
  }
}

function scrollIntoView() {
  void nextTick(() => {
    const el = listRef.value?.querySelector<HTMLElement>(
      ".palette-item.active",
    );
    el?.scrollIntoView({ block: "nearest" });
  });
}

function toggleStar(item: NavItem, event: MouseEvent) {
  event.stopPropagation();
  const added = toggleFavorite(item.path);
  ElMessage.success(added ? "已收藏" : "已取消收藏");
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

watch(open, (value) => {
  if (value) document.body.classList.add("palette-open");
  else document.body.classList.remove("palette-open");
});

let dispose: (() => void) | null = null;

onMounted(() => {
  window.addEventListener("keydown", globalKeydown);
  dispose = on("open-palette", show);
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", globalKeydown);
  dispose?.();
  document.body.classList.remove("palette-open");
});
</script>

<template>
  <teleport to="body">
    <transition name="palette-fade">
      <div v-if="open" class="palette-mask" @click.self="hide">
        <div class="palette" role="dialog" aria-label="命令面板">
          <div class="palette-search">
            <el-icon class="palette-search-icon"><Search /></el-icon>
            <input
              ref="inputRef"
              v-model="query"
              class="palette-input"
              placeholder="搜索功能，例如「打印」「word」「合并」"
              @keydown="onKeydown"
            />
            <kbd class="palette-kbd">Esc</kbd>
          </div>

          <div ref="listRef" class="palette-list">
            <div v-if="results.length === 0" class="palette-empty">
              {{ emptyHint }}
            </div>
            <button
              v-for="(item, index) in results"
              :key="item.path"
              type="button"
              class="palette-item"
              :class="{ active: index === cursor }"
              @mouseenter="cursor = index"
              @click="go(item)"
            >
              <el-icon class="palette-icon"
                ><component :is="item.icon"
              /></el-icon>
              <span class="palette-label">{{ item.label }}</span>
              <span class="palette-section">{{ sectionLabel(item) }}</span>
              <span
                class="palette-star"
                :class="{ on: isFavorite(item.path) }"
                role="button"
                tabindex="0"
                :title="isFavorite(item.path) ? '取消收藏' : '收藏'"
                @click="toggleStar(item, $event)"
                @keydown.enter.prevent="toggleStar(item, $event as any)"
              >
                <el-icon>
                  <StarFilled v-if="isFavorite(item.path)" />
                  <Star v-else />
                </el-icon>
              </span>
            </button>
          </div>

          <div class="palette-foot">
            <span><kbd>↑</kbd><kbd>↓</kbd> 选择</span>
            <span><kbd>Enter</kbd> 打开</span>
            <span><kbd>⌘K</kbd> 开关面板</span>
          </div>
        </div>
      </div>
    </transition>
  </teleport>
</template>

<style scoped>
.palette-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 12vh;
  background: rgba(0, 0, 0, 0.18);
  backdrop-filter: blur(2px);
}
.palette {
  width: min(620px, calc(100vw - 48px));
  max-height: 62vh;
  display: flex;
  flex-direction: column;
  border-radius: var(--radius-xl);
  overflow: hidden;
  background:
    var(--glass-fill) padding-box,
    var(--core-edge) border-box;
  backdrop-filter: saturate(155%) blur(24px);
  -webkit-backdrop-filter: saturate(155%) blur(24px);
  border: 1px solid transparent;
  box-shadow:
    inset 0 1px 0 var(--glass-highlight),
    var(--glass-shadow);
}
.palette-search {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--border);
}
.palette-search-icon {
  color: var(--muted);
  font-size: 16px;
}
.palette-input {
  flex: 1;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  font-size: 15px;
  color: var(--text);
}
.palette-kbd,
.palette-foot kbd {
  font-family: inherit;
  font-size: 10.5px;
  color: var(--muted);
  background: var(--surface-subtle);
  border: 1px solid var(--border);
  border-radius: var(--radius-xs);
  padding: 4px 8px;
}
.palette-list {
  overflow-y: auto;
  padding: 8px;
}
.palette-empty {
  padding: 20px 12px;
  text-align: center;
  font-size: 12.5px;
  color: var(--muted);
}
.palette-item {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 8px 12px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}
.palette-item.active {
  background: var(--accent-soft);
  color: var(--accent);
}
.palette-icon {
  font-size: 15px;
  color: var(--muted);
  flex-shrink: 0;
}
.palette-item.active .palette-icon {
  color: var(--accent);
}
.palette-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.palette-section {
  font-size: 11px;
  color: var(--muted);
}
.palette-star {
  display: inline-flex;
  padding: 4px;
  border-radius: var(--radius-xs);
  color: var(--faint);
  opacity: 0;
  transition:
    opacity 0.12s ease,
    color 0.12s ease;
}
.palette-item.active .palette-star,
.palette-star.on,
.palette-item:hover .palette-star,
.palette-star:focus-visible {
  opacity: 1;
}
.palette-star.on {
  color: #e8a33d;
}
.palette-foot {
  display: flex;
  gap: 16px;
  padding: 8px 16px;
  border-top: 1px solid var(--border);
  font-size: 11px;
  color: var(--muted);
}
.palette-foot kbd {
  margin-right: 4px;
}
.palette-fade-enter-active,
.palette-fade-leave-active {
  transition: opacity 0.14s ease;
}
.palette-fade-enter-from,
.palette-fade-leave-to {
  opacity: 0;
}
@media (prefers-reduced-transparency: reduce) {
  .palette {
    background: var(--gray-50);
    border-color: var(--border);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
  .palette-mask {
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}
</style>
