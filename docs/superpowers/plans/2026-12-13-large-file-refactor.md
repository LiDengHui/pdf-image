# 大文件拆分重构 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 把 7 个超过人类舒适阅读上限的源码文件按职责拆成小模块，纯搬移、不改变任何行为与界面。

**Architecture:** 前端 Vue SFC 的 script 段按职责抽成 composable，scoped style 外置为独立 CSS；全局 `style.css` 按现有注释分区拆成 `styles/` 子文件并由入口 `@import`；Rust 大文件拆成同名字目录（如 `net_split/`），`mod.rs` 保留入口与共享逻辑。每个任务只搬移代码，保持对外 `export` / `pub use` / `#[tauri::command]` 名称不变。

**Tech Stack:** Vue 3 `<script setup>` + TypeScript、Element Plus、Tauri 2 Rust、Vite+、Playwright、cargo test

**Spec:** `docs/superpowers/specs/2026-12-13-large-file-refactor-design.md`

## Global Constraints

- 一个文件一次拆分，每次完成后立即跑全量验证，通过后才进入下一个文件。
- 全量验证命令：`pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e`
- 纯搬移优先：不改变函数签名、不改变行为、不改变界面、不改变对外导出的名字。
- Vue composable 必须保持响应性：用 `toRefs` 或直接传 `ref`，禁止解构后丢失响应式。
- Element Plus 覆盖样式必须在全局 `style.css` 中最后加载，避免层叠失效。
- `#[tauri::command]` 注册名不变，`generate_handler!` 清单不变。
- 每步验证后执行 `git diff --check`，确认无空白错误。
- 不创建子代理，不提交或推送，除非用户另行要求。

## Review Focus

- 拖拽中的响应式状态：`PdfCompose.vue` 的 pointer 拖拽依赖 `docs`/`selection`/`thumbs` 等 ref，抽离后若解构丢响应性会导致拖页失效或界面不更新 → 在 Task 1 的运行验证中由 `compose-interactions.spec.ts` 的拖页用例覆盖。
- 保存流程的参数来源：`useComposeSave` 依赖 `docs`、`selection`、`lastFileName` 和 `nextVersionPath`，接口缺失会导致另存覆盖模式错误 → Task 1 由 `compose.spec.ts` 的保存用例覆盖。
- 样式层叠顺序：`style.css` 拆分后若 Element Plus 覆盖不在最后加载，毛玻璃与表格样式会失效 → Task 2 由 `liquid-glass.spec.ts` 的表格/控件用例覆盖。
- Rust 模块可见性：`net_split` 拆子模块后私有符号若未 `pub(crate)` 会编译失败 → Task 3 由 `cargo test --quiet` 覆盖。
- 命令注册路径：`lib.rs` 拆命令模块后 `generate_handler!` 若未同步引用会编译失败 → Task 4 由 `cargo test --quiet` 与前端构建覆盖。

---

### Task 1: 拆分 `PdfCompose.vue`

**Files:**
- Modify: `ui/src/views/PdfCompose.vue`（1578 → ≤ 400）
- Create: `ui/src/types/compose.ts`
- Create: `ui/src/composables/useComposeDocs.ts`
- Create: `ui/src/composables/useComposeSelection.ts`
- Create: `ui/src/composables/useComposeSave.ts`
- Create: `ui/src/composables/useComposeDrag.ts`
- Create: `ui/src/assets/pdf-compose.css`
- Test: `e2e/compose-interactions.spec.ts`, `e2e/compose.spec.ts`（现有，不修改）

**Interfaces:**
- Consumes: `VirtualPageList.vue` 导出的 `DropMode` / `DropTarget` / `PageSizeInfo` / `PanelPage`；`utils/fileDrop`、`utils/sessionState`、`utils/motion`；`@tauri-apps/api/core`。
- Produces: `types/compose.ts` 导出 `FileSignature`、`DocState`、`RenderedPageDto` 与常量 `THUMB_WIDTH`、`PREVIEW_MAX_WIDTH`；四个 composable 各自导出一个 `useComposeXxx(...)` 函数，返回值保持原 SFC 内同名函数/状态可用于模板绑定。

