# PDF Merge And Split Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add `dhlx pdf --merge/-m` and `dhlx pdf --split/-s` so the CLI can merge multiple PDFs and split one PDF into multiple output files.

**Architecture:** The top-level CLI will gain a new `PdfArgs` command group that uses mutually exclusive `--merge` and `--split` mode flags. A new `pdf_ops` module will validate input/output combinations, parse split markers, and perform document merge/split operations using a document-level PDF library instead of rasterization. Shared progress reporting will be extended so `pdf2image`, `image2pdf`, and `pdf` operations all follow the same TTY-aware behavior.

**Tech Stack:** Rust, `clap`, `lopdf`, `image`, `indicatif`, `pdfium-render`, `printpdf`, `rayon`, `thiserror`, `assert_cmd`, `justpdf`, `tempfile`

---

### Task 1: Add CLI parsing for the new `pdf` command

**Files:**
- Modify: `D:/dhlx/pdf-to-image/src/lib.rs`
- Modify: `D:/dhlx/pdf-to-image/tests/cli.rs`

**Step 1: Write the failing test**

Add parsing tests that expect:
- `dhlx pdf -m a.pdf b.pdf -o merged.pdf`
- `dhlx pdf -s input.pdf -o out-dir --pages 1,2,3`

**Step 2: Run test to verify it fails**

Run: `cargo test cli_parses_pdf_merge_and_split --test cli`

Expected: FAIL because the `pdf` command does not exist yet.

**Step 3: Write minimal implementation**

Add `PdfArgs` and the `pdf` command variant with mutually exclusive merge/split mode flags.

**Step 4: Run test to verify it passes**

Run: `cargo test cli_parses_pdf_merge_and_split --test cli`

Expected: PASS

### Task 2: Add split marker parsing and validation behind tests

**Files:**
- Create: `D:/dhlx/pdf-to-image/src/pdf_ops.rs`
- Create: `D:/dhlx/pdf-to-image/tests/pdf_ops.rs`
- Modify: `D:/dhlx/pdf-to-image/src/error.rs`

**Step 1: Write the failing test**

Add tests for:
- sorting and de-duplicating split markers
- discarding markers greater than the page count
- rejecting markers below 1
- rejecting non-PDF inputs

**Step 2: Run test to verify it fails**

Run: `cargo test --test pdf_ops`

Expected: FAIL because split parsing and validation do not exist yet.

**Step 3: Write minimal implementation**

Implement PDF input validation, split marker parsing, and normalized range generation.

**Step 4: Run test to verify it passes**

Run: `cargo test --test pdf_ops`

Expected: PASS

### Task 3: Implement PDF merge

**Files:**
- Modify: `D:/dhlx/pdf-to-image/Cargo.toml`
- Modify: `D:/dhlx/pdf-to-image/src/pdf_ops.rs`
- Modify: `D:/dhlx/pdf-to-image/src/progress.rs`
- Modify: `D:/dhlx/pdf-to-image/tests/pdf_ops.rs`

**Step 1: Write the failing test**

Add an integration test that creates small fixture PDFs, merges them, and verifies the merged page count.

**Step 2: Run test to verify it fails**

Run: `cargo test merge_pdfs_preserves_input_order --test pdf_ops`

Expected: FAIL because merge logic does not exist yet.

**Step 3: Write minimal implementation**

Use `lopdf` to merge PDFs in input order and write the merged document to the requested output path.

**Step 4: Run test to verify it passes**

Run: `cargo test merge_pdfs_preserves_input_order --test pdf_ops`

Expected: PASS

### Task 4: Implement PDF split

**Files:**
- Modify: `D:/dhlx/pdf-to-image/src/pdf_ops.rs`
- Modify: `D:/dhlx/pdf-to-image/tests/pdf_ops.rs`

**Step 1: Write the failing test**

Add tests for:
- default per-page splitting
- explicit `--pages 1,2,3`
- output file naming

**Step 2: Run test to verify it fails**

Run: `cargo test split_pdf_respects_markers --test pdf_ops`

Expected: FAIL because split writing does not exist yet.

**Step 3: Write minimal implementation**

Split the input document into new PDF files using the normalized split ranges and write them under the output directory.

**Step 4: Run test to verify it passes**

Run: `cargo test split_pdf_respects_markers --test pdf_ops`

Expected: PASS

### Task 5: Wire the new command and verify end to end

**Files:**
- Modify: `D:/dhlx/pdf-to-image/src/lib.rs`
- Modify: `D:/dhlx/pdf-to-image/README.md`

**Step 1: Add command dispatch**

Route `dhlx pdf ...` into `pdf_ops::run_with_progress()`.

**Step 2: Run focused tests**

Run: `cargo test --test cli`

Expected: PASS

**Step 3: Run PDF ops tests**

Run: `cargo test --test pdf_ops`

Expected: PASS

**Step 4: Run the full suite**

Run: `cargo test`

Expected: PASS

**Step 5: Smoke test merge and split**

Run:
- `cargo run -- pdf -m a.pdf b.pdf -o merged.pdf`
- `cargo run -- pdf -s merged.pdf -o split-out --pages 1,2`

Expected: PASS and produce the expected PDF outputs.
