# dhlr UI 重设计方案（macOS 轻量风）

## 一、诊断：现界面的问题

现结构是「标题栏 + 左侧双级菜单 + 中间卡片堆 + 右侧常驻状态栏」四层平铺，具体问题：

1. **视觉重量均匀**。拖拽区、每张卡片、蓝色执行条、状态栏都用了接近的边框与留白，用户第一眼不知道该看哪里；真正的主角（待处理文件）被夹在中间。
2. **右侧 272px 状态栏常驻**，但 90% 的时间它只有一句"准备就绪"。代价是每个页面永久损失 22% 的可视宽度，列表与缩略图被迫变窄。
3. **卡片边框 + 蓝色底执行条**双重容器，属于 Windows 工具软件的表达；macOS 习惯用"白底 + 轻投影"分层，靠留白而不是描边。
4. **拖拽区每次都占 96px 高**，即使已经导入文件也不收缩，首屏被无效区域吃掉。
5. **双级菜单要展开才看到功能**，且分组名（PDF 工具/Markdown 工具）与页面标题重复。
6. 信息层级只有"标题/正文/灰色小字"三档，缺少辅助说明、次级操作的分层。

## 二、设计原则

| 原则 | 落地方式 |
|---|---|
| 内容优先 | 去掉常驻右栏，主内容占满宽度；状态改为底部悬浮条 |
| 一屏一个主角 | 每页只保留"导入 → 设置 → 执行"三段，其余收进卡片 |
| 分层靠光影不靠描边 | 卡片白底 + `0 1px 2px rgba(0,0,0,.04)`，去掉 1px 边框 |
| 少而准的强调色 | 仅主按钮、激活项、进度用系统蓝 `#0071e3`，其余中性灰 |
| 动效短且可关闭 | 120–160ms，`prefers-reduced-motion` 全部降为 0 |
| 悬停不是唯一入口 | 操作按钮同时响应 hover 与 `:focus-within`，触屏设备常显 |

## 三、布局重构

```
┌──────────────────────────────────────────────────────────┐
│ dhlr / PDF 打印                      ← 38px 半透明标题栏   │
├────────────┬─────────────────────────────────────────────┤
│ PDF        │  页面标题 + 一行说明                        │
│  转图片    │  ┌───────────────────────────────────────┐  │
│  合并      │  │ 导入区（有文件后收成一条细条）        │  │
│  拆分      │  └───────────────────────────────────────┘  │
│  页面编辑  │  ┌───────────────────────────────────────┐  │
│  打印      │  │ 白底无边框卡片（轻投影）              │  │
│ 图片       │  └───────────────────────────────────────┘  │
│ 文档       │  ┌───────────────────────────────────────┐  │
│ 系统       │  │ 执行条：说明左、主按钮右              │  │
│ 其他      │  └───────────────────────────────────────┘  │
│            │                                             │
│  ← 208px   │        ┌─────────────────────────────┐      │
│  半透明    │        │ 悬浮状态条（可展开详情/日志）│      │
└────────────┴────────└─────────────────────────────┘──────┘
```

关键变化：

- **左栏改为单级导航**，按 PDF / 图片 / 文档 / 系统 / 其他分组，用小号全大写分组标签 + 28px 行高条目，不再需要展开收起。导航本身半透明磨砂，与内容区同底。
- **右栏消失**，状态/进度/最近输出/日志收进底部悬浮的 `ActivityBar`：折叠态只有一行"正在渲染页面 3/10" + 进度条；点击展开看详情、输出位置与日志。不占用任何布局宽度。
- **主区域是唯一滚动容器**，页面内不再嵌套滚动；底部预留 88px 给悬浮条，避免遮挡。
- **拖拽区具备两种形态**：空状态是 84px 虚线框；一旦有文件立刻变成一条 8px padding 的实线细条，把首屏让给真正的数据。
- **执行条**从蓝色横幅改为白底卡片，左边一句说明、右边一个主按钮，与其它卡片同层。

