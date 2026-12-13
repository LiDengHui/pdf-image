<script setup lang="ts">
import { ref, computed, watch, inject, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Refresh, Switch } from "@element-plus/icons-vue";
import { useSessionState } from "../utils/sessionState";
import { isMac } from "../utils/platform";

interface NetAdapterInfo {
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

interface SplitRule {
  prefix: string;
  outlet: "wired" | "wifi" | string;
}

interface RuleStatus {
  prefix: string;
  outlet: string;
  ok: boolean;
}

interface ConflictCheck {
  conflict: boolean;
  message: string;
  wired: string;
  wifi: string;
}

interface SplitStatus {
  applied: boolean;
  default_route_ok: boolean;
  rules_ok: boolean;
  rules: RuleStatus[];
  detail: string;
}

interface AuditEntry {
  time: string;
  op: string;
  ok: boolean;
  commands: string[];
  error?: string | null;
  before: string;
  after: string;
}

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

const kindLabel: Record<string, string> = {
  wired: "有线",
  wifi: "无线",
  other: "其他",
};

const wiredOptions = computed(() => adapters.value);
const wifiOptions = computed(() => adapters.value);

function adapterLabel(a: NetAdapterInfo) {
  // macOS 用设备名（en0/en5…）标识网卡；Windows 显示 ifIndex
  const id = isMac ? a.name : `ifIndex ${a.if_index}`;
  return `${a.alias}（${a.ip}/${a.prefix_len}，${id}）`;
}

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

function isValidCidr(s: string): boolean {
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
      { type: "warning", confirmButtonText: "删除", cancelButtonText: "取消" },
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
</script>

<template>
  <div>
    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>网卡识别（{{ adapters.length }} 块活动网卡）</span>
          <el-button
            :icon="Refresh"
            :loading="loading"
            size="small"
            @click="refreshAdapters"
          >
            刷新
          </el-button>
        </div>
      </template>
      <div class="card-hint">
        自动枚举本机活动的 IPv4 网卡。请分别指定「有线网卡」与「WiFi
        网卡」，识别不对时可手动改选。
      </div>
      <el-form label-width="90px" @submit.prevent>
        <el-form-item label="有线网卡">
          <el-select
            v-model="wiredSel"
            placeholder="选择默认出口（有线）"
            style="max-width: 420px"
          >
            <el-option
              v-for="a in wiredOptions"
              :key="a.if_index"
              :label="adapterLabel(a)"
              :value="a.if_index"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="WiFi 网卡">
          <el-select
            v-model="wifiSel"
            placeholder="选择分流出口（WiFi）"
            style="max-width: 420px"
          >
            <el-option
              v-for="a in wifiOptions"
              :key="a.if_index"
              :label="adapterLabel(a)"
              :value="a.if_index"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <el-table v-loading="loading" :data="adapters" size="small">
        <el-table-column prop="name" label="名称" show-overflow-tooltip />
        <el-table-column prop="alias" label="别名" show-overflow-tooltip />
        <el-table-column label="IP / 掩码" width="160">
          <template #default="{ row }"
            >{{ row.ip }}/{{ row.prefix_len }}</template
          >
        </el-table-column>
        <el-table-column label="默认网关" width="130">
          <template #default="{ row }">{{ row.gateway || "—" }}</template>
        </el-table-column>
        <el-table-column :label="isMac ? '接口' : 'ifIndex'" width="90">
          <template #default="{ row }">{{
            isMac ? row.name : row.if_index
          }}</template>
        </el-table-column>
        <el-table-column :label="isMac ? '优先级' : '跃点'" width="110">
          <template #default="{ row }">
            <template v-if="isMac">服务顺序</template>
            <template v-else
              >{{ row.interface_metric
              }}{{ row.automatic_metric ? "（自动）" : "" }}</template
            >
          </template>
        </el-table-column>
        <el-table-column label="类型" width="70">
          <template #default="{ row }">{{
            kindLabel[row.kind] || row.kind
          }}</template>
        </el-table-column>
        <template #empty>未找到活动的 IPv4 网卡</template>
      </el-table>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>一键分流（{{ rules.length }} 条规则）</span>
        </div>
      </template>
      <div class="card-hint">
        <template v-if="isMac">
          应用后：默认流量走有线（服务顺序最前），下表中各网段按所选出口走线（分流路由优先）。macOS
          分流路由不随重启保留，重启后需重新应用。网关与网卡参数在应用时从本机实时读取。
        </template>
        <template v-else>
          应用后：默认流量走有线（跃点 10），下表中各网段按所选出口走线（WiFi
          跃点 50，分流路由优先）。网关与网卡参数在应用时从本机实时读取。
        </template>
      </div>
      <el-table
        :data="rules"
        size="small"
        style="margin-bottom: var(--space-3)"
      >
        <el-table-column type="index" label="#" width="50" />
        <el-table-column
          prop="prefix"
          label="目标网段（CIDR）"
          min-width="180"
        />
        <el-table-column label="出口" width="120">
          <template #default="{ row }">
            {{ row.outlet === "wired" ? "有线" : "WiFi（无线）" }}
          </template>
        </el-table-column>
        <el-table-column label="操作" width="130">
          <template #default="{ $index }">
            <el-button
              text
              type="primary"
              size="small"
              @click="openEditRule($index)"
            >
              编辑
            </el-button>
            <el-button
              text
              type="danger"
              size="small"
              :disabled="rules.length <= 1"
              @click="removeRule($index)"
            >
              删除
            </el-button>
          </template>
        </el-table-column>
        <template #empty>暂无规则，点击下方「添加规则」</template>
      </el-table>
      <el-button
        size="small"
        type="primary"
        plain
        style="margin-bottom: var(--space-3)"
        @click="openAddRule"
      >
        添加规则
      </el-button>
      <el-dialog
        v-model="ruleDialog"
        :title="editingIndex === -1 ? '添加规则' : '编辑规则'"
        width="420px"
        append-to-body
      >
        <el-form label-width="90px" @submit.prevent>
          <el-form-item label="目标网段">
            <el-input
              v-model="ruleForm.prefix"
              placeholder="CIDR，如 100.64.0.0/16"
              @keyup.enter="saveRule"
            />
          </el-form-item>
          <el-form-item label="出口">
            <el-radio-group v-model="ruleForm.outlet">
              <el-radio-button value="wifi">WiFi（无线）</el-radio-button>
              <el-radio-button value="wired">有线</el-radio-button>
            </el-radio-group>
          </el-form-item>
        </el-form>
        <template #footer>
          <el-button @click="ruleDialog = false">取消</el-button>
          <el-button type="primary" @click="saveRule">
            {{ editingIndex === -1 ? "添加" : "保存" }}
          </el-button>
        </template>
      </el-dialog>
      <el-alert
        v-if="check"
        :type="check.conflict ? 'warning' : 'success'"
        :title="check.message"
        :closable="false"
        show-icon
        style="margin-bottom: var(--space-3)"
      />
      <el-button
        type="primary"
        :icon="Switch"
        :loading="applying || checking"
        :disabled="wiredSel == null || wifiSel == null || rules.length === 0"
        @click="apply"
      >
        应用分流配置
      </el-button>
    </el-card>

    <el-card v-if="showConflictHelp" shadow="never" class="form-card">
      <template #header>IP 冲突处理</template>
      <div class="card-hint">
        两块网卡处于同一网段。任选一种方案处理后，回到上方重新检测并应用：
      </div>
      <el-alert
        type="info"
        :closable="false"
        style="margin-bottom: var(--space-3)"
      >
        <template #title>
          方案①：修改 WiFi 侧路由器 DHCP 网段（如改为
          192.168.2.1/24），让两块网卡处在不同网段，然后重连 WiFi。
        </template>
      </el-alert>
      <el-form label-width="90px" @submit.prevent>
        <el-form-item label="方案②">
          <span class="muted-text"
            >给 WiFi 网卡设置与有线不同网段的静态 IP：</span
          >
        </el-form-item>
        <el-form-item label="静态 IP">
          <el-input
            v-model="staticIp"
            placeholder="例如 192.168.2.100"
            style="max-width: 180px"
          />
        </el-form-item>
        <el-form-item label="掩码位数">
          <el-input-number v-model="staticPrefix" :min="1" :max="32" />
        </el-form-item>
        <el-form-item label="网关">
          <el-input
            v-model="staticGateway"
            placeholder="例如 192.168.2.1"
            style="max-width: 180px"
          />
          <el-button
            type="primary"
            :loading="settingIp"
            style="margin-left: var(--space-2)"
            @click="applyStaticIp"
          >
            设置静态 IP
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>状态与还原</span>
          <div class="result-actions">
            <el-tag v-if="status" :type="status.applied ? 'success' : 'info'">
              {{ status.applied ? "已生效" : "未生效" }}
            </el-tag>
            <el-button
              :icon="Refresh"
              :loading="statusLoading"
              size="small"
              @click="refreshStatus"
            >
              刷新状态
            </el-button>
            <el-button
              type="danger"
              plain
              :loading="restoring"
              size="small"
              @click="restore"
            >
              还原默认
            </el-button>
          </div>
        </div>
      </template>
      <div v-if="status" class="card-hint">{{ status.detail }}</div>
      <el-button text size="small" @click="toggleAudit">
        {{ showAudit ? "收起审计日志" : "查看审计日志" }}
      </el-button>
      <template v-if="showAudit">
        <div v-loading="auditLoading" style="margin-top: var(--space-2)">
          <el-table v-if="audit.length" :data="audit" size="small">
            <el-table-column prop="time" label="时间" width="150" />
            <el-table-column prop="op" label="操作" width="90" />
            <el-table-column label="结果" width="80">
              <template #default="{ row }">
                <el-tag :type="row.ok ? 'success' : 'danger'" size="small">
                  {{ row.ok ? "成功" : "失败" }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column label="命令" min-width="240">
              <template #default="{ row }">
                <div v-for="(c, i) in row.commands" :key="i">{{ c }}</div>
                <div v-if="row.error" style="color: var(--el-color-danger)">
                  {{ row.error }}
                </div>
              </template>
            </el-table-column>
          </el-table>
          <div v-else class="muted-text">暂无审计记录</div>
        </div>
      </template>
    </el-card>
  </div>
</template>
