import {
  createVNode,
  render,
  h,
  defineComponent,
  type AppContext,
  type Component,
} from "vue";
import { createTemplatePromise } from "@vueuse/core";

/** 弹框的最终状态：用户做了什么 */
export type DialogState = "confirm" | "cancel" | "close";

/** 所有弹框统一的返回结构 */
export interface DialogResult<T = unknown> {
  state: DialogState;
  data?: T;
}

/**
 * 正文组件收到的 props（插槽渲染期间 Promise 必然 pending，isRevealed 恒为 true）。
 * 正文只表达“用户做了什么”，返回值结构由基座构造，正文无法绕过。
 */
export interface DialogContentProps<T, Args extends any[]> {
  args: Args;
  isRevealed: boolean;
  /** 用户确认，可携带业务数据 */
  confirm: (data?: T) => void;
  /** 用户取消 */
  cancel: () => void;
  /** 用户关闭（关闭按钮 / 遮罩 / Esc） */
  close: () => void;
}

/** 基座返回的实例 */
export interface DialogInstance<T, Args extends any[]> {
  start: (...args: Args) => Promise<DialogResult<T>>;
  TemplatePromise: ReturnType<
    typeof createTemplatePromise<DialogResult<T>, Args>
  >;
}

let appContext: AppContext | null = null;

/** 由插件调用，保存主 app 的 context */
export function setDialogAppContext(app: { _context: AppContext }) {
  appContext = app._context;
}

/**
 * 基座工厂：传入正文组件，返回一个可直接 await 调用的弹框实例。
 * 基座负责创建 TemplatePromise、动态挂载宿主、把 resolve 包装成语义化的
 * confirm / cancel / close，保证每个弹框对外都是 { state, data } 契约。
 */
export function createDialog<T, Args extends any[] = []>(
  Content: Component,
  options: { singleton?: boolean } = {},
): DialogInstance<T, Args> {
  const TemplatePromise = createTemplatePromise<DialogResult<T>, Args>({
    singleton: options.singleton ?? true,
  });

  let mounted = false;

  function ensureMounted() {
    if (mounted) return;
    mounted = true;

    // 宿主：只做一件事——把正文组件塞进 TemplatePromise 的插槽。
    // 插槽只在 Promise pending 期间渲染，因此 isRevealed 恒为 true。
    const Host = defineComponent({
      name: "DialogHost",
      setup() {
        return () =>
          h(TemplatePromise, null, {
            default: (slotProps: any) => {
              const { resolve, args } = slotProps;

              return h(Content, {
                args,
                isRevealed: true,
                confirm: (data?: T) => resolve({ state: "confirm", data }),
                cancel: () => resolve({ state: "cancel" }),
                close: () => resolve({ state: "close" }),
              });
            },
          });
      },
    });

    const container = document.createElement("div");
    const vnode = createVNode(Host);
    if (appContext) vnode.appContext = appContext; // 继承主 app 上下文
    render(vnode, container);
    document.body.appendChild(container);
  }

  return {
    TemplatePromise,
    start: (...args: Args) => {
      ensureMounted();
      return TemplatePromise.start(...args);
    },
  };
}