- [ ] **Step 1: 建立类型文件**

把 `PdfCompose.vue:31-54` 的三个 interface 和两个常量原样搬到 `ui/src/types/compose.ts` 并 `export`，主文件改为 `import type` 引入。接口字段与常量值保持不变。

- [ ] **Step 2: 抽出 `useComposeDocs`**

把 `stageFile`(71)、`pickDoc`(285)、`loadDoc`(290)、`ensureDoc`(332)、`ensureThumb`(361)、`loadVisibleThumbs`(384)、`sizesOf`(271)、`pageCacheKey`(267)、`thumbSrc`(275)、`labelOf`(280)、`isImagePath`/`isPdfPath`/`asset`(248-256)、`refreshSignature` 相关逻辑搬入 composable。保留 `docs`、`thumbs`、`inFlight`、`sessionId`、`nextId` 为内部 `ref`/变量并通过返回值暴露。所有跨 composable 共享的状态用返回 `ref` 的方式传递，不解构。

- [ ] **Step 3: 抽出 `useComposeSelection`**

把 `toggleSelect`(134)、`clearSelection`(150)、`firstSelected`(160)、`previewSelected`(165)、`moveSelected`(172)、`removeSelected`(197)、越界清理(181-195)、`selection`(132) 搬入。函数签名增加必要的 `ref` 参数（如 `docs`），返回 `selection` 与上述函数。

- [ ] **Step 4: 抽出 `useComposeSave`**

把 `setDirty`(390)、`removePage`(397)、`movePage`(415)、`revertChanges`(472)、`panelPlan`(497)、`nextVersionPath`(513)、`save`(548)、`confirmSave`(557)、`runSave`(615)、`previewItem`(427)、`zoom`(465) 搬入。保留 `saveStatus`、`saveChoiceVisible`、`saveTarget`、`busy`、`lastFileName` 为内部状态并暴露。签名增加所需 `ref` 参数。

- [ ] **Step 5: 抽出 `useComposeDrag`**

把 `panelFromPosition`(683)、`onPanelDragOver`(695)、`handleGlobalDrop`(700)、`registerFileDrop` 调用(740)、`dropModeAt`(753)、`onPointerStart`(758)、`findRowAt`(772)、`onPointerMove`(795)、`onPointerUp`(828)、`onPointerCancel`(909)、`onKeyDown`(915)、`onMounted`/`onBeforeUnmount` 中的事件监听与清理搬入。返回 `disposeDrop` 供卸载调用。注意 `nextId`、`docs`、`selection` 等以 `ref` 传入。

- [ ] **Step 6: 外置 scoped style**

把 `PdfCompose.vue:1223-1578` 的 `<style scoped>` 内容原样写入 `ui/src/assets/pdf-compose.css`，主文件用 `<style scoped src="../assets/pdf-compose.css"></style>` 引入。CSS 内容与选择器不变。

- [ ] **Step 7: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63，无空白错误。若失败，定位到搬移步骤修复后重跑，不进入 Task 2。

---

### Task 2: 拆分 `style.css`

**Files:**
- Modify: `ui/src/style.css`（1572 → 仅 `@import`）
- Create: `ui/src/styles/tokens.css`、`base.css`、`components.css`、`element-overrides.css`、`motion.css`、`responsive.css`、`glass.css`
- Test: `e2e/liquid-glass.spec.ts`, `e2e/design-tokens.spec.ts`（现有，不修改）

**Interfaces:**
- Consumes: 现有 `style.css:1-1572` 全部内容。
- Produces: 七个 CSS 文件，`style.css` 按顺序 `@import` 它们，最终层叠顺序与拆分前完全一致。

- [ ] **Step 1: 按注释边界切片**

