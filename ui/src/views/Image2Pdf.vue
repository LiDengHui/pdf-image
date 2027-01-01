<script setup lang="ts">
import { inject } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import FileDropZone from "../components/FileDropZone.vue";
import SortableFileList from "../components/SortableFileList.vue";
import { useSessionState } from "../utils/sessionState";
import { useHandoffNotice } from "../utils/useHandoffNotice";

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const running = inject<Ref<boolean>>("running")!;

const inputs = useSessionState<string[]>("i2p.inputs", []);
const output = useSessionState("i2p.output", "");

// 从首页带入文件时给一次轻提示
useHandoffNotice("i2p.inputs");
const dpi = useSessionState("i2p.dpi", "300");
const pageSize = useSessionState("i2p.pageSize", "original");

async function addFiles() {
  const paths = await invoke<string[]>("select_files", { filter: "images" });
  if (paths) inputs.value = [...inputs.value, ...paths];
}

async function useDir() {
  const path = await invoke<string | null>("select_folder");
  if (path) inputs.value = [path];
}

async function pickSave() {
  const base = inputs.value[0]?.split(/[\\/]/).pop() || "merged";
  const defaultName = base.replace(/\.[^.]+$/, "") + ".pdf";
  const path = await invoke<string | null>("select_save_file", {
    filter: "pdf",
    defaultName: defaultName,
  });
  if (path) output.value = path;
}

function onDrop(files: string[]) {
  const imgs = files.filter((f) => /\.(png|jpg|jpeg)$/i.test(f));
  inputs.value = [...inputs.value, ...imgs];
}

function run() {
  runCommand("image2pdf", {
    inputs: inputs.value,
    output: output.value.trim() || null,
    dpi: parseFloat(dpi.value) || 300,
    page_size: pageSize.value,
  });
}
</script>

<template>
  <div>
    <FileDropZone
      :compact="inputs.length > 0"
      title="导入图片素材"
      hint="拖入多张图片，或拖入一个目录。当前列表顺序就是输出页顺序。"
      :chips="['PNG', 'JPG', 'JPEG']"
      @drop="onDrop"
    />

    <GlassCard shadow="never" class="form-card">
      <template #header>图片列表</template>
      <div class="form-row-btns">
        <GlassButton type="info" @click="addFiles">添加文件</GlassButton>
        <GlassButton type="info" @click="useDir">使用目录</GlassButton>
        <GlassButton type="info" @click="inputs = []">清空</GlassButton>
      </div>
      <SortableFileList v-model="inputs" />
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>参数与输出</template>
      <div class="form-inline">
        <div class="form-item">
          <span class="form-label">DPI</span>
          <GlassInput v-model="dpi" style="width: 110px" />
        </div>
        <div class="form-item">
          <span class="form-label">页面模式</span>
          <GlassSegmented
            v-model="pageSize"
            :options="[
              { label: '原始尺寸', value: 'original' },
              { label: '适配 A4', value: 'a4' },
            ]"
          />
        </div>
      </div>
      <GlassForm label-width="80px">
        <GlassFormItem label="输出 PDF">
          <GlassInput
            v-model="output"
            placeholder="留空则输出到第一个输入所在目录，文件名相同、后缀为 .pdf"
            clearable
          />
          <GlassButton
            type="info"
            :disabled="running"
            style="margin-left: var(--space-2)"
            @click="pickSave"
          >
            保存为
          </GlassButton>
        </GlassFormItem>
      </GlassForm>
    </GlassCard>

    <div class="action-bar">
      <div class="muted-text">目录模式下只保留一个目录输入。</div>
      <GlassButton type="primary" :loading="running" @click="run">
        {{ running ? "执行中..." : "开始执行" }}
      </GlassButton>
    </div>
  </div>
</template>
