<script setup lang="ts">
import { ref, computed } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useSessionState } from "../utils/sessionState";
import { toast } from "../utils/feedback";
import { confirmAction } from "../utils/confirm";

interface ProcessInfo {
  pid: number;
  name: string;
  ports: number[];
}

const by = useSessionState<"port" | "name">("proc.by", "port", {
  storage: "local",
});
const portQuery = useSessionState("proc.query.port", "", { storage: "local" });
const nameQuery = useSessionState("proc.query.name", "", { storage: "local" });
// 按查询方式桥接到对应的持久化值，切换方式时回填该方式最后一次的输入
const query = computed({
  get: () => (by.value === "port" ? portQuery.value : nameQuery.value),
  set: (v: string) => {
    if (by.value === "port") {
      portQuery.value = v;
    } else {
      nameQuery.value = v;
    }
  },
});
const list = ref<ProcessInfo[]>([]);
const selectedKeys = ref<(string | number)[]>([]);
const selected = computed(() =>
  list.value.filter((p) => selectedKeys.value.includes(p.pid)),
);
const columns = [
  { prop: "pid", label: "PID", width: 100, sortable: true },
  { prop: "name", label: "程序名称" },
  { prop: "ports", label: "占用端口", width: 130 },
];
const byOptions = [
  { label: "端口号", value: "port" },
  { label: "程序名称", value: "name" },
];
const loading = ref(false);
const killing = ref(false);
const searched = ref(false);

const queryLabel = computed(() =>
  by.value === "port" ? "端口号" : "程序名称",
);
const queryPlaceholder = computed(() =>
  by.value === "port"
    ? "例如 8080，多个用逗号隔开：8080, 3306"
    : "例如 chrome（模糊匹配，不区分大小写），多个用逗号隔开：python, chrome",
);

async function search() {
  if (!query.value.trim()) {
    toast.warning(`请输入${queryLabel.value}`);
    return;
  }
  loading.value = true;
  searched.value = false;
  try {
    list.value = await invoke<ProcessInfo[]>("query_processes", {
      query: query.value.trim(),
      by: by.value,
    });
    searched.value = true;
    if (list.value.length === 0) {
      toast.info("未查询到匹配的进程");
    } else {
      // 查询结果默认全选，方便直接批量结束
      selectedKeys.value = list.value.map((p) => p.pid);
    }
  } catch (e: any) {
    toast.error(typeof e === "string" ? e : e?.message || String(e));
    list.value = [];
  } finally {
    loading.value = false;
  }
}

async function killSelected() {
  if (selected.value.length === 0) return;
  const names = selected.value
    .slice(0, 5)
    .map((p) => `${p.name} (PID ${p.pid})`)
    .join("、");
  const suffix =
    selected.value.length > 5 ? ` 等 ${selected.value.length} 个进程` : "";
  const proceed = await confirmAction({
    title: "确认结束进程",
    content: `确定要强制结束 ${names}${suffix} 吗？此操作不可撤销。`,
    type: "warning",
    confirmText: "结束进程",
    cancelText: "取消",
  });
  if (!proceed) return;
  killing.value = true;
  try {
    const result = await invoke<string>("kill_processes", {
      pids: selected.value.map((p) => p.pid),
    });
    toast.success(result);
    await search();
  } catch (e: any) {
    toast.error(typeof e === "string" ? e : e?.message || String(e));
  } finally {
    killing.value = false;
  }
}
</script>

<template>
  <div>
    <GlassCard shadow="never" class="form-card">
      <template #header>进程查询</template>

      <div class="card-hint">
        按端口号或程序名称查询进程，勾选后可批量结束。按端口查询会同时列出
        TCP/UDP 占用。支持多个值，用逗号（, 或 ，）隔开。
      </div>
      <GlassForm label-width="80px" @submit.prevent>
        <GlassFormItem label="查询方式">
          <GlassSegmented v-model="by" :options="byOptions" />
        </GlassFormItem>
        <GlassFormItem :label="queryLabel">
          <GlassInput
            v-model="query"
            :placeholder="queryPlaceholder"
            clearable
            style="max-width: 360px"
            @keyup.enter="search"
          />
          <GlassButton
            type="primary"
            icon="ep:search"
            :loading="loading"
            style="margin-left: var(--space-2)"
            @click="search"
          >
            查询
          </GlassButton>
          <GlassButton
            v-if="searched"
            type="info"
            icon="ep:refresh"
            style="margin-left: var(--space-2)"
            @click="search"
          >
            刷新
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard v-if="searched" shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>查询结果（{{ list.length }} 个进程）</span>
          <div class="result-actions">
            <span class="muted-text">已选 {{ selected.length }} 个进程</span>
            <GlassButton
              type="danger"
              icon="ep:circle-close"
              :disabled="selected.length === 0"
              :loading="killing"
              @click="killSelected"
            >
              批量结束进程
            </GlassButton>
          </div>
        </div>
      </template>
      <div class="table-scroll" :class="{ 'is-loading': loading }">
        <GlassTable
          :data="list"
          :columns="columns"
          row-key="pid"
          selection
          v-model:selected-keys="selectedKeys"
          empty-text="未查询到匹配的进程"
        >
          <template #cell-ports="{ row }">
            <span v-if="row.ports.length" class="badge-soft info">
              {{ row.ports.join(", ") }}
            </span>
            <span v-else class="muted-text">—</span>
          </template>
        </GlassTable>
        <GlassLoading v-if="loading" :loading="true" text="查询中..." />
      </div>
    </GlassCard>
  </div>
</template>

<style scoped>
.table-scroll {
  position: relative;
  max-height: 360px;
  overflow: auto;
}
.table-scroll.is-loading {
  opacity: 0.6;
}
</style>
