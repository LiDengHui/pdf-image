import { getCurrentScope, onScopeDispose, ref, watch } from "vue";
import type { Ref } from "vue";

/**
 * 与 Web Storage 绑定的响应式状态。
 * 初始化时优先读取缓存值，之后每次变更自动写回，
 * 切换页面时输入内容不丢失。
 * 默认使用 sessionStorage（同一会话内有效）；传 { storage: "local" }
 * 则使用 localStorage，关闭并重开程序后仍然保留。
 */
export function useSessionState<T>(
  key: string,
  initial: T,
  options?: { storage?: "session" | "local" },
): Ref<T> {
  const store = options?.storage === "local" ? localStorage : sessionStorage;
  const storageKey = `dhlr:${key}`;
  let value = initial;
  try {
    const saved = store.getItem(storageKey);
    if (saved != null) {
      value = JSON.parse(saved) as T;
    }
  } catch {
    // 缓存损坏或不可用时回落到默认值
  }
  const state = ref(value) as Ref<T>;

  const write = (v: T) => {
    try {
      store.setItem(storageKey, JSON.stringify(v));
    } catch {
      // 存储满或被禁用时静默忽略
    }
  };

  // 写入按 200ms 尾部防抖合并；页面隐藏/关闭前同步落盘，避免丢最后一次输入。
  let pending: T | undefined;
  let hasPending = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const flush = () => {
    if (timer !== undefined) {
      clearTimeout(timer);
      timer = undefined;
    }
    if (!hasPending) return;
    hasPending = false;
    const latest = pending as T;
    pending = undefined;
    write(latest);
  };

  watch(
    state,
    (v) => {
      pending = v;
      hasPending = true;
      if (timer !== undefined) clearTimeout(timer);
      timer = setTimeout(flush, 200);
    },
    { deep: true },
  );

  window.addEventListener("pagehide", flush);
  if (getCurrentScope()) {
    onScopeDispose(() => {
      flush();
      window.removeEventListener("pagehide", flush);
    });
  }

  return state;
}
