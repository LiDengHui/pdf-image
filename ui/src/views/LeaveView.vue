<script setup lang="ts">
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
  Plus,
  Delete,
  RefreshLeft,
  Clock,
  Search,
  Upload,
} from "@element-plus/icons-vue";

type Kind = "annual" | "parental" | "sick" | "personal" | "bereavement";
type Unit = "day" | "hour";

interface LeaveQuota {
  year: number;
  kind: Kind;
  hours: number;
}

/** 后端解析粘贴文本得到的一条记录（尚未生成 id） */
interface ParsedLeave {
  kind: Kind;
  date: string;
  start?: string | null;
  end?: string | null;
  hours: number;
}

interface LeaveRecord extends ParsedLeave {
  id: string;
  note: string;
}

interface LeaveConfig {
  hours_per_day: number;
  quotas: LeaveQuota[];
  records: LeaveRecord[];
}

const KINDS: { key: Kind; label: string }[] = [
  { key: "annual", label: "年假" },
  { key: "parental", label: "育儿假" },
  { key: "sick", label: "病假" },
  { key: "personal", label: "事假" },
  { key: "bereavement", label: "丧假" },
];

const PASTE_SAMPLE = [
  "请假类型",
  "育儿假",
  "开始时间",
  "2026/7/7 08:00",
  "结束时间",
  "2026/7/7 17:30",
  "请假时长",
  "8小时",
].join("\n");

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
let idSeq = 0;

const round2 = (n: number) => Math.round(n * 100) / 100;

/** 每天折算小时数（配置异常时回落到 8，保证换算不会除以 0） */
const hoursPerDay = computed(() =>
  Number.isFinite(cfg.hours_per_day) && cfg.hours_per_day > 0
    ? cfg.hours_per_day
    : 8,
);

const kindLabel = (kind: Kind) =>
  KINDS.find((k) => k.key === kind)?.label ?? kind;
const yearOf = (date: string) => Number(date.slice(0, 4));

function pad2(n: number) {
  return String(n).padStart(2, "0");
}

