# 大文件拆分重构设计

## 目标

把超过人类舒适阅读上限的源码文件拆成按职责划分的小模块，降低单文件认知负担，同时不改变任何行为、界面和对外接口。

## 背景与实测数据

前端最大的两个文件：`ui/src/views/PdfCompose.vue` 1578 行、`ui/src/style.css` 1572 行；Rust 最大的两个：`src-tauri/src/net_split.rs` 1656 行、`src-tauri/src/lib.rs` 1377 行。其余偏大文件为 `LeaveView.vue` 852、`PdfPrint.vue` 724、`NetworkSplit.vue` 717、`ImageCrop2.vue` 631、`leave.rs` 761、`print.rs` 674、`md2pdf.rs` 554、`liquid-glass.spec.ts` 571。

## 目标大小标准

| 类型 | 目标 | 硬上限 |
| --- | --- | --- |
| Vue SFC 总计 | ≤ 350 | 400 |
| 其中 script | ≤ 250 | 300 |
| composable / TS 模块 | ≤ 250 | 300 |
| CSS 单文件 | ≤ 300 | 350 |
| Rust 单模块 | ≤ 350 | 400 |
| 测试文件 | ≤ 300 | 350 |

依据：一屏约 40–60 行，300 行约 5–8 屏，仍可在一次滚动中建立完整心智模型；超过 500 行后函数间跳转的上下文切换成本明显上升。

## 已选方案

采用“按变化原因拆分 + 纯搬移优先”的方案：先只搬移代码、保持对外 `export` / `pub use` 与函数签名不变，不改写行为；每一步拆分后跑全量验证，确认无回归再进入下一个文件。

未采用按行数机械切割，因为会破坏职责内聚；未采用一次性大重构，因为无法定位回归来源；未采用引入新框架或新状态库，因为本次目标是结构整理而非架构改造。

## 拆分清单

### P0

- `PdfCompose.vue`（1578）：script 段 1–992、template 994–1221、style 1223–1578。抽出 `composables/useComposeDocs.ts`（文件载入、临时副本、缩略图缓存、签名刷新）、`useComposeSelection.ts`（选中/多选/移动/删除/撤销）、`useComposeSave.ts`（panelPlan/nextVersionPath/save/confirmSave/runSave）、`useComposeDrag.ts`（全局拖入、面板间 pointer 拖页 753–914、快捷键），类型到 `types/compose.ts`，scoped style 外置到 `assets/pdf-compose.css`。主文件只剩装配、模板与少量胶水。
- `style.css`（1572）：现有 `/* ===== */` 分区天然可拆。拆为 `styles/tokens.css`（变量/深色/对比度/EP 变量，1–424）、`base.css`（滚动条/焦点/外壳/导航，425–664）、`components.css`（卡片/拖拽区/列表/操作条，665–947）、`element-overrides.css`（948–1270）、`motion.css`、`responsive.css`、`glass.css`（表格/降透明度/强制色），`style.css` 只保留 `@import`。Element Plus 覆盖必须在最后加载，避免层叠失效。

### P1

- `net_split.rs`（1656）：现有分区为类型 24–134 / 纯函数 136–361 / Windows 脚本 377–747 / 命令 747–1029 / `mod macos` 1030–1439 / tests。拆为 `net_split/{types,logic,windows,macos,commands,mod}.rs`，`mod.rs` 保留 state/audit 读写与 re-export；`build_restore_script` 保持返回 `Result<ActionScript, String>`。
- `tauri/lib.rs`（1377）：已有 `mod leave/net_split/preview/schedule`，自身仍含约 1295 行。拆为 `commands/{convert,compose,print,system}.rs` 与 `progress.rs`，`lib.rs` 只留 `mod` 声明与 `run()`。转换类、编辑会话类、打印类、系统类各自独立。

### P2

- `LeaveView.vue` 852、`PdfPrint.vue` 724、`NetworkSplit.vue` 717、`ImageCrop2.vue` 631：优先抽 script 到 composable，样式视体积外置。`leave.rs` 761 超过上限，一并处理。`print.rs` 674、`md2pdf.rs` 554 结构紧凑，暂不动。

### P3

- `liquid-glass.spec.ts` 571：按断言主题拆为 core/controls 两个 spec。

## 执行方式

一个文件一次拆分，每次完成后立即跑全量验证：

```bash
pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e
```

验证通过并 `git diff --check` 后进入下一个文件。任何一步失败先修复再继续，不累积未验证改动。

## 原则与风险

- 按变化原因拆，不按行数机械切；同一职责的代码即使略超上限也放在一起。
- 保持对外 `export` / `pub use` / `#[tauri::command]` 名称不变，先做纯搬移。
- composable 返回明确函数集合，副作用留在调用方可见处。
- Rust 子模块用 `pub(crate)` / `pub use` 控制可见性。
- 风险：`PdfCompose.vue` 拖拽逻辑与 reactive 状态耦合较深，抽 composable 时用 `toRefs` 或解构保持响应性；`style.css` 的 `@import` 顺序决定层叠，Element Plus 覆盖必须最后；`lib.rs` 的 `generate_handler!` 引用需与命令迁移同步。

## 验证

每个文件拆分后跑上述全量命令；全部完成后再跑一次，并确认 63 个 E2E 与全部 Rust 测试组通过、前端构建成功、无横向溢出与界面回归。当前会话直接实现，不创建子代理，不提交或推送，除非用户另行要求。
