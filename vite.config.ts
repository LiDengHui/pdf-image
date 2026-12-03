import { defineConfig } from "vite-plus";

const ignored = [
  "**/node_modules/**",
  "ui/dist/**",
  "src-tauri/**",
  "target/**",
  "tools/**",
  "output/**",
  "docs/**",
  ".agents/**",
  ".claude/**",
];

// unplugin 每次构建都会重写这两个声明文件，格式检查没有意义
const generated = ["ui/src/auto-imports.d.ts", "ui/src/components.d.ts"];

export default defineConfig({
  defaultPackage: "./ui",
  lint: { ignorePatterns: ignored },
  fmt: {
    printWidth: 80,
    ignorePatterns: [...ignored, ...generated],
  },
});
