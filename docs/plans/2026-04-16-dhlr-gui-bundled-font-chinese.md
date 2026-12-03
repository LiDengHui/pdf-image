# dhlr GUI Bundled-Font Chinese Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Translate `dhlr-gui` into Simplified Chinese and bundle a Chinese-capable font into the built executable so Chinese labels and Chinese paths render reliably.

**Architecture:** Add a `build.rs` step that copies one available Windows Chinese font into `OUT_DIR`, then embed that generated file into the GUI binary at compile time. Update GUI strings to Chinese and register the bundled font in egui before rendering the interface.

**Tech Stack:** Rust, `eframe`/`egui`, Cargo build script, Windows system fonts, existing `pdf_to_image` GUI runtime

---

### Task 1: Add the build-time font bundling path

**Files:**
- Create: `build.rs`

**Step 1: Find candidate system fonts**

Probe several Windows fonts such as:

- `simhei.ttf`
- `simfang.ttf`
- `simkai.ttf`
- `simsunb.ttf`
- `msyh.ttc`

**Step 2: Copy one available font into `OUT_DIR`**

Write it as `embedded_zh_font.ttf`.

**Step 3: Preserve compile success when no font exists**

Create an empty placeholder file when no candidate is found so the binary still compiles.

### Task 2: Add failing localization and font tests

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Add a localized-label unit test**

Assert that a top tab label returns the expected Chinese text.

**Step 2: Add a bundled-font presence test**

On Windows, assert that embedded font bytes are non-empty.

**Step 3: Run the GUI test target to confirm failure before implementation**

Run: `cargo test --bin dhlr-gui`
Expected: fail on English labels or missing embedded font wiring

### Task 3: Wire the bundled font into egui

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Add `include_bytes!` for the generated font**

Point at `OUT_DIR/embedded_zh_font.ttf`.

**Step 2: Register the font in egui**

Insert it into both proportional and monospace font families.

**Step 3: Guard empty-font case**

If the generated file is empty, skip the registration cleanly.

### Task 4: Translate GUI copy into Chinese

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Translate top navigation**

- window title
- top tabs
- sub-tabs

**Step 2: Translate workflow panels**

- labels
- helper copy
- status copy
- drag hints

**Step 3: Translate progress language**

Keep the same progress logic, but make stages and messages Chinese.

### Task 5: Verify and rebuild

**Files:**
- Modify: `README.md`

**Step 1: Document the Chinese display strategy**

Note that the GUI now bundles a Chinese-capable font during Windows builds.

**Step 2: Run verification**

Run: `cargo fmt`
Expected: formatting succeeds

Run: `cargo test`
Expected: all tests pass

Run: `cargo build --release --bin dhlr-gui`
Expected: release GUI builds successfully

**Step 3: Manual smoke check**

Run the GUI and confirm:

- Chinese tabs show correctly
- Chinese path text shows correctly
- no tofu blocks appear for common Chinese names
