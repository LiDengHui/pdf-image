# 全应用液态玻璃扩展 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将鲸鱼娘背景与 PDF 编辑页的玻璃语言统一到所有页面，同时限制实时滤镜数量并保持内容清晰。

**Architecture:** 通过全局语义变量和现有共享类扩展材质；表单卡仅用渐变与棱线，实时模糊只用于少量导航和悬浮层。业务结构、路由和 PDF/图片内容不变。

**Tech Stack:** Vue 3、原生 CSS、Playwright、现有 Tauri/Vite 工具链。

**Spec:** `docs/superpowers/specs/2026-12-12-liquid-glass-emphasis-design.md`

## Global Constraints

- 不逐页编写独立玻璃样式，不给每个容器添加 `backdrop-filter`。
- PDF 纸张、图片预览、正文与虚拟列表保持实色和现有交互。
- 深色、窄窗口和 reduced-transparency 必须有统一回退。
- 保留鲸鱼娘素材及非商业许可，不增加依赖，不提交或推送。

## Review Focus

- 一页多张表单的性能：任务 1 验证表单卡无实时滤镜。
- 命令面板和任务条等 Teleport/悬浮层也须统一：任务 1 实际打开并检查。
- 图片预览与 PDF 纸张不得被透明材质影响：任务 1 检查实色。
- 降低透明度时所有新增材质须回退：任务 1 检查代表页面与弹层。
- 所有既有功能页不能因 CSS 覆盖失效：任务 2 跑完整测试和代表页面截图。

---

### Task 1: 全局共享材质与悬浮层扩展

**Files:**
- Modify: `ui/src/style.css`
- Modify: `ui/src/views/HomeView.vue`
- Modify: `ui/src/components/AppSidebar.vue`
- Modify: `ui/src/components/ActivityBar.vue`
- Modify: `ui/src/components/CommandPalette.vue`
- Modify: `ui/src/components/OperationPreview.vue`
- Test: `e2e/liquid-glass.spec.ts`

**Interfaces:**
- Consumes: 现有 `--glass-fill`、`--core-edge`、`--core-head` 和共享 `form-card`。
- Produces: `--form-fill` 内容卡填充变量，以及各悬浮组件对核心玻璃变量的统一消费。

- [ ] **Step 1: 写失败的全局材质测试**

遍历 PDF、图片、文档、系统与其他代表路由，断言首个 `.form-card` 有渐变棱线但 `backdrop-filter: none`。检查首页 hero、命令面板和任务条使用共享渐变与有限模糊；预览图片仍为白底。模拟 reduced-transparency 后表单卡与弹层回退为实色且无滤镜。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm exec playwright test e2e/liquid-glass.spec.ts`
Expected: FAIL，因为全局表单与悬浮组件尚未消费统一材质。

- [ ] **Step 3: 实现共享材质**

`form-card` 使用 `--form-fill` 与 `--core-edge` 的 padding/border 双层背景，不添加滤镜；卡头使用 `--core-head`。首页 hero、操作条、侧栏搜索、任务条和命令面板复用核心填充与棱线，只在悬浮层使用适度模糊。预览 tile 使用内容卡填充，实际图片和 PDF 纸张继续白底。各 scoped 组件补 reduced-transparency 实色回退。

- [ ] **Step 4: 运行测试确认通过**

Run: `pnpm exec playwright test e2e/liquid-glass.spec.ts e2e/views-smoke.spec.ts e2e/compose-interactions.spec.ts`
Expected: PASS，所有代表页面与既有交互通过。

### Task 2: 全量验证与跨页面截图

**Files:**
- Replace: `docs/images/liquid-glass-home.png`
- Replace: `docs/images/liquid-glass-compose.png`
- Create: `docs/images/liquid-glass-tools.png`

**Interfaces:**
- Consumes: 任务 1 的全局材质和当前运行中的 Tauri 服务。
- Produces: 首页、PDF 编辑和一个表单工具页的实际效果与完整测试结果。

- [ ] **Step 1: 运行静态检查、构建与完整测试**

Run: `pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e`
Expected: 全部退出码为 0，构建继续包含人物和许可。

- [ ] **Step 2: 生成并检查跨页面截图**

使用真实 Vue 页面和现有 IPC mock 截取首页、PDF 编辑与 PDF 合并工具页，实际读取检查材质统一、正文清晰、内容无溢出；不把浏览器截图描述为原生窗口截图。

- [ ] **Step 3: 自审并清理**

检查完整 diff、Review Focus 与 `git status --short`，删除临时脚本与不需要的输出，仅保留实现、设计、素材、测试和截图，不提交、不推送。
