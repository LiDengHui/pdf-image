import type { DialogResult } from "./createDialog";

/** 只在用户确认时执行回调，其余状态（cancel / close）静默跳过 */
export async function onConfirm<T>(
  promise: Promise<DialogResult<T>>,
  handler: (data: T) => void | Promise<void>,
) {
  const { state, data } = await promise;
  if (state === "confirm") await handler(data as T);
}
