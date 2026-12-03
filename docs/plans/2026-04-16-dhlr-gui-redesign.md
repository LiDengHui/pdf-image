# dhlr GUI Redesign Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Redesign `dhlr-gui` into a professional light workbench with picker-first workflows, stronger visual hierarchy, drag-and-drop support, and clearer task feedback.

**Architecture:** Keep the current `App -> Cli -> run_with_progress()` execution pipeline. Rebuild the GUI surface around reusable workbench cards, segmented controls, list-based inputs, and a fixed right-side task panel without changing the core conversion logic.

**Tech Stack:** Rust, `eframe`/`egui`, `rfd`, existing `pdf_to_image` runtime APIs, threaded background execution with channel updates

---

### Task 1: Establish reusable workbench styling primitives

**Files:**
- Modify: `src/gui/app.rs`
- Check: `src/gui/mod.rs`

**Step 1: Introduce color and spacing helpers**

Add small helper functions or constants for:

- canvas background
- card fill
- border stroke
- accent color
- success color
- error color

**Step 2: Introduce reusable card wrappers**

Add helper rendering methods for:

- section card
- side-panel card
- segmented selector
- labeled text field row

**Step 3: Verify compile shape**

Run: `cargo check --bin dhlr-gui`
Expected: GUI binary compiles or only reports follow-up rendering gaps.

### Task 2: Rebuild the app layout into a professional workbench

**Files:**
- Modify: `src/gui/app.rs`

**Step 1: Replace the simple top bar**

Render a compact header with:

- product title
- active subtitle
- large tab strip

**Step 2: Replace the old central panel flow**

Move to a two-column layout:

- left: active workflow card
- right: fixed task panel

**Step 3: Keep right panel card order stable**

Render fixed sections for:

- current status
- stage progress
- latest output
- tips and logs

### Task 3: Convert input UX from raw text boxes to picker-first cards

**Files:**
- Modify: `src/gui/app.rs`
- Review: `src/gui/forms.rs`

**Step 1: Add picker helpers**

Create helper methods for:

- pick one file
- pick many files
- pick one folder
- assign selected paths into the active form

**Step 2: Replace multi-line input-first UI**

Render list-backed multi-input sections with:

- add files
- add folder when relevant
- clear all
- row delete actions

**Step 3: Preserve text editing for advanced cases**

Keep editable text fields for single-path forms and compact manual editing for list entries when needed.

### Task 4: Add workflow-specific cards and parameter grids

**Files:**
- Modify: `src/gui/app.rs`

**Step 1: Add one main card per workflow**

Render dedicated methods for:

- `PDF 转图片`
- `图片转 PDF`
- `PDF 工具`
- `图片工具`
- `系统`

**Step 2: Add local segmented controls**

Use local mode selectors for:

- `PDF 工具`: `合并 / 拆分`
- `图片工具`: `合并 / 裁剪`

**Step 3: Tighten parameter layout**

Use compact grids for numeric and mode fields so the form reads like a tool panel rather than stacked debug controls.

### Task 5: Add drag-and-drop and smarter result actions

**Files:**
- Modify: `src/gui/app.rs`

**Step 1: Handle active-workflow drops**

Read dropped files from `egui` input and route them only to the active workflow.

**Step 2: Surface compatibility feedback**

Show a clear status message when dropped content does not fit the current workflow.

**Step 3: Expose output actions**

After successful runs:

- capture the latest output path
- show it in the side panel
- expose `打开输出位置`

### Task 6: Improve progress and status readability

**Files:**
- Modify: `src/gui/app.rs`
- Review: `src/gui/progress.rs`

**Step 1: Keep current progress integration**

Retain the existing progress channel flow and snapshot updates.

**Step 2: Present progress in the new side-panel card**

Render:

- stage title
- thick progress bar when progress fraction exists
- compact detail text such as `3/12`

**Step 3: Distinguish states clearly**

Use restrained visual differences for idle, running, success, and error states without making the UI noisy.

### Task 7: Update docs and verify end to end

**Files:**
- Modify: `README.md`

**Step 1: Update GUI notes**

Document:

- workbench layout
- picker-first inputs
- drag-and-drop support
- status and latest output side panel

**Step 2: Format and test**

Run: `cargo fmt`
Expected: formatting succeeds

Run: `cargo test`
Expected: current tests pass

Run: `cargo build --release --bin dhlr-gui`
Expected: release GUI builds successfully

**Step 3: Manual smoke check**

Run: `cargo run --bin dhlr-gui`
Expected: GUI opens with the new workbench layout and key workflows remain usable
