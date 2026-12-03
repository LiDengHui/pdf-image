import { createDialog } from "./createDialog";
import ConfirmContent from "../../components/dialogs/ConfirmContent.vue";
import FormContent from "../../components/dialogs/FormContent.vue";
import NestedContent from "../../components/dialogs/NestedContent.vue";
import type { ConfirmOptions, FormOptions, NestedOptions } from "./types";

export type { DialogResult, DialogState } from "./createDialog";
export { onConfirm } from "./onConfirm";

/** 确认框：无业务数据，T = undefined */
export const confirmDialog = createDialog<undefined, [ConfirmOptions]>(
  ConfirmContent,
);

/** 表单框：携带输入的字符串，T = string；允许同时打开多个 */
export const formDialog = createDialog<string, [FormOptions]>(FormContent, {
  singleton: false,
});

/**
 * 嵌套框：正文内部会再打开其他弹框，返回内层操作结果的描述字符串。
 * 必须 singleton: false —— 否则递归打开自己时会复用同一个实例。
 */
export const nestedDialog = createDialog<string | undefined, [NestedOptions]>(
  NestedContent,
  {
    singleton: false,
  },
);
