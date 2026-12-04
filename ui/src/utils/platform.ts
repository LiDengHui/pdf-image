/**
 * 平台探测。优先用 Tauri 注入的 USER_AGENT 信息，浏览器预览时退回 UA 判断。
 * 只做"外壳怎么画"的决策，不承载业务逻辑。
 */
const ua = navigator.userAgent.toLowerCase();

export const isMac = ua.includes("mac os x") || ua.includes("macintosh");
export const isWindows = ua.includes("windows");
export const isLinux = ua.includes("linux") && !ua.includes("android");

/** macOS 用红绿灯 + 覆盖式标题栏；Windows/Linux 用系统原生标题栏。 */
export const chrome = isMac ? "mac" : isWindows ? "windows" : "other";

/**
 * 当前外壳模式：
 * - mac：Tauri titleBarStyle=Overlay，标题栏让出左 78px 给红绿灯
 * - native：Windows/Linux 使用系统原生标题栏，页面内不再重复绘制窗口按钮
 */
export const shellMode: "overlay" | "native" = isMac ? "overlay" : "native";
