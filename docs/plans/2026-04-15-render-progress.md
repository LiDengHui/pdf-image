# Render Progress Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add interactive, stage-aware progress feedback to the CLI without coupling terminal UI directly into the PDF rendering and output logic.

**Architecture:** The library will introduce a small progress event abstraction that can receive pipeline lifecycle updates. `run()` will decide whether to create a real terminal progress sink or a no-op sink based on whether `stderr` is a TTY, then pass that sink into rendering and output helpers. The render loop will emit one update per completed page, `pages` mode will emit per-page write updates, and `grid` mode will emit compose/write stage transitions.

**Tech Stack:** Rust, `clap`, `indicatif`, `pdfium-render`, `image`, `rayon`, `thiserror`, `assert_cmd`, `justpdf`, `tempfile`

---

### Task 1: Document the feature and add failing stage progress tests

**Files:**
- Create: `D:/dhlx/pdf-to-image/docs/plans/2026-04-15-render-progress-design.md`
- Create: `D:/dhlx/pdf-to-image/tests/render_progress.rs`

**Step 1: Write the failing test**

Add tests that generate a small PDF, invoke progress-aware render and pipeline entry points, and assert that `pages` and `grid` modes emit the expected stage sequence.

**Step 2: Run test to verify it fails**

Run: `cargo test render_pdf_reports_progress_for_each_page --test render_progress`

Expected: FAIL because the stage-aware progress API does not exist yet.

**Step 3: Write minimal implementation**

Add the stage event type and sink abstraction needed to compile the new tests.

**Step 4: Run test to verify it passes**

Run: `cargo test render_pdf_reports_progress_for_each_page --test render_progress`

Expected: PASS

### Task 2: Add terminal-aware, stage-aware CLI wiring

**Files:**
- Modify: `D:/dhlx/pdf-to-image/Cargo.toml`
- Modify: `D:/dhlx/pdf-to-image/src/lib.rs`
- Create: `D:/dhlx/pdf-to-image/src/progress.rs`
- Modify: `D:/dhlx/pdf-to-image/src/render.rs`

**Step 1: Write the failing test**

Add a CLI integration test that succeeds through redirected pipes and asserts that a non-TTY successful run keeps `stderr` empty.

**Step 2: Run test to verify it fails**

Run: `cargo test successful_runs_stay_quiet_when_stderr_is_not_a_tty --test cli`

Expected: FAIL after the feature is wired because the terminal output path has not been constrained yet.

**Step 3: Write minimal implementation**

Use `stderr().is_terminal()` to choose between an `indicatif` sink and a no-op sink, then route render, compose, and write updates through the new pipeline API.

**Step 4: Run test to verify it passes**

Run: `cargo test successful_runs_stay_quiet_when_stderr_is_not_a_tty --test cli`

Expected: PASS

### Task 3: Verify the full behavior

**Files:**
- Modify: `D:/dhlx/pdf-to-image/README.md` if user-facing CLI behavior needs documentation

**Step 1: Run targeted tests**

Run: `cargo test render_progress --test render_progress`

Expected: PASS

**Step 2: Run the full test suite**

Run: `cargo test`

Expected: PASS

**Step 3: Smoke test the interactive CLI path**

Run: `cargo run -- "D:/dhlx/pdf-to-image/4.10-认知评估与训练系统说明书A2.pdf" --mode grid --dpi 100 --output "D:/dhlx/pdf-to-image/output/a2-progress-smoke"`

Expected: PASS and display stage-aware progress when run in an interactive terminal.
