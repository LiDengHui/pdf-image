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

function runRemovePath() {
  runCommand("remove_path", {});
}
</script>

<template>
  <div>
    <GlassCard shadow="never" class="form-card">
      <template #header>系统维护</template>

      <div class="card-hint">
        把 dhlr 命令安装到终端 PATH，或从 PATH 中移除。
      </div>
      <GlassAlert
        type="info"
        :closable="false"
        style="margin-bottom: var(--space-3)"
        title="Windows 会写入当前用户的 PATH 环境变量；macOS 会创建 /usr/local/bin/dhlr 链接（需要管理员授权）。安装完成后新开的终端可以直接运行 dhlr。"
      />
      <div class="action-bar">
        <div class="muted-text">适合首次安装后做一次。</div>
        <GlassButton type="primary" :loading="running" @click="runAddPath">
          {{ running ? "执行中..." : "加入 PATH" }}
        </GlassButton>
        <GlassButton type="info" :loading="running" @click="runRemovePath">
          从 PATH 移除
        </GlassButton>
      </div>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>关于</template>
      <dl class="desc-list">
        <div class="desc-row">
          <dt>版本</dt>
          <dd>{{ version }}</dd>
        </div>
        <div class="desc-row">
          <dt>CLI 入口</dt>
          <dd>dhlr</dd>
        </div>
        <div class="desc-row">
          <dt>功能列表</dt>
          <dd>
            PDF 转图片（网格 / 分页）<br />
            图片转 PDF <br />
            PDF 合并 / 拆分 <br />
            图片合并 / 裁剪
          </dd>
        </div>
      </dl>
    </GlassCard>

    <GlassCard shadow="never" class="form-card">
      <template #header>快捷键</template>
      <dl class="desc-list">
        <div class="desc-row">
          <dt>拖拽导入</dt>
          <dd>所有页面都支持文件拖拽到投放区</dd>
        </div>
        <div class="desc-row">
          <dt>排序调整</dt>
          <dd>在文件列表中拖拽条目即可调整顺序</dd>
        </div>
      </dl>
    </GlassCard>
  </div>
</template>

<style scoped>
.desc-list {
  margin: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  overflow: hidden;
}
.desc-row {
  display: grid;
  grid-template-columns: 140px 1fr;
  border-bottom: 1px solid var(--border);
}
.desc-row:last-child {
  border-bottom: none;
}
.desc-row dt {
  padding: 10px 12px;
  background: var(--control-fill);
  font-weight: 500;
}
.desc-row dd {
  padding: 10px 12px;
  margin: 0;
}
</style>
