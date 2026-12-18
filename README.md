# dhlr

Cross-platform Rust CLI for PDF and image conversion utilities.

## Screenshots

Desktop GUI (macOS-light redesign):

| PDF 转图片                                       | PDF 打印                                   | PDF 页面编辑                                   | Word 转 PDF                                    |
| ------------------------------------------------ | ------------------------------------------ | ---------------------------------------------- | ---------------------------------------------- |
| ![PDF to image](docs/images/v2-pdf-to-image.png) | ![PDF print](docs/images/v2-pdf-print.png) | ![PDF compose](docs/images/v2-pdf-compose.png) | ![Word to PDF](docs/images/v2-word-to-pdf.png) |

Design rationale: [`docs/ui-redesign.md`](docs/ui-redesign.md).

## Features

- `Word 转 PDF` (GUI, `/word/to-pdf`, CLI `dhlr word2pdf`): convert one `.docx`, several `.docx`, or every `.docx` in a directory. Each file gets its own PDF **in the same folder with the same name** (`report.docx` → `report.pdf`); nothing is merged. `--skip-existing` keeps existing PDFs untouched.
- `PDF 页面编辑` (GUI, `/pdf/compose`) shows two **equal, editable** panels (左文档 / 右文档). Dropped or selected files are copied into a temporary workspace first — every read (thumbnails, preview, page sizes, compose source) uses the copy, so the original stays untouched until you save. Drag pages between panels (edges = insert, center = replace; cross-panel drags copy, same-panel drags move), tick the checkbox on a page to select several pages for batch drag or batch delete, then "保存" writes each edited panel back to its own original PDF after auto-backing-up the originals with a timestamped `.bak` file in the same folder. "另存为" and "撤销" are also available.
- `print` opens the PDF print workspace: per-page thumbnails, page selection, full-page preview, and printing only the selected pages.
- `p2i` converts a PDF into one grid PNG or per-page PNG files.
- `i2p` merges images into a single PDF.
- `pdf` supports PDF merge and split workflows.
- `image` supports image merge and shape-based crop workflows.
- `md2docx` converts Markdown into a Word document with native math and rendered mermaid diagrams.
- `md2pdf` converts Markdown, Word (`.docx`), and image inputs into a single PDF.
- `add-path` installs the bundled `dhlr` executable so the terminal can run `dhlr` directly: it appends the executable directory to the user `PATH` on Windows, and creates a `/usr/local/bin/dhlr` (macOS) or `~/.local/bin/dhlr` (Linux) symlink elsewhere. `remove-path` undoes it.
- `dhlr-gui` 是独立的桌面图形界面（基于 Tauri），与 `dhlr` 命令共享同一套核心库。
- Multi-threaded page rendering.
- Pdfium-backed rendering for stronger text fidelity.
- Interactive runs show stage-aware progress on `stderr` while rendering, composing, and writing output.
- Cross-platform runtime support for Windows, macOS, and Linux.
- Automatic Pdfium download and caching on first run when a local or system library is unavailable.

## Installation

The project is a Cargo workspace:

- `crates/dhlr-core` — shared library used by both front ends
- `crates/dhlr-cli` — the `dhlr` command
- `src-tauri` — the Tauri desktop GUI (`dhlr-gui`)

Build and install the CLI from the project directory:

```bash
cargo install --path crates/dhlr-cli --force
```

The executable is installed to your Cargo bin directory, typically:

- Windows: `%USERPROFILE%\\.cargo\\bin`
- macOS/Linux: `$HOME/.cargo/bin`

Make sure that directory is on your `PATH`.

The desktop installers also ship the `dhlr` command next to the GUI: the Windows installer adds it to the user `PATH` automatically, and on macOS the app's 系统 page has a 「加入 PATH」 button (one-time admin authorization) that links `/usr/local/bin/dhlr` to the bundled binary.

`cargo install` copies only the compiled binary, so the bundled `tools/pandoc/` directory is **not** installed. The `md2docx` and `md2pdf` commands need pandoc; pick one of:

- install pandoc system-wide (`winget install --id JohnMacFarlane.Pandoc`, `brew install pandoc`, `apt install pandoc`), or
- set the `PANDOC` environment variable to the pandoc executable, or
- pass `--pandoc <path>` on each run, or
- copy the platform pandoc executable into a `tools/pandoc/` directory next to the installed `dhlr` executable.

When pandoc cannot be found, the error message lists every location that was searched.

`md2pdf` additionally needs a headless Chromium-based browser (Microsoft Edge, Google Chrome, Chromium, or Brave). It is looked up automatically; use `--browser <path>` or the `DHLR_BROWSER` environment variable to point at a specific one.

## Usage

