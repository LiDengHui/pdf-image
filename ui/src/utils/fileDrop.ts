import { getCurrentWindow } from "@tauri-apps/api/window";

const DND_LOG = "[dnd]";
type LogFn = (message: string, data?: unknown) => void;
let logSink: LogFn | null = null;

/** 让业务页把拖放日志接到自己的状态区，便于定位。 */
export function setFileDropLogger(fn: LogFn | null) {
  logSink = fn;
}

function log(message: string, data?: unknown) {
  const line = `${DND_LOG} ${message}`;
  if (data === undefined) console.info(line);
  else console.info(line, data);
  // 转发到 Rust：Tauri 的 WebKit console 不会进入应用 stdout，
  // 用一条轻量命令把事件写进进程日志，便于从外部排查。
  if (isTauri()) {
    void import("@tauri-apps/api/core")
      .then(({ invoke }) => invoke("dnd_log", { message, data }))
      .catch(() => undefined);
  }
  try {
    logSink?.(message, data);
  } catch {
    // 日志失败不影响拖放
  }
}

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
  log("initFileDrop called", {
    isTauri: isTauri(),
    listening,
    hasHandler: !!activeDropHandler,
  });
  if (!isTauri() || listening) return;
  listening = true;
  try {
    unlisten = await getCurrentWindow().onDragDropEvent((event) => {
      const payload = event.payload;
      log(`event: ${payload.type}`, {
        paths: "paths" in payload ? payload.paths : undefined,
        position: "position" in payload ? payload.position : undefined,
      });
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
        log("drop paths", {
          paths,
          hasHandler: !!activeDropHandler,
        });
        if (paths.length) activeDropHandler?.(paths);
        else log("drop ignored: empty paths");
      } else if (payload.type === "leave") {
        activeHoverHandler?.(false);
      }
    });
  } catch (error) {
    log("onDragDropEvent registration FAILED", String(error));
    listening = false;
  }
  log("listener registered", { ok: !!unlisten });
}

/** 当前视图注册自己的处理函数；返回注销函数。 */
let registrationSeq = 0;
export function registerFileDrop(
  handler: DropHandler,
  onHover?: HoverHandler,
  onPosition?: (x: number, y: number) => void,
  label = "unnamed",
) {
  const seq = ++registrationSeq;
  log("register", { seq, label });
  activeDropHandler = handler;
  activeHoverHandler = onHover ?? null;
  activePositionHandler = onPosition ?? null;
  void initFileDrop();
  return () => {
    log("unregister", {
      seq,
      label,
      stillCurrent: activeDropHandler === handler,
    });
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
