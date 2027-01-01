import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { toast } from "../utils/feedback";
import { useSessionState } from "../utils/sessionState";
import {
  COLUMNS,
  PREVIEW_MAX_WIDTH,
  THUMB_WIDTH,
  type OrientationRule,
  type PageRule,
  type PageSizeDto,
  type PaperSize,
  type PrintResultDto,
  type RenderedPageDto,
  type ScaleMode,
} from "../utils/pdfPrint";

export function usePdfPrint() {
  const input = useSessionState("pdfPrint.input", "");
  const printer = useSessionState("pdfPrint.printer", "");
  const copies = useSessionState("pdfPrint.copies", "1");
  const paper = useSessionState<PaperSize>("pdfPrint.paper", "auto");
  const scale = useSessionState<ScaleMode>("pdfPrint.scale", "fit");
  const margin = useSessionState("pdfPrint.margin", "0");
  const orientationRules = useSessionState<OrientationRule[]>(
    "pdfPrint.orientationRules",
    [],
  );
  const pageText = ref("");

  const sizes = ref<PageSizeDto[]>([]);
  const loadingDoc = ref(false);
  const selecting = ref(false);
  const printing = ref(false);
  const lastResult = ref<PrintResultDto | null>(null);

  const selected = ref<Set<number>>(new Set());
  const thumbs = ref<Map<number, string>>(new Map());
  const thumbInFlight = new Set<number>();

  const previewPage = ref(1);
  const previewSrc = ref("");
  const previewLoading = ref(false);
  const previewZoom = ref(1);
  const previewBox = ref<HTMLDivElement | null>(null);

  const printers = ref<string[]>([]);
  const gridBox = ref<HTMLDivElement | null>(null);
  const scrollTop = ref(0);
  const viewportHeight = ref(600);
  const containerWidth = ref(900);
  let resizeObserver: ResizeObserver | null = null;
  let thumbTimer: number | null = null;
  let previewTimer: number | null = null;

  const pageCount = computed(() => sizes.value.length);
  const selectedCount = computed(() => selected.value.size);

  const aspectOf = (page: number) => {
    const size = sizes.value[page - 1];
    if (!size || !size.height) return 210 / 297;
    return size.width / size.height;
  };

  const cellWidth = computed(() =>
    Math.max(96, Math.floor((containerWidth.value - 24) / COLUMNS) - 10),
  );
  const rowHeight = computed(() => {
    const first = sizes.value[0];
    const aspect = first && first.width ? first.height / first.width : 1.414;
    return cellWidth.value * aspect + 34;
  });

  const firstVisibleRow = computed(() =>
    Math.max(0, Math.floor(scrollTop.value / rowHeight.value) - 1),
  );
  const visibleRows = computed(
    () => Math.ceil(viewportHeight.value / rowHeight.value) + 3,
  );
  const visibleStart = computed(() => firstVisibleRow.value * COLUMNS + 1);
  const visibleEnd = computed(() =>
    Math.min(
      pageCount.value,
      (firstVisibleRow.value + visibleRows.value) * COLUMNS,
    ),
  );
  const visiblePages = computed(() => {
    const start = visibleStart.value;
    const end = visibleEnd.value;
    const pages: number[] = [];
    for (let page = start; page <= end; page += 1) pages.push(page);
    return pages;
  });
  const gridHeight = computed(() => {
    const rows = Math.ceil(pageCount.value / COLUMNS);
    return rows * rowHeight.value;
  });

  const selectedText = computed(() => {
    if (selected.value.size === 0) return "";
    if (selected.value.size === pageCount.value) return "全部";
    const pages = Array.from(selected.value).sort((a, b) => a - b);
    const parts: string[] = [];
    let start = pages[0];
    let prev = pages[0];
    const push = (from: number, to: number) =>
      parts.push(from === to ? `${from}` : `${from}-${to}`);
    for (const page of pages.slice(1)) {
      if (page === prev + 1) {
        prev = page;
        continue;
      }
      push(start, prev);
      start = page;
      prev = page;
    }
    push(start, prev);
    return parts.join(",");
  });

  watch(selectedText, (text) => {
    if (!selecting.value) pageText.value = text;
  });

  async function pickFile() {
    const paths = await invoke<string[]>("select_files", { filter: "pdf" });
    if (paths?.length) await openFile(paths[0]);
  }

  async function openFile(path: string) {
    if (!path) return;
    const changed = input.value !== path;
    input.value = path;
    loadingDoc.value = true;
    selected.value = new Set();
    thumbs.value = new Map();
    thumbInFlight.clear();
    previewSrc.value = "";
    pageText.value = "";
    if (changed) orientationRules.value = [];
    lastResult.value = null;
    try {
      sizes.value = await invoke<PageSizeDto[]>("pdf_print_page_sizes", {
        input: path,
      });
      previewPage.value = 1;
      if (sizes.value.length > 0) await ensurePreview(1);
    } catch (error) {
      toast.error(String(error));
      sizes.value = [];
    } finally {
      loadingDoc.value = false;
    }
  }

  async function loadPrinters() {
    try {
      printers.value = await invoke<string[]>("pdf_print_list_printers");
    } catch {
      printers.value = [];
    }
  }

  async function ensureThumb(page: number) {
    if (thumbs.value.has(page) || thumbInFlight.has(page)) return;
    thumbInFlight.add(page);
    try {
      const rendered = await invoke<RenderedPageDto>("pdf_print_render_page", {
        input: input.value,
        page,
        width: THUMB_WIDTH,
        quality: "thumb",
      });
      const next = new Map(thumbs.value);
      next.set(page, convertFileSrc(rendered.path));
      thumbs.value = next;
    } catch {
      // 单页失败不阻塞其他页
    } finally {
      thumbInFlight.delete(page);
    }
  }

  function scheduleThumbs() {
    if (thumbTimer != null) window.clearTimeout(thumbTimer);
    thumbTimer = window.setTimeout(() => {
      for (const page of visiblePages.value) void ensureThumb(page);
    }, 80);
  }

  watch([visiblePages], scheduleThumbs, { immediate: true });

  async function ensurePreview(page: number) {
    if (!input.value || page < 1 || page > pageCount.value) return;
    previewPage.value = page;
    previewLoading.value = true;
    const box = previewBox.value;
    const targetWidth = Math.min(
      PREVIEW_MAX_WIDTH,
      Math.max(
        600,
        Math.round(
          (box?.clientWidth || 900) *
            window.devicePixelRatio *
            previewZoom.value,
        ),
      ),
    );
    try {
      const rendered = await invoke<RenderedPageDto>("pdf_print_render_page", {
        input: input.value,
        page,
        width: targetWidth,
        quality: "preview",
      });
      if (previewPage.value === page)
        previewSrc.value = convertFileSrc(rendered.path);
      void prefetchNeighbors(page);
    } catch (error) {
      toast.error(String(error));
    } finally {
      previewLoading.value = false;
    }
  }

  async function prefetchNeighbors(page: number) {
    const box = previewBox.value;
    const width = Math.min(
      PREVIEW_MAX_WIDTH,
      Math.max(
        600,
        Math.round((box?.clientWidth || 900) * window.devicePixelRatio),
      ),
    );
    for (const neighbor of [page - 1, page + 1]) {
      if (neighbor < 1 || neighbor > pageCount.value) continue;
      invoke("pdf_print_render_page", {
        input: input.value,
        page: neighbor,
        width,
        quality: "preview",
      }).catch(() => undefined);
    }
  }

  function togglePage(page: number, shift: boolean) {
    const next = new Set(selected.value);
    if (shift && next.size > 0) {
      const anchor = previewPage.value;
      const [low, high] = anchor <= page ? [anchor, page] : [page, anchor];
      for (let i = low; i <= high; i += 1) next.add(i);
    } else if (next.has(page)) {
      next.delete(page);
    } else {
      next.add(page);
    }
    selected.value = next;
  }

  function selectAll() {
    selected.value = new Set(
      Array.from({ length: pageCount.value }, (_, i) => i + 1),
    );
  }

  function clearSelection() {
    selected.value = new Set();
  }

  function selectParity(odd: boolean) {
    const next = new Set<number>();
    for (let page = 1; page <= pageCount.value; page += 1) {
      if (page % 2 === (odd ? 1 : 0)) next.add(page);
    }
    selected.value = next;
  }

  function applyPageText() {
    if (!pageText.value.trim()) {
      selected.value = new Set();
      return;
    }
    const next = new Set<number>();
    for (const token of pageText.value.split(",")) {
      const part = token.trim();
      if (!part) continue;
      const [from, to] = part.split("-");
      const start = Number(from);
      const end = to === undefined ? start : Number(to);
      if (!Number.isFinite(start) || !Number.isFinite(end)) continue;
      const [low, high] = start <= end ? [start, end] : [end, start];
      for (
        let page = Math.max(1, low);
        page <= Math.min(pageCount.value, high);
        page += 1
      ) {
        next.add(page);
      }
    }
    selected.value = next;
  }

  function onScroll(event: Event) {
    const el = event.target as HTMLElement;
    scrollTop.value = el.scrollTop;
    viewportHeight.value = el.clientHeight;
    scheduleThumbs();
  }

  function goPreview(delta: number) {
    const next = previewPage.value + delta;
    if (next < 1 || next > pageCount.value) return;
    void ensurePreview(next);
  }

  function zoom(delta: number) {
    previewZoom.value = Math.min(
      3,
      Math.max(1, Number((previewZoom.value + delta).toFixed(2))),
    );
    if (previewTimer != null) window.clearTimeout(previewTimer);
    previewTimer = window.setTimeout(
      () => void ensurePreview(previewPage.value),
      200,
    );
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      goPreview(-1);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      goPreview(1);
    } else if (
      (event.metaKey || event.ctrlKey) &&
      event.key.toLowerCase() === "a"
    ) {
      event.preventDefault();
      selectAll();
    }
  }

  function selectorMatchesPage(expression: string, page: number): boolean {
    const text = expression.trim().toLowerCase();
    if (!text || text === "all") return true;
    if (text === "odd") return page % 2 === 1;
    if (text === "even") return page % 2 === 0;
    for (const token of text.split(",")) {
      const part = token.trim();
      if (!part) continue;
      const [from, to] = part.split("-");
      const start = Number(from);
      const end = to === undefined ? start : Number(to);
      if (!Number.isFinite(start) || !Number.isFinite(end)) continue;
      const [low, high] = start <= end ? [start, end] : [end, start];
      if (page >= low && page <= high) return true;
    }
    return false;
  }

  function orientationForPage(page: number): "portrait" | "landscape" | null {
    for (
      let index = orientationRules.value.length - 1;
      index >= 0;
      index -= 1
    ) {
      const rule = orientationRules.value[index];
      if (selectorMatchesPage(rule.pages, page)) return rule.orientation;
    }
    return null;
  }

  function pageBadge(page: number): string {
    const orientation = orientationForPage(page);
    if (orientation === "landscape") return "横";
    if (orientation === "portrait") return "竖";
    return "";
  }

  function setSelectedOrientation(orientation: "portrait" | "landscape") {
    if (selected.value.size === 0) {
      toast.warning("请先选择要设置的页面");
      return;
    }
    const pages = selectedText.value;
    const next = orientationRules.value.filter((rule) => rule.pages !== pages);
    next.push({ pages, orientation });
    orientationRules.value = next;
  }

  function removeOrientationRule(index: number) {
    orientationRules.value = orientationRules.value.filter(
      (_, ruleIndex) => ruleIndex !== index,
    );
  }

  function clearOrientationRules() {
    orientationRules.value = [];
  }

  async function printSelected() {
    if (selected.value.size === 0) {
      toast.warning("请先选择要打印的页码");
      return;
    }
    const marginValue = Number(margin.value);
    if (!Number.isFinite(marginValue) || marginValue < 0) {
      toast.warning("页边距需要是非负数");
      return;
    }
    printing.value = true;
    lastResult.value = null;
    try {
      const defaultRule: PageRule = {
        pages: "all",
        orientation: "auto",
        paper: paper.value,
        scale: scale.value,
        margin_mm: marginValue,
      };
      const rules: PageRule[] = orientationRules.value.map((rule) => ({
        ...defaultRule,
        pages: rule.pages,
        orientation: rule.orientation,
      }));
      const result = await invoke<PrintResultDto>("pdf_print", {
        payload: {
          input: input.value,
          pages: selectedText.value,
          printer: printer.value || null,
          copies: Number(copies.value) || 1,
          rules,
          default_rule: defaultRule,
        },
      });
      lastResult.value = result;
      if (result.silent) {
        toast.success(`已发送 ${result.printed_pages} 页到打印机`);
      } else {
        toast.info(result.hint || "已打开系统打印窗口");
      }
    } catch (error) {
      toast.error(String(error));
    } finally {
      printing.value = false;
    }
  }

  function onDrop(files: string[]) {
    const pdf = files.find((file) => file.toLowerCase().endsWith(".pdf"));
    if (pdf) void openFile(pdf);
  }

  onMounted(async () => {
    window.addEventListener("keydown", onKeydown);
    await loadPrinters();
    if (input.value) await openFile(input.value);
    await nextTick();
    const box = gridBox.value;
    if (box) {
      containerWidth.value = box.clientWidth;
      viewportHeight.value = box.clientHeight;
      resizeObserver = new ResizeObserver(() => {
        containerWidth.value = box.clientWidth;
        viewportHeight.value = box.clientHeight;
      });
      resizeObserver.observe(box);
    }
  });

  onBeforeUnmount(() => {
    window.removeEventListener("keydown", onKeydown);
    resizeObserver?.disconnect();
    if (thumbTimer != null) window.clearTimeout(thumbTimer);
    if (previewTimer != null) window.clearTimeout(previewTimer);
  });

  return {
    applyPageText,
    aspectOf,
    cellWidth,
    clearOrientationRules,
    clearSelection,
    COLUMNS,
    containerWidth,
    copies,
    ensurePreview,
    ensureThumb,
    firstVisibleRow,
    goPreview,
    gridBox,
    gridHeight,
    input,
    lastResult,
    loadingDoc,
    onDrop,
    onScroll,
    openFile,
    orientationRules,
    pageBadge,
    pageCount,
    pageText,
    paper,
    pickFile,
    previewBox,
    previewLoading,
    previewPage,
    previewSrc,
    previewZoom,
    printer,
    printers,
    printing,
    printSelected,
    removeOrientationRule,
    rowHeight,
    scrollTop,
    selectAll,
    selected,
    selectedCount,
    selectedText,
    selecting,
    selectParity,
    setSelectedOrientation,
    scale,
    margin,
    sizes,
    thumbs,
    thumbInFlight,
    togglePage,
    viewportHeight,
    visibleEnd,
    visiblePages,
    visibleRows,
    visibleStart,
    zoom,
  };
}
