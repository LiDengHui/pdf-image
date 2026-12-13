<script setup lang="ts">
import {
  ref,
  reactive,
  watch,
  onMounted,
  onBeforeUnmount,
  nextTick,
} from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Plus, Delete, RefreshLeft, Bell } from "@element-plus/icons-vue";

interface ScheduleItem {
  time: string;
  label: string;
  enabled: boolean;
}

interface ScheduleConfig {
  enabled: boolean;
  workdays_only: boolean;
  items: ScheduleItem[];
}

const DEFAULT_ITEMS: ScheduleItem[] = [
  { time: "08:00", label: "提前提醒 · 距上午开始还有 1 小时", enabled: true },
  { time: "09:00", label: "上午工作/学习开始（09:00–12:00）", enabled: true },
  { time: "12:00", label: "上午结束 · 午间休息", enabled: true },
  { time: "13:00", label: "下午开始前 1 小时提醒", enabled: true },
  { time: "14:00", label: "下午工作/学习开始（14:00–18:00）", enabled: true },
  { time: "18:00", label: "下午工作/学习结束", enabled: true },
];

const cfg = reactive<ScheduleConfig>({
  enabled: true,
  workdays_only: false,
  items: [],
});

const loaded = ref(false);
const saving = ref(false);
const testing = ref(false);
// 首次加载完成前不自动保存：避免打开页面就写盘，也避免加载失败时用默认值覆盖已有配置
let hydrated = false;
let saveTimer: ReturnType<typeof setTimeout> | null = null;

const enabledCount = () => cfg.items.filter((i) => i.enabled).length;

async function load() {
  try {
    const saved = await invoke<ScheduleConfig>("schedule_load");
    cfg.enabled = saved.enabled;
    cfg.workdays_only = saved.workdays_only;
    cfg.items = saved.items;
  } catch (e: any) {
    ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
  } finally {
    loaded.value = true;
    // 等本次赋值触发的 watch 回调走完再开启自动保存
    await nextTick();
    hydrated = true;
  }
}

// 变更即保存（防抖）
function scheduleSave() {
  if (!hydrated) return;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    saving.value = true;
    try {
      await invoke("schedule_save", { cfg: JSON.parse(JSON.stringify(cfg)) });
    } catch (e: any) {
      ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
    } finally {
      saving.value = false;
    }
  }, 400);
}

watch(
  () => ({ ...cfg, items: cfg.items.map((i) => ({ ...i })) }),
  scheduleSave,
  { deep: true },
);

function addItem() {
  cfg.items.push({ time: "09:00", label: "", enabled: true });
  scheduleSave();
}

function removeItem(index: number) {
  cfg.items.splice(index, 1);
  scheduleSave();
}

function restoreDefaults() {
  cfg.items = JSON.parse(JSON.stringify(DEFAULT_ITEMS));
  scheduleSave();
}

async function sendTest() {
  testing.value = true;
  try {
    await invoke("schedule_test");
    ElMessage.success("测试提醒已发送：系统通知可用时弹出，应用内提醒已显示");
  } catch (e: any) {
    ElMessage.error(typeof e === "string" ? e : e?.message || String(e));
  } finally {
    testing.value = false;
  }
}

onMounted(load);
onBeforeUnmount(() => {
  if (saveTimer) clearTimeout(saveTimer);
});
</script>

<template>
  <div>
    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>作息时间表</span>
          <div class="result-actions">
            <span class="muted-text">{{
              loaded ? "已启用 " + enabledCount() + " 个提醒点" : ""
            }}</span>
          </div>
        </div>
      </template>
      <div class="card-hint">
        按工作时间段规划一天的到点提醒：上午 09:00–12:00、下午 14:00–18:00，
        到点会弹出系统通知与应用内通知。提醒点可增删、改时间与文案。
      </div>

      <el-alert
        type="warning"
        :closable="false"
        style="margin-bottom: var(--space-3)"
      >
        提醒由后台定时引擎触发，需要应用保持运行（可最小化，但请勿完全退出）。
        安装版应用会弹出系统通知；开发模式下系统通知可能受系统限制，应用内提醒不受影响。
      </el-alert>

      <div class="schedule-toolbar">
        <div class="toolbar-left">
          <el-switch
            v-model="cfg.enabled"
            active-text="启用作息提醒"
            inactive-text="已停用"
            inline-prompt
          />
          <el-radio-group
            v-model="cfg.workdays_only"
            style="margin-left: var(--space-4)"
          >
            <el-radio-button :value="false">每天</el-radio-button>
            <el-radio-button :value="true"
              >仅工作日（周一~周五）</el-radio-button
            >
          </el-radio-group>
        </div>
        <div class="toolbar-right">
          <el-button :icon="Plus" @click="addItem">新增提醒</el-button>
          <el-button :icon="RefreshLeft" @click="restoreDefaults"
            >恢复默认</el-button
          >
          <el-button
            type="primary"
            :icon="Bell"
            :loading="testing"
            @click="sendTest"
          >
            发送测试提醒
          </el-button>
        </div>
      </div>

      <el-table
        :data="cfg.items"
        style="margin-top: var(--space-1)"
        empty-text="暂无提醒点，点击“新增提醒”添加"
      >
        <el-table-column label="时间" width="180">
          <template #default="{ row }">
            <el-time-picker
              v-model="row.time"
              value-format="HH:mm"
              format="HH:mm"
              placeholder="选择时间"
              style="width: 120px"
              :disabled="!cfg.enabled"
            />
          </template>
        </el-table-column>
        <el-table-column label="提醒内容" min-width="260">
          <template #default="{ row }">
            <el-input
              v-model="row.label"
              placeholder="例如：上午工作/学习开始"
              maxlength="60"
              show-word-limit
              :disabled="!cfg.enabled"
            />
          </template>
        </el-table-column>
        <el-table-column label="启用" width="90" align="center">
          <template #default="{ row }">
            <el-switch v-model="row.enabled" :disabled="!cfg.enabled" />
          </template>
        </el-table-column>
        <el-table-column label="操作" width="90" align="center">
          <template #default="{ $index }">
            <el-button
              type="danger"
              link
              :icon="Delete"
              @click="removeItem($index)"
            >
              删除
            </el-button>
          </template>
        </el-table-column>
      </el-table>

      <div class="muted-text" style="margin-top: var(--space-2)">
        应用在提醒时间之后（如 09:00
        后才打开）不会补发当天错过的提醒；次日自动恢复。
      </div>
    </el-card>
  </div>
</template>

<style scoped>
.schedule-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 12px;
}
</style>
