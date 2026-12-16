import { getCurrentWindow } from "@tauri-apps/api/window";

const DND_LOG = "[dnd]";
const DEV = import.meta.env.DEV;
type DropHandler = (
  paths: string[],
  position?: { x: number; y: number },
) => void;
type HoverHandler = (active: boolean) => void;
type PositionHandler = (x: number, y: number) => void;
type LogFn = (message: string, data?: unknown) => void;

interface Registration {
  label: string;
  drop: DropHandler;
  hover?: HoverHandler;
  position?: PositionHandler;
}

/** 以路由为 key 保存处理器，避免组件卸载顺序造成 handler 串台。 */
const registrations = new Map<string, Registration>();
let currentKey = "";
let logSink: LogFn | null = null;
let listening = false;
let unlisten: (() => void) | null = null;
let seq = 0;

export function setFileDropLogger(fn: LogFn | null) {
  logSink = fn;
}

function isTauri() {
  return "__TAURI_INTERNALS__" in window;
}

function log(message: string, data?: unknown) {
  if (!DEV) return;
  const line = `${DND_LOG} ${message}`;
  if (data === undefined) console.info(line);
  else console.info(line, data);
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

let pendingPosition: {
  handler: PositionHandler;
  x: number;
  y: number;
} | null = null;
let positionFrame = 0;

/** rAF 合并高频 over 坐标回调，每帧最多派发一次。 */
function queuePosition(handler: PositionHandler, x: number, y: number) {
  pendingPosition = { handler, x, y };
  if (positionFrame !== 0) return;
  positionFrame = requestAnimationFrame(() => {
    positionFrame = 0;
    const pending = pendingPosition;
    pendingPosition = null;
    pending?.handler(pending.x, pending.y);
  });
}

function current(): Registration | undefined {
  return registrations.get(currentKey);
}

export async function initFileDrop() {
  log("initFileDrop called", { isTauri: isTauri(), listening });
  if (!isTauri() || listening) return;
  listening = true;
  try {
    unlisten = await getCurrentWindow().onDragDropEvent((event) => {
      const payload = event.payload;
      log(`event: ${payload.type}`, {
        paths: "paths" in payload ? payload.paths : undefined,
        position: "position" in payload ? payload.position : undefined,
        key: currentKey,
      });
      const reg = current();
      if (!reg) {
        log("no handler for current key", { key: currentKey });
        return;
      }
      if (payload.type === "enter") {
        reg.hover?.(true);
      } else if (payload.type === "over") {
        reg.hover?.(true);
        if (reg.position) {
          queuePosition(reg.position, payload.position.x, payload.position.y);
        }
      } else if (payload.type === "drop") {
        // 注意：不要再调用 hover(false)；它会清掉 Compose 的落点状态。
        const paths = (payload.paths || []).filter(Boolean);
        log("dispatch drop", { key: reg.label, paths });
        if (paths.length) {
          try {
            log("calling handler", {
              key: reg.label,
              position: "position" in payload ? payload.position : undefined,
            });
            reg.drop(
              paths,
              "position" in payload
                ? { x: payload.position.x, y: payload.position.y }
                : undefined,
            );
            log("handler returned", { key: reg.label });
          } catch (error) {
            log("handler THREW", { key: reg.label, error: String(error) });
          }
        } else log("drop ignored: empty paths");
      } else if (payload.type === "leave") {
        reg.hover?.(false);
      }
    });
  } catch (error) {
    log("onDragDropEvent registration FAILED", String(error));
    listening = false;
  }
  log("listener registered", { ok: !!unlisten });
}

/** 每个视图用自己的 key 注册；切换路由时调用 setActiveFileDrop(key)。 */
export function registerFileDrop(
  key: string,
  handler: DropHandler,
  onHover?: HoverHandler,
  onPosition?: PositionHandler,
  label = key,
) {
  const n = ++seq;
  log("register", { seq: n, key, label });
  registrations.set(key, {
    label,
    drop: handler,
    hover: onHover,
    position: onPosition,
  });
  if (currentKey === key) log("active handler updated", { key });
  void initFileDrop();
  return () => {
    log("unregister", { seq: n, key, label });
    const reg = registrations.get(key);
    if (reg?.label === label) registrations.delete(key);
  };
}

/** 由路由守卫/视图挂载时调用，决定当前哪个视图接收拖放。 */
export function setActiveFileDrop(key: string) {
  log("setActive", {
    from: currentKey,
    to: key,
    known: registrations.has(key),
  });
  currentKey = key;
}

export function pathsFromDataTransfer(event: DragEvent): string[] {
  return Array.from(event.dataTransfer?.files || [])
    .map((file) => (file as unknown as { path?: string }).path)
    .filter(
      (path): path is string => typeof path === "string" && path.length > 0,
    );
}

export function stopFileDrop() {
  if (positionFrame !== 0) {
    cancelAnimationFrame(positionFrame);
    positionFrame = 0;
  }
  pendingPosition = null;
  unlisten?.();
  unlisten = null;
  registrations.clear();
  currentKey = "";
  listening = false;
}
