<script setup lang="ts">
import { ref } from "vue";
import { ElMessage } from "element-plus";
import {
  confirmDialog,
  formDialog,
  nestedDialog,
  onConfirm,
} from "../utils/dialog";

const lastResult = ref("尚未调用");

async function handleConfirm() {
  const { state } = await confirmDialog.start({
    title: "确认删除",
    content: "删除后不可恢复，确定吗？",
  });
  lastResult.value = `确认框：state = ${state}`;
  if (state === "confirm") ElMessage.success("已确认");
}

async function handleForm() {
  const { state, data } = await formDialog.start({
    title: "重命名",
    label: "新名称",
    placeholder: "请输入新名称",
    defaultValue: "未命名",
  });
  lastResult.value =
    state === "confirm"
      ? `输入框：state = confirm, data = 「${data}」`
      : `输入框：state = ${state}`;
  if (state === "confirm" && data) ElMessage.success(`新名称：${data}`);
}

async function handleChain() {
  const { state, data } = await formDialog.start({
    title: "第一步：输入名称",
    placeholder: "请输入名称",
  });
  if (state !== "confirm" || !data) {
    lastResult.value = `连续调用：第一步 state = ${state}`;
    return;
  }
  const second = await confirmDialog.start({
    title: "第二步：确认",
    content: `确定使用「${data}」吗？`,
  });
  lastResult.value = `连续调用：第二步 state = ${second.state}`;
  if (second.state === "confirm") {
    lastResult.value = `连续调用：确认使用「${data}」`;
    ElMessage.success(`已使用：${data}`);
  }
}

async function handleOnConfirm() {
  await onConfirm(
    formDialog.start({ title: "onConfirm 助手", placeholder: "请输入内容" }),
    (text) => {
      lastResult.value = `onConfirm：仅在 confirm 时执行回调，data = 「${text}」`;
      ElMessage.success(`回调执行：${text}`);
    },
  );
  if (!lastResult.value.startsWith("onConfirm")) {
    lastResult.value = "onConfirm：取消或关闭，回调未执行";
  }
}

async function handleNested() {
  const { state, data } = await nestedDialog.start({
    title: "第一层弹框",
    content: "在这个弹框里继续打开别的弹框，二级弹框会叠在它上面。",
  });
  lastResult.value =
    state === "confirm"
      ? `嵌套框：state = confirm，内层结果「${data}」`
      : `嵌套框：state = ${state}`;
}
</script>

<template>
  <div class="dialog-demo">
    <el-card shadow="never">
      <template #header>弹框服务 Demo（统一返回 { state, data }）</template>
      <div class="demo-actions">
        <el-button type="danger" plain @click="handleConfirm">确认框</el-button>
        <el-button type="primary" plain @click="handleForm">输入框</el-button>
        <el-button plain @click="handleChain"
          >连续调用（输入 → 确认）</el-button
        >
        <el-button plain @click="handleOnConfirm">onConfirm 助手</el-button>
        <el-button type="warning" plain @click="handleNested"
          >弹框内再开弹框</el-button
        >
      </div>
      <el-alert
        class="demo-result"
        type="info"
        :closable="false"
        :title="lastResult"
      />
      <p class="demo-hint">
        state 取值：confirm（确认）、cancel（点取消）、close（关闭按钮 / 遮罩 /
        Esc）。
      </p>
    </el-card>
  </div>
</template>

<style scoped>
.dialog-demo {
  max-width: 640px;
}
.demo-actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.demo-result {
  margin-top: 12px;
}
.demo-hint {
  margin: 8px 0 0;
  color: var(--el-text-color-secondary);
  font-size: 12px;
}
</style>