## 四、视觉规范

### 色彩
- 背景 `#f7f7f9`，卡片 `#ffffff`，侧栏 `rgba(244,244,247,.72)` + 20px 模糊
- 文本 `#1d1d1f`，次要 `#3a3a3c`，弱化 `#6e6e73`，极弱 `#86868b`
- 分隔线 `#e5e5ea`，边框加压 `#d2d2d7`
- 强调 `#0071e3`，浅底 `#eef5fe`

### 字体与间距
- 系统字体栈（`-apple-system` 优先），13px 正文、17px 页面标题、11px 辅助
- 4px 基线网格；卡片内边距 12/14，卡片间距 12，页面边距 18/22

### 组件细节
- 圆角：控件 8px，卡片 10px，弹窗 14px
- 输入框：`inset` 1px 描边，聚焦时换成强调色 + 3px 淡蓝光圈
- 文件行：默认透明，hover 才出现浅底；行内操作按钮默认透明，hover/键盘聚焦时出现（触屏常显）
- 按钮：主按钮带 1px 蓝投影，其余无阴影

## 五、关键交互改进

1. **首屏不再浪费**：导入后拖拽区自动收起，列表与缩略图直接上移。
2. **状态不抢戏**：底部悬浮条只在有任务时醒目，完成后短暂显示"执行完成"并可展开查看输出路径。
3. **页面自带说明**：每个路由 `meta.desc` 一行解释这个功能做什么，替代原来只有标题的空白页头。
4. **键盘可用**：全局 `:focus-visible` 2px 强调色描边；文件行操作在 `:focus-within` 下同样可见。
5. **窄窗口适配**：`max-width: 900px` 时侧栏收窄到 60px、页面边距减小。
6. **动效可控**：系统开启「减弱动态效果」时，所有过渡与动画降到 0.01ms。

## 六、实施范围

已改动：
- `ui/src/style.css` 整体重写为 v2 设计系统
- `ui/src/App.vue` 外壳（标题栏 + 单级导航 + 悬浮状态条）
- 新增 `ui/src/components/AppSidebar.vue`、`ui/src/components/ActivityBar.vue`
- `ui/src/components/FileDropZone.vue` 增加 `compact` 形态
- 各业务页传入 `compact`，路由补充 `desc`

保留不动：所有业务逻辑、Tauri 命令、PDF/图片/Word 处理链路，确保功能零回归。

## 六点五、效果截图

截图位于 `docs/images/`：

| 文件 | 内容 |
|---|---|
| `pdf-to-image.png` | 旧版「PDF 转图片」 |
| `pdf-print.png` | 旧版「PDF 打印」 |
| `pdf-compose.png` | 旧版「PDF 页面编辑」 |
| `v2-pdf-to-image.png` | 新版「PDF 转图片」 |
| `v2-pdf-print.png` | 新版「PDF 打印」 |
| `v2-pdf-compose.png` | 新版「PDF 页面编辑」 |
| `v2-word-to-pdf.png` | 新版「Word 转 PDF」 |

## 六点六、第一期落地：任务中心 + 跟随系统外观

- **任务队列替代单任务锁**：`ui/src/utils/tasks.ts` 提供 `submitTask`，任务排队串行执行；页面不再被 `running` 阻止切换，底部状态条展示当前任务 + 已完成记录（可显示输出位置、可删除）。
- **标题栏任务徽标**：执行中/排队数量直接显示在标题栏，切到任何页面都能看到。
- **外观三态**：跟随系统 / 浅色 / 深色，`ui/src/utils/appearance.ts` 写入 `data-theme`，只覆盖语义层 token，业务样式零改动。
- **系统偏好降级**：`prefers-reduced-transparency` 时磨砂退化为实色，`prefers-contrast: more` 时边框加压。

### 分年路线

