---
name: dhlr-cli
description: Use when running, scripting, or documenting the dhlr command-line tool in this project - PDF/image conversion (p2i, i2p), PDF merge/split/layout/print, image merge/crop, Word/Markdown conversion (word2pdf, md2docx, md2pdf), NDJSON output for GUI integration, or installing the command into PATH (add-path, remove-path).
---

# DHLR CLI

## Overview

`dhlr` 是本项目的命令行入口，位于 `crates/dhlr-cli`，与桌面 GUI（`src-tauri`）共享 `dhlr-core`。GUI 的转换操作也是通过启动随包的 `dhlr` 子进程完成的，因此 CLI 的参数与 NDJSON 输出是两者之间的协议，改动时要同时想到 GUI 端。

```
dhlr [--json] <command> [options]
```

`--json` 是全局选项，可放在子命令前或后；交互式运行时的进度输出到 stderr，`--json` 时改成 stdout 的 NDJSON。

## Quick Reference

| 命令          | 作用                           |
| ------------- | ------------------------------ |
| `p2i`         | PDF 转图片（网格图或逐页 PNG） |
| `i2p`         | 图片合并为 PDF                 |
| `pdf-merge`   | 合并多个 PDF                   |
| `pdf-split`   | 拆分 PDF                       |
| `pdf-layout`  | 按规则重排打印用 PDF           |
| `pdf-print`   | 按规则排版并发送打印           |
| `img-merge`   | 合并图片                       |
| `img-crop`    | 裁剪图片（矩形/圆形/椭圆）     |
| `word2pdf`    | Word (.docx) 转 PDF            |
| `md2docx`     | Markdown 转 Word               |
| `md2pdf`      | Markdown/Word/图片 转 PDF      |
| `add-path`    | 把 `dhlr` 安装到 PATH          |
| `remove-path` | 从 PATH 移除 `dhlr`            |

## Conversion commands

### p2i - PDF 转图片

```bash
dhlr p2i <input.pdf> [-o <dir>] [--mode grid|pages] [--columns N] [--dpi N] [--threads auto|N]
```

- `--mode grid`（默认）：把全部页面拼接成网格图；`--columns` 控制列数（默认 1）。
- `--mode pages`：每页输出一个 PNG。
- `--dpi` 默认 100；`--threads` 默认 `auto`，也可给正整数。
- 省略 `--output` 时输出到输入文件同目录的 `<文件名>-images/`。

### i2p - 图片转 PDF

```bash
dhlr i2p <input...> [-o <output.pdf>] [--dpi N] [--page-size original|a4]
```

- `--dpi` 默认 300，`--page-size` 默认 `original`。
- 省略 `--output` 时写到第一张图片旁边，同名 `.pdf`。

### pdf-merge / pdf-split

```bash
dhlr pdf-merge <input1.pdf> <input2.pdf> ... -o <merged.pdf>
dhlr pdf-split <input.pdf> -o <output-dir> [--pages 1,3,5]
```

- `pdf-split` 的 `--pages` 是拆分点页码列表（逗号分隔）；省略时逐页拆分。
- 两个命令的 `--output` 都是必填。

### pdf-layout / pdf-print

```bash
dhlr pdf-layout <input.pdf> -o <print.pdf> [--pages 1-3,5] \
  [--rule "4:landscape,a4"]... [--rules-file rules.json]
dhlr pdf-print <input.pdf> [--pages 1-3,5] [--rule "2:portrait,a4"]... \
  [--rules-file rules.json] [--printer <name>] [--copies N]
```

- `pdf-layout` 生成打印用 PDF；`pdf-print` 先生成临时 PDF 再交给系统打印（Unix `lp`；Windows SumatraPDF/Adobe/PowerShell）。
- `--pages` 选择源页（默认 `all`），按源文档顺序输出；规则里的页码也指源页码。
- `--rule` 格式 `页码范围:选项`，选项用逗号分隔：`auto|portrait|landscape`（也可写 `自动|竖版|横版`）、`auto|a4|a3|letter`、`fit|shrink|actual|percent=N`、`margin=N`（mm）、`rotate=auto|0|90|180|270`。后面的规则覆盖前面的规则。
- `--rules-file` 读取 JSON：`{ "pages": "all", "rules": [{ "pages": "1-4", "orientation": "landscape", "paper": "a4", "scale": "fit", "margin_mm": 0 }], "default": {} }`；CLI 的 `--rule` 追加在文件规则之后。
- 每张输出页有独立 MediaBox，可在同一份 PDF 里横竖版穿插；内容以矢量矩阵变换保留文字与图形，`/Rotate` 归零，页面注解会被丢弃。
- `--json` 的结果行：`pdf-layout` 带 `output`、`source_pages`、`pages`；`pdf-print` 带 `printed_pages`、`source_pages`、`printer`、`silent`。

