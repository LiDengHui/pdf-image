<script setup lang="ts">
import { Refresh, Switch } from "@element-plus/icons-vue";
import { isMac } from "../utils/platform";
import { useNetworkSplit } from "../composables/useNetworkSplit";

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
