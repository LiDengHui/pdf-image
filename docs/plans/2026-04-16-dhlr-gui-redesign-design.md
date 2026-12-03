# dhlr GUI Redesign Design

**Goal:** Turn `dhlr-gui` into a professional light workbench that feels like a dependable desktop utility, while keeping the newly added progress reporting.

## Confirmed Direction

The approved direction is a `professional workbench` with a `steady light theme`.

The window should feel:

- calm, not flashy
- efficient, not dense
- trustworthy, not experimental

The GUI should look like a real tool used for document and image workflows, not a debug form and not a marketing page.

## User Problems

- The current interface is functionally useful, but visually too close to a raw form editor.
- Progress is now visible, but the rest of the page does not frame the workflow clearly.
- Common tasks still feel manual because inputs are represented as plain text boxes first.
- Multi-file operations do not feel controlled or ordered enough.
- Success, failure, and output location do not have a strong enough landing area.

## Product Direction

The redesign should optimize for three user outcomes:

- finish common tasks without typing most paths
- understand the current task status at a glance
- move through the window in a predictable desktop-tool workflow

## Layout

### Overall Window

Use a stable two-column workbench layout.

- Left column: about two thirds of the width, dedicated to the active operation
- Right column: about one third of the width, dedicated to status, progress, output, and guidance

The window should not jump between different layouts while the user is running tasks.

### Top Navigation

The top of the window should feel like a desktop tool strip:

- product title
- one-line subtitle for the active workflow
- a row of large top tabs

Tabs remain:

- `PDF 转图片`
- `图片转 PDF`
- `PDF 工具`
- `图片工具`
- `系统`

The selected tab should use a restrained blue-gray accent, not a bright or decorative color.

### Left Work Area

The left side uses `one primary card per workflow`.

Each workflow card follows the same order:

1. input source
2. parameters
3. output location
4. primary action

This keeps the mental model consistent across all tabs.

### Right Status Area

The right side uses four stacked cards:

1. `当前状态`
2. `阶段进度`
3. `最近输出`
4. `操作提示 / 日志`

These cards stay in the same order whether the app is idle, running, successful, or failed.

## Interaction Design

### Input Strategy

Inputs should be `button-first` and `text-second`.

- Single file workflows use `选择文件`
- Single directory workflows use `选择目录`
- Multi-file workflows use `添加文件` and `清空`
- Folder-accepting multi-input workflows may also use `添加目录`

Text boxes remain available for power users, but they should no longer be the primary visual emphasis.

### Drag and Drop

The active workflow card should expose a visible drop zone near the top of the input section.

The drop zone should:

- clearly describe accepted items
- highlight on hover
- only handle drops for the active workflow

Compatibility rules:

- single-input workflows keep the first compatible item
- multi-input workflows append compatible items in drop order
- incompatible drops surface a clear inline or status-panel message

### Ordered Multi-File Workflows

Ordered inputs should render as list rows rather than large multiline text areas.

Each row should show:

- file name
- shortened path
- remove action

The list should feel controlled and scannable.

### Execution Actions

The bottom of the main card should contain the execution bar:

- short helper text on the left
- primary `开始执行` button on the right

When running:

- execution button becomes disabled
- status panel becomes the main place for feedback

When successful:

- the latest output path becomes obvious
- a quick `打开输出位置` action should be available

## Visual Direction

### Theme

The approved visual tone is `steady light workbench`.

- background: warm off-white, not pure white
- cards: slightly darker than the background
- borders: light but visible
- corners: rounded, but modest
- shadows: subtle, used sparingly

### Accent Color

Use one restrained blue-gray accent for:

- active tab
- selected segmented control
- primary action button
- progress bar highlight

Use deep teal for success and muted brick red for failure.

### Typography

Typography should communicate hierarchy without becoming loud.

- window title: strong and compact
- section headings: clear but restrained
- field labels: readable and consistent
- helper text: smaller and lower contrast

Avoid oversized marketing-style headings.

### Spacing

The UI should feel organized through spacing more than decoration.

- generous spacing between cards
- tight but readable spacing inside cards
- strong alignment of labels, controls, and actions

## Workflow-Specific Notes

### PDF 转图片

- emphasize a single PDF input and drop target
- expose `模式`、`列数`、`DPI`、`线程数`
- if mode makes `列数` irrelevant, weaken or hide it

### 图片转 PDF

- emphasize ordered image inputs
- show `DPI` and `页面模式`
- keep the page simple and avoid overloading it with extra controls

### PDF 工具

Use a local segmented switch for `合并 / 拆分`.

- merge mode should emphasize ordered inputs
- split mode should emphasize source PDF, page range, and output folder

### 图片工具

Use a local segmented switch for `合并 / 裁剪`.

- merge mode emphasizes ordered inputs
- crop mode uses a compact parameter grid for shape and geometry

### 系统

The system page should be a proper maintenance card with:

- what `加入 PATH` does
- who it affects
- what happens after execution

It should not look like a placeholder page.

## Data and Code Approach

Keep the existing runtime architecture:

- GUI form state produces a `Cli`
- work executes through `run_with_progress()`
- progress events continue through the existing channel model

Recommended code structure:

- keep `App` as the top-level state holder
- split rendering into helper methods by card and workflow
- use reusable helper methods for labeled fields, list rows, segmented controls, and cards
- preserve validation close to form submission

## Validation and Testing

### Manual Verification

- launch the GUI
- switch tabs and local workflow modes
- select files and folders using buttons
- drag supported files into the active drop area
- run at least one happy-path flow per major workflow group
- confirm progress, status, latest output, and open-output action behave correctly

### Regression Protection

- keep current unit tests green
- add helper-level tests where logic becomes reusable and isolated
- build the GUI in release mode after the redesign

## Risks

- `egui` desktop polish depends on careful composition of fills, strokes, spacing, and frames; overdoing visual styling could reduce the professional feel
- drag-and-drop can become confusing if the active workflow is not visually obvious
- replacing multiline inputs with list-driven inputs must still preserve enough manual editing for advanced users

## Success Criteria

- a first-time user can understand the current page within a few seconds
- common tasks no longer begin with manual path typing
- the right panel clearly communicates idle, running, success, and failure states
- recent output and next actions are obvious after a successful run
- the window feels like a professional desktop workbench rather than a debug surface
