# Cross-Platform CLI Design

**Goal:** Make the `pdf-to-image` CLI run consistently on Windows, macOS, and Linux while keeping Windows shell integration optional.

## Scope

- Keep the Rust CLI cross-platform.
- Keep PDF rendering based on Pdfium for text fidelity.
- Use `pdfium-auto` to download and cache a matching platform library when a local or system library is unavailable.
- Retain the Windows context-menu `.reg` file as an optional Windows-only extra.
- Add CI coverage for Windows, macOS, and Linux.

## Recommended Approach

### Option 1: Runtime auto-download of Pdfium

- Use `pdfium-render` for rendering.
- Use `pdfium-auto` to resolve a platform-matching shared library at runtime.
- Prefer a local library beside the executable first, then fall back to the system library, then to the downloaded cache.

Pros:
- Cross-platform with one CLI code path.
- No manual setup required on first successful run.
- Keeps release artifacts smaller than bundling Pdfium into the executable.

Cons:
- First run may require network access.

### Option 2: Bundle Pdfium into every release build

- Use `pdfium-auto` bundled mode or a custom release pipeline to embed the library.

Pros:
- Fully offline runtime.

Cons:
- Larger release binaries.
- More complicated release pipeline.

### Option 3: Separate render backends per platform

- Use Pdfium on some platforms and other renderers elsewhere.

Pros:
- Maximum flexibility.

Cons:
- Higher maintenance cost.
- More testing and behavioral drift.

## Recommendation

Choose Option 1 for the core CLI. It gives the cleanest cross-platform story with the smallest maintenance burden. Windows shell integration remains outside the core and does not block other platforms.

## Architecture

- `render` resolves Pdfium in this order:
  1. executable directory
  2. current working directory
  3. system library path
  4. `pdfium-auto` downloaded cache
- `render` must use the platform-native library filename rather than hardcoding `pdfium.dll`.
- CLI behavior and output remain unchanged across platforms.
- Windows context-menu registration stays in `add-context-menu.reg`, documented as optional.

## Testing

- Unit tests for platform-aware library candidate resolution.
- Existing CLI integration tests remain the cross-platform regression suite.
- CI runs `cargo test` and `cargo build --release` on all three desktop platforms.
