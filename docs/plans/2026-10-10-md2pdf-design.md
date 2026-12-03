# md2pdf and pandoc discovery Design

**Goal:** Make `md2docx` work after installation instead of only from the development tree, and add an `md2pdf` command that turns Markdown into PDF while also accepting the Word and image files that sit next to it.

## User Problems

- `dhlr md2docx notes.md` works when run from `target/debug/dhlr.exe` but fails with `pandoc not found` once the binary is installed to `%USERPROFILE%\.cargo\bin`.
- There is no way to produce a PDF from Markdown without installing LaTeX or another PDF engine by hand.
- Markdown documents rarely stand alone: they reference images, and the same folder often holds Word files that belong in the same output.

## Why pandoc was not found

`find_pandoc` walked the ancestors of the running executable looking for `tools/pandoc/pandoc.exe`. That layout only exists inside the source tree (`target/debug/dhlr.exe` -> project root). `cargo install --path .` copies only the compiled binary, and `tools/` is git-ignored, so the installed executable has no `tools/` directory anywhere above it. The Tauri bundle had no `resources` entry either, so the installer did not ship pandoc.

## Confirmed Direction

- Keep pandoc as the Markdown reader: it is already a dependency of `md2docx`, it parses GFM, tables, math, and `.docx` far better than anything hand-written here.
- Do **not** depend on a LaTeX toolchain. This machine has no `xelatex`, `typst`, or `wkhtmltopdf`, and pandoc cannot emit PDF without one of them.
- Produce the PDF with a headless Chromium-based browser, which is already present on Windows as Microsoft Edge and gives correct CJK text, tables, images, and MathML.
- Report every searched path when a tool is missing, so the failure explains itself.

## Command Shape

```
dhlr md2pdf <inputs...> [--output <out.pdf>]
             [--pandoc <path>] [--browser <path>]
             [--page-size <a4|letter>] [--margin <mm>]
             [--css <file>] [--title <text>] [--keep-html <file>]
```

- Inputs are `.md` / `.markdown` / `.txt`, `.docx`, and `.png` / `.jpg` / `.jpeg`, or a single directory containing them.
- `--output` is optional. Without it the PDF is written next to the first input, keeping the input's name and swapping the extension for `.pdf` (`notes.md` -> `notes.pdf`, a `docs/` directory -> `docs.pdf`). An explicit `--output` always wins, and is still validated to end in `.pdf`.
- Inputs are converted in the order given and concatenated into one PDF; each input starts on a new page.
- Images referenced from Markdown are resolved relative to that Markdown file; images inside `.docx` files are extracted by pandoc.

## Pipeline

1. Resolve pandoc and the browser up front, so a missing tool fails before any work is done.
2. Per input, produce a standalone HTML fragment:
   - Markdown: pre-render `mermaid` fences to PNG (shared with `md2docx`), then `pandoc -f gfm+tex_math_dollars -t html5 -s --embed-resources --mathml`.
   - Word: `pandoc -t html5 -s --embed-resources --mathml --extract-media=<dir>`.
   - Image: synthesize a one-line Markdown file `![](<absolute path>)` and run the Markdown branch, so images are inlined as base64 by the same code path.
3. Splice the `<body>` of every fragment into one document that supplies its own CSS: `@page` size and margin, CJK font stack, table and code styling, and `break-before: page` between inputs. `--css` is appended last so users can override.
4. Print the HTML to PDF with `<browser> --headless=new --user-data-dir=<temp> --print-to-pdf=<staged>`. The output is staged in the temp directory and validated (`%PDF-` header) before it replaces the target file, so a failed run never leaves a stale or partial PDF behind.

## Module Layout

- `src/tool_paths.rs` — `PATH` lookup and executable-name helpers shared by the two finders.
- `src/pandoc.rs` — `find_pandoc`, the expanded candidate list, and the `attempted` list for the error message.
- `src/browser.rs` — `find_browser` for Edge, Chrome, Chromium, and Brave.
- `src/mermaid.rs` — the mermaid pre-rendering moved out of `md2docx.rs` so both commands share it.
- `src/md2pdf.rs` — input collection, HTML assembly, and the browser invocation.

## Trade-offs

- `md2pdf` needs a Chromium-based browser at runtime. On Windows this is free (Edge ships with the OS); on Linux it is an extra package. A native `printpdf` renderer would remove that dependency but costs roughly an order of magnitude more code and produces visibly worse tables, code blocks, and math.
- Bundling pandoc into the Windows installer adds about 230 MB to the installer, which is the point of keeping `tools/pandoc/` in the repository layout.
- The intermediate HTML is throwaway unless `--keep-html` is passed, which keeps the normal run free of stray files.

## Out of Scope

- GUI wiring for `md2pdf` (`ui/` and `src-tauri` still only expose `md2docx`).
- A native PDF layout engine.
