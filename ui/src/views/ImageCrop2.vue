<script setup lang="ts">
import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import FileDropZone from "../components/FileDropZone.vue";
import { useSessionState } from "../utils/sessionState";

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const running = inject<Ref<boolean>>("running")!;
const setStatus =
  inject<(tone: any, title: string, detail: string) => void>("setStatus")!;

const input = useSessionState("imgCrop2.input", "");
const output = useSessionState("imgCrop2.output", "");
const cropType = useSessionState<"rect" | "circle">("imgCrop2.type", "rect");

// 浏览器预览环境下 convertFileSrc 无法加载本地文件，给出提示而不是报错
const isTauri = "__TAURI_INTERNALS__" in window;

const imgRef = ref<HTMLImageElement | null>(null);
const canvasRef = ref<HTMLCanvasElement | null>(null);

const imgSrc = computed(() =>
  input.value && isTauri ? convertFileSrc(input.value) : "",
);

const naturalW = ref(0);
const naturalH = ref(0);
const displayW = ref(0);
const displayH = ref(0);
// 显示像素 -> 原图像素 的换算比例
const scale = computed(() =>
  naturalW.value ? displayW.value / naturalW.value : 1,
);

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

// 当前框选区域（显示像素坐标）
const sel = ref<Rect | null>(null);

const MIN_SIZE = 16; // 最小裁剪尺寸（显示像素）
const HANDLE_HIT = 8; // 手柄命中半径
const HANDLE_HALF = 4; // 手柄绘制半边长

type HandleId = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";
type DragMode = "draw" | "move" | HandleId;

let drag: {
  mode: DragMode;
  startX: number;
  startY: number;
  orig: Rect;
} | null = null;

const HANDLE_CURSORS: Record<string, string> = {
  nw: "nwse-resize",
  se: "nwse-resize",
  ne: "nesw-resize",
  sw: "nesw-resize",
  n: "ns-resize",
  s: "ns-resize",
  e: "ew-resize",
  w: "ew-resize",
};

function clamp(v: number, min: number, max: number) {
  return Math.min(Math.max(v, min), Math.max(min, max));
}

// ---------- 几何计算 ----------

function handlePoints(): { id: HandleId; x: number; y: number }[] {
  const s = sel.value;
  if (!s) return [];
  const { x, y, w, h } = s;
  const corners: { id: HandleId; x: number; y: number }[] = [
    { id: "nw", x, y },
    { id: "ne", x: x + w, y },
    { id: "se", x: x + w, y: y + h },
    { id: "sw", x, y: y + h },
  ];
  // 圆形模式只保留四角手柄，保持 1:1 等比
  if (cropType.value === "circle") return corners;
  return [
    ...corners,
    { id: "n", x: x + w / 2, y },
    { id: "e", x: x + w, y: y + h / 2 },
    { id: "s", x: x + w / 2, y: y + h },
    { id: "w", x, y: y + h / 2 },
  ];
}

function hitHandle(p: { x: number; y: number }): HandleId | null {
  for (const h of handlePoints()) {
    if (
      Math.abs(p.x - h.x) <= HANDLE_HIT &&
      Math.abs(p.y - h.y) <= HANDLE_HIT
    ) {
      return h.id;
    }
  }
  return null;
}

function insideSel(p: { x: number; y: number }): boolean {
  const s = sel.value;
  if (!s) return false;
  if (cropType.value === "circle") {
    const rx = s.w / 2;
    const ry = s.h / 2;
    if (rx <= 0 || ry <= 0) return false;
    const dx = (p.x - (s.x + rx)) / rx;
    const dy = (p.y - (s.y + ry)) / ry;
    return dx * dx + dy * dy <= 1;
  }
  return p.x >= s.x && p.x <= s.x + s.w && p.y >= s.y && p.y <= s.y + s.h;
}

function clampRect(r: Rect): Rect {
  const w = clamp(r.w, 0, displayW.value);
  const h = clamp(r.h, 0, displayH.value);
  return {
    x: clamp(r.x, 0, displayW.value - w),
    y: clamp(r.y, 0, displayH.value - h),
    w,
    h,
  };
}

function clampPoint(p: { x: number; y: number }) {
  return { x: clamp(p.x, 0, displayW.value), y: clamp(p.y, 0, displayH.value) };
}