function todayStr() {
  const d = new Date();
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

function newId() {
  idSeq += 1;
  return `${Date.now().toString(36)}-${idSeq}-${Math.random().toString(36).slice(2, 8)}`;
}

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

/** 展示用：时间段 */
function describeRange(record: { start?: string | null; end?: string | null }) {
  if (record.start && record.end) return `${record.start}–${record.end}`;
  return record.start || record.end || "—";
}

/**
 * 请假时间段标识：同一日期 + 同一开始/结束时间视为同一条请假。
 * 只填了日期、没有具体时段的记录不参与去重（同一天可能有多次零散请假）。
 */
function slotKey(record: {
  date: string;
  start?: string | null;
  end?: string | null;
}) {
  if (!record.start || !record.end) return null;
  return `${record.date}|${record.start}|${record.end}`;
}

/** 写入一条请假：时间段已存在则覆盖原记录，否则新增 */
function upsertRecord(incoming: Omit<LeaveRecord, "id">): "added" | "replaced" {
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

/** "HH:MM" -> 当日分钟数 */
function minutesOf(time?: string | null) {
  const matched = /^(\d{1,2}):(\d{2})$/.exec(time || "");
  if (!matched) return null;
  const hour = Number(matched[1]);
  const minute = Number(matched[2]);
  if (hour > 23 || minute > 59) return null;
  return hour * 60 + minute;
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
</script>

<template>
  <div>
    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>假期额度与剩余</span>
          <div class="result-actions">
            <span class="muted-text">{{
              saving ? "保存中…" : loaded ? "已自动保存" : "加载中…"
            }}</span>
            <el-select v-model="year" style="width: 120px">
              <el-option
                v-for="y in yearOptions"
                :key="y"
                :label="`${y} 年`"
                :value="y"
              />
            </el-select>
          </div>
        </div>
      </template>
      <div class="card-hint">
        在这里填写每种假期的年度总额度，登记请假后会自动扣减并计算剩余。
        额度按年度保存，切换年度即可查看/填写该年度额度，跨年自动从零开始。
      </div>

      <div class="leave-toolbar">
        <div class="toolbar-left">
          <span class="muted-text">额度输入单位</span>
          <el-radio-group v-model="quotaUnit" size="small">
            <el-radio-button value="day">天</el-radio-button>
            <el-radio-button value="hour">小时</el-radio-button>
          </el-radio-group>
          <span class="muted-text" style="margin-left: var(--space-4)"
            >每天折算</span
          >
          <el-input-number
            v-model="cfg.hours_per_day"
            :min="0.5"
            :max="24"
            :step="0.5"
            :precision="1"
            size="small"
            style="width: 110px"
          />
          <span class="muted-text">小时</span>
        </div>
        <div class="toolbar-right">
          <el-button :icon="RefreshLeft" @click="resetYearQuotas">
            清空 {{ year }} 年额度
          </el-button>
        </div>
      </div>

      <el-table :data="KINDS" style="margin-top: var(--space-1)">
        <el-table-column label="假期类型" width="110">
          <template #default="{ row }">{{ row.label }}</template>
        </el-table-column>
        <el-table-column
          :label="`总额度（${quotaUnit === 'day' ? '天' : '小时'}）`"
          width="170"
        >
          <template #default="{ row }">
            <el-input-number
              v-model="quotaInput[row.key]"
              :min="0"
              :step="quotaUnit === 'day' ? 0.5 : 1"
              :precision="2"
              :controls="false"
              size="small"
              style="width: 120px"
              @change="onQuotaChange(row.key)"
            />
          </template>
        </el-table-column>
        <el-table-column label="总额度（小时）" width="120">
          <template #default="{ row }">{{
            round2(quotaHours(row.key))
          }}</template>
        </el-table-column>
        <el-table-column label="已使用" width="150">
          <template #default="{ row }">{{
            describeHours(usedHours(row.key))
          }}</template>
        </el-table-column>
        <el-table-column label="剩余" width="150">
          <template #default="{ row }">
            <span
              class="badge-soft"
              :class="
                remainingHours(row.key) < 0
                  ? 'danger'
                  : remainingHours(row.key) === 0
                    ? 'warning'
                    : 'success'
              "
            >
              {{ describeHours(remainingHours(row.key)) }}
            </span>
          </template>
        </el-table-column>
        <el-table-column label="使用进度" min-width="160">
          <template #default="{ row }">
            <el-progress
              :percentage="usedPercent(row.key)"
              :status="progressStatus(row.key)"
              :stroke-width="10"
            />
          </template>
        </el-table-column>
      </el-table>

      <div class="muted-text" style="margin-top: var(--space-2)">
        额度统一按小时存储，切换「天 / 小时」只影响输入与显示；剩余 = 总额度 −
        已使用（仅统计当前年度）。 额度未填写时按 0
        计，剩余会显示为负数，填上总额度即恢复正常。
      </div>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>粘贴导入</span>
          <div class="result-actions">
            <span class="muted-text"
              >把请假数据整段粘贴进来，一次可导入多条</span
            >
          </div>
        </div>
      </template>
      <div class="card-hint">
        格式为「字段名一行、取值一行」，字段包括 请假类型 / 开始时间 / 结束时间
        / 请假时长；
        多条记录之间用空行隔开即可。也支持「请假类型：育儿假」这种同一行写法。
        请假时长按原文填写（8小时 / 4.5小时 /
        1天），不会用开始结束时间推算，便于扣除午休。 同一日期 +
        同一时间段的请假视为同一条，重复导入会覆盖原记录而不是新增。
      </div>
      <el-input
        v-model="pasteText"
        type="textarea"
        :rows="7"
        :placeholder="PASTE_SAMPLE"
        spellcheck="false"
      />
      <div class="action-bar" style="margin-top: var(--space-2)">
        <span class="muted-text">
          {{
            parsed.length
              ? `已解析 ${parsed.length} 条：新增 ${parsedActions.filter((a) => a === "新增").length} 条，覆盖 ${parsedActions.filter((a) => a === "覆盖").length} 条`
              : "粘贴后点击「解析」预览"
          }}
        </span>
        <div>
          <el-button
            :icon="RefreshLeft"
            :disabled="!pasteText && !parsed.length"
            @click="clearPaste"
          >
            清空
          </el-button>
          <el-button
            type="primary"
            :icon="Search"
            :loading="parsing"
            @click="doParse"
          >
            解析
          </el-button>
          <el-button
            type="success"
            :icon="Upload"
            :disabled="parsed.length === 0"
            @click="confirmImport"
          >
            确认导入
          </el-button>
        </div>
      </div>

      <el-table
        v-if="parsed.length"
        :data="parsed"
        style="margin-top: var(--space-2)"
      >
        <el-table-column label="处理" width="90">
          <template #default="{ $index }">
            <el-tag
              size="small"
              disable-transitions
              :type="parsedActions[$index] === '覆盖' ? 'warning' : 'success'"
            >
              {{ parsedActions[$index] }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="类型" width="100">
          <template #default="{ row }">
            <el-tag size="small" disable-transitions>{{
              kindLabel(row.kind)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="date" label="日期" width="120" />
        <el-table-column label="时间段" width="150">
          <template #default="{ row }">{{ describeRange(row) }}</template>
        </el-table-column>
        <el-table-column label="时长" min-width="200">
          <template #default="{ row }">{{ describeHours(row.hours) }}</template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>请假登记</template>
      <div class="card-hint">
        支持按小时请假（例如半天 4 小时、2
        小时），也可以按天填写，登记后自动从对应额度中扣减。
        填了开始/结束时间时，同一日期同一时间段的请假会覆盖原记录；只填日期不填时段则按新增处理。
      </div>
      <el-form label-width="72px" @submit.prevent>
        <el-form-item label="假期类型">
          <el-select v-model="form.kind" style="width: 160px">
            <el-option
              v-for="k in KINDS"
              :key="k.key"
              :label="k.label"
              :value="k.key"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="请假日期">
          <el-date-picker
            v-model="form.date"
            type="date"
            value-format="YYYY-MM-DD"
            format="YYYY-MM-DD"
            placeholder="选择日期"
            style="width: 180px"
          />
        </el-form-item>
        <el-form-item label="请假时段">
          <el-time-picker
            v-model="form.start"
            value-format="HH:mm"
            format="HH:mm"
            placeholder="开始"
            style="width: 130px"
          />
          <span class="muted-text" style="margin: 0 var(--space-2)">至</span>
          <el-time-picker
            v-model="form.end"
            value-format="HH:mm"
            format="HH:mm"
            placeholder="结束"
            style="width: 130px"
          />
          <span
            v-if="formSpan !== null"
            class="muted-text"
            style="margin-left: var(--space-3)"
          >
            跨度 {{ formSpan }} 小时
          </span>
        </el-form-item>
        <el-form-item label="请假时长">
          <el-input-number
            v-model="form.duration"
            :min="0"
            :step="form.unit === 'day' ? 0.5 : 1"
            :precision="2"
            size="small"
            style="width: 130px"
          />
          <el-radio-group
            v-model="form.unit"
            size="small"
            style="margin-left: var(--space-2)"
          >
            <el-radio-button value="hour">小时</el-radio-button>
            <el-radio-button value="day">天</el-radio-button>
          </el-radio-group>
          <span class="muted-text" style="margin-left: var(--space-3)">
            = {{ round2(toHours(Number(form.duration), form.unit)) }} 小时
          </span>
        </el-form-item>
        <el-form-item label="备注">
          <el-input
            v-model="form.note"
            placeholder="可填写事由，例如：孩子疫苗"
            maxlength="60"
            show-word-limit
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :icon="Plus" @click="addRecord"
            >登记请假</el-button
          >
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>请假记录（{{ year }} 年 {{ yearRecords.length }} 条）</span>
          <div class="result-actions">
            <span class="muted-text">
              <el-icon><Clock /></el-icon>
              合计 {{ describeHours(yearUsedTotal) }}
            </span>
          </div>
        </div>
      </template>
      <el-table
        :data="yearRecords"
        empty-text="该年度还没有请假记录，可在上方「粘贴导入」或「请假登记」中添加"
      >
        <el-table-column prop="date" label="日期" width="120" />
        <el-table-column label="类型" width="100">
          <template #default="{ row }">
            <el-tag size="small" disable-transitions>{{
              kindLabel(row.kind)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="时间段" width="140">
          <template #default="{ row }">{{ describeRange(row) }}</template>
        </el-table-column>
        <el-table-column label="时长" min-width="200">
          <template #default="{ row }">{{ describeHours(row.hours) }}</template>
        </el-table-column>
        <el-table-column label="备注" min-width="160" show-overflow-tooltip>
          <template #default="{ row }">{{ row.note || "—" }}</template>
        </el-table-column>
        <el-table-column label="操作" width="90" align="center">
          <template #default="{ row }">
            <el-button
              type="danger"
              link
              :icon="Delete"
              @click="removeRecord(row.id)"
            >
              删除
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>
  </div>
</template>

<style scoped>
.leave-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 12px;
}
.leave-toolbar .toolbar-left {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.over-quota {
  color: var(--danger);
  font-weight: 600;
}
</style>