### img-merge / img-crop

```bash
dhlr img-merge <input...|directory> -o <merged.png>
dhlr img-crop <input.png> -o <cropped.png> [--crop-type rect|circle|ellipse] [--x N] [--y N] [--w N] [--h N]
```

- `img-crop` 默认 `--crop-type rect --x 0 --y 0 --w 100 --h 100`。

### word2pdf

```bash
dhlr word2pdf <input.docx|directory>... [--page-size a4|letter] [--margin <mm>] [--skip-existing] [--pandoc <path>] [--browser <path>]
```

每个输入生成同名 PDF（`report.docx` → `report.pdf`），不合并。`--skip-existing` 跳过已存在的 PDF。需要 pandoc（见下）。

### md2docx / md2pdf

```bash
dhlr md2docx <input.md> [-o <output.docx>] [--pandoc <path>]
dhlr md2pdf <input...|directory> [-o <output.pdf>] [--page-size a4|letter] [--margin <mm>] \
  [--pandoc <path>] [--browser <path>] [--css <file>] [--title <text>] [--keep-html <file>]
```

- `md2pdf` 接受 `.md`、`.markdown`、`.txt`、`.docx`、`.png/.jpg/.jpeg`，或包含它们的单个目录；按顺序拼接为一个 PDF，每个输入另起一页。
- 省略 `--output` 时写到第一个输入旁边（`notes.md` → `notes.pdf`，目录 `docs/` → `docs.pdf`）。
- `--page-size` 默认 `a4`，`--margin` 默认 18mm。

## 外部依赖

- `md2docx`、`md2pdf`、`word2pdf` 需要 pandoc：`--pandoc <path>` → `PANDOC` 环境变量 → `PATH` → 可执行文件旁的 `tools/pandoc/` → 常见安装位置。
- `md2pdf` 还需要 Chromium 系浏览器（Edge/Chrome/Chromium/Brave）：`--browser` → `DHLR_BROWSER` → `PATH` → 已知安装位置。
- Pdfium 首次使用时自动下载并缓存，无需手动准备。

## add-path / remove-path

```bash
dhlr add-path
dhlr remove-path
```

- Windows：写入/删除 `HKCU\Environment\Path` 中的可执行文件目录，并广播环境变量变更。
- macOS：创建/删除 `/usr/local/bin/dhlr` 符号链接，无权限时用 `osascript` 请求一次管理员授权。
- Linux：创建/删除 `~/.local/bin/dhlr` 符号链接。
- Windows 安装包（NSIS）在安装后自动执行 `add-path`，卸载前执行 `remove-path`；macOS 由 GUI「系统」页按钮触发。

## --json NDJSON 协议

给 GUI 或脚本使用时加 `--json`，stdout 每行一个 JSON：

```json
{"type":"progress","event":"render_started","total_pages":3}
{"type":"progress","event":"page_rendered","completed_items":1,"total_items":3}
{"type":"result"}
{"type":"error","message":"...","cancelled":false}
```

- `progress`：`event` 表示阶段；带计数的阶段有 `completed_items` / `total_items`。
- `result`：成功结束；`word2pdf` 的结果行额外带 `converted` 与 `skipped` 路径数组。
- `error`：失败时输出，`cancelled` 标识是否为用户取消。

退出码：`0` 成功，`1` 失败，`130` 取消。

GUI 端解析在 `src-tauri/src/progress.rs`（`payload_from_cli_event`）与 `src-tauri/src/cli_process.rs`；新增或改名事件时要同步这两处。

## Development

```bash
cargo build --release -p dhlr-cli   # 生成 target/release/dhlr
cargo test -p dhlr-cli              # CLI 集成测试
pnpm prepare:cli                   # 构建并复制为 Tauri sidecar
```

新增子命令时：在 `crates/dhlr-cli/src/cli.rs` 定义 clap 参数，在 `run.rs` 调用核心库并输出进度/结果；核心库 `dhlr-core` 不依赖 clap，不要把 CLI 类型放进核心。