// 从锚点拖出新框选区域
function drawFrom(
  anchor: { x: number; y: number },
  raw: { x: number; y: number },
): Rect {
  const p = clampPoint(raw);
  if (cropType.value === "circle") {
    // 锁定 1:1，以锚点为角、沿拖动方向扩展
    const dirX = p.x >= anchor.x ? 1 : -1;
    const dirY = p.y >= anchor.y ? 1 : -1;
    const maxX = dirX > 0 ? displayW.value - anchor.x : anchor.x;
    const maxY = dirY > 0 ? displayH.value - anchor.y : anchor.y;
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
  const x1 = clamp(Math.min(anchor.x, p.x), 0, displayW.value);
  const y1 = clamp(Math.min(anchor.y, p.y), 0, displayH.value);
  const x2 = clamp(Math.max(anchor.x, p.x), 0, displayW.value);
  const y2 = clamp(Math.max(anchor.y, p.y), 0, displayH.value);
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}

// 方形：按手柄方向自由调整宽高
function resizeRect(
  mode: HandleId,
  raw: { x: number; y: number },
  orig: Rect,
): Rect {
  const p = clampPoint(raw);
  let x1 = orig.x;
  let y1 = orig.y;
  let x2 = orig.x + orig.w;
  let y2 = orig.y + orig.h;
  if (mode.includes("w")) x1 = clamp(p.x, 0, x2 - MIN_SIZE);
  if (mode.includes("e")) x2 = clamp(p.x, x1 + MIN_SIZE, displayW.value);
  if (mode.includes("n")) y1 = clamp(p.y, 0, y2 - MIN_SIZE);
  if (mode.includes("s")) y2 = clamp(p.y, y1 + MIN_SIZE, displayH.value);
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}

// 圆形：以被拖手柄的对角为锚点，保持 1:1
function resizeCircle(
  mode: HandleId,
  raw: { x: number; y: number },
  orig: Rect,
): Rect {
  const p = clampPoint(raw);
  const anchorX = mode.includes("w") ? orig.x + orig.w : orig.x;
  const anchorY = mode.includes("n") ? orig.y + orig.h : orig.y;
  const dirX = mode.includes("w") ? -1 : 1;
  const dirY = mode.includes("n") ? -1 : 1;
  const maxX = dirX > 0 ? displayW.value - anchorX : anchorX;
  const maxY = dirY > 0 ? displayH.value - anchorY : anchorY;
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

// ---------- 画布绘制 ----------

function draw() {
  const canvas = canvasRef.value;
  if (!canvas || !displayW.value || !displayH.value) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const dpr = window.devicePixelRatio || 1;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, displayW.value, displayH.value);

  const s = sel.value;
  if (!s || s.w <= 0 || s.h <= 0) return;

  // 区域外半透明压暗
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, displayW.value, displayH.value);
  if (cropType.value === "circle") {
    ctx.arc(s.x + s.w / 2, s.y + s.h / 2, s.w / 2, 0, Math.PI * 2);
  } else {
    ctx.rect(s.x, s.y, s.w, s.h);
  }
  ctx.fillStyle = "rgba(0, 0, 0, 0.5)";
  ctx.fill("evenodd");
  ctx.restore();

  // 选区边框
  ctx.beginPath();
  if (cropType.value === "circle") {
    ctx.arc(s.x + s.w / 2, s.y + s.h / 2, s.w / 2, 0, Math.PI * 2);
  } else {
    ctx.rect(s.x, s.y, s.w, s.h);
  }
  ctx.strokeStyle = "#409eff";
  ctx.lineWidth = 1.5;
  ctx.stroke();

  // 手柄
  for (const h of handlePoints()) {
    ctx.beginPath();
    ctx.rect(
      h.x - HANDLE_HALF,
      h.y - HANDLE_HALF,
      HANDLE_HALF * 2,
      HANDLE_HALF * 2,
    );
    ctx.fillStyle = "#ffffff";
    ctx.fill();
    ctx.strokeStyle = "#409eff";
    ctx.lineWidth = 1;
    ctx.stroke();
  }
}

watch([sel, cropType, displayW, displayH], draw, { deep: true });

// ---------- 画布尺寸同步 ----------

function syncCanvas() {
  const canvas = canvasRef.value;
  const img = imgRef.value;
  if (!canvas || !img) return;
  displayW.value = img.clientWidth;
  displayH.value = img.clientHeight;
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(displayW.value * dpr);
  canvas.height = Math.round(displayH.value * dpr);
}

function resetSelection() {
  if (!displayW.value || !displayH.value) {
    sel.value = null;
    return;
  }
  // 默认取中央 60% 区域
  const w = displayW.value * 0.6;
  const h = displayH.value * 0.6;
  const side = Math.min(w, h);
  const r = cropType.value === "circle" ? { w: side, h: side } : { w, h };
  sel.value = clampRect({
    x: (displayW.value - r.w) / 2,
    y: (displayH.value - r.h) / 2,
    ...r,
  });
}

function onImgLoad() {
  const img = imgRef.value;
  if (!img) return;
  naturalW.value = img.naturalWidth;
  naturalH.value = img.naturalHeight;
  syncCanvas();
  resetSelection();
}