| 年份 | 内容 | 状态 |
|---|---|---|
| 第一年 | 任务中心、跟随系统外观 | 已实现 |
| 第二年 | ⌘K 命令面板、启动页、收藏 | 已实现 |
| 第三年 | 平台自适应外壳（macOS 覆盖式标题栏 / Windows 原生）、容器查询 | 已实现 |
| 第四年 | 设计系统补全（elevation/状态色/密度/动效 token）、数据密集页表格化 | 已实现 |

## 六点七、第二期落地：⌘K / 启动页 / 收藏

- **导航单一数据源**：`ui/src/utils/nav.ts` 定义分组、路径、图标与搜索关键词，侧栏、命令面板、收藏、启动页共用一份。
- **⌘K 命令面板**：`CommandPalette.vue`，⌘K/Ctrl+K 唤起，按标题、路径、关键词模糊检索，↑↓ 选择、Enter 打开、Esc 关闭；每项可直接星标收藏。
- **启动页**：`HomeView.vue` 作为 `/`，空状态是一句"拖入文件开始"；拖入或选择文件后按扩展名推荐动作（PDF → 转图片/拆分/合并/打印，docx → 转 PDF，md → 转 PDF/Word，图片 → 转 PDF/合并）。
- **侧栏收藏**：收藏项置顶显示（最多 6 个），未收藏项在悬停或键盘聚焦时显示星标；收藏结果持久化到 localStorage。
- **文件选择器补齐**：`select_files` 新增 `docx` 与 `all` 过滤，启动页可直接按类型选文件。

## 六点八、第三期落地：平台自适应外壳 + 容器查询

- **平台探测**：`ui/src/utils/platform.ts` 输出 `chrome`（mac/windows/other）与 `shellMode`，只影响外壳绘制，不参与业务判断。
- **macOS 覆盖式标题栏**：`tauri.conf.json` 设 `titleBarStyle: "Overlay"` + `hiddenTitle`，页面标题栏用 `-webkit-app-region: drag` 承担拖动，左侧留 78px 给红绿灯。
- **Windows/Linux**：保留系统原生标题栏，页面内不再重复绘制最小化/最大化/关闭，避免出现两套窗口按钮。
- **容器查询替代全局断点**：PDF 打印的工作区按自身宽度（≤720px）把「缩略图列表 + 预览」从并排改为上下堆叠；PDF 页面编辑的双文档区同理（≤680px）。这样页面嵌进任何窄区域都能正确重排，而不是依赖窗口宽度。

## 六点九、第四期落地：设计系统补全 + 数据表规范

- **高程刻度**：`--elevation-0..4`，分别对应贴地、卡片、悬浮条、弹层、模态；旧 `--shadow-*` 保留为别名，避免一次性大改。
- **状态色**：补齐 `warning` / `info` 与四组 `*-soft` 底色，并提供 `.badge-soft.success|warning|danger|info` 与 `.state-*` 语义类，组件不再写内联颜色。
- **密度刻度**：`--row-height` / `--row-height-compact` 与单元格内边距 token，表头 32px、数据行 40px。
- **动效 token**：`--duration-fast/base/slow` + 统一缓动曲线，配合已有的 `prefers-reduced-motion` 归零。
- **数据表规范**：去掉表格外框与分隔竖线，表头改低对比底色、小号字；行悬停用强调色浅底。
- **语义徽标落地**：请假额度的剩余值按超支/归零/正常分别用 danger/warning/success 徽标；进程管理端口用 info 徽标，不再只是纯文本。
- **纸张色例外**：PDF 预览与编辑中的页面画布保持真实白色（打印所见即所得），已在代码中注释说明，深色主题下不反色。

## 六点十、收尾优化：可读任务名 + 最近使用

- **任务标题可读化**：`ui/src/utils/describe.ts` 把命令名与参数翻译成「PDF 合并 · 3 个文件」「Word 转 PDF · 报告.docx」「打印 · 2 段页码」这类短标题，任务列表与状态条不再只显示 `pdf_merge`。
- **最近使用**：任务成功时记录当前页面到 `localStorage`（最多 5 条），首页新增「最近使用」分组，和「收藏」并列。

