import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface PreviewItem {
  label: string;
  path: string;
  width: number;
  height: number;
}

type PreviewKind = "pdf_merge" | "pdf_split" | "image_merge" | "image_crop";

interface PreviewPayload {
  kind: PreviewKind;
  [key: string]: unknown;
}

/** 统一的"执行前预览"状态：生成结果到缓存目录，返回图片项供展示。 */
export function useOperationPreview() {
  const previewItems = ref<PreviewItem[]>([]);
  const previewLoading = ref(false);
  const previewError = ref("");

  async function refreshPreview(payload: PreviewPayload) {
    previewLoading.value = true;
    previewError.value = "";
    try {
      const result = await invoke<{
        items: PreviewItem[];
        outputs: string[];
      }>("preview_operation", { payload });
      previewItems.value = result.items;
    } catch (error) {
      previewItems.value = [];
      previewError.value = String(error);
    } finally {
      previewLoading.value = false;
    }
  }

  function clearPreview() {
    previewItems.value = [];
    previewError.value = "";
  }

  return {
    previewItems,
    previewLoading,
    previewError,
    refreshPreview,
    clearPreview,
  };
}
