# dhlr GUI Bundled-Font Chinese Design

**Goal:** Make `dhlr-gui` display Chinese reliably by translating the GUI into Simplified Chinese and bundling a Chinese-capable font into the built executable, while keeping the existing tool workflows intact.

## Problem

The user still sees two issues:

- GUI labels are not consistently in Chinese
- Chinese file and folder paths can render as tofu blocks or garbled text

The previous attempt depended too heavily on runtime environment assumptions. For this pass, we need a deterministic display path.

## Chosen Direction

Use a build-time bundled font strategy with a runtime fallback stack:

- At build time on Windows, copy one available system Chinese font into `OUT_DIR`
- At runtime, embed that copied font through `include_bytes!`
- Inject the embedded font into both proportional and monospace font families in egui
- Keep default fonts behind it for Latin text and symbols

This gives stable Chinese rendering without keeping a proprietary font file inside the repository.

## UI Localization Scope

Translate the following GUI surfaces to Simplified Chinese:

- window title
- top-level tabs
- sub-operation buttons
- form labels
- helper text
- action buttons
- status panel
- progress labels
- drag-and-drop guidance

Internal Rust enums, command routing, and CLI identifiers remain unchanged.

## Architecture

### Build Layer

Add `build.rs`:

- search common Windows system font candidates
- copy the first available candidate into `$OUT_DIR/embedded_zh_font.ttf`
- if no font is found, write an empty placeholder file so compilation still succeeds

### Runtime Layer

In `dhlr-gui.rs`:

- load `include_bytes!(concat!(env!("OUT_DIR"), "/embedded_zh_font.ttf"))`
- if bytes are non-empty, register that font in egui
- prepend it to both proportional and monospace families
- fall back to egui defaults if necessary

### Validation Layer

Add small unit tests that verify:

- localized labels return Chinese text
- embedded font bytes are present on Windows builds

These are not full rendering tests, but they protect the intended wiring.

## UX Expectations

Once complete:

- Chinese paths should render normally in fields, logs, and status panels
- all visible tool labels should be Chinese
- drag-and-drop zones should remain visible and understandable
- the GUI should feel like a localized desktop utility rather than a partially translated wrapper

## Risks

- Different Windows machines may not contain the same font files, so the build script must try multiple candidates
- If no system Chinese font is available, build output should remain functional, but Chinese may still degrade
- Translating many UI strings at once risks accidental syntax or encoding issues; verification must rely on compiler output and actual GUI behavior, not terminal echo alone

## Success Criteria

- `dhlr-gui` compiles with bundled font support
- GUI labels are Chinese
- Chinese paths display correctly in the running GUI
- tests and release build remain green
