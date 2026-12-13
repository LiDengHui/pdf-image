import { computed, ref, type ComputedRef, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ElMessage } from "element-plus";
import type { PanelPage } from "../types/pageList";
import { PREVIEW_MAX_WIDTH, type RenderedPageDto } from "../types/compose";
import type { ComposeDocs } from "./useComposeDocs";

export interface ComposePreview {
  previewSrc: Ref<string>;
  previewLabel: Ref<string>;
  previewLoading: Ref<boolean>;
  previewZoom: Ref<number>;
  previewZoomPercent: ComputedRef<number>;
  previewBox: Ref<HTMLDivElement | null>;
  previewVisible: Ref<boolean>;
  previewItem: (item: PanelPage) => void;
  zoom: (delta: number) => void;
}

export function useComposePreview(core: ComposeDocs): ComposePreview {
  const docs = core.docs;
  const previewSrc = ref("");
  const previewLabel = ref("");
  const previewLoading = ref(false);
  const previewZoom = ref(1);
  const previewZoomPercent = computed({
    get: () => Math.round(previewZoom.value * 100),
    set: (value: number) => {
      previewZoom.value = Math.min(3, Math.max(1, value / 100));
    },
  });
  const previewBox = ref<HTMLDivElement | null>(null);
  const previewVisible = ref(false);

  function previewItem(item: PanelPage) {
    if (item.kind === "image") {
      previewLabel.value = core.labelOf(item, 0);
      previewSrc.value = core.asset(item.path);
      previewVisible.value = true;
      return;
    }
    const state = docs.value[item.sourceDoc];
    if (!state) return;
    previewLabel.value = `${state.label} · 第 ${item.page} 页`;
    previewVisible.value = true;
    previewLoading.value = true;
    const width = Math.min(
      PREVIEW_MAX_WIDTH,
      Math.max(
        600,
        Math.round(
          (previewBox.value?.clientWidth || 900) *
            window.devicePixelRatio *
            previewZoom.value,
        ),
      ),
    );
    invoke<RenderedPageDto>("pdf_print_render_page", {
      input: state.workPath,
      page: item.page,
      width,
      quality: "preview",
    })
      .then((rendered) => {
        previewSrc.value = core.asset(rendered.path);
      })
      .catch((error) => ElMessage.error(String(error)))
      .finally(() => {
        previewLoading.value = false;
      });
  }

  function zoom(delta: number) {
    previewZoom.value = Math.min(
      3,
      Math.max(1, Number((previewZoom.value + delta).toFixed(2))),
    );
  }

  return {
    previewSrc,
    previewLabel,
    previewLoading,
    previewZoom,
    previewZoomPercent,
    previewBox,
    previewVisible,
    previewItem,
    zoom,
  };
}
