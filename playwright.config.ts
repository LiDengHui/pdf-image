import { defineConfig, devices } from "@playwright/test";

/**
 * E2E 测试：在浏览器里驱动 Vite dev server，通过 init script 注入 Tauri IPC mock。
 * 覆盖真实 UI 交互流程（左右面板独立保存、保存对话框、预览按钮等）。
 */
export default defineConfig({
  testDir: "./e2e",
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  workers: 1,
  reporter: "list",
  timeout: 30_000,
  use: {
    baseURL: "http://localhost:1420",
    trace: "on-first-retry",
    screenshot: "on",
    ...devices["Desktop Chrome"],
  },
  webServer: {
    command: "pnpm dev",
    url: "http://localhost:1420",
    reuseExistingServer: true,
    timeout: 120_000,
  },
});
