# dhlr GUI Chinese Polish Design

**Goal:** Improve the GUI so Chinese UI copy and Chinese file paths display correctly, drag-and-drop targets are obvious, and progress feedback feels like a real desktop tool instead of a log-only wrapper.

## Problems Observed

- The page structure is better than before, but the drop target is still implicit.
- Chinese text in the UI and Chinese paths can render as garbled or missing glyphs.
- Progress feedback is too text-heavy and does not show a strong sense of stage or completion.
- Some labels still feel like internal tool text rather than a polished end-user interface.

## User-Validated Direction

The user wants:

- the GUI translated to Chinese
- Chinese paths and filenames to display correctly
- stronger drag-and-drop affordances
- a more refined UI pass on top of the existing tabbed structure

The user is comfortable with a system-font-first strategy plus a fallback plan when needed.

## Recommended Approach

### 1. Chinese Font Strategy

Use a font setup layer during GUI initialization:

- prefer Windows system Chinese fonts from `C:\Windows\Fonts`
- prioritize regular, readable fonts before legacy fallback fonts
- inject the chosen font into both proportional and monospace families for egui
- keep the default egui fonts in the stack so Latin and symbols still render well

This solves the core display issue for:

- Chinese tab labels
- Chinese buttons and status text
- Chinese paths and filenames shown in text fields, logs, and output panels

### 2. Full Chinese UI Copy

Convert visible GUI copy to Chinese:

- window title
- top tabs
- sub-operation buttons
- field labels
- action buttons
- status titles
- drag-and-drop hints
- progress stage labels

Command routing and internal enum names can stay in English to avoid disturbing the execution layer.

### 3. Visible Drop Zones

Each active operation panel should include a dedicated drag area with:

- a large bordered surface
- explicit Chinese instructions
- accepted file type hints
- highlighted state when files are hovering over the window

The drop zone should feel intentional and discoverable, not like a hidden power-user feature.

### 4. Better Progress Model

Progress should become a first-class right-panel component:

- current phase name
- determinate progress bar when totals are known
- spinner-style running state when only phase is known
- latest event text below the bar

Existing `ProgressEvent` values are already enough to derive this.

### 5. Additional UI Polish

Refine the visual hierarchy:

- stronger section titles
- cleaner Chinese helper text
- more obvious primary action button
- calmer but clearer status colors
- drop zone styling that stands apart from ordinary cards

The GUI should feel like a practical Chinese desktop utility, not a translated debug panel.

## Implementation Notes

- Reuse the existing `run_with_progress()` architecture
- extend the GUI event channel with explicit progress updates
- keep drag handling global, but present drop targets locally inside the active workflow panel
- keep current multiline path model for this iteration unless it blocks the design goals

## Success Criteria

- Chinese UI copy renders correctly without missing glyphs
- Chinese paths display correctly in fields, status panels, and logs
- users can immediately see where drag-and-drop is supported
- progress feedback is visible as a true stage/progress component
- the interface feels more finished and easier to trust