按 `style.css` 的 `/* ===== */` 分区把内容切成七块：`1-424` → `tokens.css`（Primitive/Semantic/深色/对比度/EP 变量）；`425-664` → `base.css`（滚动条/焦点/外壳/导航/主内容）；`665-947` → `components.css`（卡片/拖拽区/文件列表/操作条/结果状态）；`948-1270` + `1171-1283` 的预览相关 → `element-overrides.css`（EP 覆盖 + 提示条/按钮/开关/字数 + 预览动效）；`1271-1320` → `motion.css`（动效与降级）；`1321-1356` → `responsive.css`（窄窗口与外观切换）；`1357-1572` → `glass.css`（表格/降低透明度/强制色）。每块内容原样保留，不改写选择器或属性。

- [ ] **Step 2: 重建入口顺序**

把 `ui/src/style.css` 改为按以下顺序的 `@import`：`tokens.css` → `base.css` → `components.css` → `element-overrides.css` → `motion.css` → `responsive.css` → `glass.css`。确保 Element Plus 变量覆盖与组件覆盖位于最后，深色与降级规则保持原有相对顺序。

- [ ] **Step 3: 验证入口仍生效**

确认 `ui/src/main.ts:5` 的 `import "./style.css"` 与 `ui/index.html:6` 的 `<link rel="stylesheet" href="/src/style.css">` 无需改动即可加载全部拆分后的样式。不修改这两个文件。

- [ ] **Step 4: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63，`liquid-glass.spec.ts` 的表格/控件/降级用例无回归。

---

### Task 3: 拆分 `net_split.rs`

**Files:**
- Modify: `src-tauri/src/net_split.rs`（1656 → ≤ 400）
- Create: `src-tauri/src/net_split/types.rs`、`logic.rs`、`windows.rs`、`macos.rs`、`commands.rs`、`mod.rs`
- Test: `src-tauri/src/net_split.rs` 内嵌 `mod tests`（与源码一同搬入 `mod.rs` 或独立 `tests.rs`）

**Interfaces:**
- Consumes: 现有 `net_split.rs` 全部内容与 `AppHandle`、`tauri` 依赖。
- Produces: `net_split/mod.rs` 保留 `pub use` 导出所有原 `pub` 类型与函数（含 `NetAdapterInfo`、`SplitRule`、`parse_ipv4`、`normalize_cidr`、`parse_snapshot`、`compute_status`、`load_state` 及全部 `net_split_*` 命令），`lib.rs` 的 `mod net_split;` 与 `generate_handler!` 中的 `net_split::net_split_*` 引用不变。

- [ ] **Step 1: 建目录与类型模块**

创建 `src-tauri/src/net_split/`，把 `net_split.rs:24-134` 的所有 `pub struct` / `enum` 搬到 `types.rs`。把所有 `pub` 类型在原 `net_split.rs` 中的可见性通过 `mod.rs` 的 `pub use types::*;` 保持对外一致。

- [ ] **Step 2: 抽出纯逻辑模块**

把 `136-361` 的 `parse_ipv4`、`mask_of`、`same_subnet`、`normalize_cidr`、`adapter_kind`、`ParsedNet`/`v_i64`/`v_str`/`parse_snapshot`、`compute_status`、`describe` 搬到 `logic.rs`。`pub` 函数保持 `pub`，私有函数按跨模块使用情况改为 `pub(crate)` 或在 `mod.rs` 内 re-export。

- [ ] **Step 3: 抽出平台脚本模块**

