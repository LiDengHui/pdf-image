import { onMounted, ref } from "vue";
import { ElMessage } from "element-plus";

/**
 * 首页"带文件过来"后的轻提示。
 * 各页面的输入本身由 useSessionState 在 setup 阶段自动读取，
 * 这里只负责告诉用户"这些文件是带过来的"，避免列表凭空出现。
 */
export function useHandoffNotice(key: string) {
  const count = ref(0);
  onMounted(() => {
    try {
      const raw = sessionStorage.getItem(`dhlr:handoff:${key}`);
      if (!raw) return;
      const value = JSON.parse(raw);
      const n = typeof value === "number" ? value : Number(value) || 0;
      sessionStorage.removeItem(`dhlr:handoff:${key}`);
      if (n > 0) {
        count.value = n;
        ElMessage.info(`已从首页带入 ${n} 个文件`);
      }
    } catch {
      // 提示失败不影响功能
    }
  });
  return count;
}