## 六点十一、长任务可取消

- **协作式取消**：`ProgressSink` 新增 `is_cancelled()` 默认方法，`CancellableProgressSink` 覆写它；循环内统一调用 `progress::check_cancelled`，返回 `AppError::Cancelled`（中文提示「操作已取消」）。
- **接入点**：PDF 渲染逐页循环、Word 批量转换逐文件循环都在每轮开头检查，取消后不再处理下一项。
- **Tauri 桥接**：新增 `cancel_task` / `reset_cancel` 命令，通过 `CANCEL_FLAG` 与 sink 共享取消状态；每次任务开始前重置，避免上一次的取消影响下一次。
- **前端**：任务条当前任务右侧出现「取消」胶囊；排队中的任务直接标为已取消，执行中的任务在下一个检查点退出并记入任务记录（状态 `cancelled`）。

## 六点十二、首页文件直达

- **交接机制**：`ui/src/utils/handoff.ts` 定义"哪个页面用哪个 sessionStorage 键、接受哪些类型"，首页点击推荐卡片时先把匹配文件写进目标页的输入键，再跳转。
- **零改动接入**：各业务页本来就用 `useSessionState` 读取同一个键，因此不需要为交接新增参数或 props，页面打开即已带好文件。
- **轻提示**：`useHandoffNotice` 在目标页挂载时读一次标记并立即删除，提示「已从首页带入 N 个文件」，避免列表凭空出现。
- **页面编辑特例**：`pdfCompose.pending` 支持一次带两个 PDF，首页选中的前两个分别作为主文档与参考文档自动载入。

## 六点十三、可用性走查与两处真实缺陷修复

用 Chrome DevTools Protocol 驱动真实点击、真实按键走查 17 条路由，发现并修复：

1. **`overlayscrollbars` 接管路由容器导致整页空白**
   `v-scrollbar` 挂在 `.main-area` 上时，OverlayScrollbars 会把 Vue 管理的子节点搬进自己的 viewport，
   路由切换时 Vue 找不到原父节点，抛 `Cannot read properties of null (reading 'parentNode')`，
   表现为「切页后只剩标题、内容全消失」。
   修复：移除该指令与依赖用法（`ui/src/utils/scrollbar.ts`、`StatusPanel.vue` 一并删除），
   主区改用 CSS 细滚动条——视觉一致，且不会与 Vue 的 patch 冲突。

2. **`ImageMerge` 页整页空白**
   `:compact="inputs.length > 0"` 引用了不存在的 `inputs`（该页变量名是 `mergeInputs`），
   模板渲染直接抛错。修复后该页正常显示导入区与卡片。

走查结论（修复后，生产构建、17 条路由）：全部正常渲染、无控制台异常；
侧栏点击、⌘K 搜索并回车跳转、Esc 关闭、收藏、深浅色切换均按预期工作。

## 六点十四、双面板原生拖放

- **去掉顶部投放区**：PDF 页面编辑页不再有全局拖拽条，只保留左右两个对等面板（左文档 / 右文档）与结果区。
- **Tauri 原生拖放**：`ui/src/utils/fileDrop.ts` 用 `getCurrentWindow().onDragDropEvent` 拿真实路径，`over` 事件的物理坐标除以 `devicePixelRatio` 后判断落在哪个面板或结果区哪个插入点；`drop` 时按目标分发。不再依赖 Electron 式的 `dataTransfer.files[i].path`。
- **对等语义**：PDF 落到哪个面板就载入哪个面板；图片作为新页插入结果区落点；缩略图可从任一面板拖出并加入结果。
- **视觉反馈**：目标面板显示强调色外圈，结果区显示 3px 插入线。

## 六点十五、拖放"放不进球"根因与修复

