# PDF Merge And Split Design

**Goal:** Add a `dhlx pdf` command group that supports PDF merge and split operations through `--merge/-m` and `--split/-s`.

## Requirements

- Add `dhlx pdf` as a new command group.
- Support:
  - `dhlx pdf -m <input1.pdf> <input2.pdf> ... -o <merged.pdf>`
  - `dhlx pdf -s <input.pdf> -o <output-dir> [--pages 1,2,3]`
- `--merge` and `--split` must be mutually exclusive.
- Merge keeps the exact input order.
- Split accepts one input PDF only.
- Split page markers are 1-based and mean “split after this page”.
- If split markers are omitted, split into one PDF per page.
- Split markers should be sorted and de-duplicated internally.
- Markers greater than the total page count should be ignored.
- Markers less than 1 should fail validation.
- Non-PDF inputs should fail with a clear error.

## Chosen Approach

- Add a new `PdfArgs` command payload under the top-level `dhlx` CLI.
- Implement merge and split behavior in a new `pdf_ops` module.
- Use a PDF manipulation crate designed for document-level page access so the implementation does not need to rasterize pages.

## CLI Shape

```text
dhlx pdf --merge <input1.pdf> <input2.pdf> ... --output <merged.pdf>
dhlx pdf --split <input.pdf> --output <output-dir> [--pages 1,2,3]
```

Short flags:

- `--merge`, `-m`
- `--split`, `-s`
- `--output`, `-o`

## Split Semantics

Examples for a 10-page PDF:

- `--pages 1`
  - outputs page ranges `1` and `2-10`
- `--pages 1,2,3`
  - outputs page ranges `1`, `2`, `3`, and `4-10`
- no `--pages`
  - outputs `1`, `2`, `3`, ... `10`

Page markers are processed as follows:

- parse comma-separated values
- reject values less than 1
- sort ascending
- remove duplicates
- discard markers greater than or equal to the document page count

## Output Naming

- Merge:
  - `--output` must be a PDF file path
- Split:
  - `--output` must be a directory path
  - output files use the pattern:
    - `<input-stem>-part-0001.pdf`
    - `<input-stem>-part-0002.pdf`
    - ...

## Progress

- Merge:
  - `Loading PDFs`
  - `Merging PDFs`
  - `Writing PDF`
- Split:
  - `Loading PDF`
  - `Building split PDFs`
  - `Writing PDFs`

## Testing

- CLI parsing tests for `dhlx pdf -m ...` and `dhlx pdf -s ...`
- Merge integration test for output file creation and merged page count
- Split integration tests for:
  - default per-page splitting
  - explicit split markers
  - sorted/deduplicated marker handling
  - ignoring out-of-range markers
  - rejecting invalid markers and non-PDF inputs
