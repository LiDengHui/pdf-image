# 液态玻璃 UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为现有 Vue/Tauri 桌面工具加入克制、清透、高性能的液态玻璃视觉和关键交互动效，同时保持全部 PDF 功能与虚拟滚动行为不变。

**Architecture:** 在全局语义变量上建立玻璃材质和柔光背景，业务页面只消费变量；PDF 编辑页单独实现 200ms 详情缩放、原生缩放滑块和短距离跨面板飞行动画。所有空间动效按系统减少动态效果设置降级，不增加依赖。

**Tech Stack:** Vue 3、TypeScript、Element Plus、原生 CSS、Web Animations API、Playwright、Tauri 2。

**Spec:** `docs/superpowers/specs/2026-12-12-liquid-glass-ui-design.md`

## Global Constraints

- 约 80% 界面保持清透，只有核心工作卡使用淡彩折射。
- 开屏聚光不超过 1 秒、只播放一次且不阻塞交互；详情进入时长固定为 200ms。
- 空间动画仅使用 `transform` 和 `opacity`，不引入新的 UI 或动画依赖。
- 遵循 `prefers-reduced-motion` 与 `prefers-reduced-transparency`，降级后内容仍保持最终可见状态。
- 保留现有双栏编辑、虚拟滚动、选择、拖拽、删除、预览和保存逻辑。
- 兼容 macOS 与 Windows Chromium WebView，磨砂必须提供实色降级。

## Review Focus

- 千页列表快速滚动：玻璃效果不得附着在每一行或每个缩略图上；由任务 1 的测试检查虚拟列表不使用 `backdrop-filter`。
- 系统减少动态效果：开屏、详情、滑块和飞行动画不得把内容留在透明状态；任务 1、2、3 分别用 reduced-motion 测试固定行为。
- 不支持 Web Animations API 的 WebView：拖页数据操作仍须完成；任务 3 在移除 `Element.prototype.animate` 后执行同一拖拽测试。
- 拖拽连续取消或组件卸载：飞行节点不得累积；任务 3 检查动画结束清理以及减少动态效果时零节点。
- 浅色、深色和降低透明度：文字与控件仍须可读；任务 1 检查语义变量和实色降级，任务 4 做实际截图复核。

---

### Task 1: 全局液态玻璃材质与单次开屏聚光

**Files:**
- Modify: `ui/src/style.css`
- Modify: `ui/src/App.vue:142-180`
- Test: `e2e/liquid-glass.spec.ts`

**Interfaces:**
- Consumes: 现有 `--surface-glass`、`--accent-soft`、`data-theme="dark"` 与外观切换逻辑。
- Produces: 语义变量 `--glass-highlight`、`--glass-edge`、`--glass-shadow`、`--ambient-canvas`；应用外壳类 `app-shell`；装饰元素类 `app-boot-light`。

- [ ] **Step 1: 写失败的全局视觉与降级测试**

在 `liquid-glass.spec.ts` 中断言：应用存在 `aria-hidden="true"` 的 `.app-boot-light`；该层 `pointer-events: none`；普通模式聚光时长不超过 1000ms；`.virtual-viewport` 的计算样式不含 `backdrop-filter`；`page.emulateMedia({ reducedMotion: "reduce" })` 后开屏层无动画且 `.app`、主内容可见。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm e2e -- e2e/liquid-glass.spec.ts`
Expected: FAIL，因为开屏装饰层和玻璃语义尚未实现。

- [ ] **Step 3: 实现全局材质和开屏层**

在 `style.css` 中用分层径向渐变建立固定淡蓝、淡紫、浅青底光，以 OKLab 插值和现有渐变为渐进增强；标题栏、悬浮条、弹窗采用轻薄高光边和同色系双层阴影，普通表单卡与虚拟列表保持清透。按“外圆角 = 内圆角 + 间距”调整现有圆角变量，并仅在 `@supports (corner-shape: squircle)` 中增强曲线。深色、更多对比度、降低透明度分别覆盖语义层，不重写业务组件。

把现有全局 `0.01ms` 减少动态效果规则改为按动画组件降级。`App.vue` 在 `.app` 上添加 `app-shell` 和一个 `.app-boot-light` 装饰层，以 720ms 单次 `opacity/transform` 聚光实现开屏；默认最终状态不可见，减少动态效果时完全不启用动画。

- [ ] **Step 4: 运行测试确认通过**

Run: `pnpm e2e -- e2e/liquid-glass.spec.ts e2e/views-smoke.spec.ts`
Expected: PASS，外观切换与既有页面行为无回归。

### Task 2: 详情原位缩放与水滴缩放滑块

**Files:**
- Modify: `ui/src/views/PdfCompose.vue:233-246,420-463,1156-1181`
- Modify: `ui/src/style.css`
- Test: `e2e/liquid-glass.spec.ts`

**Interfaces:**
- Consumes: 现有 `previewVisible`、`previewZoom`、`zoom(delta: number)` 和 `previewSelected(doc)`。
- Produces: 双向计算属性 `previewZoomPercent: number`（范围 100–300，步进 25）；原生滑块类 `preview-zoom-slider`；弹窗类 `liquid-preview-dialog`。

- [ ] **Step 1: 写失败的详情与滑块测试**

载入左文档、选中第一页并点击浮动预览按钮，断言预览对话框可见；`.el-dialog` 的进入过渡时长为 200ms；定位 `role="slider"` 的“预览缩放比例”，用键盘 End 将百分比改为 300%，再用 Home 回到 100%。减少动态效果时，断言预览无空间动画且内容立即可见。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm e2e -- e2e/liquid-glass.spec.ts`
Expected: FAIL，因为缩放滑块和专用预览动效尚不存在。

