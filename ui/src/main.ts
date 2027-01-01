import { createApp, vaporInteropPlugin } from "vue";
import GlassUI from "@dhlx/glass-ui";
import "@dhlx/glass-ui/style.css";
import App from "./App.vue";
import router from "./router";
import { DialogPlugin } from "./utils/dialog/plugin";
import "./style.css";

// 早期探针：确认 Tauri 注入时机（诊断用）
console.info("[dhlr-boot] script start", {
  hasTauri: "__TAURI_INTERNALS__" in window,
  href: location.href,
});
window.addEventListener("DOMContentLoaded", () => {
  console.info("[dhlr-boot] DOMContentLoaded", {
    hasTauri: "__TAURI_INTERNALS__" in window,
  });
});

function showFatal(message: string) {
  const el = document.querySelector("#app");
  if (!el) return;
  // 进入这里说明 Vue 未能挂载；必须先清掉 index.html 预置的启动占位，
  // 否则用户只会看到一直转圈的「正在启动…」，也就是"白屏"。
  el.replaceChildren();
  const pre = document.createElement("pre");
  pre.style.cssText =
    "margin:0;padding:24px;font:13px/1.6 ui-monospace,monospace;color:#b42318;background:#fff;white-space:pre-wrap;word-break:break-word";
  pre.textContent = `界面启动失败\n\n${message}`;
  el.appendChild(pre);
}

window.addEventListener("error", (event) => {
  if (!event.message) return;
  showFatal(`${event.message}\n${event.filename}:${event.lineno}`);
});
window.addEventListener("unhandledrejection", (event) => {
  showFatal(`Promise 未处理：${String(event.reason)}`);
});

// 兜底：若 8 秒后 #app 里仍是预置的启动占位，说明挂载静默失败了。
// 不设这个，用户只能看到永远转圈的「正在启动…」，误以为白屏。
window.setTimeout(() => {
  const el = document.querySelector("#app");
  if (el?.querySelector(".dhlr-splash")) {
    showFatal("应用未能完成挂载（超时），请查看控制台错误信息。");
  }
}, 8000);

try {
  const app = createApp(App)
    .use(vaporInteropPlugin)
    .use(GlassUI, { locale: "zh-CN" })
    .use(router)
    .use(DialogPlugin);
  app.mount("#app");
} catch (error) {
  showFatal(String(error));
}
