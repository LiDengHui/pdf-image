<script setup lang="ts">
import { inject, ref } from "vue";
import type { Ref } from "vue";

const runCommand =
  inject<(cmd: string, payload: unknown) => Promise<void>>("runCommand")!;
const running = inject<Ref<boolean>>("running")!;

const version = ref("0.1.0");

function runAddPath() {
  runCommand("add_path", {});
}
</script>

<template>
  <div>
    <el-card shadow="never" class="form-card">
      <template #header>系统维护</template>
      <div class="card-hint">把当前 dhlr 可执行目录加入当前用户的 PATH。</div>
      <el-alert
        type="info"
        :closable="false"
        style="margin-bottom: var(--space-3)"
      >
        执行后会把 dhlr 所在目录加入当前用户 PATH，新开的终端可以直接运行 dhlr。
        仅影响当前用户环境变量，不修改系统级 PATH。
      </el-alert>
      <div class="action-bar">
        <div class="muted-text">适合首次安装后做一次。</div>
        <el-button type="primary" :loading="running" @click="runAddPath">
          {{ running ? "执行中..." : "加入 PATH" }}
        </el-button>
      </div>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>关于</template>
      <el-descriptions :column="1" border>
        <el-descriptions-item label="版本">{{ version }}</el-descriptions-item>
        <el-descriptions-item label="CLI 入口">dhlr</el-descriptions-item>
        <el-descriptions-item label="功能列表">
          PDF 转图片（网格 / 分页）<br />
          图片转 PDF <br />
          PDF 合并 / 拆分 <br />
          图片合并 / 裁剪
        </el-descriptions-item>
      </el-descriptions>
    </el-card>

    <el-card shadow="never" class="form-card">
      <template #header>快捷键</template>
      <el-descriptions :column="1" border>
        <el-descriptions-item label="拖拽导入">
          所有页面都支持文件拖拽到投放区
        </el-descriptions-item>
        <el-descriptions-item label="排序调整">
          在文件列表中拖拽条目即可调整顺序
        </el-descriptions-item>
      </el-descriptions>
    </el-card>
  </div>
</template>
