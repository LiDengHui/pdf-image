<script setup lang="ts">
import { ref, computed, nextTick } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Search, CircleClose, Refresh } from "@element-plus/icons-vue";
import { useSessionState } from "../utils/sessionState";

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
const selected = ref<ProcessInfo[]>([]);
const tableRef = ref();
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
    ElMessage.warning(`请输入${queryLabel.value}`);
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
      ElMessage.info("未查询到匹配的进程");
    } else {
      // 查询结果默认全选，方便直接批量结束
      await nextTick();
      tableRef.value?.toggleAllSelection();
    }
  } catch (e: any) {
    ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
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
  try {
    await ElMessageBox.confirm(
      `确定要强制结束 ${names}${suffix} 吗？此操作不可撤销。`,
      "确认结束进程",
      {
        type: "warning",
        confirmButtonText: "结束进程",
        cancelButtonText: "取消",
      },
    );
  } catch {
    return; // 用户取消
  }
  killing.value = true;
  try {
    const result = await invoke<string>("kill_processes", {
      pids: selected.value.map((p) => p.pid),
    });
    ElMessage.success(result);
    await search();
  } catch (e: any) {
    ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
  } finally {
    killing.value = false;
  }
}
</script>

<template>
  <div>
    <el-card shadow="never" class="form-card">
      <template #header>进程查询</template>
      <div class="card-hint">
        按端口号或程序名称查询进程，勾选后可批量结束。按端口查询会同时列出
        TCP/UDP 占用。支持多个值，用逗号（, 或 ，）隔开。
      </div>
      <el-form label-width="80px" @submit.prevent>
        <el-form-item label="查询方式">
          <el-radio-group v-model="by">
            <el-radio-button value="port">端口号</el-radio-button>
            <el-radio-button value="name">程序名称</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="queryLabel">
          <el-input
            v-model="query"
            :placeholder="queryPlaceholder"
            clearable
            style="max-width: 360px"
            @keyup.enter="search"
          />
          <el-button
            type="primary"
            :icon="Search"
            :loading="loading"
            style="margin-left: var(--space-2)"
            @click="search"
          >
            查询
          </el-button>
          <el-button
            v-if="searched"
            :icon="Refresh"
            style="margin-left: var(--space-2)"
            @click="search"
          >
            刷新
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card v-if="searched" shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>查询结果（{{ list.length }} 个进程）</span>
          <div class="result-actions">
            <span class="muted-text">已选 {{ selected.length }} 个进程</span>
            <el-button
              type="danger"
              :icon="CircleClose"
              :disabled="selected.length === 0"
              :loading="killing"
              @click="killSelected"
            >
              批量结束进程
            </el-button>
          </div>
        </div>
      </template>
      <el-table
        ref="tableRef"
        v-loading="loading"
        :data="list"
        height="360"
        @selection-change="selected = $event"
      >
        <el-table-column type="selection" width="46" />
        <el-table-column prop="pid" label="PID" width="100" sortable />
        <el-table-column prop="name" label="程序名称" show-overflow-tooltip />
        <el-table-column label="占用端口" width="130">
          <template #default="{ row }">
            <span v-if="row.ports.length" class="badge-soft info">
              {{ row.ports.join(", ") }}
            </span>
            <span v-else class="muted-text">—</span>
          </template>
        </el-table-column>
        <template #empty>未查询到匹配的进程</template>
      </el-table>
    </el-card>
  </div>
</template>
