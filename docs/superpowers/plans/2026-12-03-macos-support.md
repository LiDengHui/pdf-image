# macOS Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the copied `pdf-to-image` source tree build and run on macOS while keeping existing Windows behavior intact.

**Architecture:** Preserve the Rust CLI/Tauri workspace. Add focused Rust integration tests for platform-neutral configuration and tool discovery, then gate Windows-only GUI/process code with `cfg(windows)` and supply explicit macOS behavior. Keep the Tauri bundle free of hard-coded Windows resources and document platform-specific prerequisites.

**Tech Stack:** Rust 2024, Cargo workspace, Tauri 2, Vue 3, Vite Plus, pnpm, clap, serde_json.

**Spec:** `docs/superpowers/specs/2026-12-03-macos-support-design.md`

## Global Constraints

- The Windows directory has no `.git`; the Mac copy is a clean `git init` baseline of functional source only, not a restoration of commit history.
- Generated artifacts (`node_modules/`, `ui/dist/`, `target/`, `tools/`, `output/`, `src-tauri/gen/`, logs, screenshots, Windows registry files) are not source and stay excluded.
- Rust tests must pass with `cargo test`; release CLI must pass `cargo build --release`; frontend must pass `pnpm check` and `pnpm -C ui build`.
- Windows behavior remains unchanged where already guarded by `cfg(windows)`.
- No new runtime dependencies are added for macOS support.
- The Tauri GUI must compile on macOS; Windows-only network-split/process-management commands must return clear unsupported errors instead of invoking Windows executables.
- `md2docx`/`md2pdf` integration tests must discover a platform-appropriate pandoc binary rather than hard-coding `pandoc.exe`.

## Review Focus

- Tauri config on macOS with no `tools/pandoc/pandoc.exe`: Task 1 test asserts there is no Windows resource mapping and no `.exe` resource path.
- `add-path` on macOS: Task 2 test invokes the binary and expects a clean unsupported-platform error, not a Windows registry call.
- Tauri process commands on macOS: Task 3 compile checks catch missing `background_command`/`decode_console_output` symbols on non-Windows targets.
- Pandoc integration tests on macOS when pandoc is installed: Task 4 test resolves the binary through `primary_executable_name("pandoc")`, which is `pandoc` on macOS.
- Browser discovery on macOS with Chrome installed: `src/browser.rs` already probes `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`; Task 4 exercises `find_browser(None)` only as a runtime smoke check and skips when no browser is installed.

---

### Task 1: Remove Windows-Only Bundle Assumptions

**Files:**
- Create: `tests/macos_compat.rs`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `.gitignore`

**Interfaces:**
- Consumes: `serde_json::Value` from the existing `serde_json` workspace dependency.
- Produces: `tests/macos_compat.rs::tauri_bundle_does_not_require_windows_pandoc_executable`, asserting on parsed `src-tauri/tauri.conf.json`.

- [ ] **Step 1: Write the failing test**

```rust
use std::fs;
use std::path::Path;

#[test]
fn tauri_bundle_does_not_require_windows_pandoc_executable() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src-tauri")
        .join("tauri.conf.json");
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).expect("tauri config readable"))
            .expect("tauri config is valid JSON");
    let resources = &config["bundle"]["resources"];

    assert!(resources.is_null() || resources.as_object().is_some_and(|map| map.is_empty()));
    assert!(!config.to_string().contains("pandoc.exe"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test macos_compat tauri_bundle_does_not_require_windows_pandoc_executable`
Expected: FAIL because `bundle.resources` maps `../tools/pandoc/pandoc.exe`.

- [ ] **Step 3: Remove the hard-coded Windows pandoc resource**

In `src-tauri/tauri.conf.json`, delete the `bundle.resources` object. Keep the NSIS subsection under `bundle.windows`, because Tauri ignores it on macOS. In `.gitignore`, add `src-tauri/gen/` so Tauri-generated schemas stay untracked.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test macos_compat tauri_bundle_does_not_require_windows_pandoc_executable`
Expected: PASS.

- [ ] **Step 5: Run test to verify it passes**

Run: `cargo test --test macos_compat tauri_bundle_does_not_require_windows_pandoc_executable`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add tests/macos_compat.rs src-tauri/tauri.conf.json .gitignore
git commit -m "build: remove Windows-only Tauri bundle resource"
```

### Task 2: Make `add-path` Explicitly Unsupported on macOS

**Files:**
- Modify: `tests/macos_compat.rs`
- Modify: `src/add_path.rs`
- Modify: `src/error.rs`

**Interfaces:**
- Consumes: `assert_cmd::Command` from existing dev dependencies; `AppError::AddPathUnsupportedPlatform`.
- Produces: `tests/macos_compat.rs::add_path_reports_unsupported_platform_on_macos`.

- [ ] **Step 1: Write the failing test**