function onWindowResize() {
  const img = imgRef.value;
  if (!img || !img.clientWidth) return;
  const oldW = displayW.value;
  const oldH = displayH.value;
  syncCanvas();
  // 窗口尺寸变化时按比例缩放框选区域
  const s = sel.value;
  if (s && oldW && oldH && displayW.value && displayH.value) {
    const rx = displayW.value / oldW;
    const ry = displayH.value / oldH;
    sel.value = { x: s.x * rx, y: s.y * ry, w: s.w * rx, h: s.h * ry };
  }
}

onMounted(() => window.addEventListener("resize", onWindowResize));
onBeforeUnmount(() => window.removeEventListener("resize", onWindowResize));

// 切换形状时保留区域中心
watch(cropType, (t) => {
  const s = sel.value;
  if (!s || !displayW.value || !displayH.value) return;
  if (t === "circle" && s.w !== s.h) {
    const side = Math.min(s.w, s.h, displayW.value, displayH.value);
    const cx = s.x + s.w / 2;
    const cy = s.y + s.h / 2;
    sel.value = clampRect({
      x: cx - side / 2,
      y: cy - side / 2,
      w: side,
      h: side,
    });
  }
});

// ---------- 鼠标交互 ----------

function canvasPos(e: PointerEvent | WheelEvent) {
  const canvas = canvasRef.value;
  if (!canvas) return { x: 0, y: 0 };
  const r = canvas.getBoundingClientRect();
  return { x: e.clientX - r.left, y: e.clientY - r.top };
}

function updateCursor(p: { x: number; y: number }) {
  const canvas = canvasRef.value;
  if (!canvas) return;
  const h = sel.value ? hitHandle(p) : null;
  if (h) canvas.style.cursor = HANDLE_CURSORS[h] || "crosshair";
  else if (insideSel(p)) canvas.style.cursor = "move";
  else canvas.style.cursor = "crosshair";
}

function onPointerDown(e: PointerEvent) {
  if (!displayW.value || running.value) return;
  const canvas = canvasRef.value;
  if (!canvas) return;
  canvas.setPointerCapture(e.pointerId);
  const p = canvasPos(e);
  const s = sel.value;
  const h = s ? hitHandle(p) : null;
  if (s && h) {
    drag = { mode: h, startX: p.x, startY: p.y, orig: { ...s } };
  } else if (s && insideSel(p)) {
    drag = { mode: "move", startX: p.x, startY: p.y, orig: { ...s } };
  } else {
    drag = {
      mode: "draw",
      startX: p.x,
      startY: p.y,
      orig: { x: p.x, y: p.y, w: 0, h: 0 },
    };
    sel.value = { x: p.x, y: p.y, w: 0, h: 0 };
  }
  updateCursor(p);
}

function onPointerMove(e: PointerEvent) {
  const p = canvasPos(e);
  if (!drag) {
    updateCursor(p);
    return;
  }
  if (drag.mode === "draw") {
    sel.value = drawFrom({ x: drag.startX, y: drag.startY }, p);
  } else if (drag.mode === "move") {
    sel.value = clampRect({
      x: drag.orig.x + (p.x - drag.startX),
      y: drag.orig.y + (p.y - drag.startY),
      w: drag.orig.w,
      h: drag.orig.h,
    });
  } else {
    sel.value =
      cropType.value === "circle"
        ? resizeCircle(drag.mode, p, drag.orig)
        : resizeRect(drag.mode, p, drag.orig);
  }
}

function onPointerUp(e: PointerEvent) {
  const canvas = canvasRef.value;
  if (canvas && canvas.hasPointerCapture(e.pointerId)) {
    canvas.releasePointerCapture(e.pointerId);
  }
  // 单击未拖出有效区域时清除框选
  if (drag?.mode === "draw") {
    const s = sel.value;
    if (s && (s.w < 4 || s.h < 4)) sel.value = null;
  }
  drag = null;
  updateCursor(canvasPos(e));
}

function onWheel(e: WheelEvent) {
  const s = sel.value;
  if (!s || running.value) return;
  // 以区域中心为锚点缩放
  const factor = e.deltaY < 0 ? 1.1 : 1 / 1.1;
  let w = clamp(s.w * factor, MIN_SIZE, displayW.value);
  let h = clamp(s.h * factor, MIN_SIZE, displayH.value);
  if (cropType.value === "circle") {
    const side = Math.min(w, h);
    w = side;
    h = side;
  }
  const cx = s.x + s.w / 2;
  const cy = s.y + s.h / 2;
  sel.value = clampRect({ x: cx - w / 2, y: cy - h / 2, w, h });
}

