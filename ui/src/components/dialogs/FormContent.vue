<script setup lang="ts">
import { ref } from "vue";
import type { DialogContentProps } from "../../utils/dialog/createDialog";
import type { FormOptions } from "../../utils/dialog/types";

const props = defineProps<DialogContentProps<string, [FormOptions]>>();

const value = ref(props.args[0]?.defaultValue ?? "");

function handleConfirm() {
  if (!value.value.trim()) return;
  props.confirm(value.value);
}
</script>

<template>
  <GlassDialog
    :model-value="isRevealed"
    :title="args[0]?.title ?? '请输入'"
    width="420px"
    @close="close"
  >
    <GlassInput
      v-model="value"
      :placeholder="args[0]?.placeholder ?? '请输入'"
      @keyup.enter="handleConfirm"
    />
    <template #footer>
      <GlassButton @click="cancel">取消</GlassButton>
      <GlassButton type="primary" @click="handleConfirm">确认</GlassButton>
    </template>
  </GlassDialog>
</template>
