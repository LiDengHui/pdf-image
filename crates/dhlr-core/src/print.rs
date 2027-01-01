use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document as LoDocument, Object, ObjectId, dictionary};

use crate::{AppError, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
    pub rotation: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrintPlan {
    pub program: String,
    pub args: Vec<String>,
    pub silent: bool,
}

/// 解析 `1-3,5` 这类页码表达式，去重升序并裁剪到文档范围内。
pub fn parse_page_ranges(raw: &str, page_count: u32) -> Result<Vec<u32>> {
    if page_count == 0 {
        return Err(AppError::EmptyDocument);
    }
    let mut pages = BTreeSet::new();
    for token in raw.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((start, end)) = token.split_once('-') {
            let start = parse_marker(start, token)?;
            let end = parse_marker(end, token)?;
            let (low, high) = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            for page in low.max(1)..=high.min(page_count) {
                pages.insert(page);
            }
        } else {
            let page = parse_marker(token, token)?;
            if (1..=page_count).contains(&page) {
                pages.insert(page);
            }
        }
    }
    Ok(pages.into_iter().collect())
}

fn parse_marker(raw: &str, token: &str) -> Result<u32> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| AppError::InvalidSplitPageMarkerFormat(token.to_string()))
}

/// 只读取页面的 MediaBox / Rotate，不做任何渲染。
pub fn page_sizes(input: &Path) -> Result<Vec<PageSize>> {
    let document = match LoDocument::load(input) {
        Ok(document) => document,
        Err(error) => return page_sizes_via_pdfium(input, error),
    };
    let sizes = page_sizes_from_lopdf(&document)?;
    if sizes.is_empty() {
        return Err(AppError::EmptyDocument);
    }
    Ok(sizes)
}

fn page_sizes_from_lopdf(document: &LoDocument) -> Result<Vec<PageSize>> {
    let mut sizes = Vec::new();
    for page_id in document.get_pages().into_values() {
        let page = document.get_object(page_id)?.as_dict()?;
        let media_box = inherited(document, page, b"MediaBox")
            .ok_or_else(|| AppError::PrintPdf(format!("page {page_id:?} has no MediaBox")))?;
        let values = media_box.as_array()?;
        if values.len() < 4 {
            return Err(AppError::PrintPdf("MediaBox must have four numbers".into()));
        }
        let x1 = number(&values[0]);
        let y1 = number(&values[1]);
        let x2 = number(&values[2]);
        let y2 = number(&values[3]);
        let mut width = (x2 - x1).abs();
        let mut height = (y2 - y1).abs();
        let rotation = inherited(document, page, b"Rotate")
            .and_then(|value| value.as_i64().ok())
            .unwrap_or(0)
            .rem_euclid(360);
        if rotation == 90 || rotation == 270 {
            std::mem::swap(&mut width, &mut height);
        }
        sizes.push(PageSize {
            width,
            height,
            rotation,
        });
    }
    Ok(sizes)
}

/// lopdf 无法解析某些由 printpdf/线性化生成的 PDF（典型错误 InvalidTrailer）。
/// 改用 pdfium 逐页读取尺寸，保证 GUI 拖入这类文件仍能预览与编辑。
fn page_sizes_via_pdfium(input: &Path, lopdf_error: lopdf::Error) -> Result<Vec<PageSize>> {
    use pdfium_render::prelude::PdfPageIndex;

    let pdfium = crate::render::bind_pdfium_public().map_err(|_| AppError::Lopdf(lopdf_error))?;
    let bytes = std::fs::read(input)?;
    let document = pdfium
        .load_pdf_from_byte_vec(bytes, None)
        .map_err(|error| AppError::PrintPdf(format!("pdfium load failed: {error}")))?;
    let count = document.pages().len() as usize;
    let mut sizes = Vec::with_capacity(count);
    for index in 0..count {
        let page = document.pages().get(index as PdfPageIndex)?;
        sizes.push(PageSize {
            width: page.width().value,
            height: page.height().value,
            rotation: 0,
        });
    }
    if sizes.is_empty() {
        return Err(AppError::EmptyDocument);
    }
    Ok(sizes)
}

