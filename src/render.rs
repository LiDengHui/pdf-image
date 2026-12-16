use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::RgbaImage;
use lopdf::Document as LoDocument;
use pdfium_auto::ensure_pdfium_library;
use pdfium_render::prelude::*;
use rayon::prelude::*;

use crate::error::{AppError, Result};
use crate::progress::{
    NoopProgressSink, PageProgress, ProgressEvent, ProgressSink, check_cancelled,
};

#[derive(Debug)]
pub struct RenderedPage {
    pub index: usize,
    pub image: RgbaImage,
}

/// 批量渲染写出的单个图片文件。
#[derive(Debug, Clone)]
pub struct RenderedImageFile {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

pub fn pdfium_library_candidates_for(executable_path: &Path) -> Vec<std::path::PathBuf> {
    let mut candidates = Vec::new();
    let library_name = Pdfium::pdfium_platform_library_name();

    if let Some(directory) = executable_path.parent() {
        candidates.push(directory.join(&library_name));
    }

    candidates.push(Pdfium::pdfium_platform_library_name_at_path("./"));
    candidates
}

pub fn render_pdf(input: &Path, dpi: f64, threads: usize) -> Result<Vec<RenderedPage>> {
    let progress = NoopProgressSink;
    render_pdf_with_progress(input, dpi, threads, &progress)
}

/// 读取 PDF 页数，不渲染任何页面。
pub fn page_count(input: &Path) -> Result<u32> {
    let (_, page_count) = prepare_renderable_pdf_bytes(input)?;
    Ok(page_count as u32)
}

/// 只渲染一页，按目标宽度输出 PNG 或 JPEG，返回实际像素尺寸。
/// `index` 为 0 基页索引。
pub fn render_page_png(
    input: &Path,
    index: usize,
    target_width: u32,
    output: &Path,
    jpeg: bool,
) -> Result<(u32, u32)> {
    if target_width == 0 {
        return Err(AppError::InvalidDpi(f64::from(target_width)));
    }
    let (bytes, page_count) = prepare_renderable_pdf_bytes(input)?;
    if index >= page_count {
        return Err(AppError::PrintPdf(format!(
            "page {} is outside 1..={page_count}",
            index + 1
        )));
    }

    let image = render_page_at_width(bytes.as_slice(), index, target_width)?;
    save_rendered_image(image, output, jpeg)
}

/// 批量渲染多页到 `output_dir`（`{stem}-p{页码}.{png|jpg}`）。
/// 只读取和解析一次 PDF，供打印预览等需要连续渲染多页的场景使用。
pub fn render_pages_to_files(
    input: &Path,
    indices: &[usize],
    target_width: u32,
    output_dir: &Path,
    stem: &str,
    jpeg: bool,
) -> Result<Vec<RenderedImageFile>> {
    if target_width == 0 {
        return Err(AppError::InvalidDpi(f64::from(target_width)));
    }
    if indices.is_empty() {
        return Ok(Vec::new());
    }

    let (bytes, page_count) = prepare_renderable_pdf_bytes(input)?;
    if let Some(index) = indices.iter().find(|index| **index >= page_count) {
        return Err(AppError::PrintPdf(format!(
            "page {} is outside 1..={page_count}",
            index + 1
        )));
    }

    std::fs::create_dir_all(output_dir)?;
    let pdfium = bind_pdfium()?;
    let document = pdfium.load_pdf_from_byte_slice(bytes.as_slice(), None)?;
    let extension = if jpeg { "jpg" } else { "png" };
    let mut files = Vec::with_capacity(indices.len());
    for &index in indices {
        let image = render_page_image(&document, index, target_width)?;
        let path = output_dir.join(format!("{stem}-p{}.{extension}", index + 1));
        let (width, height) = save_rendered_image(image, &path, jpeg)?;
        files.push(RenderedImageFile {
            path,
            width,
            height,
        });
    }
    Ok(files)
}

/// 读取已渲染图片的像素尺寸（不需要重新解码整张图）。
pub fn read_image_size(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

fn render_page_at_width(bytes: &[u8], index: usize, target_width: u32) -> Result<RgbaImage> {
    let pdfium = bind_pdfium()?;
    let document = pdfium.load_pdf_from_byte_slice(bytes, None)?;
    render_page_image(&document, index, target_width)
}

fn render_page_image(
    document: &PdfDocument<'_>,
    index: usize,
    target_width: u32,
) -> Result<RgbaImage> {
    let page = document.pages().get(index as PdfPageIndex)?;
    let aspect = page.height().value / page.width().value.max(f32::EPSILON);
    let target_height = ((target_width as f32 * aspect).round() as Pixels).max(1);
    let config = PdfRenderConfig::new()
        .set_target_width(target_width as Pixels)
        .set_maximum_height(target_height)
        .use_print_quality(false)
        .set_text_smoothing(true)
        .set_image_smoothing(true)
        .render_form_data(true);
    Ok(page.render_with_config(&config)?.as_image()?.into_rgba8())
}

fn save_rendered_image(image: RgbaImage, output: &Path, jpeg: bool) -> Result<(u32, u32)> {
    let width = image.width();
    let height = image.height();
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if jpeg {
        let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
        rgb.save_with_format(output, image::ImageFormat::Jpeg)?;
    } else {
        image.save_with_format(output, image::ImageFormat::Png)?;
    }
    Ok((width, height))
}

pub fn render_pdf_with_progress(
    input: &Path,
    dpi: f64,
    threads: usize,
    progress: &dyn ProgressSink,
) -> Result<Vec<RenderedPage>> {
    let (bytes, page_count) = prepare_renderable_pdf_bytes(input)?;
    if page_count == 0 {
        return Err(AppError::EmptyDocument);
    }

    progress.on_event(ProgressEvent::RenderStarted {
        total_pages: page_count,
    });

    let threads = threads.max(1);
    // 先在主线程完成一次绑定，避免多个工作线程同时初始化 Pdfium 全局绑定。
    bind_pdfium()?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()?;
    let chunk_size = page_count.div_ceil(threads).max(1);
    let indexes = (0..page_count).collect::<Vec<_>>();
    let completed = AtomicUsize::new(0);

    let chunks = pool.install(|| {
        indexes
            .par_chunks(chunk_size)
            .map(|chunk| {
                // 每个工作线程使用独立 Pdfium 句柄，并且只加载一次文档。
                let pdfium = Pdfium::default();
                let document = pdfium.load_pdf_from_byte_slice(bytes.as_slice(), None)?;
                let mut rendered = Vec::with_capacity(chunk.len());
                for &index in chunk {
                    check_cancelled(progress)?;
                    let page = document.pages().get(index as PdfPageIndex)?;
                    let config = render_config_for(&page, dpi);
                    let image = page.render_with_config(&config)?.as_image()?.into_rgba8();
                    rendered.push(RenderedPage { index, image });
                    let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
                    progress.on_event(ProgressEvent::PageRendered(PageProgress {
                        completed_items: done,
                        total_items: page_count,
                    }));
                }
                Ok::<_, AppError>(rendered)
            })
            .collect::<Vec<_>>()
    });

    let mut pages = Vec::with_capacity(page_count);
    for chunk in chunks {
        pages.extend(chunk?);
    }
    progress.on_event(ProgressEvent::RenderFinished);
    Ok(pages)
}

fn prepare_renderable_pdf_bytes(input: &Path) -> Result<(Arc<Vec<u8>>, usize)> {
    let original_bytes = std::fs::read(input)?;
    let pdfium = bind_pdfium()?;

    match count_pages_in_bytes(&pdfium, &original_bytes) {
        Ok(page_count) => Ok((Arc::new(original_bytes), page_count)),
        Err(error) if is_pdfium_format_error(&error) => {
            let repaired_bytes = repair_pdf_bytes(&original_bytes)?;
            match count_pages_in_bytes(&pdfium, &repaired_bytes) {
                Ok(page_count) => Ok((Arc::new(repaired_bytes), page_count)),
                Err(retry_error) if is_pdfium_format_error(&retry_error) => {
                    Err(AppError::UnsupportedPdfRenderFormat(input.to_path_buf()))
                }
                Err(retry_error) => Err(retry_error.into()),
            }
        }
        Err(error) => Err(error.into()),
    }
}

fn count_pages_in_bytes(pdfium: &Pdfium, bytes: &[u8]) -> std::result::Result<usize, PdfiumError> {
    let document = pdfium.load_pdf_from_byte_slice(bytes, None)?;
    let page_count = document.pages().len() as usize;
    drop(document);
    Ok(page_count)
}

fn repair_pdf_bytes(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut document = LoDocument::load_mem(bytes)?;
    let mut normalized = Vec::new();
    document.save_to(&mut normalized)?;
    Ok(normalized)
}

fn is_pdfium_format_error(error: &PdfiumError) -> bool {
    matches!(
        error,
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError)
    )
}

pub(crate) fn bind_pdfium_public() -> Result<Pdfium> {
    bind_pdfium()
}

fn bind_pdfium() -> Result<Pdfium> {
    let current_exe = std::env::current_exe()?;
    let candidates = pdfium_library_candidates_for(&current_exe);

    for candidate in &candidates {
        match Pdfium::bind_to_library(candidate) {
            Ok(bindings) => return Ok(Pdfium::new(bindings)),
            Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => {
                return Ok(Pdfium::default());
            }
            Err(PdfiumError::LoadLibraryError(_)) => continue,
            Err(error) => return Err(error.into()),
        }
    }

    match Pdfium::bind_to_system_library() {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(PdfiumError::LoadLibraryError(_)) => {
            let downloaded_path = ensure_pdfium_library(None)?;
            match Pdfium::bind_to_library(&downloaded_path) {
                Ok(bindings) => Ok(Pdfium::new(bindings)),
                Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
                Err(PdfiumError::LoadLibraryError(_)) => {
                    let mut attempted = candidates;
                    attempted.push(downloaded_path);
                    Err(AppError::PdfiumLibraryNotFound { attempted })
                }
                Err(error) => Err(error.into()),
            }
        }
        Err(error) => Err(error.into()),
    }
}

fn render_config_for(page: &PdfPage<'_>, dpi: f64) -> PdfRenderConfig {
    let width = points_to_pixels(page.width().value, dpi);
    let height = points_to_pixels(page.height().value, dpi);

    PdfRenderConfig::new()
        .set_target_width(width)
        .set_maximum_height(height)
        .use_print_quality(true)
        .use_lcd_text_rendering(true)
        .set_text_smoothing(true)
        .set_image_smoothing(true)
        .render_form_data(true)
}

fn points_to_pixels(points: f32, dpi: f64) -> Pixels {
    ((f64::from(points) * dpi) / 72.0).round().max(1.0) as Pixels
}
