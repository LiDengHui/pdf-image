<script setup lang="ts">
import { computed, inject, ref } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import AppIcon from "../components/AppIcon.vue";
import { toast } from "../utils/feedback";
import FileDropZone from "../components/FileDropZone.vue";
import { useSessionState } from "../utils/sessionState";
import { useHandoffNotice } from "../utils/useHandoffNotice";

interface Word2PdfResultDto {
  converted: string[];
  skipped: string[];
}

const running = inject<Ref<boolean>>("running")!;
const pushLog = inject<((message: string) => void) | null>("pushLog", null);

const inputs = useSessionState<string[]>("word2pdf.inputs", []);
const pageSize = useSessionState("word2pdf.pageSize", "a4");

// 从首页带入文件时给一次轻提示
useHandoffNotice("word2pdf.inputs");
const skipExisting = useSessionState("word2pdf.skipExisting", false);
const result = ref<Word2PdfResultDto | null>(null);
const busy = ref(false);

const docxFiles = computed(() =>
  inputs.value.filter((path) => path.toLowerCase().endsWith(".docx")),
);
const directoryInputs = computed(() =>
  inputs.value.filter((path) => !/\.[^\\/]+$/.test(path)),
);
const targetCount = computed(() => {
  if (directoryInputs.value.length > 0)
    return `目录：${directoryInputs.value[0]}`;
  return `${docxFiles.value.length} 个文件`;
});

async function pickFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "docx" });
  if (paths?.length) inputs.value = [...inputs.value, ...paths];
}

async function pickFolder() {
  const path = await invoke<string | null>("select_folder");
  if (path) inputs.value = [path];
}

function onDrop(files: string[]) {
  const accepted = files.filter((file) => {
    if (file.toLowerCase().endsWith(".docx")) return true;
    // 目录在 Tauri 拖放里也会以路径形式进来，保留无扩展名的项
    return !/\.[^\\/]+$/.test(file);
  });
  if (accepted.length) inputs.value = [...inputs.value, ...accepted];
}

async function convert() {
  if (inputs.value.length === 0) {
    toast.warning("请先选择 Word 文件或目录");
    return;
  }
  busy.value = true;
  result.value = null;
  try {
    const output = await invoke<Word2PdfResultDto>("word2pdf", {
      payload: {
        inputs: inputs.value,
        skip_existing: skipExisting.value,
        page_size: pageSize.value,
        margin: 18,
      },
    });
    result.value = output;
    pushLog?.(`转换完成：${output.converted.length} 个`);
    toast.success(
      output.converted.length > 0
        ? `已生成 ${output.converted.length} 个 PDF`
        : "没有需要转换的文件",
    );
  } catch (error) {
    toast.error(String(error));
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="inputs.length > 0"
      title="导入 Word 文件或目录"
      hint="支持单个 .docx、多个 .docx，或一个目录批量转换。"
      :chips="['单个转换', '目录批量', '同名同目录输出']"
      @drop="onDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>输入</template>
      <div class="form-row-btns">
        <GlassButton type="info" @click="pickFiles">
          <AppIcon name="Document" />
          选择 Word 文件
        </GlassButton>
        <GlassButton type="info" @click="pickFolder">
          <AppIcon name="FolderOpened" />
          选择目录
        </GlassButton>
        <GlassButton type="info" @click="inputs = []">清空</GlassButton>
      </div>

      <div v-if="inputs.length === 0" class="empty muted-text">
        尚未选择输入。
      </div>
      <ul v-else class="input-list">
        <li v-for="path in inputs" :key="path" :title="path">{{ path }}</li>
      </ul>

      <div class="summary muted-text">
        当前：{{ targetCount }}；输出与源文件同名、同目录（扩展名改为 .pdf）。
      </div>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>参数</template>
      <div class="form-inline">
        <div class="form-item">
          <span class="form-label">纸张</span>
          <GlassSegmented
            v-model="pageSize"
            :options="[
              { label: 'A4', value: 'a4' },
              { label: 'Letter', value: 'letter' },
            ]"
          />
        </div>
        <div class="form-item">
          <span class="form-label">已存在 PDF</span>
          <GlassCheckbox v-model="skipExisting" label="跳过不覆盖" />
        </div>
      </div>
    </GlassCard>

    <div class="action-bar">
      <div>
        <div class="action-title">开始转换</div>
        <div class="muted-text">
          每个 Word 各自生成一个 PDF，不合并；目录输入会转换其中全部 .docx。
        </div>
      </div>
      <GlassButton
        type="primary"
        :loading="busy || running"
        :disabled="inputs.length === 0"
        @click="convert"
      >
        {{ busy ? "转换中..." : "开始转换" }}
      </GlassButton>
    </div>

    <GlassCard v-if="result" shadow="never" class="form-card">
      <template #header>结果</template>
      <div class="summary muted-text">
        生成 {{ result.converted.length }} 个，跳过
        {{ result.skipped.length }} 个。
      </div>
      <ul class="input-list">
        <li v-for="path in result.converted" :key="path">{{ path }}</li>
      </ul>
    </GlassCard>
  </div>
</template>

<style scoped>
.form-row-btns {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.input-list {
  margin: 12px 0 0;
  padding-left: 18px;
  max-height: 220px;
  overflow-y: auto;
  font-size: var(--font-sm);
  color: var(--muted);
  word-break: break-all;
}
.input-list li {
  line-height: 1.7;
}
.summary {
  margin-top: 12px;
}
.empty {
  margin-top: 12px;
}
</style>
