<script setup lang="ts">
import { computed } from "vue";
import { GlassIcon } from "@dhlx/glass-ui";
import { GLASS_ICON_NAMES } from "../utils/icons";

const props = defineProps<{
  name: string;
  size?: "small" | "default" | "large" | number;
  spin?: boolean;
}>();

const icon = computed(() => GLASS_ICON_NAMES[props.name] ?? `ep:${props.name}`);
const glassSize = computed(() =>
  typeof props.size === "number" ? undefined : props.size,
);
const pxSize = computed(() =>
  typeof props.size === "number" ? { fontSize: `${props.size}px` } : undefined,
);
</script>

<template>
  <GlassIcon
    :icon="icon"
    :size="glassSize"
    :spin="spin"
    :style="pxSize"
    class="app-icon"
  />
</template>

<style scoped>
.app-icon {
  display: inline-block;
  width: 1em;
  height: 1em;
  flex-shrink: 0;
  vertical-align: -0.125em;
  font-size: inherit;
}
</style>
