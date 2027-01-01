<script setup lang="ts">
import { computed } from "vue";
import { isMac } from "../utils/platform";
import { useNetworkSplit } from "../composables/useNetworkSplit";
import AppIcon from "../components/AppIcon.vue";

const {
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
} = useNetworkSplit();

const wiredSelectOptions = computed(() =>
  wiredOptions.value.map((a) => ({
    label: adapterLabel(a),
    value: a.if_index,
  })),
);
const wifiSelectOptions = computed(() =>
  wifiOptions.value.map((a) => ({
    label: adapterLabel(a),
    value: a.if_index,
  })),
);
const outletOptions = [
  { label: "WiFi（无线）", value: "wifi" },
  { label: "有线", value: "wired" },
];
const adapterColumns = computed(() => [
  { prop: "name", label: "名称" },
  { prop: "alias", label: "别名" },
  { prop: "ip", label: "IP / 掩码", width: 160 },
  { prop: "gateway", label: "默认网关", width: 130 },
  { prop: "if", label: isMac ? "接口" : "ifIndex", width: 90 },
  { prop: "priority", label: isMac ? "优先级" : "跃点", width: 110 },
  { prop: "kind", label: "类型", width: 70 },
]);
const ruleColumns = [
  { prop: "index", label: "#", width: 50 },
  { prop: "prefix", label: "目标网段（CIDR）" },
  { prop: "outlet", label: "出口", width: 120 },
  { prop: "actions", label: "操作", width: 130 },
];
const auditColumns = [
  { prop: "time", label: "时间", width: 150 },
  { prop: "op", label: "操作", width: 90 },
  { prop: "result", label: "结果", width: 80 },
  { prop: "commands", label: "命令" },
];
</script>
<template>
  <div>
    <GlassCard shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>网卡识别（{{ adapters.length }} 块活动网卡）</span>
          <GlassButton
            type="info"
            icon="ep:refresh"
            :loading="loading"
            size="small"
            @click="refreshAdapters"
          >
            刷新
          </GlassButton>
        </div>
      </template>

      <div class="card-hint">
        自动枚举本机活动的 IPv4 网卡。请分别指定「有线网卡」与「WiFi
        网卡」，识别不对时可手动改选。
      </div>
      <GlassForm label-width="90px" @submit.prevent>
        <GlassFormItem label="有线网卡">
          <GlassSelect
            v-model="wiredSel"
            :options="wiredSelectOptions"
            placeholder="选择默认出口（有线）"
            style="max-width: 420px"
          />
        </GlassFormItem>
        <GlassFormItem label="WiFi 网卡">
          <GlassSelect
            v-model="wifiSel"
            :options="wifiSelectOptions"
            placeholder="选择分流出口（WiFi）"
            style="max-width: 420px"
          />
        </GlassFormItem>
      </GlassForm>
      <div class="table-scroll" :class="{ 'is-loading': loading }">
        <GlassTable
          :data="adapters"
          :columns="adapterColumns"
          row-key="if_index"
          size="small"
          empty-text="未找到活动的 IPv4 网卡"
        >
          <template #cell-ip="{ row }">{{
            `${row.ip}/${row.prefix_len}`
          }}</template>
          <template #cell-gateway="{ row }">{{ row.gateway || "—" }}</template>
          <template #cell-if="{ row }">{{
            isMac ? row.name : row.if_index
          }}</template>
          <template #cell-priority="{ row }">
            <template v-if="isMac">服务顺序</template>
            <template v-else
              >{{ row.interface_metric
              }}{{ row.automatic_metric ? "（自动）" : "" }}</template
            >
          </template>
          <template #cell-kind="{ row }">{{
            kindLabel[row.kind] || row.kind
          }}</template>
        </GlassTable>
        <GlassLoading v-if="loading" :loading="true" />
      </div>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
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
      <GlassTable
        :data="rules"
        :columns="ruleColumns"
        size="small"
        style="margin-bottom: var(--space-3)"
        empty-text="暂无规则，点击下方「添加规则」"
      >
        <template #cell-index="{ index }">{{ index + 1 }}</template>
        <template #cell-outlet="{ row }">
          {{ row.outlet === "wired" ? "有线" : "WiFi（无线）" }}
        </template>
        <template #cell-actions="{ index }">
          <GlassButton
            type="info"
            class="btn-text"
            size="small"
            @click="openEditRule(index)"
          >
            编辑
          </GlassButton>
          <GlassButton
            type="danger"
            class="btn-text"
            size="small"
            :disabled="rules.length <= 1"
            @click="removeRule(index)"
          >
            删除
          </GlassButton>
        </template>
      </GlassTable>
      <GlassButton
        size="small"
        type="primary"
        style="margin-bottom: var(--space-3)"
        @click="openAddRule"
      >
        添加规则
      </GlassButton>
      <GlassDialog
        v-model="ruleDialog"
        :title="editingIndex === -1 ? '添加规则' : '编辑规则'"
        width="420px"
      >
        <GlassForm label-width="90px" @submit.prevent>
          <GlassFormItem label="目标网段">
            <GlassInput
              v-model="ruleForm.prefix"
              placeholder="CIDR，如 100.64.0.0/16"
              @keyup.enter="saveRule"
            />
          </GlassFormItem>
          <GlassFormItem label="出口">
            <GlassSegmented
              v-model="ruleForm.outlet"
              :options="outletOptions"
            />
          </GlassFormItem>
        </GlassForm>
        <template #footer>
          <GlassButton type="info" @click="ruleDialog = false"
            >取消</GlassButton
          >
          <GlassButton type="primary" @click="saveRule">
            {{ editingIndex === -1 ? "添加" : "保存" }}
          </GlassButton>
        </template>
      </GlassDialog>
      <GlassAlert
        v-if="check"
        :type="check.conflict ? 'warning' : 'success'"
        :title="check.message"
        :closable="false"
        style="margin-bottom: var(--space-3)"
      />
      <GlassButton
        type="primary"
        :loading="applying || checking"
        :disabled="wiredSel == null || wifiSel == null || rules.length === 0"
        @click="apply"
      >
        <AppIcon name="Switch" />
        应用分流配置
      </GlassButton>
    </GlassCard>

    <GlassCard v-if="showConflictHelp" shadow="never" class="form-card">
      <template #header>IP 冲突处理</template>
      <div class="card-hint">
        两块网卡处于同一网段。任选一种方案处理后，回到上方重新检测并应用：
      </div>
      <GlassAlert
        type="info"
        :closable="false"
        style="margin-bottom: var(--space-3)"
        title="方案①：修改 WiFi 侧路由器 DHCP 网段（如改为 192.168.2.1/24），让两块网卡处在不同网段，然后重连 WiFi。"
      />
      <GlassForm label-width="90px" @submit.prevent>
        <GlassFormItem label="方案②">
          <span class="muted-text"
            >给 WiFi 网卡设置与有线不同网段的静态 IP：</span
          >
        </GlassFormItem>
        <GlassFormItem label="静态 IP">
          <GlassInput
            v-model="staticIp"
            placeholder="例如 192.168.2.100"
            style="max-width: 180px"
          />
        </GlassFormItem>
        <GlassFormItem label="掩码位数">
          <GlassInputNumber v-model="staticPrefix" :min="1" :max="32" />
        </GlassFormItem>
        <GlassFormItem label="网关">
          <GlassInput
            v-model="staticGateway"
            placeholder="例如 192.168.2.1"
            style="max-width: 180px"
          />
          <GlassButton
            type="primary"
            :loading="settingIp"
            style="margin-left: var(--space-2)"
            @click="applyStaticIp"
          >
            设置静态 IP
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>状态与还原</span>
          <div class="result-actions">
            <GlassTag v-if="status" :type="status.applied ? 'success' : 'info'">
              {{ status.applied ? "已生效" : "未生效" }}
            </GlassTag>
            <GlassButton
              type="info"
              icon="ep:refresh"
              :loading="statusLoading"
              size="small"
              @click="refreshStatus"
            >
              刷新状态
            </GlassButton>
            <GlassButton
              type="danger"
              :loading="restoring"
              size="small"
              @click="restore"
            >
              还原默认
            </GlassButton>
          </div>
        </div>
      </template>
      <div v-if="status" class="card-hint">{{ status.detail }}</div>
      <GlassButton
        type="info"
        class="btn-text"
        size="small"
        @click="toggleAudit"
      >
        {{ showAudit ? "收起审计日志" : "查看审计日志" }}
      </GlassButton>
      <template v-if="showAudit">
        <div
          class="table-scroll"
          :class="{ 'is-loading': auditLoading }"
          style="margin-top: var(--space-2)"
        >
          <GlassTable
            v-if="audit.length"
            :data="audit"
            :columns="auditColumns"
            size="small"
          >
            <template #cell-result="{ row }">
              <GlassTag :type="row.ok ? 'success' : 'danger'" size="small">
                {{ row.ok ? "成功" : "失败" }}
              </GlassTag>
            </template>
            <template #cell-commands="{ row }">
              <div v-for="(c, i) in row.commands" :key="i">{{ c }}</div>
              <div v-if="row.error" style="color: var(--danger)">
                {{ row.error }}
              </div>
            </template>
          </GlassTable>
          <div v-else class="muted-text">暂无审计记录</div>
          <GlassLoading v-if="auditLoading" :loading="true" />
        </div>
      </template>
    </GlassCard>
  </div>
</template>

<style scoped>
.table-scroll {
  position: relative;
}
.table-scroll.is-loading {
  opacity: 0.6;
}
</style>
