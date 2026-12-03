# DHLX CLI Design

**Goal:** Rename the CLI to `dhlx`, move the existing PDF-to-image flow under `pdf2image`, and add an `image2pdf` subcommand that supports directory input or explicit image lists.

## Requirements

- Rename the CLI command from `pdf-to-image` to `dhlx`.
- Replace the flat CLI with subcommands:
  - `dhlx pdf2image ...`
  - `dhlx image2pdf ...`
- Preserve the current `pdf2image` behavior and progress reporting.
- Add `image2pdf` support for:
  - a single directory input, scanning that directory for images and sorting them by filename
  - multiple image file inputs, preserving the order passed on the command line
- Do not support mixing directory and file inputs in one invocation.
- Keep successful non-interactive runs quiet.

## Chosen Approach

- Split the top-level CLI into a command dispatcher plus two focused modules:
  - `pdf2image`
  - `image2pdf`
- Keep shared terminal progress logic in `progress`.
- Add a new image-to-PDF writer module using a PDF generation crate designed for embedding raster images into pages.

This keeps the existing PDF rendering path isolated while letting `image2pdf` grow without inheriting unrelated PDF-to-image options.

## CLI Shape

```text
dhlx pdf2image <input.pdf> [--output <dir>] [--mode <grid|pages>] [--columns <n>] [--dpi <n>] [--threads <n>]
dhlx image2pdf <input...> --output <output.pdf>
```

`image2pdf` input rules:

- One directory argument:
  - collect supported image files from that directory
  - sort them by filename
- Multiple file arguments:
  - preserve the command-line order exactly
- Mixed file and directory arguments:
  - return a clear validation error

## Image2Pdf Scope

The first version should stay intentionally small:

- Support `png`, `jpg`, and `jpeg`
- Scan only the top level of a directory
- Create one PDF page per image
- Fit each image to the page without cropping
- Keep page sizing simple, with a default document page size such as A4 unless the implementation naturally supports original image size

## Progress

`pdf2image` keeps the existing stage-aware progress.

`image2pdf` should add its own stage events:

- `Loading images`
- `Building PDF pages`
- `Writing PDF`

## Testing

- CLI parsing tests for `dhlx pdf2image` and `dhlx image2pdf`
- Integration tests for:
  - directory input sorting by filename
  - multiple file input preserving command-line order
  - mixed directory and file input failing validation
  - output PDF file creation
- Non-TTY success-path test to ensure `stderr` remains quiet
