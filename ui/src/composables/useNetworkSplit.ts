import { ref, computed, watch, inject, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ElMessage, ElMessageBox } from "element-plus";
import { useSessionState } from "../utils/sessionState";
import { isMac } from "../utils/platform";
import {
  adapterLabel,
  isValidCidr,
  kindLabel,
  type AuditEntry,
  type ConflictCheck,
  type NetAdapterInfo,
  type SplitRule,
  type SplitStatus,
} from "../utils/netSplit";

export function useNetworkSplit() {
  const pushLog = inject<(msg: string) => void>("pushLog", () => {});
  const log = (msg: string) => pushLog(`[网络分流] ${msg}`);

  const adapters = ref<NetAdapterInfo[]>([]);
  const loading = ref(false);
  const wiredSel = useSessionState<number | null>("net.wiredIf", null, {
    storage: "local",
  });
  const wifiSel = useSessionState<number | null>("net.wifiIf", null, {
    storage: "local",
  });
  // 分流规则列表：每条 = 目标网段 + 出口（有线/无线），默认 100.64.0.0/16 走 WiFi
  const rules = useSessionState<SplitRule[]>(
    "net.rules",
    [{ prefix: "100.64.0.0/16", outlet: "wifi" }],
    { storage: "local" },
  );
  const check = ref<ConflictCheck | null>(null);
  const checking = ref(false);
  const status = ref<SplitStatus | null>(null);
  const statusLoading = ref(false);
  const applying = ref(false);
  const restoring = ref(false);
  const showConflictHelp = ref(false);
  const audit = ref<AuditEntry[]>([]);
  const showAudit = ref(false);
  const auditLoading = ref(false);

  // WiFi 静态 IP 表单（冲突处理方案②）
  const staticIp = ref("");
  const staticPrefix = ref(24);
  const staticGateway = ref("");
  const settingIp = ref(false);

  const wiredOptions = computed(() => adapters.value);
  const wifiOptions = computed(() => adapters.value);

  async function refreshAdapters() {
    loading.value = true;
    try {
      adapters.value = await invoke<NetAdapterInfo[]>("net_split_adapters");
      // 存储的选择失效时按类型自动预选
      const valid = (v: number | null) =>
        v != null && adapters.value.some((a) => a.if_index === v);
      if (!valid(wiredSel.value)) {
        wiredSel.value =
          adapters.value.find((a) => a.kind === "wired")?.if_index ?? null;
      }
      if (!valid(wifiSel.value)) {
        wifiSel.value =
          adapters.value.find((a) => a.kind === "wifi")?.if_index ?? null;
      }
      if (adapters.value.length === 0) {
        ElMessage.warning("未找到活动的 IPv4 网卡");
      }
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      loading.value = false;
    }
  }

  async function runCheck() {
    check.value = null;
    showConflictHelp.value = false;
    if (wiredSel.value == null || wifiSel.value == null) return;
    if (wiredSel.value === wifiSel.value) {
      check.value = {
        conflict: true,
        message: "有线网卡与 WiFi 网卡不能是同一块，请重新选择。",
        wired: "",
        wifi: "",
      };
      return;
    }
    checking.value = true;
    try {
      check.value = await invoke<ConflictCheck>("net_split_check", {
        wiredIfIndex: wiredSel.value,
        wifiIfIndex: wifiSel.value,
      });
      showConflictHelp.value = check.value.conflict;
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      checking.value = false;
    }
  }
  watch([wiredSel, wifiSel], runCheck);

  async function refreshStatus() {
    statusLoading.value = true;
    try {
      status.value = await invoke<SplitStatus>("net_split_status");
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      statusLoading.value = false;
    }
  }

  const ruleDialog = ref(false);
  const editingIndex = ref(-1); // -1 表示新增
  const ruleForm = ref<SplitRule>({ prefix: "", outlet: "wifi" });

  function openAddRule() {
    editingIndex.value = -1;
    ruleForm.value = { prefix: "", outlet: "wifi" };
    ruleDialog.value = true;
  }

  function openEditRule(index: number) {
    editingIndex.value = index;
    ruleForm.value = { ...rules.value[index] };
    ruleDialog.value = true;
  }

  function saveRule() {
    if (!isValidCidr(ruleForm.value.prefix)) {
      ElMessage.warning("目标网段格式不正确，应为 CIDR 格式，如 100.64.0.0/16");
      return;
    }
    const rule = {
      prefix: ruleForm.value.prefix.trim(),
      outlet: ruleForm.value.outlet,
    };
    if (editingIndex.value === -1) {
      rules.value.push(rule);
    } else {
      rules.value[editingIndex.value] = rule;
    }
    ruleDialog.value = false;
  }

  async function removeRule(index: number) {
    try {
      await ElMessageBox.confirm(
        `确定删除规则「${rules.value[index].prefix} → ${
          rules.value[index].outlet === "wired" ? "有线" : "WiFi"
        }」吗？`,
        "删除规则",
        {
          type: "warning",
          confirmButtonText: "删除",
          cancelButtonText: "取消",
        },
      );
    } catch {
      return;
    }
    rules.value.splice(index, 1);
  }
  async function doApply(force: boolean) {
    if (wiredSel.value == null || wifiSel.value == null) {
      ElMessage.warning("请先选择有线网卡与 WiFi 网卡");
      return;
    }
    applying.value = true;
    try {
      const result = await invoke<SplitStatus>("net_split_apply", {
        payload: {
          wired_if_index: wiredSel.value,
          wifi_if_index: wifiSel.value,
          rules: rules.value.map((r) => ({
            prefix: r.prefix.trim(),
            outlet: r.outlet,
          })),
          force,
        },
      });
      status.value = result;
      ElMessage.success(
        result.applied ? "分流配置已生效" : `已应用：${result.detail}`,
      );
      log(`应用分流配置（force=${force}）：${result.detail}`);
      await refreshAdapters();
    } catch (e: any) {
      const msg = typeof e === "string" ? e : e?.message || String(e);
      if (!force && msg.startsWith("CONFLICT:")) {
        // 冲突二次确认：仍要应用 / 先处理冲突
        try {
          await ElMessageBox.confirm(
            `${msg.replace(/^CONFLICT:\s*/, "")} 仍要强制应用吗？`,
            "检测到同网段冲突",
            {
              type: "warning",
              confirmButtonText: "仍要应用",
              cancelButtonText: "先处理冲突",
              distinguishCancelAndClose: true,
            },
          );
          await doApply(true);
        } catch {
          showConflictHelp.value = true;
        }
        return;
      }
      ElMessage.error(msg);
      log(`应用失败：${msg}`);
    } finally {
      applying.value = false;
    }
  }

  async function apply() {
    if (wiredSel.value == null || wifiSel.value == null) {
      ElMessage.warning("请先选择有线网卡与 WiFi 网卡");
      return;
    }
    if (rules.value.length === 0) {
      ElMessage.warning("请至少添加一条分流规则");
      return;
    }
    for (let i = 0; i < rules.value.length; i++) {
      if (!isValidCidr(rules.value[i].prefix)) {
        ElMessage.warning(
          `第 ${i + 1} 条规则的目标网段格式不正确（${rules.value[i].prefix || "空"}），应为 CIDR 格式，如 100.64.0.0/16`,
        );
        return;
      }
    }
    try {
      await ElMessageBox.confirm(
        isMac
          ? `将按 ${rules.value.length} 条规则添加分流路由，并调整网络服务顺序使默认流量走有线。macOS 的分流路由不随系统重启保留，重启后需重新应用。非管理员运行时会请求管理员授权。`
          : `将修改两块网卡的跃点数，并按 ${rules.value.length} 条规则添加持久化静态路由。非管理员运行时会弹出 UAC 授权窗口。`,
        "确认应用分流配置",
        {
          type: "warning",
          confirmButtonText: "应用",
          cancelButtonText: "取消",
        },
      );
    } catch {
      return;
    }
    await doApply(false);
  }

  async function restore() {
    try {
      await ElMessageBox.confirm(
        isMac
          ? "将删除本功能添加的分流路由，并恢复应用前的网络服务顺序。"
          : "将删除本功能添加的静态路由，并恢复两块网卡应用前的跃点配置。",
        "确认还原默认配置",
        {
          type: "warning",
          confirmButtonText: "还原",
          cancelButtonText: "取消",
        },
      );
    } catch {
      return;
    }
    restoring.value = true;
    try {
      const result = await invoke<SplitStatus>("net_split_restore");
      status.value = result;
      ElMessage.success("已还原到应用前状态");
      log(`还原默认配置：${result.detail}`);
      await refreshAdapters();
    } catch (e: any) {
      const msg = typeof e === "string" ? e : e?.message || String(e);
      ElMessage.error(msg);
      log(`还原失败：${msg}`);
    } finally {
      restoring.value = false;
    }
  }

  async function applyStaticIp() {
    if (wifiSel.value == null) {
      ElMessage.warning("请先选择 WiFi 网卡");
      return;
    }
    if (!staticIp.value.trim() || !staticGateway.value.trim()) {
      ElMessage.warning("请填写静态 IP 与网关");
      return;
    }
    try {
      const wifiName = isMac
        ? (adapters.value.find((a) => a.if_index === wifiSel.value)?.name ?? "")
        : `ifIndex ${wifiSel.value}`;
      await ElMessageBox.confirm(
        `将把 WiFi 网卡（${wifiName}）改为静态 IP ${staticIp.value}/${staticPrefix.value}，网关 ${staticGateway.value}。原 DHCP 地址会被移除。`,
        "确认设置静态 IP",
        {
          type: "warning",
          confirmButtonText: "设置",
          cancelButtonText: "取消",
        },
      );
    } catch {
      return;
    }
    settingIp.value = true;
    try {
      const result = await invoke<string>("net_split_set_static_ip", {
        payload: {
          if_index: wifiSel.value,
          ip: staticIp.value.trim(),
          prefix_len: staticPrefix.value,
          gateway: staticGateway.value.trim(),
        },
      });
      ElMessage.success(result);
      log(result);
      await refreshAdapters();
      await runCheck();
    } catch (e: any) {
      const msg = typeof e === "string" ? e : e?.message || String(e);
      ElMessage.error(msg);
      log(`设置静态 IP 失败：${msg}`);
    } finally {
      settingIp.value = false;
    }
  }

  async function toggleAudit() {
    showAudit.value = !showAudit.value;
    if (!showAudit.value) return;
    auditLoading.value = true;
    try {
      audit.value = await invoke<AuditEntry[]>("net_split_audit");
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      auditLoading.value = false;
    }
  }

  onMounted(async () => {
    await refreshAdapters();
    await refreshStatus();
  });

  return {
    adapterLabel,
    adapters,
    apply,
    applying,
    applyStaticIp,
    audit,
    auditLoading,
    check,
    checking,
    doApply,
    editingIndex,
    isValidCidr,
    kindLabel,
    loading,
    log,
    openAddRule,
    openEditRule,
    pushLog,
    refreshAdapters,
    refreshStatus,
    removeRule,
    restore,
    restoring,
    ruleDialog,
    ruleForm,
    rules,
    runCheck,
    saveRule,
    settingIp,
    showAudit,
    showConflictHelp,
    staticGateway,
    staticIp,
    staticPrefix,
    status,
    statusLoading,
    toggleAudit,
    wifiOptions,
    wifiSel,
    wiredOptions,
    wiredSel,
  };
}