用前端 + Rust 双层日志定位：启动日志显示 `register HomeView` 后再无 `register PdfCompose`，
说明全局拖放处理器一直停在首页——切到 PDF 页面编辑后，事件仍被 HomeView 接走，
左右面板永远收不到，表现为"拖不进球"。

根因：`fileDrop.ts` 用模块级单例 handler，依赖组件 `onBeforeUnmount` 注销再注册；
路由切换时注册时序/卸载顺序不可靠，旧 handler 没被替换。

修复：改成**以路由 path 为 key 的注册表** + `setActiveFileDrop(path)`：
- `App.vue` 的 `watch(route.path)` 在每次路由变化立刻切换当前处理器；
- 各视图用固定 key 注册，不再互相覆盖；
- 事件到达时按 `currentKey` 查表分发，日志里能看到 `dispatch drop { key }`。

日志通道：`ui/src/utils/fileDrop.ts` 的 `setFileDropLogger` 把事件接到 Compose 页的「拖放日志」区；
同时 `invoke("dnd_log")` 转发到 Rust `eprintln!`，从应用进程日志也能看；
Rust 侧另有 `WindowEvent::DragDrop` 探针，用于确认 Tauri 是否真的产生拖放事件。

## 六点十六、拖入 PDF 后"没反应"的真正原因（解析层）

用户拖入 `benchmark-1000-pages-rust.pdf` 后的日志：

```
[dhlr-dnd] dispatch drop  key=PdfCompose
compose: load pdf FAILED {"error":"couldn't parse input: invalid file trailer"}
```

拖放链路完全正常，断在 `pdf_print_page_sizes` → `lopdf::Document::load`。
该文件是 `printpdf` 生成的 1000 页 PDF，`file` 识别正常、trailer/startxref/EOF 完整，
但 lopdf 0.40 的 xref/trailer 解析器拒绝它（`Parse(InvalidTrailer)`）。

修复分两层：
1. **预览可用**：`page_sizes` 在 lopdf 失败时回退到 pdfium 逐页读尺寸，
   已验证能读出 1000 页（120×200pt），左右面板会正常显示缩略图。
2. **保存不静默**：`compose_pages` 加载源文档失败时，
   把内部术语翻译成中文提示，并给出"重新生成 PDF 再编辑"的建议；
   原始错误写进 Rust 日志供排查。

回归测试：`page_sizes_falls_back_to_pdfium_when_lopdf_rejects_trailer`
与 `compose_pages_reports_unsupported_source_format_clearly`。

## 六点十七、大文档虚拟滚动

用户拖入 1000 页 PDF 后，左右面板原本用 `v-for` 一次渲染全部缩略图，容易卡顿。

改为 `VirtualPageList.vue`：
- 左右面板各 **1 列**，行高 172px，视口 480px，前后各缓冲 3 行；
- 只渲染可见区间，用 `transform: translateY(offsetTop)` 定位，
  spacer 高度 = 页数 × 行高，滚动条比例与真实文档一致；
- `scrollTop` 钳制到 `totalHeight - viewportHeight`，避免滚过头时算出越界索引；
- 视口高度用 `ResizeObserver` 跟随，容器查询窄屏时自动堆叠；
- 每次可见区间变化 emit `visible(doc, pages)`，只对这些页调 `pdf_print_render_page`，
  缩略图不入队全量渲染。

实测（独立挂载 1000 页）：
- 初始 **6 行**，spacer `172000px`
- 滚到底 **9 行**，页码 986–994
- 混合 A4 竖 / A4 横 / Letter / 自定义尺寸时，行高分别为 212 / 120 / 196 / 245px，spacer `193250px`，滚到底 10 行
- DOM 节点数与页数无关

## 七、后续建议（未实施）

- 把「页面编辑」的左右双栏在窄窗口下改为上下堆叠（容器查询）
- 为长列表补滚动渐隐遮罩（scroll-driven mask），提示还有内容
- 首页改为"最近使用的功能 + 拖入文件即选择动作"的启动页，减少一次菜单点击
