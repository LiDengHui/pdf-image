import { computed, ref, watch } from "vue";

export type Appearance = "system" | "light" | "dark";

const STORAGE_KEY = "dhlr:appearance";

function readStored(): Appearance {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    if (value === "light" || value === "dark" || value === "system")
      return value;
  } catch {
    // 存储不可用时回退到跟随系统
  }
  return "system";
}

export const appearance = ref<Appearance>(readStored());

const media = window.matchMedia("(prefers-color-scheme: dark)");

export const systemDark = ref(media.matches);
media.addEventListener("change", (event) => {
  systemDark.value = event.matches;
});

export const isThemeDark = computed(() =>
  appearance.value === "system"
    ? systemDark.value
    : appearance.value === "dark",
);

export const APPEARANCE_LABELS: Record<Appearance, string> = {
  system: "跟随系统",
  light: "浅色",
  dark: "深色",
};

export function setAppearance(value: Appearance) {
  appearance.value = value;
}

export function cycleAppearance() {
  const order: Appearance[] = ["system", "light", "dark"];
  const index = order.indexOf(appearance.value);
  appearance.value = order[(index + 1) % order.length];
}

function apply() {
  const root = document.documentElement;
  if (isThemeDark.value) root.setAttribute("data-theme", "dark");
  else root.removeAttribute("data-theme");
  root.style.colorScheme = isThemeDark.value ? "dark" : "light";
}

watch(appearance, (value) => {
  try {
    localStorage.setItem(STORAGE_KEY, value);
  } catch {
    // 忽略存储失败
  }
  apply();
});

watch(systemDark, apply);
apply();
