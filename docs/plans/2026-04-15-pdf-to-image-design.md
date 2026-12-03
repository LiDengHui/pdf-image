# PDF To Image CLI Design

**Goal:** Build a Rust CLI that converts a single PDF into PNG output in either per-page mode or a grid-composited mode.

## Requirements

- Input is a single PDF file.
- Default mode is `grid`.
- `pages` mode exports one PNG per page.
- `grid` mode renders all pages and combines them into one PNG.
- Grid layout defaults to one column and supports custom column counts.
- The tool should stay as pure Rust as practical and avoid requiring external system libraries.
- The tool should use multiple threads to handle large PDFs efficiently.

## CLI Shape

```text
pdf-to-image <input.pdf> [--output <dir>] [--mode <grid|pages>] [--columns <n>] [--dpi <n>] [--threads <n>]
```

Defaults:

- `--mode grid`
- `--columns 1`
- `--dpi 144`
- `--threads auto`
- `--output <input-stem>-images`

Output naming:

- `pages` mode: `page-0001.png`, `page-0002.png`, ...
- `grid` mode: `<input-stem>-grid.png`

## Architecture

- `cli`: argument parsing and validation.
- `render`: open the PDF and render each page to RGBA pixels.
- `pages`: write one PNG per page.
- `grid`: place rendered pages into a centered grid and encode the final PNG.
- `errors`: central application error type.

## Rendering Strategy

- Initial implementation used `justpdf`, but text rendering quality proved insufficient for real documents.
- Switch the rendering backend to `pdfium-render`, which wraps the Chromium Pdfium engine and generally provides stronger text fidelity.
- Resolve the platform-specific Pdfium shared library from the executable directory first, then the working directory, then the system library path, then the `pdfium-auto` cache.
- Render pages in parallel with `rayon`.
- Preserve page order by tagging each rendered result with its page index and sorting before output.

## Large File Strategy

- Allow explicit `--threads`.
- Default to a bounded automatic thread count.
- Estimate the output canvas size before building the grid image.
- Return a clear error when the merged output would be too large for safe in-memory composition.

## Grid Composition

- Compute the maximum rendered page width and height.
- Use those values as the grid cell size.
- Center each page image in its cell without stretching.
- Fill unused cell space with white.

## Testing

- Unit tests for CLI validation and grid math.
- Integration tests for:
  - page mode exporting multiple files
  - grid mode producing a single PNG
  - column layout affecting output dimensions