pub(crate) fn number(object: &Object) -> f32 {
    match object {
        Object::Integer(value) => *value as f32,
        Object::Real(value) => *value,
        _ => 0.0,
    }
}

/// 沿 Parent 链查找可继承的页面属性（MediaBox / Rotate 等）。
pub(crate) fn inherited<'a>(
    document: &'a LoDocument,
    mut dictionary: &'a Dictionary,
    key: &[u8],
) -> Option<&'a Object> {
    loop {
        if let Ok(value) = dictionary.get_deref(key, document) {
            return Some(value);
        }
        match dictionary.get_deref(b"Parent", document) {
            Ok(Object::Dictionary(parent)) => dictionary = parent,
            _ => return None,
        }
    }
}

/// 只保留 `pages` 中的页，按原文档顺序输出；保留矢量内容，不做栅格化。
pub fn extract_pages(input: &Path, pages: &[u32], output: &Path) -> Result<()> {
    let wanted = pages.iter().copied().collect::<BTreeSet<_>>();
    if wanted.is_empty() {
        return Err(AppError::PrintPdf("no pages selected".into()));
    }

    let mut document = crate::pdf_load::load_pdf_document(input)?;
    let available = document.get_pages();
    if available.is_empty() {
        return Err(AppError::EmptyDocument);
    }
    if !wanted.iter().any(|page| available.contains_key(page)) {
        return Err(AppError::PrintPdf(format!(
            "selected pages are outside 1..={}",
            available.len()
        )));
    }

    let to_delete = available
        .keys()
        .filter(|page| !wanted.contains(page))
        .copied()
        .collect::<Vec<_>>();
    document.delete_pages(&to_delete);
    document.prune_objects();
    document.renumber_objects();
    document.adjust_zero_pages();

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    document.save(output)?;
    Ok(())
}

/// 把面板序号（0=左 / 1=右）映射成 `compose_items` 的 `doc` 索引：
/// 目标面板自身的页 → 0，对方文档的页 → 1。
pub fn remap_source_doc(target_panel: usize, source_doc: usize) -> usize {
    usize::from(source_doc != target_panel)
}

/// 打印/编辑时引用某份文档中的某一页（`doc` 为调用方传入的文档索引，`page` 为 1 基页码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageRef {
    pub doc: usize,
    pub page: u32,
}

/// 按 `order` 重建一份新 PDF：可重排、插入其他文档的页、通过省略实现删除。
/// `primary` 是主文档；`extra` 中的文档按顺序编号为 1、2…，供 `PageRef.doc` 引用。
/// `PageRef.doc == 0` 表示主文档。结果保留原始矢量内容。
pub fn compose_pages(
    primary: &Path,
    extra: &[PathBuf],
    order: &[PageRef],
    output: &Path,
) -> Result<()> {
    if order.is_empty() {
        return Err(AppError::PrintPdf("no pages left in the document".into()));
    }

    let mut sources = vec![load_compose_source(primary)?];
    for path in extra {
        sources.push(load_compose_source(path)?);
    }

    // 让各文档的对象编号互不重叠，复制时就不需要再维护 ID 映射。
    let mut next_id = 1;
    for document in &mut sources {
        document.renumber_objects_with(next_id);
        next_id = document.max_id + 1;
    }

    let mut builder = build_document_from_page_refs(&sources, order)?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    builder.save(output)?;
    Ok(())
}

