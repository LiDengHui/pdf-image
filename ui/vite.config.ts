import { defineConfig } from "vite-plus";
import vue from "@vitejs/plugin-vue";

export default defineConfig(async () => ({
  // Tauri 打包后页面从自定义协议根路径加载，用相对路径避免依赖部署位置
  base: "./",
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
}));
