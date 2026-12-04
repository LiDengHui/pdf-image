import { computed, ref, watch } from "vue";

const STORAGE_KEY = "dhlr:favorites";
const RECENT_KEY = "dhlr:recent-pages";
const MAX_RECENT = 5;
const MAX_FAVORITES = 6;

function read(): string[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((value): value is string => typeof value === "string");
  } catch {
    return [];
  }
}

export const favorites = ref<string[]>(read());

watch(
  favorites,
  (value) => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(value));
    } catch {
      // 存储不可用时只影响持久化
    }
  },
  { deep: true },
);

export const favoriteCount = computed(() => favorites.value.length);

export function isFavorite(path: string) {
  return favorites.value.includes(path);
}

/** 收藏置顶，已满时挤出最早收藏的一项。 */
export function toggleFavorite(path: string) {
  const index = favorites.value.indexOf(path);
  if (index >= 0) {
    favorites.value = favorites.value.filter((item) => item !== path);
    return false;
  }
  const next = [...favorites.value, path];
  favorites.value = next.slice(-MAX_FAVORITES);
  return true;
}

function readRecent(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed)
      ? parsed.filter((v): v is string => typeof v === "string")
      : [];
  } catch {
    return [];
  }
}

/** 最近用过的功能页面；首页用它做「继续上次」。 */
export const recentPages = ref<string[]>(readRecent());

export function recordRecent(path: string) {
  if (!path || path === "/") return;
  const next = [
    path,
    ...recentPages.value.filter((item) => item !== path),
  ].slice(0, MAX_RECENT);
  recentPages.value = next;
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    // 持久化失败不影响本次会话
  }
}

export function moveFavorite(from: number, to: number) {
  const next = [...favorites.value];
  if (from < 0 || from >= next.length || to < 0 || to >= next.length) return;
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  favorites.value = next;
}
