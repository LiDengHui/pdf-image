import {
  ref,
  reactive,
  computed,
  watch,
  onMounted,
  onBeforeUnmount,
  nextTick,
} from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  KINDS,
  PASTE_SAMPLE,
  describeRange,
  kindLabel,
  makeIdFactory,
  minutesOf,
  round2,
  slotKey,
  todayStr,
  yearOf,
  type Kind,
  type LeaveConfig,
  type ParsedLeave,
  type Unit,
} from "../utils/leave";

export function useLeave() {
  const cfg = reactive<LeaveConfig>({
    hours_per_day: 8,
    quotas: [],
    records: [],
  });
  const year = ref(new Date().getFullYear());
  const quotaUnit = ref<Unit>("day");
  const loaded = ref(false);
  const saving = ref(false);

  // 首次加载完成前不自动保存：避免打开页面就写盘，也避免加载失败时用默认值覆盖已有数据
  let hydrated = false;
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  const newId = makeIdFactory();

  /** 每天折算小时数（配置异常时回落到 8，保证换算不会除以 0） */
  const hoursPerDay = computed(() =>
    Number.isFinite(cfg.hours_per_day) && cfg.hours_per_day > 0
      ? cfg.hours_per_day
      : 8,
  );

  /** 小时 -> 当前单位的展示值 */
  function toUnit(hours: number, unit: Unit) {
    return round2(unit === "day" ? hours / hoursPerDay.value : hours);
  }

  /** 当前单位的输入值 -> 小时 */
  function toHours(value: number, unit: Unit) {
    const v = Number.isFinite(value) ? value : 0;
    return round2(unit === "day" ? v * hoursPerDay.value : v);
  }

  /** 展示用：同时给出小时与天数 */
  function describeHours(hours: number) {
    return `${round2(hours)} 小时（${round2(hours / hoursPerDay.value)} 天）`;
  }

  /** 写入一条请假：时间段已存在则覆盖原记录，否则新增 */
  function upsertRecord(
    incoming: Omit<ParsedLeave, "id"> & { note: string },
  ): "added" | "replaced" {
    const key = slotKey(incoming);
    if (key) {
      const existing = cfg.records.find((r) => slotKey(r) === key);
      if (existing) {
        existing.kind = incoming.kind;
        existing.hours = incoming.hours;
        existing.start = incoming.start ?? null;
        existing.end = incoming.end ?? null;
        // 覆盖时以新记录为准（粘贴导入不带备注，会把示例备注替换掉）
        existing.note = incoming.note;
        return "replaced";
      }
    }
    cfg.records.push({ ...incoming, id: newId() });
    return "added";
  }

  // ---------- 额度 ----------

  /** 额度输入框的展示值（跟随单位换算） */
  const quotaInput = reactive<Record<Kind, number>>({
    annual: 0,
    parental: 0,
    sick: 0,
    personal: 0,
    bereavement: 0,
  });

  function quotaHours(kind: Kind, y: number = year.value) {
    return cfg.quotas.find((q) => q.year === y && q.kind === kind)?.hours ?? 0;
  }

  function syncQuotaInputs() {
    for (const k of KINDS) {
      quotaInput[k.key] = toUnit(quotaHours(k.key), quotaUnit.value);
    }
  }

  function onQuotaChange(kind: Kind) {
    const hours = toHours(quotaInput[kind], quotaUnit.value);
    const existing = cfg.quotas.find(
      (q) => q.year === year.value && q.kind === kind,
    );
    if (existing) {
      existing.hours = hours;
    } else {
      cfg.quotas.push({ year: year.value, kind, hours });
    }
  }

  function resetYearQuotas() {
    cfg.quotas = cfg.quotas.filter((q) => q.year !== year.value);
    syncQuotaInputs();
    void saveNow();
    ElMessage.success(`已清空 ${year.value} 年的额度设置`);
  }

  // ---------- 统计 ----------

  const usedHours = (kind: Kind) =>
    round2(
      cfg.records
        .filter((r) => r.kind === kind && yearOf(r.date) === year.value)
        .reduce((sum, r) => sum + r.hours, 0),
    );

  const remainingHours = (kind: Kind) =>
    round2(quotaHours(kind) - usedHours(kind));

  const yearRecords = computed(() =>
    cfg.records
      .filter((r) => yearOf(r.date) === year.value)
      .slice()
      .sort((a, b) =>
        a.date === b.date ? b.id.localeCompare(a.id) : a.date < b.date ? 1 : -1,
      ),
  );

  const yearUsedTotal = computed(() =>
    round2(yearRecords.value.reduce((s, r) => s + r.hours, 0)),
  );

  const yearOptions = computed(() => {
    const set = new Set<number>([new Date().getFullYear(), year.value]);
    for (const q of cfg.quotas) set.add(q.year);
    for (const r of cfg.records) {
      const y = yearOf(r.date);
      if (Number.isFinite(y)) set.add(y);
    }
    return [...set].sort((a, b) => b - a);
  });

  function usedPercent(kind: Kind) {
    const quota = quotaHours(kind);
    const used = usedHours(kind);
    if (quota <= 0) return used > 0 ? 100 : 0;
    return Math.min(100, Math.round((used / quota) * 100));
  }

  function progressStatus(
    kind: Kind,
  ): "success" | "warning" | "exception" | undefined {
    const remaining = remainingHours(kind);
    if (remaining < 0) return "exception";
    if (remaining === 0 && quotaHours(kind) > 0) return "warning";
    return undefined;
  }

  // ---------- 请假登记 ----------

  const form = reactive({
    kind: "annual" as Kind,
    date: todayStr(),
    start: null as string | null,
    end: null as string | null,
    duration: 2,
    unit: "hour" as Unit,
    note: "",
  });

  /** 手动填写时段时，提示开始/结束的跨度，便于核对时长 */
  const formSpan = computed(() => {
    const start = minutesOf(form.start);
    const end = minutesOf(form.end);
    if (start === null || end === null) return null;
    const diff = end >= start ? end - start : end + 1440 - start;
    return round2(diff / 60);
  });

  function addRecord() {
    if (!form.date) {
      ElMessage.warning("请选择请假日期");
      return;
    }
    const value = Number(form.duration);
    if (!Number.isFinite(value) || value <= 0) {
      ElMessage.warning("请假时长必须大于 0");
      return;
    }
    const hours = toHours(value, form.unit);
    if (hours <= 0) {
      ElMessage.warning("请假时长太小，换算后不足 0.01 小时");
      return;
    }
    const result = upsertRecord({
      kind: form.kind,
      date: form.date,
      start: form.start || null,
      end: form.end || null,
      hours,
      note: form.note.trim(),
    });
    // 登记到其它年度时跟随切换，保证新记录可见
    year.value = yearOf(form.date);
    form.note = "";
    void saveNow();
    ElMessage.success(
      result === "replaced"
        ? `该时间段已有请假，已覆盖为 ${kindLabel(form.kind)} ${describeHours(hours)}`
        : `已登记 ${kindLabel(form.kind)} ${describeHours(hours)}`,
    );
  }

  function removeRecord(id: string) {
    const index = cfg.records.findIndex((r) => r.id === id);
    if (index >= 0) {
      const [removed] = cfg.records.splice(index, 1);
      void saveNow();
      ElMessage.success(
        `已删除 ${removed.date} 的${kindLabel(removed.kind)}记录`,
      );
    }
  }

  // ---------- 粘贴导入 ----------

  const pasteText = ref("");
  const parsing = ref(false);
  const parsed = ref<ParsedLeave[]>([]);

  async function doParse() {
    if (!pasteText.value.trim()) {
      ElMessage.warning("请先粘贴请假数据");
      return;
    }
    parsing.value = true;
    try {
      parsed.value = await invoke<ParsedLeave[]>("leave_parse_records", {
        text: pasteText.value,
        // Tauri v2 的命令参数默认按 camelCase 匹配（Rust 侧 hours_per_day）
        hoursPerDay: hoursPerDay.value,
      });
      ElMessage.success(
        `解析到 ${parsed.value.length} 条记录，确认无误后点击「确认导入」`,
      );
    } catch (e: any) {
      parsed.value = [];
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      parsing.value = false;
    }
  }

  /** 预览每行的处理方式：同一日期 + 时间段已存在则显示「覆盖」 */
  const parsedActions = computed(() => {
    const seen = new Set<string>();
    for (const record of cfg.records) {
      const key = slotKey(record);
      if (key) seen.add(key);
    }
    return parsed.value.map((item) => {
      const key = slotKey(item);
      if (key && seen.has(key)) return "覆盖";
      if (key) seen.add(key);
      return "新增";
    });
  });

  function confirmImport() {
    if (parsed.value.length === 0) return;
    let added = 0;
    let replaced = 0;
    for (const item of parsed.value) {
      if (upsertRecord({ ...item, note: "" }) === "replaced") replaced += 1;
      else added += 1;
    }
    year.value = yearOf(parsed.value[parsed.value.length - 1].date);
    parsed.value = [];
    pasteText.value = "";
    void saveNow();
    ElMessage.success(
      `已导入 ${added + replaced} 条：新增 ${added} 条，覆盖 ${replaced} 条`,
    );
  }

  function clearPaste() {
    pasteText.value = "";
    parsed.value = [];
  }

  // ---------- 持久化 ----------

  async function load() {
    try {
      const saved = await invoke<LeaveConfig>("leave_load");
      cfg.hours_per_day = saved.hours_per_day > 0 ? saved.hours_per_day : 8;
      cfg.quotas = saved.quotas ?? [];
      cfg.records = saved.records ?? [];
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      loaded.value = true;
      syncQuotaInputs();
      // 等本次赋值触发的 watch 回调走完再开启自动保存
      await nextTick();
      hydrated = true;
    }
  }

  /** 取消尚未触发的防抖保存 */
  function cancelPendingSave() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
  }

  /** 立即落盘（登记 / 删除 / 导入等一次性操作，以及离开页面时的兜底） */
  async function saveNow() {
    cancelPendingSave();
    if (!hydrated) return;
    saving.value = true;
    try {
      await invoke("leave_save", { cfg: JSON.parse(JSON.stringify(cfg)) });
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      saving.value = false;
    }
  }

  /** 连续输入（额度、每天折算小时数）走防抖，避免每敲一个字都写盘 */
  function scheduleSave() {
    if (!hydrated) return;
    cancelPendingSave();
    saveTimer = setTimeout(() => {
      saveTimer = null;
      void saveNow();
    }, 400);
  }

  watch(
    () => ({
      hours_per_day: cfg.hours_per_day,
      quotas: cfg.quotas.map((q) => ({ ...q })),
      records: cfg.records.map((r) => ({ ...r })),
    }),
    scheduleSave,
    { deep: true },
  );

  // 切换年度或单位时，额度输入框跟随换算
  watch([year, quotaUnit], syncQuotaInputs);
  // 修改每天折算小时数后，按「天」展示的额度需要重新换算
  watch(hoursPerDay, syncQuotaInputs);

  // 页面被关闭/刷新时，把还没落盘的改动补写一次
  function flushBeforeUnload() {
    if (saveTimer) void saveNow();
  }

  onMounted(() => {
    window.addEventListener("beforeunload", flushBeforeUnload);
    void load();
  });

  onBeforeUnmount(() => {
    window.removeEventListener("beforeunload", flushBeforeUnload);
    // 切换页面或热更新时同样补写，避免丢掉最后一次操作
    if (saveTimer) void saveNow();
  });

  return {
    addRecord,
    cfg,
    clearPaste,
    confirmImport,
    describeHours,
    describeRange,
    doParse,
    form,
    formSpan,
    hoursPerDay,
    kindLabel,
    KINDS,
    loaded,
    onQuotaChange,
    parsed,
    parsedActions,
    parsing,
    PASTE_SAMPLE,
    pasteText,
    progressStatus,
    quotaHours,
    quotaInput,
    quotaUnit,
    remainingHours,
    removeRecord,
    resetYearQuotas,
    saving,
    toHours,
    toUnit,
    round2,
    usedHours,
    usedPercent,
    year,
    yearOptions,
    yearRecords,
    yearUsedTotal,
  };
}