/// 从已加载（且对象编号互不重叠）的源文档按 `order` 构建新文档。
/// `PageRef.doc` 是 `sources` 的下标，`page` 为 1 基页码。
pub(crate) fn build_document_from_page_refs(
    sources: &[LoDocument],
    order: &[PageRef],
) -> Result<LoDocument> {
    let page_index = sources
        .iter()
        .map(|document| document.get_pages())
        .collect::<Vec<_>>();

    let mut builder = LoDocument::with_version("1.5");
    let mut kids = Vec::with_capacity(order.len());
    let mut copied = BTreeSet::new();
    let mut page_ids = Vec::with_capacity(order.len());

    for reference in order {
        let Some(page_id) = page_index
            .get(reference.doc)
            .and_then(|pages| pages.get(&reference.page))
            .copied()
        else {
            return Err(AppError::PrintPdf(format!(
                "page {} does not exist in document {}",
                reference.page,
                reference.doc + 1
            )));
        };
        if copied.insert(page_id) {
            collect_page_objects(
                &sources[reference.doc],
                page_id,
                &mut builder.objects,
                &mut BTreeSet::new(),
            );
        }
        kids.push(Object::Reference(page_id));
        page_ids.push(page_id);
    }

    // 新建节点必须分配在已复制对象之上，否则会和源文档的页对象 ID 冲突。
    builder.max_id = builder
        .objects
        .keys()
        .map(|(number, _)| *number)
        .max()
        .unwrap_or(0);
    let pages_id = builder.new_object_id();
    let catalog_id = builder.new_object_id();

    // 页面必须指回新文档的 Pages 节点，不能保留旧文档的 Parent。
    for id in &page_ids {
        if let Some(Object::Dictionary(page)) = builder.objects.get_mut(id) {
            page.set("Parent", pages_id);
        }
    }

    builder.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => page_ids.len() as i64
        }),
    );
    builder.objects.insert(
        catalog_id,
        Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id
        }),
    );
    builder.trailer.set("Root", catalog_id);

    builder.prune_objects();
    builder.renumber_objects();
    builder.adjust_zero_pages();
    Ok(builder)
}

/// 递归复制一页及其依赖对象；跳过 Parent，避免把整棵页面树拉进来。
fn collect_page_objects(
    document: &LoDocument,
    page_id: ObjectId,
    into: &mut BTreeMap<ObjectId, Object>,
    visiting: &mut BTreeSet<ObjectId>,
) {
    if !visiting.insert(page_id) {
        return;
    }
    let Ok(object) = document.get_object(page_id) else {
        return;
    };
    let object = object.clone();
    let mut references = Vec::new();
    collect_references(&object, &mut references, true);
    for reference in references {
        collect_page_objects(document, reference, into, visiting);
    }
    into.insert(page_id, object);
}

fn collect_references(object: &Object, out: &mut Vec<ObjectId>, skip_parent: bool) {
    match object {
        Object::Reference(id) => out.push(*id),
        Object::Array(values) => {
            for value in values {
                collect_references(value, out, false);
            }
        }
        Object::Dictionary(dictionary) => {
            for (key, value) in dictionary.iter() {
                if skip_parent && key == b"Parent" {
                    continue;
                }
                collect_references(value, out, skip_parent && key == b"Parent");
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                collect_references(value, out, false);
            }
        }
        _ => {}
    }
}

/// 生成打印命令。纯逻辑，便于按平台断言。
pub fn print_plan(file: &Path, printer: Option<&str>, copies: u32) -> PrintPlan {
    let copies = copies.max(1);
    let path = file.to_string_lossy().to_string();

    #[cfg(unix)]
    {
        let mut args = vec!["-n".to_string(), copies.to_string()];
        if let Some(printer) = printer {
            args.push("-d".to_string());
            args.push(printer.to_string());
        }
        args.push(path);
        PrintPlan {
            program: "lp".to_string(),
            args,
            silent: true,
        }
    }

    #[cfg(windows)]
    {
        match windows_print_tool() {
            Some(program) => PrintPlan {
                program,
                args: windows_tool_args(printer, copies)
                    .into_iter()
                    .chain([path])
                    .collect(),
                silent: true,
            },
            None => {
                let escaped = path.replace('\'', "''");
                PrintPlan {
                    program: "powershell".to_string(),
                    args: vec![
                        "-NoProfile".to_string(),
                        "-Command".to_string(),
                        format!("Start-Process -FilePath '{escaped}' -Verb Print"),
                    ],
                    silent: false,
                }
            }
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = (printer, path);
        PrintPlan {
            program: String::new(),
            args: Vec::new(),
            silent: false,
        }
    }
}

#[cfg(windows)]
fn windows_tool_args(printer: Option<&str>, copies: u32) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(printer) = printer {
        args.push("-print-to".to_string());
        args.push(printer.to_string());
    } else {
        args.push("-print-to-default".to_string());
    }
    if copies > 1 {
        args.push("-copies".to_string());
        args.push(copies.to_string());
    }
    args.push("-silent".to_string());
    args
}

