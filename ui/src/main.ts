import { createApp } from "vue";
import App from "./App.vue";
import router from "./router";
import { vScrollbar } from "./utils/scrollbar";
import { DialogPlugin } from "./utils/dialog/plugin";
import "overlayscrollbars/overlayscrollbars.css";
import "./style.css";

function showFatal(message: string) {
  const el = document.querySelector("#app");
  if (!el || el.childElementCount > 0) return;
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

try {
  createApp(App)
    .use(router)
    .use(DialogPlugin)
    .directive("scrollbar", vScrollbar)
    .mount("#app");
} catch (error) {
  showFatal(String(error));
}
