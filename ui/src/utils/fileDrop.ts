import { getCurrentWindow } from "@tauri-apps/api/window";

type DropHandler = (paths: string[]) => void;
type HoverHandler = (active: boolean) => void;

let activeDropHandler: DropHandler | null = null;
let activeHoverHandler: HoverHandler | null = null;
let activePositionHandler: ((x: number, y: number) => void) | null = null;
let listening = false;
let unlisten: (() => void) | null = null;

function isTauri() {
  return "__TAURI_INTERNALS__" in window;
}

/**
 * 注册 Tauri 窗口级文件拖放。
 *
 * Tauri 2 的 WKWebView / WebView2 不提供 `DataTransfer.files[i].path`，
 * 且会拦截 HTML5 拖放，因此必须用 `getCurrentWindow().onDragDropEvent`
 * 拿真实路径。这里做成单一监听器，避免每个页面各注册一个导致重复触发。
 */
export async function initFileDrop() {
  if (!isTauri() || listening) return;
  listening = true;
  try {
    unlisten = await getCurrentWindow().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter") {
        activeHoverHandler?.(true);
        if ("paths" in payload) {
          // 记录候选文件，drop 时即使 payload 缺 paths 也能用
        }
      } else if (payload.type === "over") {
        activeHoverHandler?.(true);
        activePositionHandler?.(payload.position.x, payload.position.y);
      } else if (payload.type === "drop") {
        activeHoverHandler?.(false);
        const paths = (payload.paths || []).filter(Boolean);
        if (paths.length) activeDropHandler?.(paths);
      } else if (payload.type === "leave") {
        activeHoverHandler?.(false);
      }
    });
  } catch {
    // 浏览器预览 / 不支持拖放的环境：保持按钮入口可用
    listening = false;
  }
}

/** 当前视图注册自己的处理函数；返回注销函数。 */
export function registerFileDrop(
  handler: DropHandler,
  onHover?: HoverHandler,
  onPosition?: (x: number, y: number) => void,
) {
  activeDropHandler = handler;
  activeHoverHandler = onHover ?? null;
  activePositionHandler = onPosition ?? null;
  void initFileDrop();
  return () => {
    if (activeDropHandler === handler) activeDropHandler = null;
    if (activeHoverHandler === onHover) activeHoverHandler = null;
    if (activePositionHandler === onPosition) activePositionHandler = null;
  };
}

/** 兜底：处理从浏览器/其他来源拿到的 DOM drop（仅在有 path 字段时有效）。 */
export function pathsFromDataTransfer(event: DragEvent): string[] {
  return Array.from(event.dataTransfer?.files || [])
    .map((file) => (file as unknown as { path?: string }).path)
    .filter(
      (path): path is string => typeof path === "string" && path.length > 0,
    );
}

export function stopFileDrop() {
  unlisten?.();
  unlisten = null;
  activeDropHandler = null;
  activeHoverHandler = null;
  activePositionHandler = null;
  listening = false;
}