#[cfg(windows)]
fn windows_print_tool() -> Option<String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(root) else {
            continue;
        };
        let base = PathBuf::from(base);
        candidates.push(base.join("SumatraPDF").join("SumatraPDF.exe"));
        candidates.push(base.join("SumatraPDF").join("SumatraPDF-3.5.2-64.exe"));
        candidates.push(
            base.join("Adobe")
                .join("Acrobat DC")
                .join("Acrobat")
                .join("Acrobat.exe"),
        );
        candidates.push(
            base.join("Adobe")
                .join("Acrobat Reader DC")
                .join("Reader")
                .join("AcroRd32.exe"),
        );
    }
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().to_string())
}

/// 执行打印命令。
pub fn run_print(plan: &PrintPlan) -> Result<()> {
    if plan.program.is_empty() {
        return Err(AppError::PrintPdf(
            "printing is not supported on this platform".into(),
        ));
    }
    let status = crate::hidden_command(&plan.program)
        .args(&plan.args)
        .status()
        .map_err(|error| AppError::PrintPdf(format!("failed to run {}: {error}", plan.program)))?;
    if !status.success() {
        return Err(AppError::PrintPdf(format!(
            "{} exited with {status}",
            plan.program
        )));
    }
    Ok(())
}

/// 列出可用打印机：Unix 用 `lpstat -a`，Windows 用 PowerShell。
pub fn list_printers() -> Result<Vec<String>> {
    #[cfg(unix)]
    {
        let output = crate::hidden_command("lpstat")
            .arg("-a")
            .output()
            .map_err(|error| AppError::PrintPdf(format!("failed to run lpstat: {error}")))?;
        if !output.status.success() {
            return Ok(Vec::new());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut printers = text
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_string)
            .collect::<Vec<_>>();
        printers.sort();
        printers.dedup();
        Ok(printers)
    }

    #[cfg(windows)]
    {
        let output = crate::hidden_command("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-Printer | Select-Object -ExpandProperty Name",
            ])
            .output()
            .map_err(|error| AppError::PrintPdf(format!("failed to run PowerShell: {error}")))?;
        if !output.status.success() {
            return Ok(Vec::new());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut printers = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        printers.sort();
        printers.dedup();
        Ok(printers)
    }

    #[cfg(not(any(unix, windows)))]
    {
        Ok(Vec::new())
    }
}

/// lopdf 无法解析某些由 printpdf / 线性化工具生成的 PDF。
/// 把内部 Parse(InvalidTrailer) 之类的错误翻译成中文，避免用户看到术语。
fn load_compose_source(path: &Path) -> Result<LoDocument> {
    crate::pdf_load::load_pdf_document(path).map_err(|error| {
        eprintln!("[dhlr] lopdf 解析失败 {:?}: {}", path, error);
        AppError::PrintPdf(format!(
            "无法解析这个 PDF 的结构（{}）。可先用「PDF 转图片」或系统打印为 PDF 重新生成后再编辑。",
            error
        ))
    })
}

/// 把某个面板的可编辑序列重映射成 `compose_items` 能消费的序列。
pub fn remap_compose_items(target_panel: usize, items: &[ComposeItem]) -> Vec<ComposeItem> {
    items
        .iter()
        .map(|item| match item {
            ComposeItem::Pdf(reference) => ComposeItem::Pdf(PageRef {
                doc: remap_source_doc(target_panel, reference.doc),
                page: reference.page,
            }),
            ComposeItem::Image(path) => ComposeItem::Image(path.clone()),
        })
        .collect()
}

/// 结果页的来源：已有 PDF 的某一页，或一张要转成 PDF 页的图片。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposeItem {
    Pdf(PageRef),
    Image(PathBuf),
}