// ---------- 换算与执行 ----------

// 换算回原图像素坐标（已 clamp 在图片范围内）
const naturalRect = computed(() => {
  const s = sel.value;
  if (!s || !naturalW.value || !naturalH.value || s.w <= 0 || s.h <= 0)
    return null;
  const x = clamp(Math.round(s.x / scale.value), 0, naturalW.value - 1);
  const y = clamp(Math.round(s.y / scale.value), 0, naturalH.value - 1);
  const w = clamp(Math.round(s.w / scale.value), 1, naturalW.value - x);
  const h = clamp(Math.round(s.h / scale.value), 1, naturalH.value - y);
  return { x, y, w, h };
});

const naturalRectText = computed(() => {
  const r = naturalRect.value;
  if (!r) return "尚未框选区域";
  return `x: ${r.x}，y: ${r.y}，宽: ${r.w}，高: ${r.h}`;
});

async function onPickFile() {
  try {
    const p = await open({
      multiple: false,
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }],
    });
    if (typeof p === "string") input.value = p;
  } catch (e: any) {
    setStatus("error", "选择文件失败", String(e?.message || e));
  }
}

async function onPickSave() {
  try {
    const p = await save({
      defaultPath: "cropped.png",
      filters: [{ name: "PNG", extensions: ["png"] }],
    });
    if (p) output.value = p;
  } catch (e: any) {
    setStatus("error", "选择保存位置失败", String(e?.message || e));
  }
}

function onDropFiles(files: string[]) {
  const img = files.find((f) => /\.(png|jpg|jpeg)$/i.test(f));
  if (img) input.value = img;
}

function runCrop() {
  const r = naturalRect.value;
  if (!input.value || !output.value || !r) return;
  runCommand("image_crop", {
    input: input.value,
    output: output.value,
    crop_type: cropType.value,
    x: r.x,
    y: r.y,
    w: r.w,
    h: r.h,
  });
}
</script>

<template>
  <div>
    <FileDropZone
      title="导入待裁剪图片"
      hint="拖入一张图片文件，或使用下方按钮选择，然后在画布上框选裁剪区域。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onDropFiles"
    />

    <el-card shadow="never" class="form-card">
      <el-form label-width="80px">
        <el-form-item label="输入图片">
          <el-input v-model="input" placeholder="选择一个图片文件" clearable />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickFile"
          >
            选择文件
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card v-if="imgSrc" shadow="never" class="form-card">
      <template #header>
        裁剪区域（空白处拖拽框选，区域内拖动移动，拖动手柄或滚轮缩放）
      </template>
      <div class="crop-stage">
        <div class="crop-canvas-wrap">
          <img ref="imgRef" :src="imgSrc" draggable="false" @load="onImgLoad" />
          <canvas
            ref="canvasRef"
            @pointerdown="onPointerDown"
            @pointermove="onPointerMove"
            @pointerup="onPointerUp"
            @pointercancel="onPointerUp"
            @wheel.prevent="onWheel"
          />
        </div>
      </div>
    </el-card>

    <el-card v-else-if="input && !isTauri" shadow="never" class="form-card">
      <div class="muted-text">
        浏览器预览环境无法加载本地图片，请在桌面应用中使用交互式裁剪。
      </div>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>参数设置</template>
      <el-form label-width="80px">
        <el-form-item label="裁剪形状">
          <el-radio-group v-model="cropType">
            <el-radio-button value="rect">方形</el-radio-button>
            <el-radio-button value="circle">圆形</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="区域(像素)">
          <span class="muted-text">{{ naturalRectText }}</span>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>输出位置</template>
      <el-form label-width="80px">
        <el-form-item label="输出图片">
          <el-input v-model="output" placeholder="选择保存位置" clearable />
          <el-button
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="onPickSave"
          >
            保存为
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <div class="action-bar">
      <div class="muted-text">
        在画布上框选区域后，确认输出位置即可开始裁剪。
      </div>
      <el-button
        type="primary"
        :loading="running"
        :disabled="!naturalRect || !input || !output"
        @click="runCrop"
      >
        {{ running ? "执行中..." : "开始执行" }}
      </el-button>
    </div>
  </div>
</template>

<style scoped>
.crop-stage {
  display: flex;
  justify-content: center;
}

.crop-canvas-wrap {
  position: relative;
  display: inline-block;
  max-width: 100%;
  line-height: 0;
}

.crop-canvas-wrap img {
  display: block;
  max-width: 100%;
  max-height: 60vh;
  user-select: none;
}

.crop-canvas-wrap canvas {
  position: absolute;
  left: 0;
  top: 0;
  width: 100%;
  height: 100%;
  touch-action: none;
}
</style>
