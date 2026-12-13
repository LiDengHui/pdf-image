---
name: dhlx-styles
description: Use when building or refactoring glassmorphism, frosted-glass, or translucent gradient interfaces, especially data-heavy desktop apps, Element Plus tables and navigation, dark mode, reduced transparency, forced-colors, or long-list rendering performance.
---

# DHLX Styles

## Overview

**分层液态玻璃（Layered Liquid Glass）**：玻璃属于容器，内容保持清晰；实时滤镜预算按可见容器计算，绝不随卡片、表格行或虚拟列表项数量增长。

适用于桌面 Web、Tauri、Electron 和数据密集型界面。若只是静态展示页、打印样式或正文阅读页，使用普通实色卡片，不强行加玻璃。

## Quick Reference

| 层级   | 表面                                 | 实时模糊                    |
| ------ | ------------------------------------ | --------------------------- |
| 背景层 | 淡彩渐变、装饰插画；装饰不接收指针   | 否                          |
| 材质层 | 侧栏、对话框、表格或工作区的最外容器 | 每个可见区域最多一层        |
| 清透层 | 表单卡、工具条、当前导航项           | 否；共享渐变、棱线和阴影    |
| 内容层 | PDF、图片、输入内容、正文            | 否；实色或高不透明度托底    |
| 数据层 | 行、单元格、缩略图、虚拟列表项       | 否；默认透明，仅 hover 改色 |

同心圆角使用 `外圆角 = 内圆角 + 内外间距`。复用项目已有圆角和间距变量，不为玻璃另创一套尺寸。

## Implementation

先定义语义变量，再让组件共享。渐变使用 `in oklab`，通过空变量保留旧引擎回退。

```css
:root {
  color-scheme: light;
  --dhlx-in-oklab: ;
  --dhlx-text: #1d1d1f;
  --dhlx-solid: #f4f7fb;
  --dhlx-border: #d2d2d7;
  --dhlx-fill: linear-gradient(
    135deg var(--dhlx-in-oklab),
    rgb(214 237 255 / 76%),
    rgb(226 231 255 / 60%)
  );
  --dhlx-edge: linear-gradient(
    135deg var(--dhlx-in-oklab),
    rgb(255 255 255 / 96%),
    rgb(129 183 237 / 42%)
  );
}
@supports (background: linear-gradient(in oklab, white, black)) {
  :root {
    --dhlx-in-oklab: in oklab;
  }
}
.dhlx-glass {
  color: var(--dhlx-text);
  background:
    var(--dhlx-fill) padding-box,
    var(--dhlx-edge) border-box;
  border: 1px solid transparent;
  border-radius: 16px;
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 76%);
}
.dhlx-glass--live {
  backdrop-filter: saturate(160%) blur(20px);
  -webkit-backdrop-filter: saturate(160%) blur(20px);
}
.dhlx-glass :where(.row, .thumbnail) {
  background: transparent;
  backdrop-filter: none;
}
:root[data-theme="dark"] {
  color-scheme: dark;
  --dhlx-text: #f5f5f7;
  --dhlx-solid: #232832;
  --dhlx-border: #4a4a52;
  --dhlx-fill: linear-gradient(
    135deg var(--dhlx-in-oklab),
    rgb(35 65 97 / 76%),
    rgb(50 50 84 / 62%)
  );
}
@media (prefers-reduced-transparency: reduce) {
  .dhlx-glass,
  .dhlx-glass--live {
    background: var(--dhlx-solid);
    border-color: var(--dhlx-border);
    box-shadow: none;
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
}
@media (forced-colors: active) {
  .dhlx-glass,
  .dhlx-glass--live {
    color: CanvasText;
    background: Canvas;
    border: 1px solid CanvasText;
    box-shadow: none;
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
  .dhlx-glass [aria-current="page"] {
    color: HighlightText;
    background: Highlight;
  }
}
@supports not (
  (backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))
) {
  .dhlx-glass--live {
    background: var(--dhlx-solid);
  }
}
```

降级规则放在基础材质之后，避免被后续声明覆盖。`prefers-reduced-transparency` 是系统媒体查询，不是第三套手动 `data-theme`；它必须能与深色模式组合。

### Component-Library Overrides

先修正加载顺序，再提升一处变量规则的选择器；不要给每行写样式或扩散 `!important`。

```css
/* 在组件库 CSS 之后加载；生产构建也要验证顺序 */
:root .el-table {
  --el-table-bg-color: transparent;
  --el-table-tr-bg-color: transparent;
  --el-table-row-hover-bg-color: rgb(112 179 247 / 20%);
}
```

侧栏容器承担唯一实时模糊；当前导航项只用低透明渐变和文字/图标状态，不再嵌套滤镜。

## Verification

- 在浏览器 Computed 中确认变量最终值与行的实际背景，不能只检查源码；开发环境和生产构建都检查。
- 普通正文对比度至少 4.5:1，大文字、图标和控件边界至少 3:1；检查渐变的每个色标。
- 覆盖 light、dark、dark + reduced-transparency、forced-colors，确认滤镜为 `none` 时仍有清晰边界。
- 确认表格行、PDF 页和虚拟列表项没有 `backdrop-filter`、全局 `will-change` 或 SVG 折射滤镜。
- 长列表继续使用虚拟化。`content-visibility` 只用于视口外的大型区块，并搭配由真实内容推导的 `contain-intrinsic-size`；不得改变 PDF 比例或用固定 A4 尺寸代替所有内容。

## Rationalizations and Red Flags

| 说法                              | 正确做法                           |
| --------------------------------- | ---------------------------------- |
| “所有容器都模糊才统一”            | 统一材质变量，不统一滤镜数量       |
| “当前项再叠一层更明显”            | 当前项用渐变与状态，不嵌套实时模糊 |
| “降低透明度做成手动主题”          | 用系统媒体查询，并允许与深色组合   |
| “内容也透明才整体”                | 内容清晰度优先，玻璃只停留在容器   |
| “固定 794×1123 占位最方便”        | 占位尺寸必须来自实际内容           |
| “组件库覆盖不了就加 `!important`” | 先查加载顺序、优先级和最终计算值   |

出现以下想法先停下来：**“每行加滤镜很快”**、**“全局 will-change 能提速”**、**“只测浅色就行”**、**“源码写了变量就算生效”**。

## Common Mistakes

- 用接近不透明的白色遮住全部背景，失去玻璃感：降低填充不透明度，但保留正文托底与对比度。
- 给插画或折射伪元素开启指针事件：设为 `pointer-events: none`，装饰使用空 `alt`。
- 混色模式影响其他页面：只在核心面板使用，并以 `isolation: isolate` 限定作用域。
- 为玻璃另加动画循环或持续 SVG 滤镜：交互动效只使用短时 `transform` 和 `opacity`，并遵循 reduced-motion。