/// 按 `items` 顺序重建 PDF；图片会先转成 A4 单页 PDF 再参与合并。
pub fn compose_items(
    primary: &Path,
    extra: &[PathBuf],
    items: &[ComposeItem],
    output: &Path,
) -> Result<()> {
    if items.is_empty() {
        return Err(AppError::PrintPdf("no pages left in the document".into()));
    }
    let mut generated: Vec<PathBuf> = Vec::new();
    let mut page_refs = Vec::with_capacity(items.len());
    let mut all_extra = extra.to_vec();

    for item in items {
        match item {
            ComposeItem::Pdf(reference) => page_refs.push(*reference),
            ComposeItem::Image(path) => {
                let pdf_path = image_as_pdf_page(path, &generated.len())?;
                let doc_index = all_extra.len() + 1;
                all_extra.push(pdf_path.clone());
                generated.push(pdf_path);
                page_refs.push(PageRef {
                    doc: doc_index,
                    page: 1,
                });
            }
        }
    }

    let result = compose_pages(primary, &all_extra, &page_refs, output);
    for path in generated {
        let _ = std::fs::remove_file(path);
    }
    result
}

/// 生成进程内唯一的临时文件标识，避免并行测试/多次调用时文件名碰撞。
fn unique_stamp() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", nanos, SEQ.fetch_add(1, Ordering::Relaxed))
}

fn image_as_pdf_page(image: &Path, index: &usize) -> Result<PathBuf> {
    use printpdf::{Op, PdfDocument, PdfPage, PdfSaveOptions, PdfWarnMsg, RawImage};
    use std::fs;

    if !image.is_file() {
        return Err(AppError::UnsupportedImageInput(image.to_path_buf()));
    }
    let bytes = fs::read(image)?;
    let mut warnings = Vec::<PdfWarnMsg>::new();
    let raw = RawImage::decode_from_bytes(&bytes, &mut warnings)
        .map_err(|error| AppError::PrintPdf(error.to_string()))?;
    let (width, height, transform) =
        crate::image2pdf::page_layout_for(&raw, 96.0, crate::ImagePdfPageSize::A4);
    let mut document = PdfDocument::new("dhlr-compose-image");
    let image_id = document.add_image(&raw);
    document.with_pages(vec![PdfPage::new(
        width,
        height,
        vec![Op::UseXobject {
            id: image_id,
            transform,
        }],
    )]);
    let out = std::env::temp_dir().join(format!(
        "dhlr-compose-image-{}-{}-{index}.pdf",
        std::process::id(),
        unique_stamp(),
    ));
    let pdf_bytes = document.save(&PdfSaveOptions::default(), &mut warnings);
    fs::write(&out, pdf_bytes)?;
    Ok(out)
}

/// 为即将被覆盖的文件生成带时间戳的备份路径。
/// 命名：<stem>.bak-<YYYYMMDD-HHMMSS>.<ext>，避免多次覆盖互相覆盖。
pub fn backup_path_for(path: &Path, stamp: &str) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("document");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("pdf");
    let name = format!("{stem}.bak-{stamp}.{extension}");
    path.with_file_name(name)
}

/// 若目标存在则复制一份备份，返回备份路径；不存在则不做任何操作。
/// 同一时间戳下重复调用时追加 `-1`、`-2`…，避免覆盖已有备份。
pub fn backup_existing(path: &Path, stamp: &str) -> std::io::Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let mut backup = backup_path_for(path, stamp);
    let mut suffix = 1;
    while backup.exists() {
        backup = backup_path_for(path, &format!("{stamp}-{suffix}"));
        suffix += 1;
    }
    std::fs::copy(path, &backup)?;
    Ok(Some(backup))
}

/// 创建一个空白 A4 单页 PDF，用作空面板的工作副本。
pub fn create_blank_pdf(output: &Path) -> Result<()> {
    use printpdf::{Mm, PdfDocument, PdfPage, PdfSaveOptions, PdfWarnMsg};
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut warnings = Vec::<PdfWarnMsg>::new();
    let mut document = PdfDocument::new("dhlr-compose-blank");
    let bytes = document
        .with_pages(vec![PdfPage::new(Mm(210.0), Mm(297.0), vec![])])
        .save(&PdfSaveOptions::default(), &mut warnings);
    std::fs::write(output, bytes)?;
    Ok(())
}
