# macOS Support Design

## Intent and why

The user asked to copy the `pdf-to-image` project from the SSH host `win` path `D:\dhlx\pdf-to-image` to the Mac and make it work in a macOS environment. The Windows directory is the only available source. It has no `.git` metadata and no discoverable Git remote, so exact "committed files only" selection is impossible. The practical intent is a clean source-only copy without generated artifacts, runtime dependencies, logs, screenshots, or Windows-only shell integration.

## Goals

- Copy functional Rust, Tauri, Vue, configuration, documentation, and test source into `/Users/yanqi/work/pdf-image`.
- Initialize a clean local Git baseline representing the copied source.
- Make CLI and Tauri GUI compile and run on macOS.
- Keep Windows behavior intact where already conditionally compiled.
- Give clear unsupported-platform behavior for Windows-only features.
- Document macOS prerequisites and verify with the project's build/test commands.

## Non-goals

- Restore upstream commit history; none is available from the Windows source.
- Copy `node_modules/`, `tools/pandoc/`, `output/`, `target/`, `ui/dist/`, `src-tauri/gen/`, logs, screenshots, or debug scripts.
- Reimplement Windows network-split configuration, process management, context-menu integration, or user PATH editing for macOS.
- Bundle pandoc into the macOS app.
- Produce a signed/notarized macOS installer.

## Anti-goals

- A Mac build that still requires `pandoc.exe` or a `D:\...` path.
- A Tauri GUI that compiles only on Windows because of missing non-Windows command branches.
- Tests that silently skip on macOS solely because they hard-code `pandoc.exe`.

## Constraints

- Rust 2024 workspace, Cargo, Tauri 2, Vue 3, Vite Plus, pnpm.
- macOS host is Intel (`x86_64-apple-darwin`).
- No new runtime dependencies for platform support.
- Existing CI matrix already includes `macos-latest` but only checks `cargo test` and `cargo build --release`.
- Google Chrome is installed under `/Applications`; pandoc is not installed by default.

## Approaches considered

1. **Find the original Git remote and clone it.** Rejected: the Windows directory has no `.git`; nearby repos, command history, authenticated GitHub SSH, public GitHub repos, and authenticated Gitee repos did not contain this project.
2. **Copy the entire Windows directory, then delete ignored files.** Rejected: it would still import tool state, ad-hoc debug scripts, UTF-16 registry files, and Windows-specific artifacts; without `.git` there is no reliable committed-file list.
3. **Explicit source whitelist plus clean Git baseline (chosen).** Copy only build manifests, source, tests, docs, icons, CI, and frontend source. Then adapt platform-specific code and document macOS behavior.

## Decisions

- The local Git repository is a new baseline, not a fork of an upstream repository.
- `add-context-menu.reg` is excluded because it is Windows-only and encoded UTF-16.
- Tauri `bundle.resources` no longer maps a Windows `pandoc.exe`; pandoc is resolved at runtime through `PATH`, `PANDOC`, `--pandoc`, or documented locations.
- Windows-only Tauri commands return explicit unsupported errors on macOS rather than invoking `powershell`, `tasklist`, `taskkill`, `netstat`, or UAC elevation.
- `add-path` returns its existing unsupported-platform error on macOS.
- `tests/md2docx.rs` and `tests/md2pdf.rs` resolve the pandoc binary name through `tool_paths::primary_executable_name`.
- README gains a first-class macOS section; CI gains a macOS Tauri package check.

## What is left to the builder

Exact code edits, test names, and verification commands are in `docs/superpowers/plans/2026-12-03-macos-support.md`.
