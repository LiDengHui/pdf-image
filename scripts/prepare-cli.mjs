#!/usr/bin/env node
// 构建 dhlr 命令并复制为 Tauri sidecar：src-tauri/binaries/dhlr-<target-triple>[.exe]
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function hostTriple() {
  const output = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
  const line = output.split("\n").find((entry) => entry.startsWith("host: "));
  if (!line) {
    throw new Error("rustc -vV 没有返回 host 信息");
  }
  return line.slice("host: ".length).trim();
}

const target =
  process.env.TAURI_ENV_TARGET_TRIPLE || process.env.CARGO_BUILD_TARGET;
const triple = target || hostTriple();
const isWindows = triple.includes("windows");
const exe = isWindows ? "dhlr.exe" : "dhlr";

const cargoArgs = ["build", "--release", "-p", "dhlr-cli"];
if (target) {
  cargoArgs.push("--target", triple);
}
execFileSync("cargo", cargoArgs, { cwd: root, stdio: "inherit" });

const candidates = [
  join(root, "target", triple, "release", exe),
  join(root, "target", "release", exe),
];
const source = candidates.find((path) => existsSync(path));
if (!source) {
  console.error(`未找到 dhlr 二进制，查找过：\n${candidates.join("\n")}`);
  process.exit(1);
}

const outDir = join(root, "src-tauri", "binaries");
mkdirSync(outDir, { recursive: true });
const destination = join(outDir, `dhlr-${triple}${isWindows ? ".exe" : ""}`);
copyFileSync(source, destination);
console.log(`已准备 sidecar: ${destination}`);
