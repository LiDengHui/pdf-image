<script setup lang="ts">
import {
  Plus,
  Delete,
  RefreshLeft,
  Clock,
  Search,
  Upload,
} from "@element-plus/icons-vue";
import { useLeave } from "../composables/useLeave";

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
</script>
<template>
  <div>
    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>假期额度与剩余</span>
          <div class="result-actions">
            <span class="muted-text">{{
              saving ? "保存中…" : loaded ? "已自动保存" : "加载中…"
            }}</span>
            <el-select v-model="year" style="width: 120px">
              <el-option
                v-for="y in yearOptions"
                :key="y"
                :label="`${y} 年`"
                :value="y"
              />
            </el-select>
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
          <el-radio-group v-model="quotaUnit" size="small">
            <el-radio-button value="day">天</el-radio-button>
            <el-radio-button value="hour">小时</el-radio-button>
          </el-radio-group>
          <span class="muted-text" style="margin-left: var(--space-4)"
            >每天折算</span
          >
          <el-input-number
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
          <el-button :icon="RefreshLeft" @click="resetYearQuotas">
            清空 {{ year }} 年额度
          </el-button>
        </div>
      </div>

      <el-table :data="KINDS" style="margin-top: var(--space-1)">
        <el-table-column label="假期类型" width="110">
          <template #default="{ row }">{{ row.label }}</template>
        </el-table-column>
        <el-table-column
          :label="`总额度（${quotaUnit === 'day' ? '天' : '小时'}）`"
          width="170"
        >
          <template #default="{ row }">
            <el-input-number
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
        </el-table-column>
        <el-table-column label="总额度（小时）" width="120">
          <template #default="{ row }">{{
            round2(quotaHours(row.key))
          }}</template>
        </el-table-column>
        <el-table-column label="已使用" width="150">
          <template #default="{ row }">{{
            describeHours(usedHours(row.key))
          }}</template>
        </el-table-column>
        <el-table-column label="剩余" width="150">
          <template #default="{ row }">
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
        </el-table-column>
        <el-table-column label="使用进度" min-width="160">
          <template #default="{ row }">
            <el-progress
              :percentage="usedPercent(row.key)"
              :status="progressStatus(row.key)"
              :stroke-width="10"
            />
          </template>
        </el-table-column>
      </el-table>

      <div class="muted-text" style="margin-top: var(--space-2)">
        额度统一按小时存储，切换「天 / 小时」只影响输入与显示；剩余 = 总额度 −
        已使用（仅统计当前年度）。 额度未填写时按 0
        计，剩余会显示为负数，填上总额度即恢复正常。
      </div>
    </el-card>

    <el-card shadow="never" class="form-card">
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
      <el-input
        v-model="pasteText"
        type="textarea"
        :rows="7"
        :placeholder="PASTE_SAMPLE"
        spellcheck="false"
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
          <el-button
            :icon="RefreshLeft"
            :disabled="!pasteText && !parsed.length"
            @click="clearPaste"
          >
            清空
          </el-button>
          <el-button
            type="primary"
            :icon="Search"
            :loading="parsing"
            @click="doParse"
          >
            解析
          </el-button>
          <el-button
            type="success"
            :icon="Upload"
            :disabled="parsed.length === 0"
            @click="confirmImport"
          >
            确认导入
          </el-button>
        </div>
      </div>

      <el-table
        v-if="parsed.length"
        :data="parsed"
        style="margin-top: var(--space-2)"
      >
        <el-table-column label="处理" width="90">
          <template #default="{ $index }">
            <el-tag
              size="small"
              disable-transitions
              :type="parsedActions[$index] === '覆盖' ? 'warning' : 'success'"
            >
              {{ parsedActions[$index] }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="类型" width="100">
          <template #default="{ row }">
            <el-tag size="small" disable-transitions>{{
              kindLabel(row.kind)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="date" label="日期" width="120" />
        <el-table-column label="时间段" width="150">
          <template #default="{ row }">{{ describeRange(row) }}</template>
        </el-table-column>
        <el-table-column label="时长" min-width="200">
          <template #default="{ row }">{{ describeHours(row.hours) }}</template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>请假登记</template>
      <div class="card-hint">
        支持按小时请假（例如半天 4 小时、2
        小时），也可以按天填写，登记后自动从对应额度中扣减。
        填了开始/结束时间时，同一日期同一时间段的请假会覆盖原记录；只填日期不填时段则按新增处理。
      </div>
      <el-form label-width="72px" @submit.prevent>
        <el-form-item label="假期类型">
          <el-select v-model="form.kind" style="width: 160px">
            <el-option
              v-for="k in KINDS"
              :key="k.key"
              :label="k.label"
              :value="k.key"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="请假日期">
          <el-date-picker
            v-model="form.date"
            type="date"
            value-format="YYYY-MM-DD"
            format="YYYY-MM-DD"
            placeholder="选择日期"
            style="width: 180px"
          />
        </el-form-item>
        <el-form-item label="请假时段">
          <el-time-picker
            v-model="form.start"
            value-format="HH:mm"
            format="HH:mm"
            placeholder="开始"
            style="width: 130px"
          />
          <span class="muted-text" style="margin: 0 var(--space-2)">至</span>
          <el-time-picker
            v-model="form.end"
            value-format="HH:mm"
            format="HH:mm"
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
        </el-form-item>
        <el-form-item label="请假时长">
          <el-input-number
            v-model="form.duration"
            :min="0"
            :step="form.unit === 'day' ? 0.5 : 1"
            :precision="2"
            size="small"
            style="width: 130px"
          />
          <el-radio-group
            v-model="form.unit"
            size="small"
            style="margin-left: var(--space-2)"
          >
            <el-radio-button value="hour">小时</el-radio-button>
            <el-radio-button value="day">天</el-radio-button>
          </el-radio-group>
          <span class="muted-text" style="margin-left: var(--space-3)">
            = {{ round2(toHours(Number(form.duration), form.unit)) }} 小时
          </span>
        </el-form-item>
        <el-form-item label="备注">
          <el-input
            v-model="form.note"
            placeholder="可填写事由，例如：孩子疫苗"
            maxlength="60"
            show-word-limit
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :icon="Plus" @click="addRecord"
            >登记请假</el-button
          >
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>
        <div class="result-header">
          <span>请假记录（{{ year }} 年 {{ yearRecords.length }} 条）</span>
          <div class="result-actions">
            <span class="muted-text">
              <el-icon><Clock /></el-icon>
              合计 {{ describeHours(yearUsedTotal) }}
            </span>
          </div>
        </div>
      </template>
      <el-table
        :data="yearRecords"
        empty-text="该年度还没有请假记录，可在上方「粘贴导入」或「请假登记」中添加"
      >
        <el-table-column prop="date" label="日期" width="120" />
        <el-table-column label="类型" width="100">
          <template #default="{ row }">
            <el-tag size="small" disable-transitions>{{
              kindLabel(row.kind)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="时间段" width="140">
          <template #default="{ row }">{{ describeRange(row) }}</template>
        </el-table-column>
        <el-table-column label="时长" min-width="200">
          <template #default="{ row }">{{ describeHours(row.hours) }}</template>
        </el-table-column>
        <el-table-column label="备注" min-width="160" show-overflow-tooltip>
          <template #default="{ row }">{{ row.note || "—" }}</template>
        </el-table-column>
        <el-table-column label="操作" width="90" align="center">
          <template #default="{ row }">
            <el-button
              type="danger"
              link
              :icon="Delete"
              @click="removeRecord(row.id)"
            >
              删除
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>
  </div>
</template>

<style scoped src="../assets/leave-view.css"></style>
