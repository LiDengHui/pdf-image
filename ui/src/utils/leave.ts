export type Kind = "annual" | "parental" | "sick" | "personal" | "bereavement";
export type Unit = "day" | "hour";

export interface LeaveQuota {
  year: number;
  kind: Kind;
  hours: number;
}

/** 后端解析粘贴文本得到的一条记录（尚未生成 id） */
export interface ParsedLeave {
  kind: Kind;
  date: string;
  start?: string | null;
  end?: string | null;
  hours: number;
}

export interface LeaveRecord extends ParsedLeave {
  id: string;
  note: string;
}

export interface LeaveConfig {
  hours_per_day: number;
  quotas: LeaveQuota[];
  records: LeaveRecord[];
}

export const KINDS: { key: Kind; label: string }[] = [
  { key: "annual", label: "年假" },
  { key: "parental", label: "育儿假" },
  { key: "sick", label: "病假" },
  { key: "personal", label: "事假" },
  { key: "bereavement", label: "丧假" },
];

export const PASTE_SAMPLE = [
  "请假类型",
  "育儿假",
  "开始时间",
  "2026/7/7 08:00",
  "结束时间",
  "2026/7/7 17:30",
  "请假时长",
  "8小时",
].join("\n");

export const round2 = (n: number) => Math.round(n * 100) / 100;

export const kindLabel = (kind: Kind) =>
  KINDS.find((k) => k.key === kind)?.label ?? kind;

export const yearOf = (date: string) => Number(date.slice(0, 4));

export function pad2(n: number) {
  return String(n).padStart(2, "0");
}

export function todayStr() {
  const d = new Date();
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

export function makeIdFactory() {
  let seq = 0;
  return () => {
    seq += 1;
    return `${Date.now().toString(36)}-${seq}-${Math.random().toString(36).slice(2, 8)}`;
  };
}

/** 展示用：时间段 */
export function describeRange(record: {
  start?: string | null;
  end?: string | null;
}) {
  if (record.start && record.end) return `${record.start}–${record.end}`;
  return record.start || record.end || "—";
}

/**
 * 请假时间段标识：同一日期 + 同一开始/结束时间视为同一条请假。
 * 只填了日期、没有具体时段的记录不参与去重（同一天可能有多次零散请假）。
 */
export function slotKey(record: {
  date: string;
  start?: string | null;
  end?: string | null;
}) {
  if (!record.start || !record.end) return null;
  return `${record.date}|${record.start}|${record.end}`;
}

/** "HH:MM" -> 当日分钟数 */
export function minutesOf(time?: string | null) {
  const matched = /^(\d{1,2}):(\d{2})$/.exec(time || "");
  if (!matched) return null;
  const hour = Number(matched[1]);
  const minute = Number(matched[2]);
  if (hour > 23 || minute > 59) return null;
  return hour * 60 + minute;
}
