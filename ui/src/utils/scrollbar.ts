import { OverlayScrollbars } from "overlayscrollbars";
import type { Directive } from "vue";

/**
 * v-scrollbar：把原生滚动条替换为 mac 风 overlay 滚动条。
 * - 悬浮在内容之上，不占布局空间
 * - 鼠标离开后自动隐藏（autoHide: "leave"）
 * - 实例挂在元素 __os 属性上，供需要编程滚动的场景取用
 *   （如 StatusPanel 的日志自动滚到底部）
 */
export const vScrollbar: Directive<HTMLElement> = {
  mounted(el) {
    const instance = OverlayScrollbars(el, {
      overflow: { x: "hidden" },
      scrollbars: {
        theme: "os-theme-mac",
        autoHide: "leave",
        autoHideDelay: 600,
        clickScroll: true,
      },
    });
    (el as any).__os = instance;
  },
  unmounted(el) {
    (el as any).__os?.destroy();
    delete (el as any).__os;
  },
};
