# dhlr GUI Chinese Polish Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Localize the `dhlr-gui` interface into Chinese, make Chinese paths render correctly with system-font fallback, strengthen per-operation drop zones, and upgrade the right-side progress/status presentation.

**Architecture:** Keep the existing tabbed GUI and command reuse pattern, but add a font initialization layer, a richer progress state model, and clearer per-operation presentation components. The GUI continues to build `Cli` requests and execute them through the existing library entrypoints.

**Tech Stack:** Rust, `eframe`/`egui`, `rfd`, existing `pdf_to_image` command runners, Windows system fonts

---

### Task 1: Add the Chinese font loading layer

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Add system font candidate discovery**

Implement a helper that checks common Windows Chinese font files such as:

- `C:\Windows\Fonts\simhei.ttf`
- `C:\Windows\Fonts\simfang.ttf`
- `C:\Windows\Fonts\simkai.ttf`
- `C:\Windows\Fonts\simsunb.ttf`

**Step 2: Inject chosen font into egui**

Load the first matching font file into egui font definitions and prepend it to both proportional and monospace families.

**Step 3: Keep defaults as fallback**

Leave egui defaults in the family list so Latin characters and symbols remain stable.

### Task 2: Translate visible GUI copy to Chinese

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Convert top navigation**

Translate:

- top tabs
- sub-tabs
- window title

**Step 2: Convert operation forms**

Translate:

- field labels
- helper copy
- picker button labels
- status and reset actions

**Step 3: Convert runtime feedback**

Translate:

- progress phase names
- success/failure text
- drag-and-drop hints

### Task 3: Introduce explicit progress state for the right panel

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Add a progress snapshot model**

Track:

- current phase label
- current and total counts when available
- determinate fraction when available
- indeterminate running state otherwise

**Step 2: Send structured progress updates**

Extend GUI event flow so `ProgressEvent` maps into a UI progress snapshot.

**Step 3: Render the new status module**

Show:

- stage label
- progress bar or spinner
- latest detail text

### Task 4: Make drop zones obvious inside each active tool panel

**Files:**
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Create a reusable drop-zone component**

Render a visually distinct area with:

- larger padding
- stronger border
- Chinese label
- accepted file type text

**Step 2: Place it in the active input panel**

Each major workflow should show the drop zone near its file-entry area.

**Step 3: Highlight on hover**

When files are hovering over the window, visually emphasize the drop zone and show active guidance.

### Task 5: Final UI polish and verification

**Files:**
- Modify: `README.md`
- Modify: `src/bin/dhlr-gui.rs`

**Step 1: Refine spacing and visual hierarchy**

Polish:

- status cards
- section headings
- primary action emphasis
- helper copy density

**Step 2: Update GUI docs**

Mention:

- Chinese UI
- system Chinese font support
- visible drag-and-drop areas
- richer progress panel

**Step 3: Verify**

Run: `cargo fmt`
Expected: formatting succeeds

Run: `cargo test`
Expected: all tests pass

Run: `cargo build --release --bin dhlr-gui`
Expected: release GUI builds successfully
