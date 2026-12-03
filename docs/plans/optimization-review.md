# pdf-to-image 优化审查报告

> 审查日期：2026-05-19
> 范围：src/ + tests/ + Cargo.toml + build.rs
> 结论：代码整体质量良好，测试全部通过（~41 tests），但存在中等规模的代码膨胀、性能可提升空间和可维护性债务。

---

## 一、性能优化（高优先级）

### 1. PDF 渲染：每页重复加载 Pdfium / 重新读取 PDF 文档
**位置**: `src/render.rs:137-147`
**问题**: `render_page()` 每页都调用 `bind_pdfium()` 和 `pdfium.load_pdf_from_byte_vec((*bytes).clone(), None)`。
- `bind_pdfium()` 涉及动态库查找，有一定开销。
- `bytes` 是 `Arc<Vec<u8>>`，但 `(*bytes).clone()` 会复制整份 PDF 字节数据到 Pdfium。
- 对于一个 100 页的 PDF，PDF 数据被复制 100 次到 Pdfium。
**建议**: 
- 如果 Pdfium 支持，尝试复用同一个 `Pdfium` 实例和 `PdfDocument` 句柄来渲染多页。
- 或者至少将 `bind_pdfium()` 提升到循环外部，避免重复查找动态库。

### 2. write_pages 每次创建新的 rayon ThreadPool
**位置**: `src/pdf2image.rs:88-90`
**问题**: 每个 `write_pages` 调用都 `rayon::ThreadPoolBuilder::new().num_threads(...).build()?`。
**建议**: 使用全局 rayon 线程池（默认），或者让调用者传入一个预构建的线程池。全局线程池会复用线程，避免创建/销毁开销。

### 3. image2pdf / image_ops：图片加载是单线程的
**位置**: `src/image2pdf.rs:33-42`, `src/image_ops.rs:34-36`
**问题**: 图片解码和读取是 I/O + CPU 密集型，但当前是串行 for 循环。
**建议**: 使用 `rayon` 并行读取和解码图片（注意 `printpdf` 的 `document.add_image` 需要 document 可变引用，可以分两阶段：先并行解码为 `RawImage`，再串行添加到 document）。

### 4. GUI 图片预览：TextureHandle 缓存键使用 String
**位置**: `src/gui/app.rs:2060-2079`
**问题**: `preview_cache: HashMap<String, PreviewState>`，每次访问都分配 String。
**建议**: 在加载预览时直接缓存，避免重复 `path.to_string()` 查找。或者将 HashMap 的键改为 `PathBuf` 或 `Arc<str>`。

### 5. 缺少 Release Profile 优化
**位置**: `Cargo.toml`
**问题**: 没有 `[profile.release]` 配置，默认优化级别为 3，但缺少 LTO 等。
**建议**: 添加
```toml
[profile.release]
lto = true          # 链接时优化，显著减小体积
strip = true        # 去除符号表
opt-level = 3       # 默认已是 3，显式声明
codegen-units = 1   # 单 codegen unit 提升优化效果（编译变慢）
```

---

## 二、代码质量 / Clippy 警告（中优先级，快速修复）

当前 `cargo clippy` 产生 12 条警告（含重复），全部可自动或半自动修复：

| 警告 | 位置 | 修复方式 |
|------|------|----------|
| 未使用函数 `subtle_border_color` | `app.rs:2249` | 删除或标注 `#[allow(dead_code)]` |
| `if` 语句可折叠 | `app.rs:902,910,1034,1199,1207,1794` | `cargo clippy --fix` 自动修复 |
| 无用类型转换 `.into()` | `font.rs:14` | 移除 `.into()` |
| 建议为 `TerminalProgressSink` 实现 `Default` | `progress.rs:49` | `#[derive(Default)]` 或手动实现 |
| `Pdfium::default()` 用于 unit struct | `render.rs:110,119,124` | 使用 `Pdfium` 直接构造 |

**建议**: 运行 `cargo clippy --fix --lib -p pdf-to-image` 自动修复大部分。

---

## 三、可维护性 / 架构债务（中优先级）

### 1. `app.rs` 2441 行 — 严重膨胀
**问题**: 单文件包含所有 GUI 逻辑、辅助函数、测试。
**建议拆分**:
- `gui/app.rs` → 保留核心 App 结构 + `eframe::App` 实现
- `gui/render_workflows.rs` → 5 个 `render_*_workflow` 方法
- `gui/widgets.rs` → `show_work_card`, `text_field_with_button`, `segmented_button`, `render_info_chip`, `render_sortable_path_list` 等可复用控件
- `gui/theme.rs` → 颜色函数（`canvas_color`, `accent_color` 等 12 个）
- `gui/drag_drop.rs` → 拖拽处理逻辑
- `gui/preview.rs` → 图片预览加载逻辑

目标：单个文件 < 400 行。

### 2. 辅助函数重复定义
**位置**: `image2pdf.rs` 和 `image_ops.rs`
**重复内容**:
- `SUPPORTED_EXTENSIONS` 常量（`["png", "jpg", "jpeg"]`）
- `is_supported_image()` 函数
- `collect_from_directory()` 函数（几乎相同）
- `validate_image_file()` / `ensure_output_parent()` 等
**建议**: 提取到 `src/image_utils.rs` 或 `src/utils.rs` 公共模块。

### 3. `active_command()` 与 `build_run_request()` 逻辑重复
**位置**: `app.rs:253-335` 和 `337-462`
**问题**: 两者都基于 `top_tab` 做大量模式匹配，但 `active_command()` 构造的 `Command` 默认值被 `build_run_request()` 完全覆盖，实际上 `active_command()` 的用途只有 `active_command_label()`。
**建议**: 删除 `active_command()` 或将其简化为只返回 label，不要构造完整的 `Command`。