```rust
#[cfg(not(windows))]
#[test]
fn add_path_reports_unsupported_platform_on_macos() {
    let output = assert_cmd::Command::cargo_bin("dhlr")
        .expect("binary exists")
        .arg("add-path")
        .output()
        .expect("dhlr runs");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("add-path command is only supported on Windows"),
        "unexpected stderr: {stderr}"
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test macos_compat add_path_reports_unsupported_platform_on_macos`
Expected: FAIL. The current non-Windows `run_with_progress` computes `current_exe()` and may emit a different error; the test pins the user-facing unsupported-platform message.

- [ ] **Step 3: Return the platform error before any environment lookup**

In `src/add_path.rs`, make `run_with_progress` delegate to `add_current_executable_dir_to_path` only on Windows and return `Err(AppError::AddPathUnsupportedPlatform)` on non-Windows. Keep `src/error.rs`'s existing `AddPathUnsupportedPlatform` display text unchanged.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test macos_compat add_path_reports_unsupported_platform_on_macos`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add tests/macos_compat.rs src/add_path.rs
git commit -m "fix: report unsupported add-path on non-Windows"
```

### Task 3: Gate Windows-Only Tauri GUI Code

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/net_split.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `Cargo.lock`

**Interfaces:**
- Consumes: Tauri command functions `query_processes(query: String, by: String)`, `kill_processes(pids: Vec<u32>)`, `read_net`, and `run_action_script`.
- Produces: The same command surface on macOS, with process/network-split commands returning Chinese "仅支持 Windows" errors; Windows implementations unchanged.

- [ ] **Step 1: Write the failing compile check**

Run: `cargo check -p dhlr-tauri --target x86_64-apple-darwin`
Expected: FAIL with unresolved `background_command` and `decode_console_output` on the macOS target.

- [ ] **Step 2: Write the failing behavior test**

Add to `tests/macos_compat.rs`:

```rust
#[test]
fn tauri_gui_source_has_non_windows_process_command_branches() {
    let lib = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src-tauri/src/lib.rs"),
    )
    .expect("Tauri lib source readable");
    let net = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src-tauri/src/net_split.rs"),
    )
    .expect("Tauri net_split source readable");

    assert!(lib.contains("#[cfg(not(windows))]"));
    assert!(net.contains("#[cfg(not(windows))]"));
}
```

Run: `cargo test --test macos_compat tauri_gui_source_has_non_windows_process_command_branches`
Expected: FAIL because the compile check is red and the current source lacks the necessary non-Windows branches.

- [ ] **Step 3: Add non-Windows branches in `src-tauri/src/lib.rs`**

Keep all existing `#[cfg(windows)]` helpers exactly as they are. Add `#[cfg(not(windows))]` versions of `background_command` and `decode_console_output` only if needed after gating the callers. Wrap the bodies of `query_by_port`, `query_by_name`, `tasklist_map`, and `kill_processes` with `#[cfg(windows)]`; make `query_processes` and `kill_processes` return `"进程查询目前仅支持 Windows"` and `"进程结束目前仅支持 Windows"` respectively on non-Windows. Do not change frontend command names.

- [ ] **Step 4: Add non-Windows branches in `src-tauri/src/net_split.rs`**

Gate `decode_gbk`, `run_readonly`, `run_action_script`, and the PowerShell script constants with `#[cfg(windows)]`. Add a `#[cfg(not(windows))]` `run_readonly` returning `"网络分流配置目前仅支持 Windows"`, and a `#[cfg(not(windows))]` `run_action_script` returning `ScriptOutcome { ok: false, data: None, error: Some("网络分流配置目前仅支持 Windows".into()) }`. Preserve Windows script bodies unchanged.

- [ ] **Step 5: Gate Windows-only dependencies**

In `src-tauri/Cargo.toml`, move `encoding_rs` and `runas` under `[target.'cfg(windows)'.dependencies]`. Run `cargo check -p dhlr-tauri --target x86_64-apple-darwin`; if Cargo reports a lockfile change, run `cargo metadata --format-version 1 >/dev/null` and keep the updated `Cargo.lock`.

- [ ] **Step 6: Run compile and behavior checks to verify they pass**

Run: `cargo check -p dhlr-tauri --target x86_64-apple-darwin`
Expected: PASS with no unresolved Windows-only symbols.

