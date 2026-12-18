export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type HandleId = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";
export type DragMode = "draw" | "move" | HandleId;
export type CropType = "rect" | "square" | "circle";

export function isSquareLocked(cropType: CropType) {
  return cropType !== "rect";
}

export const MIN_SIZE = 16; // 最小裁剪尺寸（显示像素）
export const HANDLE_HIT = 8; // 手柄命中半径
export const HANDLE_HALF = 4; // 手柄绘制半边长

export const HANDLE_CURSORS: Record<string, string> = {
  nw: "nwse-resize",
  se: "nwse-resize",
  ne: "nesw-resize",
  sw: "nesw-resize",
  n: "ns-resize",
  s: "ns-resize",
  e: "ew-resize",
  w: "ew-resize",
};

export function clamp(v: number, min: number, max: number) {
  return Math.min(Math.max(v, min), Math.max(min, max));
}

export function handlePoints(
  s: Rect,
  cropType: CropType,
): { id: HandleId; x: number; y: number }[] {
  const { x, y, w, h } = s;
  const corners: { id: HandleId; x: number; y: number }[] = [
    { id: "nw", x, y },
    { id: "ne", x: x + w, y },
    { id: "se", x: x + w, y: y + h },
    { id: "sw", x, y: y + h },
  ];
  // 正方形/圆形只保留四角手柄，保持 1:1 等比
  if (isSquareLocked(cropType)) return corners;
  return [
    ...corners,
    { id: "n", x: x + w / 2, y },
    { id: "e", x: x + w, y: y + h / 2 },
    { id: "s", x: x + w / 2, y: y + h },
    { id: "w", x, y: y + h / 2 },
  ];
}

export function hitHandle(
  p: { x: number; y: number },
  points: { id: HandleId; x: number; y: number }[],
): HandleId | null {
  for (const h of points) {
    if (
      Math.abs(p.x - h.x) <= HANDLE_HIT &&
      Math.abs(p.y - h.y) <= HANDLE_HIT
    ) {
      return h.id;
    }
  }
  return null;
}

export function insideSel(
  p: { x: number; y: number },
  s: Rect,
  cropType: CropType,
): boolean {
  if (cropType === "circle") {
    const rx = s.w / 2;
    const ry = s.h / 2;
    if (rx <= 0 || ry <= 0) return false;
    const dx = (p.x - (s.x + rx)) / rx;
    const dy = (p.y - (s.y + ry)) / ry;
    return dx * dx + dy * dy <= 1;
  }
  return p.x >= s.x && p.x <= s.x + s.w && p.y >= s.y && p.y <= s.y + s.h;
}

export function clampRect(r: Rect, displayW: number, displayH: number): Rect {
  const w = clamp(r.w, 0, displayW);
  const h = clamp(r.h, 0, displayH);
  return {
    x: clamp(r.x, 0, displayW - w),
    y: clamp(r.y, 0, displayH - h),
    w,
    h,
  };
}

export function clampPoint(
  p: { x: number; y: number },
  displayW: number,
  displayH: number,
) {
  return { x: clamp(p.x, 0, displayW), y: clamp(p.y, 0, displayH) };
}

// 从锚点拖出新框选区域
export function drawFrom(
  anchor: { x: number; y: number },
  raw: { x: number; y: number },
  cropType: CropType,
  displayW: number,
  displayH: number,
): Rect {
  const p = clampPoint(raw, displayW, displayH);
  if (isSquareLocked(cropType)) {
    // 锁定 1:1，以锚点为角、沿拖动方向扩展
    const dirX = p.x >= anchor.x ? 1 : -1;
    const dirY = p.y >= anchor.y ? 1 : -1;
    const maxX = dirX > 0 ? displayW - anchor.x : anchor.x;
    const maxY = dirY > 0 ? displayH - anchor.y : anchor.y;
    const side = clamp(
      Math.max(Math.abs(p.x - anchor.x), Math.abs(p.y - anchor.y)),
      0,
      Math.min(maxX, maxY),
    );
    return {
      x: dirX > 0 ? anchor.x : anchor.x - side,
      y: dirY > 0 ? anchor.y : anchor.y - side,
      w: side,
      h: side,
    };
  }
  const x1 = clamp(Math.min(anchor.x, p.x), 0, displayW);
  const y1 = clamp(Math.min(anchor.y, p.y), 0, displayH);
  const x2 = clamp(Math.max(anchor.x, p.x), 0, displayW);
  const y2 = clamp(Math.max(anchor.y, p.y), 0, displayH);
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}

// 矩形：按手柄方向自由调整宽高
export function resizeRect(
  mode: HandleId,
  raw: { x: number; y: number },
  orig: Rect,
  displayW: number,
  displayH: number,
): Rect {
  const p = clampPoint(raw, displayW, displayH);
  let x1 = orig.x;
  let y1 = orig.y;
  let x2 = orig.x + orig.w;
  let y2 = orig.y + orig.h;
  if (mode.includes("w")) x1 = clamp(p.x, 0, x2 - MIN_SIZE);
  if (mode.includes("e")) x2 = clamp(p.x, x1 + MIN_SIZE, displayW);
  if (mode.includes("n")) y1 = clamp(p.y, 0, y2 - MIN_SIZE);
  if (mode.includes("s")) y2 = clamp(p.y, y1 + MIN_SIZE, displayH);
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}

// 正方形/圆形：以被拖手柄的对角为锚点，保持 1:1
export function resizeSquare(
  mode: HandleId,
  raw: { x: number; y: number },
  orig: Rect,
  displayW: number,
  displayH: number,
): Rect {
  const p = clampPoint(raw, displayW, displayH);
  const anchorX = mode.includes("w") ? orig.x + orig.w : orig.x;
  const anchorY = mode.includes("n") ? orig.y + orig.h : orig.y;
  const dirX = mode.includes("w") ? -1 : 1;
  const dirY = mode.includes("n") ? -1 : 1;
  const maxX = dirX > 0 ? displayW - anchorX : anchorX;
  const maxY = dirY > 0 ? displayH - anchorY : anchorY;
  const side = clamp(
    Math.max(Math.abs(p.x - anchorX), Math.abs(p.y - anchorY)),
    MIN_SIZE,
    Math.min(maxX, maxY),
  );
  return {
    x: dirX > 0 ? anchorX : anchorX - side,
    y: dirY > 0 ? anchorY : anchorY - side,
    w: side,
    h: side,
  };
}
