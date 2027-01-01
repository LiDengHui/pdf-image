<script setup lang="ts">
import type { DialogContentProps } from "../../utils/dialog/createDialog";
import type { ConfirmOptions } from "../../utils/dialog/types";

defineProps<DialogContentProps<undefined, [ConfirmOptions]>>();
</script>

<template>
  <GlassDialog
    :model-value="isRevealed"
    :title="args[0]?.title ?? '提示'"
    :width="args[0]?.width ?? '420px'"
    @close="close"
  >
    <p>{{ args[0]?.content }}</p>
    <template #footer>
      <GlassButton @click="cancel">
        {{ args[0]?.cancelText ?? "取消" }}
      </GlassButton>
      <GlassButton type="primary" @click="confirm()">
        {{ args[0]?.confirmText ?? "确认" }}
      </GlassButton>
    </template>
  </GlassDialog>
</template>
