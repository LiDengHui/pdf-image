# 全应用圆角与间距统一 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 按已确认规范统一所有页面的圆角、间距和控件尺寸，同时保持液态玻璃视觉、业务布局与功能稳定。

**Architecture:** 以 `:root` 基础 Token 为唯一数值来源，共享组件优先消费 Token，再清理视图中的自由像素值。PDF 比例、虚拟滚动和裁剪坐标等明确例外保持原逻辑。

**Tech Stack:** Vue 3、原生 CSS、Playwright、现有 Tauri/Vite 工具链。

**Spec:** `docs/superpowers/specs/2026-12-12-ui-radius-spacing-design.md`

## Global Constraints

- 圆角只使用 4/8/12/16/24/999px；同类组件同值，嵌套满足外圆角 = 内圆角 + 间距。
- 布局间距使用 4/8/12/16/20/24/32/40/48px；控件高度使用 24/32/40px，标题栏 40px，导航行 28px。
- 不改变 PDF 页面尺寸、虚拟滚动计算、图片裁剪坐标、边框、焦点环和业务选择器。
- 保留现有玻璃材质、鲸鱼娘素材和许可；不增加依赖，不提交或推送。

## Review Focus

- 大卡片嵌套小卡片时须满足同心圆角；任务 1 检查 16=12+4 与 24=16+8。
- 默认和窄窗口不得因留白增加而溢出；任务 1 检查桌面，任务 2 检查窄窗口。
- 表格和紧凑导航不得被强制放大；任务 1 固定 28px 导航行与紧凑间距。
- PDF 页面和预览尺寸不得被网格修改；任务 2 跑既有比例与虚拟滚动测试。
- 所有页面须消费同一 Token，而非仅首页改变；任务 2 检查代表路由和截图。

---

### Task 1: Token、共享组件与关键嵌套尺寸

**Files:**
- Modify: `ui/src/style.css`
- Modify: `ui/src/views/HomeView.vue`
- Modify: `ui/src/components/AppSidebar.vue`
- Modify: `ui/src/components/ActivityBar.vue`
- Modify: `ui/src/components/CommandPalette.vue`
- Modify: `ui/src/components/OperationPreview.vue`
- Modify: `ui/src/components/PageThumb.vue`
- Test: `e2e/design-tokens.spec.ts`

**Interfaces:**
- Consumes: 现有 space/radius Token 和共享组件类。
- Produces: `--radius-xs/sm/md/lg/xl/pill`、`--space-10/12`、`--layout-bottom-safe` 以及统一控件尺寸。

- [ ] **Step 1: 写失败的 Token 与共享组件测试**

断言根 Token 精确为 4/8/12/16/24px；标题栏 40px、主区域 24px 24px 88px、表单卡 16px、正文 16px、卡头 12px 16px、首页 hero 24px、首页功能卡 16px、任务条 12px、命令面板 24px、导航行 28px、控件默认 32px。验证文档卡 16px = 缩略图 12px + 内边距 4px，页码为 24×24px。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm exec playwright test e2e/design-tokens.spec.ts`
Expected: FAIL，因为当前存在 6/10/14/22px 圆角和非网格间距。

- [ ] **Step 3: 实施 Token 与共享组件归一**

按规范更新基础 Token 和 Element Plus 控件尺寸；主区域、页头、表单、拖拽区、首页、侧栏、任务条、命令面板、预览卡与缩略图全部消费 Token。保留紧凑表格、PDF 预览和业务计算尺寸，不通过全局 `*` 选择器强行覆盖。

- [ ] **Step 4: 运行测试确认通过**

Run: `pnpm exec playwright test e2e/design-tokens.spec.ts e2e/liquid-glass.spec.ts`
Expected: PASS，尺寸与既有材质测试均通过。

### Task 2: 自定义视图清理、窄窗口与全量验收

**Files:**
- Modify: `ui/src/views/PdfCompose.vue`
- Modify: `ui/src/components/VirtualPageList.vue`
- Modify: `ui/src/views/PdfPrint.vue`
- Modify: `ui/src/views/Word2Pdf.vue`
- Modify: `ui/src/views/ScheduleView.vue`
- Modify: `ui/src/views/LeaveView.vue`
- Modify: `ui/src/views/DialogDemo.vue`
- Modify: `ui/src/components/dialogs/NestedContent.vue`
- Modify: 其他包含自由布局像素值的 `ui/src/views/*.vue`
- Test: `e2e/design-tokens.spec.ts`

**Interfaces:**
- Consumes: 任务 1 的完整 Token 体系。
- Produces: 全应用一致的自定义组件尺寸和明确保留的业务例外。

- [ ] **Step 1: 增加窄窗口与业务例外测试**

验证 800px 宽窗口主区域为 16px 16px 88px、左右编辑区无横向溢出、24px 页码和选中标记一致；PDF 缩略图 aspect-ratio 与虚拟滚动计算不被 Token 改动。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm exec playwright test e2e/design-tokens.spec.ts`
Expected: FAIL，因为窄窗口和自定义视图仍有自由数值。

- [ ] **Step 3: 清理自定义视图与内联布局值**

将 PDF 编辑、打印、Word、作息、请假、对话框及其他视图中的布局像素替换为语义 Token；按规范归并旧值。保留业务坐标、边框、阴影和虚拟列表计算值，不改变组件类名。

- [ ] **Step 4: 运行完整验证与截图**

Run: `pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e`
Expected: 全部退出码为 0。随后更新 `docs/images/liquid-glass-home.png`、`liquid-glass-compose.png`、`liquid-glass-tools.png`，实际读取检查统一性、无溢出和内容清晰度，清理临时文件，不提交。

## 追加：el-card 深度定制

- 任务 1 同时验证 `.form-card` 的隔离折射层、非交互伪元素、卡头卡体尺寸与嵌套内容层级。
- `form-card::before` 使用与 PDF 文档卡一致的 soft-light 光学层，但不增加实时滤镜；卡头和卡体位于其上。
- 统一 Element Plus `--el-card-padding`、`--el-card-border-radius`、边框和背景变量；嵌套内容使用 plate 而非叠加玻璃。