把 `377-747` 的 Windows 脚本常量与函数（`READ_SCRIPT`、`background_command`、`decode_gbk`、`run_readonly`、`read_net`、`run_action_script`、`truncate`、`PlannedRoute`、`ActionScript`、`route_snapshot_body`、`build_apply_script`/`build_restore_script`/`build_static_ip_script`）搬到 `windows.rs`，用 `#[cfg(target_os = "windows")]` 约束。把 `1030-1439` 的整个 `#[cfg(target_os = "macos")] mod macos { ... }` 内容提升为 `macos.rs` 的模块级代码（去掉一层 `mod` 包裹，保留内部 `#[cfg]`）。非 Windows/macOS 的 fallback（1424-1439）放入 `mod.rs` 或独立 `fallback.rs`，用 `#[cfg(not(any(...)))]` 约束。`build_restore_script` 签名保持 `Result<ActionScript, String>`。

- [ ] **Step 4: 抽出命令模块与入口**

把 `747-1029` 的全部 `#[tauri::command] async fn net_split_*` 搬到 `commands.rs`；把 state/audit 读写（`state_path`、`audit_path`、`save_state`、`load_state`、`append_audit`、`read_audit`、`audit_entry`、`build_restore_script` 对 snapshot 的调用等共享逻辑）保留在 `mod.rs`。`mod.rs` 声明 `mod types; mod logic; mod windows; mod macos; mod commands;` 并 `pub use` 所有对外符号。原 `mod tests` 可留在 `mod.rs` 或单独 `tests.rs`。

- [ ] **Step 5: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，Rust 测试组无失败，Windows/macOS 条件编译在 `cargo check --target` 未配置时由现有 `cargo test` 为主机平台覆盖，命令注册编译通过。

---

### Task 4: 拆分 `tauri/lib.rs`

**Files:**
- Modify: `src-tauri/src/lib.rs`（1377 → ≤ 200）
- Create: `src-tauri/src/commands/mod.rs`、`convert.rs`、`compose.rs`、`print.rs`、`system.rs`
- Create: `src-tauri/src/progress.rs`
- Test: `cargo test --quiet`（现有）

**Interfaces:**
- Consumes: `lib.rs` 现有全部命令与辅助函数；`pdf_to_image` 库的 `Cli`/`Command`/各 Args 类型；`leave`/`schedule`/`net_split`/`preview` 模块。
- Produces: `commands/mod.rs` 通过 `pub use` 导出全部 `#[tauri::command]` 函数，`lib.rs` 的 `generate_handler!` 保持原清单不变（可写为 `commands::pdf2image` 等或 `pub use` 后保持裸名，二选一，以编译通过为准）。

- [ ] **Step 1: 抽出进度模块**

把 `lib.rs:25-114` 的 `ProgressPayload`、`TauriProgressSink`、`impl ProgressSink`、`progress_payload` 搬到 `src-tauri/src/progress.rs`，保持 `pub` 可见性。`lib.rs` 改为 `mod progress;` 并 `use progress::*;`（或显式引用）。注意 `progress_payload` 是 `parse_mode` 等命令的前置依赖。

- [ ] **Step 2: 抽出转换命令模块**

把 `parse_mode`(257)、`parse_page_size`(265)、`parse_crop_type`(273)、`parse_thread_count`(281)、`pdf2image`、`image2pdf`、`pdf_merge`、`pdf_split`、`image_merge`、`image_crop`、`md2docx`、`md2pdf`、`parse_md2pdf_page_size`(956)、`word2pdf` 及 `print_cache_dir`/`fnv1a`(330-357) 搬到 `commands/convert.rs`。`word2pdf` 依赖缓存目录，与转换同属一类。

- [ ] **Step 3: 抽出编辑会话模块**

把 `pdf_compose`、`compose_session_component`(459)、`compose_session_dir`(478)、`stage_compose_file`、`cleanup_compose_session`、`file_signature`、`ensure_compose_doc`、`pdf_compose_save` 搬到 `commands/compose.rs`。

- [ ] **Step 4: 抽出打印与系统模块**

