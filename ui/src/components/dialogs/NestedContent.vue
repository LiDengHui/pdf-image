<script setup lang="ts">
import { ref } from "vue";
import type { DialogContentProps } from "../../utils/dialog/createDialog";
import type { NestedOptions } from "../../utils/dialog/types";
// 与 index.ts 构成循环引用，但只在调用时取用，ESM 的实时绑定可安全解析
import { confirmDialog, formDialog, nestedDialog } from "../../utils/dialog";

const props =
  defineProps<DialogContentProps<string | undefined, [NestedOptions]>>();

const innerLog = ref("二级弹框：尚未调用");

async function openConfirmInside() {
  const { state } = await confirmDialog.start({
    title: "二级弹框 · 确认框",
    content: "这是从第一个弹框内部打开的弹框。",
  });
  innerLog.value = `二级确认框：state = ${state}`;
}

async function openFormInside() {
  const { state, data } = await formDialog.start({
    title: "二级弹框 · 输入框",
    placeholder: "请输入内容",
  });
  innerLog.value =
    state === "confirm"
      ? `二级输入框：data = 「${data}」`
      : `二级输入框：state = ${state}`;
}

async function openSelfInside() {
  const { state } = await nestedDialog.start({
    title: "三级弹框 · 同类型递归",
    content: "同一个正文组件再次打开自己，依赖 singleton: false。",
  });
  innerLog.value = `三级同类型弹框：state = ${state}`;
}
</script>

<template>
  <GlassDialog
    :model-value="isRevealed"
    :title="args[0]?.title ?? '第一层弹框'"
    width="460px"
    @close="close"
  >
    <p>{{ args[0]?.content ?? "在这个弹框里可以继续打开别的弹框。" }}</p>
    <div class="nested-actions">
      <GlassButton size="small" @click="openConfirmInside"
        >打开二级确认框</GlassButton
      >
      <GlassButton size="small" @click="openFormInside"
        >打开二级输入框</GlassButton
      >
      <GlassButton size="small" @click="openSelfInside"
        >再开一层同类型</GlassButton
      >
    </div>
    <GlassAlert class="nested-log" type="info" :title="innerLog" />
    <template #footer>
      <GlassButton @click="cancel">取消</GlassButton>
      <GlassButton type="primary" @click="confirm(innerLog)">确认</GlassButton>
    </template>
  </GlassDialog>
</template>

<style scoped>
.nested-actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  margin-top: 12px;
}
.nested-log {
  margin-top: 12px;
}
</style>