Run: `cargo test --test macos_compat tauri_gui_source_has_non_windows_process_command_branches`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add tests/macos_compat.rs src-tauri/src/lib.rs src-tauri/src/net_split.rs src-tauri/Cargo.toml Cargo.lock
git commit -m "fix: gate Windows-only Tauri commands"
```

### Task 4: Make Pandoc Tests Platform-Neutral

**Files:**
- Modify: `tests/md2docx.rs`
- Modify: `tests/md2pdf.rs`
- Modify: `tests/macos_compat.rs`

**Interfaces:**
- Consumes: `pdf_to_image::tool_paths::primary_executable_name("pandoc") -> String`.
- Produces: `tests/macos_compat.rs::pandoc_binary_name_has_no_windows_extension_on_macos`.

- [ ] **Step 1: Write the failing test**

```rust
#[cfg(not(windows))]
#[test]
fn pandoc_binary_name_has_no_windows_extension_on_macos() {
    assert_eq!(
        pdf_to_image::tool_paths::primary_executable_name("pandoc"),
        "pandoc"
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test macos_compat pandoc_binary_name_has_no_windows_extension_on_macos`
Expected: FAIL to compile because `tool_paths` is private in `src/lib.rs`.

- [ ] **Step 3: Expose the module and use it in integration tests**

Change `mod tool_paths;` to `pub mod tool_paths;` in `src/lib.rs`. In `tests/md2docx.rs` and `tests/md2pdf.rs`, replace the hard-coded `.join("pandoc.exe")` fixture path with `.join(pdf_to_image::tool_paths::primary_executable_name("pandoc"))`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test macos_compat pandoc_binary_name_has_no_windows_extension_on_macos`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/lib.rs tests/macos_compat.rs tests/md2docx.rs tests/md2pdf.rs
git commit -m "test: resolve pandoc binary by platform"
```

### Task 5: Document and Verify macOS Workflow

**Files:**
- Modify: `README.md`
- Modify: `package.json`
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: `cargo test`, `cargo build --release`, `pnpm install --frozen-lockfile`, `pnpm check`, `pnpm -C ui build`, `pnpm tauri dev`, `pnpm tauri build`.
- Produces: A README macOS section and CI that builds the Tauri package on macOS in addition to running CLI tests/build.

- [ ] **Step 1: Write the failing documentation contract**

Add to `tests/macos_compat.rs`:

```rust
#[test]
fn readme_documents_macos_setup() {
    let readme = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"),
    )
    .expect("README readable");

    assert!(readme.contains("## macOS"));
    assert!(readme.contains("brew install pandoc"));
    assert!(readme.contains("pnpm tauri build"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test macos_compat readme_documents_macos_setup`
Expected: FAIL because the README has only a short "Platform notes" section.

- [ ] **Step 3: Add macOS build and runtime instructions**

In `README.md`, add `## macOS` with: install Rust, Xcode Command Line Tools (`xcode-select --install`), pandoc (`brew install pandoc`), pnpm dependencies (`pnpm install --frozen-lockfile`); run CLI tests/build; run GUI with `pnpm tauri dev`; build app with `pnpm tauri build`; note that `add-path`, Windows context-menu integration, network-split configuration, and process management are Windows-only; explain that `md2pdf` uses Chrome/Edge/Chromium/Brave under `/Applications`. Replace Windows-only release-output wording with platform-neutral wording and list `.app`/`.dmg` outputs for macOS. Remove the absolute `D:/dhlx/pdf-to-image/add-context-menu.reg` link because the file is not copied.

- [ ] **Step 4: Extend CI's macOS coverage**

In `.github/workflows/ci.yml`, add a macOS-only step after `cargo build --release`: `cargo check -p dhlr-tauri`. Keep the existing three-OS matrix and existing Rust toolchain/cache steps.

- [ ] **Step 5: Run full verification**

Run:
```bash
cargo test
cargo build --release
cargo check -p dhlr-tauri --target x86_64-apple-darwin
pnpm install --frozen-lockfile
pnpm check
pnpm -C ui build
```
Expected: all commands exit 0. If `pnpm install --frozen-lockfile` fails because the copied lockfile encodes Windows-only optional packages, run `pnpm install` once, commit the regenerated `pnpm-lock.yaml`, and rerun the frozen install.

- [ ] **Step 6: Exercise the CLI end to end**

Run:
```bash
cargo run --release -- --help
cargo run --release -- image2pdf ui/public/favicon.svg --output /tmp/dhlr-smoke.pdf
```
Expected: help lists `dhlr` subcommands; the second command exits non-zero with an unsupported image-format error (the SVG is not a raster input), proving argument parsing and input validation run on macOS. Then generate a tiny PNG with the existing `image` test helpers or `sips`:
```bash
sips -s format png /System/Library/CoreServices/DefaultDesktop.jpg --out /tmp/dhlr-smoke.png
cargo run --release -- image2pdf /tmp/dhlr-smoke.png --output /tmp/dhlr-smoke.pdf
test -s /tmp/dhlr-smoke.pdf
```
Expected: `/tmp/dhlr-smoke.pdf` exists and is non-empty.

- [ ] **Step 7: Commit**

```bash
git add README.md package.json .github/workflows/ci.yml tests/macos_compat.rs pnpm-lock.yaml
git commit -m "docs: document and verify macOS support"
```