```bash
dhlr p2i <input.pdf> [--output <dir>] [--mode <grid|pages>] [--columns <n>] [--dpi <n>] [--threads <n>]
dhlr i2p <input...> [--output <output.pdf>] [--dpi <n>] [--page-size <original|a4>]
dhlr pdf --merge <input1.pdf> <input2.pdf> ... --output <merged.pdf>
dhlr pdf --split <input.pdf> --output <output-dir> [--pages 1,2,3]
dhlr image --merge <input...|directory> --output <merged.png>
dhlr image --crop <input.png> --output <cropped.png> --type <rect|circle|ellipse> --x <n> --y <n> --w <n> --h <n>
dhlr word2pdf <input.docx|directory>... [--page-size <a4|letter>] [--margin <mm>] [--skip-existing] [--pandoc <path>] [--browser <path>]
dhlr md2docx <input.md> [--output <output.docx>] [--pandoc <path>]
dhlr md2pdf <input...|directory> [--output <output.pdf>] [--pandoc <path>] [--browser <path>] [--page-size <a4|letter>] [--margin <mm>] [--css <file>] [--title <text>] [--keep-html <file>]
dhlr add-path
```

`i2p` and `md2pdf` do not require `--output`. When it is omitted, the PDF is written next to the first input with the same file name and a `.pdf` extension: `dhlr md2pdf ./notes.md` writes `./notes.pdf`, `dhlr i2p ./page-1.png ./page-2.png` writes `./page-1.pdf`, and a directory input such as `dhlr md2pdf ./docs` writes `./docs.pdf`. Pass `--output <path>` (absolute or relative) to override it.

`md2pdf` accepts `.md`, `.markdown`, `.txt`, `.docx`, and `.png`/`.jpg`/`.jpeg` inputs, or a single directory containing them. Inputs are converted in the order given and concatenated into one PDF, with each input starting on a new page. Images referenced by Markdown (and images embedded in Word files) are inlined into the PDF, mermaid code blocks are rendered to diagrams, and math is rendered as MathML.

GUI startup (Tauri):

```bash
pnpm install
pnpm tauri dev
```

Frontend only (Vite+ on port 1420, no Tauri window): `pnpm dev`. Static checks: `pnpm check`.

GUI interaction model:

- 前端基于 Vue 3 + Element Plus 组件库（中文语言包）
- 浅色专业工作台布局：左侧固定两级菜单，中间主操作区，右侧固定状态栏
- 左侧菜单按 `PDF 工具`、`图片工具`、`系统` 分组，每组内直接列出功能项（最多两级）
- `PDF 工具` 包含 `PDF 转图片`、`PDF 合并`、`PDF 拆分`；`图片工具` 包含 `图片转 PDF`、`图片合并`、`图片裁剪`
- 文件密集型操作优先使用原生 `选择文件`、`选择目录`、`另存为`，同时支持拖拽投放
- 多文件场景使用可编辑列表而不是大文本框，更方便控制顺序与删除单项
- 右侧面板固定显示当前状态、阶段进度、最近输出和提示/日志

Examples:

```bash
dhlr p2i ./sample.pdf
dhlr p2i ./sample.pdf --mode pages
dhlr p2i ./sample.pdf --columns 2 --dpi 150
dhlr i2p ./pages --output ./merged.pdf
dhlr i2p ./page-1.png ./page-2.png --output ./merged.pdf
dhlr i2p ./page-1.png ./page-2.png
dhlr i2p ./page-1.png ./page-2.png --output ./merged-a4.pdf --page-size a4 --dpi 200
dhlr pdf -m ./a.pdf ./b.pdf -o ./merged.pdf
dhlr pdf -s ./merged.pdf -o ./parts --pages 1,3
dhlr image -m ./page-1.png ./page-2.png -o ./merged.png
dhlr image -m ./pages -o ./merged-from-dir.png
dhlr image -c ./merged.png -o ./avatar-circle.png --type circle --x 120 --y 40 --w 300 --h 300
dhlr md2docx ./notes.md -o ./notes.docx
dhlr md2pdf ./notes.md
dhlr md2pdf ./notes.md -o ./notes.pdf
dhlr md2pdf ./notes.md ./appendix.docx ./diagram.png -o ./handbook.pdf
dhlr md2pdf ./docs -o ./docs.pdf --page-size a4 --margin 20
dhlr md2pdf ./notes.md -o ./notes.pdf --css ./brand.css
dhlr add-path
dhlr remove-path
```

Build standalone GUI executable (Tauri):

```bash
pnpm tauri build
```

Release output (under `target/release/`):

- Windows: `dhlr-gui.exe` plus `dhlr.exe`, and the NSIS installer under `target/release/bundle/nsis/`.
- macOS: `dhlr-gui` plus `dhlr`, and `dhlr.app` with a `.dmg` installer under `target/release/bundle/dmg/`.
- Linux: `dhlr-gui` plus `dhlr`, and available distribution bundles under `target/release/bundle/`.

