import { confirmDialog } from "./dialog";
import type { ConfirmOptions } from "./dialog/types";

/** 玻璃确认框：返回 true 表示用户确认。 */
export async function confirmAction(options: ConfirmOptions): Promise<boolean> {
  const { state } = await confirmDialog.start(options);
  return state === "confirm";
}

/** 便捷重载：直接传标题和正文。 */
export function confirmMessage(
  content: string,
  title: string,
  options: Omit<ConfirmOptions, "content" | "title"> = {},
) {
  return confirmAction({ title, content, ...options });
}