- [ ] **Step 3: 实现 200ms 详情与水滴手柄**

为预览 `el-dialog` 添加 `liquid-preview-dialog`，用 Vue/Element Plus 过渡类实现 200ms 原位 `scale(0.985) → scale(1)` 与透明度进入，不改变居中定位。新增 `previewZoomPercent` 计算属性，将原生 `input[type=range]` 的 100–300 映射到现有 `previewZoom` 的 1–3；保留缩放按钮和键盘操作。

在全局样式中统一 Chromium 与 Firefox 滑块轨道/手柄：仅 hover、active、focus-visible 时显示水滴张力，active 使用轻微非等比缩放和短回弹过渡；减少动态效果时只保留颜色与焦点变化。

- [ ] **Step 4: 运行测试确认通过**

Run: `pnpm e2e -- e2e/liquid-glass.spec.ts e2e/compose-interactions.spec.ts`
Expected: PASS，预览、选择、删除、拖拽和保存快捷键均无回归。

### Task 3: 跨面板拖页飞行轨迹

**Files:**
- Create: `ui/src/utils/motion.ts`
- Modify: `ui/src/views/PdfCompose.vue:751-892`
- Test: `e2e/compose-interactions.spec.ts`
- Test: `e2e/liquid-glass.spec.ts`

**Interfaces:**
- Consumes: 现有 `onPointerUp()`、`dragState`、`dropTarget`、`.virtual-row` 和 `.thumb-canvas`。
- Produces: `flyPageBetween(source: HTMLElement | null, target: HTMLElement | null): void`，同步启动、不返回 Promise、不阻塞数据更新；飞行节点类 `page-flight`。

- [ ] **Step 1: 写失败的飞行动效测试**

扩展“跨面板拖拽复制页面”测试：放置后源文档页数不变、目标从 2 页变 3 页，同时出现一个 `.page-flight`，结束后节点被移除。新增 reduced-motion 用例断言飞行节点始终为 0；新增删除 `Element.prototype.animate` 的用例，断言跨面板复制仍成功。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm e2e -- e2e/liquid-glass.spec.ts e2e/compose-interactions.spec.ts`
Expected: FAIL，因为飞行节点尚未实现。

- [ ] **Step 3: 实现可取消、可降级的短弧飞行动画**

`flyPageBetween` 在源、目标矩形有效且未要求减少动态效果时克隆源 `.thumb-canvas`，设为 `position: fixed; pointer-events: none` 并添加 `.page-flight`。使用 Web Animations API 的三个 transform/opacity 关键帧形成短弧轨迹，通过 `onfinish` 与 `oncancel` 都移除节点；不支持 `animate` 时直接返回。

`onPointerUp` 在清空拖拽状态前捕获源和目标元素，仅在跨面板且复制成功后同步调用 `flyPageBetween`；真实页数据更新和成功提示不等待动画，同面板排序不触发飞行。

- [ ] **Step 4: 运行测试确认通过**

Run: `pnpm e2e -- e2e/liquid-glass.spec.ts e2e/compose-interactions.spec.ts`
Expected: PASS，普通、减少动态效果及无 Web Animations API 三种环境均通过。

### Task 4: 全量验证与桌面截图复核

**Files:**
- Modify only if verification exposes a regression: 本计划已列文件。
- Create: `docs/images/liquid-glass-home.png`
- Create: `docs/images/liquid-glass-compose.png`

**Interfaces:**
- Consumes: 前三个任务的全部实现与现有测试工具链。
- Produces: 可供 UI 验收的首页和双栏 PDF 编辑页截图，以及完整验证结果。

- [ ] **Step 1: 运行静态检查与构建**

Run: `pnpm check && pnpm --dir ui build && cargo test --quiet`
Expected: 格式、lint、TypeScript、前端生产构建和 Rust 测试全部退出码为 0。

- [ ] **Step 2: 运行完整浏览器测试**

Run: `pnpm e2e`
Expected: 全部既有和新增测试 PASS，无未处理异常、白屏或 ResizeObserver 错误。

- [ ] **Step 3: 启动应用并截图复核**

启动现有 Tauri 开发应用，分别以当前 macOS 窗口尺寸检查首页和已载入双文档的 PDF 编辑页，将截图保存到上述 `docs/images/` 路径。核对 80% 清透、核心卡淡彩、同心圆角、文字对比、滑块键盘操作、200ms 详情、拖页飞行、减少动态效果和窗口缩放；不得为截图改变业务数据或跳过真实交互。

- [ ] **Step 4: 检查工作区产物**

Run: `git status --short`
Expected: 只保留本需求的设计、实现、测试和两张验收截图；删除本次运行产生且不需要的日志、临时脚本和测试输出，不触碰已有用户文件。
