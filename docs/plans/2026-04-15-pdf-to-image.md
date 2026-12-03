# PDF To Image CLI Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build a Rust CLI that converts a PDF into PNG files or a grid-composited PNG with multithreaded rendering.

**Architecture:** The binary parses arguments with `clap`, renders PDF pages through `pdfium-render`, and either writes per-page PNG files or composes a grid image with the `image` crate. Shared logic lives in a library crate so it can be tested directly. The runtime resolves the platform-specific Pdfium shared library from the executable directory first, then the working directory, then the system search path, then the `pdfium-auto` cache.

**Tech Stack:** Rust, `clap`, `pdfium-render`, `rayon`, `image`, `thiserror`, `assert_cmd`, `tempfile`

---

### Task 1: Bootstrap the crate layout

**Files:**
- Create: `D:/dhlx/pdf-to-image/Cargo.toml`
- Create: `D:/dhlx/pdf-to-image/src/lib.rs`
- Create: `D:/dhlx/pdf-to-image/src/main.rs`
- Create: `D:/dhlx/pdf-to-image/tests/cli.rs`

**Step 1: Write the failing test**

Create a smoke test that runs the binary with a missing input file and expects a non-zero exit status.

**Step 2: Run test to verify it fails**

Run: `cargo test tests::missing_input -- --exact`

Expected: FAIL because the crate and binary do not exist yet.

**Step 3: Write minimal implementation**

Create the Cargo package and a minimal executable that parses args and returns an error for missing files.

**Step 4: Run test to verify it passes**

Run: `cargo test missing_input -- --exact`

Expected: PASS

### Task 2: Add grid layout logic behind tests

**Files:**
- Create: `D:/dhlx/pdf-to-image/src/grid.rs`
- Create: `D:/dhlx/pdf-to-image/tests/grid_layout.rs`
- Modify: `D:/dhlx/pdf-to-image/src/lib.rs`

**Step 1: Write the failing test**

Add tests for row/column counts, output size, and page placement offsets.

**Step 2: Run test to verify it fails**

Run: `cargo test grid_layout`

Expected: FAIL because layout helpers are not implemented.

**Step 3: Write minimal implementation**

Implement deterministic grid math for one-column and multi-column output.

**Step 4: Run test to verify it passes**

Run: `cargo test grid_layout`

Expected: PASS

### Task 3: Add PDF rendering and page export

**Files:**
- Create: `D:/dhlx/pdf-to-image/src/render.rs`
- Create: `D:/dhlx/pdf-to-image/src/pages.rs`
- Modify: `D:/dhlx/pdf-to-image/src/lib.rs`
- Modify: `D:/dhlx/pdf-to-image/tests/cli.rs`

**Step 1: Write the failing test**

Generate a tiny multi-page PDF fixture and assert that `--mode pages` writes one PNG per page.

**Step 2: Run test to verify it fails**

Run: `cargo test pages_mode_writes_all_pages -- --exact`

Expected: FAIL because rendering and export do not exist.

**Step 3: Write minimal implementation**

Render pages in parallel and write ordered PNG files to disk.

**Step 4: Run test to verify it passes**

Run: `cargo test pages_mode_writes_all_pages -- --exact`

Expected: PASS

### Task 4: Add grid composition and the default CLI flow

**Files:**
- Create: `D:/dhlx/pdf-to-image/src/compose.rs`
- Modify: `D:/dhlx/pdf-to-image/src/main.rs`
- Modify: `D:/dhlx/pdf-to-image/tests/cli.rs`

**Step 1: Write the failing test**

Assert that running the CLI with no mode flag writes one grid PNG by default, and that `--columns 2` changes the output dimensions.

**Step 2: Run test to verify it fails**

Run: `cargo test default_mode_is_grid -- --exact`

Expected: FAIL because the default mode still lacks grid composition.

**Step 3: Write minimal implementation**

Compose the rendered pages into one PNG using the shared grid layout helpers and write the final image.

**Step 4: Run test to verify it passes**

Run: `cargo test default_mode_is_grid -- --exact`

Expected: PASS

### Task 5: Build and verify the executable

**Files:**
- Modify: `D:/dhlx/pdf-to-image/README.md` if needed

**Step 1: Run the full test suite**

Run: `cargo test`

Expected: PASS

**Step 2: Build the release executable**

Run: `cargo build --release`

Expected: PASS and produce `target/release/pdf-to-image.exe`

**Step 3: Smoke test the built executable**

Run: `target/release/pdf-to-image.exe --help`

Expected: PASS and print CLI help.
