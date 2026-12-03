# Render Progress CLI Design

**Goal:** Add stage-aware CLI progress feedback that appears only in interactive terminals and stays out of redirected output and scripts.

## Requirements

- Show progress for render, compose, and write stages.
- Display the progress bar only when `stderr` is attached to a TTY.
- Keep successful non-interactive runs silent.
- Avoid coupling Pdfium rendering logic directly to terminal UI code.
- Preserve the existing CLI behavior for `grid` and `pages` modes.

## Chosen Approach

- Introduce a small progress event abstraction in the library crate.
- Let `run()` choose between a terminal-backed sink and a no-op sink.
- Emit stage events for render, page writing, grid composition, and grid PNG writing.

This keeps terminal concerns in the CLI flow while leaving rendering and output code reusable and testable.

## Architecture

- `progress`: defines the stage event shape, the sink trait, a no-op sink, and an `indicatif`-backed terminal sink.
- `lib`: detects whether `stderr` is a TTY and wires the appropriate sink into render and output helpers.
- `render`: emits progress events at render start, after each page, and at successful completion.

## Terminal Behavior

- Interactive terminal:
  - `pages` mode shows `Rendering pages` progress, then `Writing pages` progress.
  - `grid` mode shows `Rendering pages` progress, then `Composing grid` spinner, then `Writing PNG` spinner.
- Non-interactive terminal: do not emit progress output.
- On successful completion: clear the bar so the CLI remains quiet after finishing.

## Testing

- Add a render-level test that verifies progress updates are reported for each rendered page.
- Add pipeline tests that verify `pages` and `grid` emit the expected stage sequence.
- Keep CLI integration tests running through redirected pipes to confirm successful non-TTY runs stay silent.
