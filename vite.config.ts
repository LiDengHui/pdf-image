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

export default defineConfig({
  defaultPackage: "./ui",
  lint: { ignorePatterns: ignored },
  fmt: {
    printWidth: 80,
    ignorePatterns: ignored,
  },
});
