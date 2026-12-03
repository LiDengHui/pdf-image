# Cross-Platform CLI Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make the PDF-to-image CLI portable across Windows, macOS, and Linux while preserving text quality and keeping Windows shell integration optional.

**Architecture:** The CLI will keep a single Pdfium-based rendering path. Platform-specific dynamic library handling will move into a small resolver that prefers local libraries, then system libraries, then the `pdfium-auto` cache. Windows right-click integration will remain a separate artifact and CI will validate the CLI on three operating systems.

**Tech Stack:** Rust, `clap`, `pdfium-render`, `pdfium-auto`, `rayon`, `image`, `thiserror`, `assert_cmd`, GitHub Actions

---

### Task 1: Align Pdfium dependencies

**Files:**
- Modify: `D:/dhlx/pdf-to-image/Cargo.toml`
- Modify: `D:/dhlx/pdf-to-image/Cargo.lock`

**Step 1: Write the failing test**

Use the existing build as the red signal: dependency graph currently includes multiple `pdfium-render` versions.

**Step 2: Run test to verify it fails**

Run: `cargo tree -d`

Expected: duplicate `pdfium-render` entries.

**Step 3: Write minimal implementation**

Pin the direct `pdfium-render` dependency to the same compatible major/minor line used by `pdfium-auto`.

**Step 4: Run test to verify it passes**

Run: `cargo tree -d`

Expected: no duplicate `pdfium-render` entry remains.

### Task 2: Make library resolution platform-aware

**Files:**
- Modify: `D:/dhlx/pdf-to-image/src/render.rs`
- Modify: `D:/dhlx/pdf-to-image/src/error.rs`
- Modify: `D:/dhlx/pdf-to-image/tests/pdfium_paths.rs`

**Step 1: Write the failing test**

Add tests that assert candidate library paths are based on the current platform library name rather than a hardcoded Windows filename.

**Step 2: Run test to verify it fails**

Run: `cargo test --test pdfium_paths`

Expected: fail because the implementation currently hardcodes `pdfium.dll`.

**Step 3: Write minimal implementation**

Use `Pdfium::pdfium_platform_library_name()` and `Pdfium::pdfium_platform_library_name_at_path()` to build candidates, and make the error message platform-neutral.

**Step 4: Run test to verify it passes**

Run: `cargo test --test pdfium_paths`

Expected: pass.

### Task 3: Document runtime behavior

**Files:**
- Create: `D:/dhlx/pdf-to-image/README.md`
- Modify: `D:/dhlx/pdf-to-image/docs/plans/2026-04-15-pdf-to-image-design.md`
- Modify: `D:/dhlx/pdf-to-image/docs/plans/2026-04-15-pdf-to-image.md`

**Step 1: Write the failing test**

Use a documentation checklist: no root README currently explains cross-platform setup, first-run download behavior, or Windows-only shell integration.

**Step 2: Run test to verify it fails**

Run: `Test-Path README.md`

Expected: `False`

**Step 3: Write minimal implementation**

Add a README covering CLI usage, first-run Pdfium download, cache location, and optional Windows `.reg` integration.

**Step 4: Run test to verify it passes**

Run: `Test-Path README.md`

Expected: `True`

### Task 4: Add multi-platform CI

**Files:**
- Create: `D:/dhlx/pdf-to-image/.github/workflows/ci.yml`

**Step 1: Write the failing test**

Use the missing workflow file as the red signal.

**Step 2: Run test to verify it fails**

Run: `Test-Path .github/workflows/ci.yml`

Expected: `False`

**Step 3: Write minimal implementation**

Create a workflow that runs `cargo test` and `cargo build --release` on Windows, Ubuntu, and macOS.

**Step 4: Run test to verify it passes**

Run: `Test-Path .github/workflows/ci.yml`

Expected: `True`

### Task 5: Verify the shipping experience

**Files:**
- Modify: `D:/dhlx/pdf-to-image/add-context-menu.reg` only if documentation comments are needed

**Step 1: Run the full test suite**

Run: `cargo test`

Expected: PASS

**Step 2: Build the release executable**

Run: `cargo build --release`

Expected: PASS

**Step 3: Reinstall the global command**

Run: `cargo install --path . --force`

Expected: PASS

**Step 4: Smoke test the installed command**

Run: `pdf-to-image --help`

Expected: PASS