### 4. `run_with_progress` 中多个模块未使用 progress 参数
**位置**: `pdf_ops.rs:9`, `image_ops.rs:11`, `add_path.rs:6`
**问题**: 参数名 `_progress` 表明预留但未实现进度上报。
**建议**: 
- PDF 拆分可以报告"已拆分 X/Y 页"。
- 图片合并可以报告"已合并 X/Y 张"。
- 或者如果不打算实现，移除参数以保持接口一致（但保留参数便于后续扩展）。

### 5. `render.rs` 中 `Pdfium::default()` 重复出现 3 次
**位置**: `render.rs:110,119,124`
**问题**: 同一个错误处理模式重复。
**建议**: 提取辅助函数 `handle_bind_result()` 或 `try_bind_pdfium()`。

---

## 四、测试优化（低-中优先级）

### 1. `PDFIUM_TEST_LOCK` 全局串行锁
**位置**: `tests/render_progress.rs:16`
**问题**: 所有涉及 Pdfium 的测试被迫串行执行，拖慢测试套件。
**建议**: 
- 确认 Pdfium 是否线程安全。如果 `Pdfium::bind_to_library` 返回的 bindings 可以独立使用，可能不需要全局锁。
- 如果必须锁，尝试缩小锁的粒度（只在 `bind_pdfium()` 调用期间持有）。

### 2. `write_fixture_pdf` 在 2 个测试文件中重复定义
**位置**: `tests/cli.rs:295-313`, `tests/render_progress.rs:191-209`
**建议**: 提取到 `tests/fixtures/mod.rs` 作为共享辅助函数。

### 3. GUI 层零测试
**问题**: `app.rs` 2441 行但没有任何自动化测试（只有底部几个单元测试）。
**建议**: 
- 至少为纯逻辑函数（`parse_path_entries`, `reorder_paths`, `extract_grid_pixel_count` 等）编写单元测试。
- 为 `build_run_request()` 编写测试，验证表单数据能正确转换为 CLI 参数。
- 考虑使用 `egui` 的截图测试或 `egui_kittest`（如果有的话）做 UI 回归测试。

---

## 五、资源/构建优化（低优先级）

### 1. `build.rs` 中文字体嵌入
**位置**: `build.rs`
**问题**: 
- 非 Windows 平台嵌入空字体文件，但 GUI 仍需要中文字体才能正常显示中文。
- 硬编码了 Windows 字体路径列表。
**建议**:
- 考虑使用开源中文字体（如 Noto Sans CJK）作为 fallback，在构建时从网络或项目目录嵌入。
- 或者使用 `fontdb` 在运行时查找系统字体。

### 2. 依赖审查
**Cargo.toml 当前依赖**:
- `lopdf = "0.40.0"` 和 `lopdf v0.39.0`（clippy 输出显示两个版本被编译）— 检查是否有依赖引入了旧版本 lopdf。
- `pdfium-auto` 和 `pdfium-render` 版本较新，保持关注。

---

## 六、安全/健壮性（低优先级）

### 1. `Mutex::lock().expect("...")` 的 panic 风险
**位置**: `progress.rs`, `gui/progress.rs`
**问题**: 如果线程 panic 时持有 Mutex，后续 `lock()` 会 poison 并 panic。
**建议**: 对非关键路径（如进度条更新），使用 `lock().unwrap_or_else(|e| e.into_inner())` 或改用 `std::sync::atomic` + `crossbeam::channel`。

### 2. `image_ops.rs:65` 的 `checked_add` 但 `x`, `y` 未检查
**问题**: `right = x.checked_add(w)` 检查了溢出，但 `x >= source_width` 的检查在 `y >= source_height` 之后。逻辑正确但顺序可以优化。

---

## 优化优先级总结

| 优先级 | 类别 | 具体事项 | 预估工作量 |
|--------|------|----------|-----------|
| 🔴 P0 | 性能 | 修复 `render_page` 重复 bind/load PDF | 0.5 天 |
| 🔴 P0 | 构建 | 添加 `[profile.release]` LTO/strip | 10 分钟 |
| 🟡 P1 | 质量 | 运行 `cargo clippy --fix` 修复全部警告 | 15 分钟 |
| 🟡 P1 | 架构 | 拆分 `app.rs` 为多个子模块 | 1-2 天 |
| 🟡 P1 | 质量 | 提取 `image2pdf`/`image_ops` 公共辅助函数 | 0.5 天 |
| 🟢 P2 | 性能 | `write_pages` 复用全局 rayon 线程池 | 0.5 天 |
| 🟢 P2 | 性能 | `image2pdf` 并行加载图片 | 0.5 天 |
| 🟢 P2 | 测试 | 提取共享 `write_fixture_pdf`，缩小 `PDFIUM_TEST_LOCK` | 0.5 天 |
| ⚪ P3 | 可维护 | 为 GUI 逻辑函数添加单元测试 | 1 天 |
| ⚪ P3 | 构建 | 非 Windows 平台中文字体 fallback | 0.5 天 |

---

## 下一步建议

1. **立刻做**: 运行 `cargo clippy --fix` + 添加 `profile.release`。
2. **本周做**: 重构 `render.rs` 的 PDF 加载逻辑，避免每页复制。
3. **本月做**: 拆分 `app.rs`，提取公共工具模块。
4. **后续做**: 并行化图片加载、优化 GUI 预览缓存。
