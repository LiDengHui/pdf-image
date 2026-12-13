# 鲸鱼娘背景与局部液态玻璃增强 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用本地鲸鱼娘立绘和有色背景，让 PDF 工作区的液态玻璃质感清晰可见，同时保持正文可读与虚拟滚动性能。

**Architecture:** 在应用外壳放置一张固定右侧装饰立绘和蓝青渐变背景，核心面板使用低白度玻璃、渐变棱线和局部 soft-light 折射。图片离线打包，交互和 PDF 数据逻辑不变。

**Tech Stack:** Vue 3、原生 CSS、本地 WebP、Playwright、现有 Tauri/Vite 工具链。

**Spec:** `docs/superpowers/specs/2026-12-12-liquid-glass-emphasis-design.md`

## Global Constraints

- 使用指定鲸鱼娘透明立绘，不裁切人物；装饰层不得拦截指针或进入辅助技术阅读顺序。
- 素材为 CC BY-NC-SA 4.0，仅非商业使用，必须保留上善 → ZipZipPipe → Small-tailqwq 完整署名链。
- PDF 纸张与正文保持高对比；虚拟列表和缩略图不得新增 `backdrop-filter`。
- 保留现有交互与 reduced-motion / reduced-transparency 降级；不增加依赖。
- 当前会话直接实现，不提交、不推送。

## Review Focus

- 图片必须确实为鲸鱼娘且完整加载，不能使用下载错误或与描述不符的素材；任务 1 检查自然宽高和截图。
- 深色、浅色与窄窗口下正文须清晰；任务 1 检查独立遮罩和响应式规则，任务 2 截图复核。
- 背景图与折射装饰不能拦截选择和拖页；任务 1 检查装饰语义，任务 2 跑完整交互测试。
- 非商业许可和署名链必须随发布资源保留；任务 1 检查 notice 文件与构建产物。
- 降低透明度时不得留下人物、彩色模糊块或折射层；任务 1 检查全部隐藏和实色回退。

---

### Task 1: 本地人物背景与核心液态玻璃

**Files:**
- Create: `ui/src/assets/whale-girl.webp`
- Create: `ui/public/licenses/whale-girl.txt`
- Modify: `ui/src/App.vue`
- Modify: `ui/src/style.css`
- Modify: `ui/src/views/PdfCompose.vue`
- Test: `e2e/liquid-glass.spec.ts`

**Interfaces:**
- Consumes: 已下载并人工确认正确的 `docs/images/whale-girl-candidate.webp`，以及现有 `.app-shell`、`.doc-row`、`.doc-panel`、`.liquid-preview-dialog`。
- Produces: 装饰图片类 `app-background-character`；语义变量 `--core-edge`、`--core-light`、`--glass-fill`；核心伪元素 `.doc-row::before`、`.doc-panel::after`。

- [ ] **Step 1: 写失败的背景与材质测试**

断言 `.app-background-character` 为装饰图片、自然尺寸 1077×2048、加载完成且不接收指针；`.doc-row::before` 有静态彩色背景；`.doc-panel` 隔离混合模式且 `::after` 使用 soft-light；`.liquid-preview-dialog` 使用渐变棱线；虚拟列表无磨砂。模拟 reduced-transparency 后人物、背光和折射隐藏，面板无滤镜。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm exec playwright test e2e/liquid-glass.spec.ts`
Expected: FAIL，因为人物背景和增强材质尚未实现。

- [ ] **Step 3: 加入本地素材与许可**

把已确认的鲸鱼娘文件复制为 `ui/src/assets/whale-girl.webp`，删除先前错误角色与重复下载文件。将来源 URL、1077×2048 尺寸、CC BY-NC-SA 4.0、非商业限制和上善 → ZipZipPipe → Small-tailqwq 完整署名链写入发布用 notice 文件。

- [ ] **Step 4: 实现应用背景与核心玻璃**

`App.vue` 使用导入的本地 WebP 和原生 `<img>`，声明 1077×2048、`alt=""`、`aria-hidden="true"` 与异步解码。应用底层使用蓝青到淡紫渐变，人物固定右下完整显示；窄窗口和深色主题分别降低干扰。

核心面板白色填充控制在 35%–55%，用 `padding-box` 填充和 `border-box` 渐变棱线分离材质与边缘；`.doc-row::before` 提供静态局部柔光，`.doc-panel::after` 提供隔离的 soft-light 折射。详情弹窗和悬浮条沿用材质变量，PDF 纸张不变。reduced-transparency 隐藏人物、背光和折射并关闭磨砂。

- [ ] **Step 5: 运行测试确认通过**

Run: `pnpm exec playwright test e2e/liquid-glass.spec.ts e2e/compose-interactions.spec.ts`
Expected: PASS，素材、材质和全部既有编辑行为通过。

### Task 2: 全量回归与增强截图验收

**Files:**
- Replace: `docs/images/liquid-glass-home.png`
- Replace: `docs/images/liquid-glass-compose.png`

**Interfaces:**
- Consumes: 任务 1 的本地人物、核心材质与现有截图方法。
- Produces: 最终增强截图和完整验证结果。

- [ ] **Step 1: 运行静态检查、构建与完整测试**

Run: `pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e`
Expected: 全部命令退出码为 0；构建产物包含人物与许可 notice，Playwright 无失败。

- [ ] **Step 2: 生成并检查增强截图**

以 1440×960 视口和现有 IPC mock 驱动真实 Vue 页面，覆盖首页、双文档、预览缩放与跨栏拖拽，将两张截图写入上述路径并实际读取检查。确认人物正确完整、玻璃透出色彩与轮廓、正文清晰、双栏无溢出；不把浏览器截图描述为原生窗口截图。

- [ ] **Step 3: 自审并清理临时产物**

检查完整 diff、Review Focus 与 `git status --short`；仅保留本需求实现、素材、许可、设计、测试和验收截图，删除临时脚本及不需要的输出，不提交、不推送。
