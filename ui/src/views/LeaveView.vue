<script setup lang="ts">
import { computed } from "vue";
import { useLeave } from "../composables/useLeave";
import AppIcon from "../components/AppIcon.vue";

const {
  addRecord,
  cfg,
  clearPaste,
  confirmImport,
  describeHours,
  describeRange,
  doParse,
  form,
  formSpan,
  hoursPerDay,
  kindLabel,
  KINDS,
  loaded,
  onQuotaChange,
  parsed,
  parsedActions,
  parsing,
  PASTE_SAMPLE,
  pasteText,
  progressStatus,
  quotaHours,
  quotaInput,
  quotaUnit,
  remainingHours,
  removeRecord,
  resetYearQuotas,
  saving,
  toHours,
  toUnit,
  round2,
  usedHours,
  usedPercent,
  year,
  yearOptions,
  yearRecords,
  yearUsedTotal,
} = useLeave();

const yearSelectOptions = computed(() =>
  yearOptions.value.map((y) => ({ label: `${y} 年`, value: y })),
);
const quotaUnitOptions = [
  { label: "天", value: "day" },
  { label: "小时", value: "hour" },
];
const formUnitOptions = [
  { label: "小时", value: "hour" },
  { label: "天", value: "day" },
];
const kindSelectOptions = computed(() =>
  KINDS.map((k) => ({ label: k.label, value: k.key })),
);
const kindColumns = computed(() => [
  { prop: "label", label: "假期类型", width: 110 },
  {
    prop: "quota",
    label: `总额度（${quotaUnit.value === "day" ? "天" : "小时"}）`,
    width: 170,
  },
  { prop: "quotaHours", label: "总额度（小时）", width: 120 },
  { prop: "used", label: "已使用", width: 150 },
  { prop: "remaining", label: "剩余", width: 150 },
  { prop: "percent", label: "使用进度" },
]);
const parsedColumns = [
  { prop: "action", label: "处理", width: 90 },
  { prop: "kind", label: "类型", width: 100 },
  { prop: "date", label: "日期", width: 120 },
  { prop: "range", label: "时间段", width: 150 },
  { prop: "hours", label: "时长" },
];
const recordColumns = [
  { prop: "date", label: "日期", width: 120 },
  { prop: "kind", label: "类型", width: 100 },
  { prop: "range", label: "时间段", width: 140 },
  { prop: "hours", label: "时长" },
  { prop: "note", label: "备注", width: 160 },
  { prop: "actions", label: "操作", width: 90, align: "center" as const },
];
</script>
<template>
  <div>
    <GlassCard shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>假期额度与剩余</span>
          <div class="result-actions">
            <span class="muted-text">{{
              saving ? "保存中…" : loaded ? "已自动保存" : "加载中…"
            }}</span>
            <GlassSelect
              v-model="year"
              :options="yearSelectOptions"
              style="width: 120px"
            />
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
          <GlassSegmented
            v-model="quotaUnit"
            :options="quotaUnitOptions"
            size="small"
          />
          <span class="muted-text" style="margin-left: var(--space-4)"
            >每天折算</span
          >
          <GlassInputNumber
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
          <GlassButton type="info" @click="resetYearQuotas">
            <AppIcon name="RefreshLeft" />
            清空 {{ year }} 年额度
          </GlassButton>
        </div>
      </div>

      <GlassTable
        :data="KINDS"
        :columns="kindColumns"
        row-key="key"
        style="margin-top: var(--space-1)"
      >
        <template #cell-quota="{ row }">
          <GlassInputNumber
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
        <template #cell-quotaHours="{ row }">{{
          round2(quotaHours(row.key))
        }}</template>
        <template #cell-used="{ row }">{{
          describeHours(usedHours(row.key))
        }}</template>
        <template #cell-remaining="{ row }">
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
        <template #cell-percent="{ row }">
          <GlassProgress
            :percentage="usedPercent(row.key)"
            :status="progressStatus(row.key)"
          />
        </template>
      </GlassTable>

      <div class="muted-text" style="margin-top: var(--space-2)">
        额度统一按小时存储，切换「天 / 小时」只影响输入与显示；剩余 = 总额度 −
        已使用（仅统计当前年度）。 额度未填写时按 0
        计，剩余会显示为负数，填上总额度即恢复正常。
      </div>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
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
      <GlassTextarea
        v-model="pasteText"
        :rows="7"
        :placeholder="PASTE_SAMPLE"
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
          <GlassButton
            type="info"
            :disabled="!pasteText && !parsed.length"
            @click="clearPaste"
          >
            <AppIcon name="RefreshLeft" />
            清空
          </GlassButton>
          <GlassButton
            type="primary"
            icon="ep:search"
            :loading="parsing"
            @click="doParse"
          >
            解析
          </GlassButton>
          <GlassButton
            type="success"
            icon="ep:upload"
            :disabled="parsed.length === 0"
            @click="confirmImport"
          >
            确认导入
          </GlassButton>
        </div>
      </div>

      <GlassTable
        v-if="parsed.length"
        :data="parsed"
        :columns="parsedColumns"
        style="margin-top: var(--space-2)"
      >
        <template #cell-action="{ index }">
          <GlassTag
            size="small"
            :type="parsedActions[index] === '覆盖' ? 'warning' : 'success'"
          >
            {{ parsedActions[index] }}
          </GlassTag>
        </template>
        <template #cell-kind="{ row }">
          <GlassTag size="small">{{ kindLabel(row.kind) }}</GlassTag>
        </template>
        <template #cell-range="{ row }">{{ describeRange(row) }}</template>
        <template #cell-hours="{ row }">{{
          describeHours(row.hours)
        }}</template>
      </GlassTable>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>请假登记</template>
      <div class="card-hint">
        支持按小时请假（例如半天 4 小时、2
        小时），也可以按天填写，登记后自动从对应额度中扣减。
        填了开始/结束时间时，同一日期同一时间段的请假会覆盖原记录；只填日期不填时段则按新增处理。
      </div>
      <GlassForm label-width="72px" @submit.prevent>
        <GlassFormItem label="假期类型">
          <GlassSelect
            v-model="form.kind"
            :options="kindSelectOptions"
            style="width: 160px"
          />
        </GlassFormItem>
        <GlassFormItem label="请假日期">
          <GlassDatePicker
            v-model="form.date"
            placeholder="选择日期"
            style="width: 180px"
          />
        </GlassFormItem>
        <GlassFormItem label="请假时段">
          <GlassTimePicker
            v-model="form.start"
            placeholder="开始"
            style="width: 130px"
          />
          <span class="muted-text" style="margin: 0 var(--space-2)">至</span>
          <GlassTimePicker
            v-model="form.end"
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
        </GlassFormItem>
        <GlassFormItem label="请假时长">
          <GlassInputNumber
            v-model="form.duration"
            :min="0"
            :step="form.unit === 'day' ? 0.5 : 1"
            :precision="2"
            size="small"
            style="width: 130px"
          />
          <GlassSegmented
            v-model="form.unit"
            :options="formUnitOptions"
            size="small"
            style="margin-left: var(--space-2)"
          />
          <span class="muted-text" style="margin-left: var(--space-3)">
            = {{ round2(toHours(Number(form.duration), form.unit)) }} 小时
          </span>
        </GlassFormItem>
        <GlassFormItem label="备注">
          <GlassInput
            v-model="form.note"
            placeholder="可填写事由，例如：孩子疫苗"
            maxlength="60"
          />
        </GlassFormItem>
        <GlassFormItem>
          <GlassButton type="primary" icon="ep:plus" @click="addRecord"
            >登记请假</GlassButton
          >
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>请假记录（{{ year }} 年 {{ yearRecords.length }} 条）</span>
          <div class="result-actions">
            <span class="muted-text">
              <AppIcon name="Clock" />
              合计 {{ describeHours(yearUsedTotal) }}
            </span>
          </div>
        </div>
      </template>
      <GlassTable
        :data="yearRecords"
        :columns="recordColumns"
        row-key="id"
        empty-text="该年度还没有请假记录，可在上方「粘贴导入」或「请假登记」中添加"
      >
        <template #cell-kind="{ row }">
          <GlassTag size="small">{{ kindLabel(row.kind) }}</GlassTag>
        </template>
        <template #cell-range="{ row }">{{ describeRange(row) }}</template>
        <template #cell-hours="{ row }">{{
          describeHours(row.hours)
        }}</template>
        <template #cell-note="{ row }">{{ row.note || "—" }}</template>
        <template #cell-actions="{ row }">
          <GlassButton
            type="danger"
            class="btn-text"
            icon="ep:delete"
            @click="removeRecord(row.id)"
          >
            删除
          </GlassButton>
        </template>
      </GlassTable>
    </GlassCard>
  </div>
</template>

<style scoped src="../assets/leave-view.css"></style>
