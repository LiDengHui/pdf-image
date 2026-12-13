import { isMac } from "./platform";

export interface NetAdapterInfo {
  if_index: number;
  name: string;
  alias: string;
  kind: "wired" | "wifi" | "other" | string;
  ip: string;
  prefix_len: number;
  gateway?: string | null;
  interface_metric: number;
  automatic_metric: boolean;
}

export interface SplitRule {
  prefix: string;
  outlet: "wired" | "wifi" | string;
}

export interface RuleStatus {
  prefix: string;
  outlet: string;
  ok: boolean;
}

export interface ConflictCheck {
  conflict: boolean;
  message: string;
  wired: string;
  wifi: string;
}

export interface SplitStatus {
  applied: boolean;
  default_route_ok: boolean;
  rules_ok: boolean;
  rules: RuleStatus[];
  detail: string;
}

export interface AuditEntry {
  time: string;
  op: string;
  ok: boolean;
  commands: string[];
  error?: string | null;
  before: string;
  after: string;
}

export const kindLabel: Record<string, string> = {
  wired: "有线",
  wifi: "无线",
  other: "其他",
};

export function adapterLabel(a: NetAdapterInfo) {
  // macOS 用设备名（en0/en5…）标识网卡；Windows 显示 ifIndex
  const id = isMac ? a.name : `ifIndex ${a.if_index}`;
  return `${a.alias}（${a.ip}/${a.prefix_len}，${id}）`;
}

export function isValidCidr(s: string): boolean {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\/(\d{1,2})$/.exec(
    s.trim(),
  );
  if (!m) return false;
  for (let i = 1; i <= 4; i++) {
    if (Number(m[i]) > 255) return false;
  }
  const prefix = Number(m[5]);
  return prefix >= 1 && prefix <= 32;
}