把 `pdf_print_page_sizes`、`pdf_print_render_page`、`pdf_print_list_printers`、`pdf_print`、`pdf_print_clear_cache` 搬到 `commands/print.rs`；把 `add_path`、`select_file(s)`/`select_folder`/`select_save_file`、`dnd_log`、`start_drag`、`cancel_task`、`reset_cancel`、`preview_operation`、`background_command`/`decode_console_output`/`tasklist_map`/`query_by_port`/`query_by_name`/`query_processes`/`kill_processes` 搬到 `commands/system.rs`。任务取消相关函数保持 `pub(crate)` 以便跨模块可见。

- [ ] **Step 5: 收敛入口与注册**

`lib.rs` 只保留 `mod` 声明、`use` 语句、`run()` 与 `generate_handler!`。在 `commands/mod.rs` 声明子模块并 `pub use` 全部命令。`generate_handler!` 清单保持原 42 项不变；若命令裸名不可用，改为 `commands::xxx` 路径并确认编译通过。

- [ ] **Step 6: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，`generate_handler!` 所有命令可解析，E2E 63/63 无回归。

---

### Task 5: 拆分 `LeaveView.vue`

**Files:**
- Modify: `ui/src/views/LeaveView.vue`（852 → ≤ 400）
- Create: `ui/src/composables/useLeave.ts`、`ui/src/assets/leave-view.css`
- Test: `e2e/liquid-glass.spec.ts`（现有，不修改）

**Interfaces:**
- Consumes: 现有 `LeaveView.vue` 的 script 与 scoped style。
- Produces: `useLeave` 暴露原 SFC 的响应式状态与函数，主文件模板可直接绑定。

- [ ] **Step 1: 抽 composable 与样式**

把 `LeaveView.vue` 的 script 逻辑按“数据载入/保存、文本解析、日历交互”职责抽成 `useLeave.ts`（必要时拆第二个 composable），把 `<style scoped>` 外置到 `ui/src/assets/leave-view.css` 并用 `<style scoped src="...">` 引入。主文件 ≤ 400 行，模板与装配保留，共享状态以 `ref` 传递不解构。

- [ ] **Step 2: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63 无回归。

---

### Task 6: 拆分 `leave.rs`

**Files:**
- Modify: `src-tauri/src/leave.rs`（761 → ≤ 400）
- Create: `src-tauri/src/leave/{types,store,parser}.rs`（以实际函数分布为准）
- Test: `cargo test --quiet`（现有）

**Interfaces:**
- Consumes: 现有 `leave.rs` 全部内容。
- Produces: `leave.rs` 拆为 `leave/` 子模块后 `pub use` 保持 `lib.rs` 对 `LeaveConfig`、`leave_load`/`leave_save`/`leave_parse_records` 的引用不变。

- [ ] **Step 1: 拆子模块**

按 `leave.rs` 的实际结构（类型定义/文件读写/文本解析）把 761 行拆为 `leave/types.rs`、`leave/store.rs`、`leave/parser.rs`（以实际函数分布为准，不生搬）。`leave.rs`/`leave/mod.rs` 用 `pub use` 保持对外 API 不变，`lib.rs` 的 `mod leave;` 与命令引用不变。

- [ ] **Step 2: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，Rust 测试无失败。

---

### Task 7: 拆分 `PdfPrint.vue`

**Files:**
- Modify: `ui/src/views/PdfPrint.vue`（724 → ≤ 400）
- Create: `ui/src/composables/usePdfPrint.ts`、`ui/src/assets/pdf-print.css`
- Test: `e2e/views-smoke.spec.ts`（现有，不修改）

**Interfaces:**
- Consumes: 现有 `PdfPrint.vue` 的 script 与 scoped style。
- Produces: `usePdfPrint` 暴露原同名状态与函数，主文件 ≤ 400 行。

- [ ] **Step 1: 抽 composable 与样式**

把 script 按“页码解析/渲染、打印机列表、缓存管理”抽成 `usePdfPrint.ts`，style 外置到 `ui/src/assets/pdf-print.css`。主文件 ≤ 400 行。打印预览的 PDF 纸张必须保持白底，不改样式选择器中的底色。