Pre-built installers for macOS (Apple Silicon + Intel `.dmg`) and Windows (`.exe`) are published on the [Releases page](https://github.com/LiDengHui/pdf-image/releases). The installers are unsigned: on macOS, right-click the app → Open (or run `xattr -cr /Applications/dhlr.app`); on Windows, click "More info → Run anyway" if SmartScreen warns.

The web frontend is compiled into the app. Pandoc is not bundled; install it separately or point the CLI to it with `PANDOC`/`--pandoc`.

## Runtime Pdfium behavior

At runtime the CLI resolves Pdfium in this order:

1. A Pdfium shared library beside the executable
2. A Pdfium shared library in the current working directory
3. A system-installed Pdfium library
4. The `pdfium-auto` cache

If no compatible local or system library is found, the CLI downloads a matching platform library on first successful use and caches it.

Default cache location:

- Windows: `%LOCALAPPDATA%\\pdf2md\\pdfium-7690\\`
- macOS/Linux: platform cache directory under `pdf2md/pdfium-7690/`

## Runtime pandoc and browser behavior

`md2docx` and `md2pdf` resolve pandoc in this order:

1. `--pandoc <path>`
2. The `PANDOC` environment variable
3. `pandoc` on `PATH`
4. `tools/pandoc/<platform pandoc executable>` beside the `dhlr` executable
5. `<executable dir>/resources/tools/pandoc/` and the macOS `../Resources/tools/pandoc/`
6. A `tools/pandoc/` directory in any ancestor of the executable (the development tree layout)
7. Well-known install locations (`%LOCALAPPDATA%\Pandoc`, `%ProgramFiles%\Pandoc`, `/usr/local/bin`, `/opt/homebrew/bin`, `~/.local/bin`)

If none of these match, the error lists every path that was searched.

`md2pdf` converts each input to HTML with pandoc and then prints that HTML to PDF with a headless Chromium-based browser, resolved in this order:

1. `--browser <path>`
2. The `DHLR_BROWSER` environment variable
3. `msedge`, `microsoft-edge`, `chrome`, `google-chrome`, `chromium`, `brave-browser`, or `brave` on `PATH`
4. Known install locations for Edge, Chrome, and Brave on Windows, and `/Applications` bundles on macOS

## PDF printing

The GUI adds a **PDF 打印** page (`/pdf/print`) that:

- renders thumbnails on demand (400px wide JPEG) as you scroll, instead of rendering the whole document up front;
- renders a full-size preview for the selected page on demand (PNG, up to 2400px wide, contains the whole page);
- extracts only the selected pages into a temporary PDF and sends that to the system printer, so print quality stays vector.

Platform support:

- macOS/Linux: printing uses `lp` (CUPS). Printers come from `lpstat -a`; without `--printer`/selection the system default is used.
- Windows: printing prefers SumatraPDF, then Adobe Acrobat/Reader in silent mode; if neither is installed it falls back to the Windows `print` verb, which opens the default PDF viewer's print dialog.

Rendered previews are cached under the app cache directory (`pdf-print/<fingerprint>/`) and reused across visits.

## macOS

Install prerequisites:

```bash
xcode-select --install
brew install pandoc
pnpm install --frozen-lockfile
```

Build and test the CLI:

```bash
cargo test -p dhlr-core -p dhlr-cli
cargo build --release -p dhlr-cli
```

Run or build the Tauri GUI:

```bash
pnpm tauri dev
pnpm tauri build
```

`md2pdf` uses Chrome, Edge, Chromium, or Brave from `/Applications` automatically; set `DHLR_BROWSER` or pass `--browser <path>` to override discovery. `add-path` creates `/usr/local/bin/dhlr` (prompting once for admin rights via `osascript` when needed); Windows context-menu integration and process management are Windows-only. Network-split works on both Windows and macOS: on macOS it reads adapters via `networksetup`/`ifconfig`/`netstat`, applies split routes with `route` + `networksetup -ordernetworkservices`, and prompts once for admin rights via `osascript`.

## Platform notes

- The CLI and Tauri GUI build on Windows, macOS, and Linux.
- `add-path` updates **user-level** PATH on Windows (`HKCU\Environment\Path`), creates `/usr/local/bin/dhlr` on macOS, and `~/.local/bin/dhlr` on Linux. `remove-path` undoes it.
- Windows-only GUI features do not affect PDF/image conversion on macOS.

## Development

Run tests:

```bash
cargo test -p dhlr-core -p dhlr-cli
```

`cargo test -p dhlr-tauri` requires the `dhlr` sidecar to exist first; run `pnpm prepare:cli` to build it.

Build a release binary:

```bash
cargo build --release -p dhlr-cli
```
