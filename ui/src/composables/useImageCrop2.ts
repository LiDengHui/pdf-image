import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Ref } from "vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useSessionState } from "../utils/sessionState";
import { derivedOutputPath } from "../utils/paths";
import {
  HANDLE_CURSORS,
  HANDLE_HALF,
  MIN_SIZE,
  clamp,
  clampRect,
  drawFrom,
  handlePoints,
  hitHandle,
  insideSel,
  isSquareLocked,
  resizeRect,
  resizeSquare,
  type CropType,
  type DragMode,
  type Rect,
} from "../utils/imageCrop2";

export function useImageCrop2() {
  const runCommand =
    inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
  const running = inject<Ref<boolean>>("running")!;
  const setStatus =
    inject<(tone: any, title: string, detail: string) => void>("setStatus")!;

  const input = useSessionState("imgCrop2.input", "");
  const output = useSessionState("imgCrop2.output", "");
  const cropType = useSessionState<CropType>("imgCrop2.type", "square");
  async function applyPastedOutput(value: string) {
    const suggestion = await invoke<string | null>("default_crop_output", {
      input: value,
    }).catch(() => null);
    if (suggestion && input.value === value) output.value = suggestion;
  }

  if (input.value && !output.value) {
    output.value = derivedOutputPath(input.value);
    void applyPastedOutput(input.value);
  }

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

  // 当前框选区域（显示像素坐标）
  const sel = ref<Rect | null>(null);

  let drag: {
    mode: DragMode;
    startX: number;
    startY: number;
    orig: Rect;
  } | null = null;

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
    for (const h of handlePoints(s, cropType.value)) {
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
    const r = isSquareLocked(cropType.value) ? { w: side, h: side } : { w, h };
    sel.value = clampRect(
      {
        x: (displayW.value - r.w) / 2,
        y: (displayH.value - r.h) / 2,
        ...r,
      },
      displayW.value,
      displayH.value,
    );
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

  // 切换形状时保留区域中心；正方形与圆形锁定 1:1
  watch(cropType, (t) => {
    const s = sel.value;
    if (!s || !displayW.value || !displayH.value) return;
    if (isSquareLocked(t) && s.w !== s.h) {
      const side = Math.min(s.w, s.h, displayW.value, displayH.value);
      const cx = s.x + s.w / 2;
      const cy = s.y + s.h / 2;
      sel.value = clampRect(
        { x: cx - side / 2, y: cy - side / 2, w: side, h: side },
        displayW.value,
        displayH.value,
      );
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
    const s = sel.value;
    const h = s ? hitHandle(p, handlePoints(s, cropType.value)) : null;
    if (h) canvas.style.cursor = HANDLE_CURSORS[h] || "crosshair";
    else if (s && insideSel(p, s, cropType.value)) canvas.style.cursor = "move";
    else canvas.style.cursor = "crosshair";
  }

  function onPointerDown(e: PointerEvent) {
    if (!displayW.value || running.value) return;
    const canvas = canvasRef.value;
    if (!canvas) return;
    canvas.setPointerCapture(e.pointerId);
    const p = canvasPos(e);
    const s = sel.value;
    const h = s ? hitHandle(p, handlePoints(s, cropType.value)) : null;
    if (s && h) {
      drag = { mode: h, startX: p.x, startY: p.y, orig: { ...s } };
    } else if (s && insideSel(p, s, cropType.value)) {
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
      sel.value = drawFrom(
        { x: drag.startX, y: drag.startY },
        p,
        cropType.value,
        displayW.value,
        displayH.value,
      );
    } else if (drag.mode === "move") {
      sel.value = clampRect(
        {
          x: drag.orig.x + (p.x - drag.startX),
          y: drag.orig.y + (p.y - drag.startY),
          w: drag.orig.w,
          h: drag.orig.h,
        },
        displayW.value,
        displayH.value,
      );
    } else {
      sel.value = isSquareLocked(cropType.value)
        ? resizeSquare(drag.mode, p, drag.orig, displayW.value, displayH.value)
        : resizeRect(drag.mode, p, drag.orig, displayW.value, displayH.value);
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
    if (isSquareLocked(cropType.value)) {
      const side = Math.min(w, h);
      w = side;
      h = side;
    }
    const cx = s.x + s.w / 2;
    const cy = s.y + s.h / 2;
    sel.value = clampRect(
      { x: cx - w / 2, y: cy - h / 2, w, h },
      displayW.value,
      displayH.value,
    );
  }

  // ---------- 换算与执行 ----------

  // 换算回原图像素坐标（已 clamp 在图片范围内）
  const naturalRect = computed(() => {
    const s = sel.value;
    if (!s || !naturalW.value || !naturalH.value || s.w <= 0 || s.h <= 0)
      return null;
    const x = clamp(Math.round(s.x / scale.value), 0, naturalW.value - 1);
    const y = clamp(Math.round(s.y / scale.value), 0, naturalH.value - 1);
    let w = clamp(Math.round(s.w / scale.value), 1, naturalW.value - x);
    let h = clamp(Math.round(s.h / scale.value), 1, naturalH.value - y);
    if (isSquareLocked(cropType.value)) {
      const side = Math.min(w, h);
      w = side;
      h = side;
    }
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
    if (img) {
      input.value = img;
    } else if (files.length) {
      setStatus("warning", "未识别到图片", "请粘贴或拖入 PNG、JPG 图片。");
    }
  }

  watch(input, (value) => {
    output.value = value ? derivedOutputPath(value) : "";
    if (value) void applyPastedOutput(value);
  });

  function runCrop() {
    const r = naturalRect.value;
    if (!input.value || !r) return;
    const out = output.value.trim() || derivedOutputPath(input.value);
    output.value = out;
    runCommand("image_crop", {
      input: input.value,
      output: out,
      crop_type: cropType.value === "circle" ? "circle" : "rect",
      x: r.x,
      y: r.y,
      w: r.w,
      h: r.h,
    });
  }

  return {
    input,
    running,
    output,
    cropType,
    isTauri,
    imgRef,
    canvasRef,
    imgSrc,
    naturalW,
    naturalH,
    displayW,
    displayH,
    scale,
    sel,
    naturalRect,
    naturalRectText,
    onImgLoad,
    onWindowResize,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onWheel,
    onPickFile,
    onPickSave,
    onDropFiles,
    runCrop,
  };
}