- [ ] **Step 2: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63，打印 smoke 用例无回归。

---

### Task 8: 拆分 `NetworkSplit.vue`

**Files:**
- Modify: `ui/src/views/NetworkSplit.vue`（717 → ≤ 400）
- Create: `ui/src/composables/useNetworkSplit.ts`、`ui/src/assets/network-split.css`
- Test: `e2e/liquid-glass.spec.ts`（现有，不修改）

**Interfaces:**
- Consumes: 现有 `NetworkSplit.vue` 的 script 与 scoped style。
- Produces: `useNetworkSplit` 暴露原同名状态与函数，主文件 ≤ 400 行。

- [ ] **Step 1: 抽 composable 与样式**

把 script 按“适配器读取、冲突校验、应用/恢复、静态 IP、审计”抽成 `useNetworkSplit.ts`，style 外置到 `ui/src/assets/network-split.css`。主文件 ≤ 400 行，共享状态以 `ref` 传递不解构。

- [ ] **Step 2: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63 无回归。

---

### Task 9: 拆分 `ImageCrop2.vue`

**Files:**
- Modify: `ui/src/views/ImageCrop2.vue`（631 → ≤ 400）
- Create: `ui/src/composables/useImageCrop2.ts`、`ui/src/assets/image-crop2.css`
- Test: `e2e/views-smoke.spec.ts`（现有，不修改）

**Interfaces:**
- Consumes: 现有 `ImageCrop2.vue` 的 script 与 scoped style。
- Produces: `useImageCrop2` 暴露原同名状态与函数，主文件 ≤ 400 行。

- [ ] **Step 1: 抽 composable 与样式**

把 script 按“图片选择、裁剪参数、预览”抽成 `useImageCrop2.ts`，style 外置到 `ui/src/assets/image-crop2.css`。主文件 ≤ 400 行，图片预览保持白底与完整比例。

- [ ] **Step 2: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63，裁剪 smoke 用例无回归。

---

### Task 10: 拆分 `liquid-glass.spec.ts`

**Files:**
- Modify: `e2e/liquid-glass.spec.ts`（571 → ≤ 350）
- Create: `e2e/liquid-glass-controls.spec.ts`
- Test: 两个 spec 文件本身

**Interfaces:**
- Consumes: 现有 571 行测试的全部断言与辅助函数。
- Produces: 原文件保留“开屏/动效/背景/核心玻璃/表格/侧栏/深色/降级”用例；新文件承载“提示条/按钮/分段/开关/输入/选择/字数”等控件材质用例。测试总数仍为 63。

- [ ] **Step 1: 按主题分组搬移**

把 `e2e/liquid-glass.spec.ts:495`（提示条）、523（按钮/分段/字数/开关）、551（降级回退）及其相关辅助断言搬到新文件 `liquid-glass-controls.spec.ts`。若 `:435/:464/:474` 的输入/选择用例更适合同组，一并搬入。断言、选择器与 `data-theme`/媒体模拟逻辑原样保留。

- [ ] **Step 2: 校验测试总数不变**

确认拆分后 `pnpm e2e` 仍报告 63 个测试（原文件用例数 + 新文件用例数 = 原数），无重复或遗漏。

- [ ] **Step 3: 全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63，无重复测试名。

---


### 最终验收

- [ ] **Step 1: 复查所有目标文件行数**

Run: `find ui/src e2e -type f \( -name '*.ts' -o -name '*.vue' -o -name '*.css' \) -exec wc -l {} + | sort -rn | head -15 && find src src-tauri/src tests -type f -name '*.rs' -exec wc -l {} + | sort -rn | head -15`
Expected: 原 7 个大文件均已降至各自上限内，无新的超过 400 行的源码文件（测试文件 ≤ 350）。

- [ ] **Step 2: 最后一次全量验证**

Run: `pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check`
Expected: 全部通过，E2E 63/63，Rust 测试组全部通过。
