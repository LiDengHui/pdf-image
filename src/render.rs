use std::path::Path;
use std::sync::Arc;

use image::RgbaImage;
use lopdf::Document as LoDocument;
use pdfium_auto::ensure_pdfium_library;
use pdfium_render::prelude::*;

use crate::error::{AppError, Result};
use crate::progress::{NoopProgressSink, PageProgress, ProgressEvent, ProgressSink};

#[derive(Debug)]
pub struct RenderedPage {
    pub index: usize,
    pub image: RgbaImage,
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

pub fn render_pdf_with_progress(
    input: &Path,
    dpi: f64,
    _threads: usize,
    progress: &dyn ProgressSink,
) -> Result<Vec<RenderedPage>> {
    let (bytes, page_count) = prepare_renderable_pdf_bytes(input)?;
    if page_count == 0 {
        return Err(AppError::EmptyDocument);
    }

    progress.on_event(ProgressEvent::RenderStarted {
        total_pages: page_count,
    });
    let mut pages = Vec::with_capacity(page_count);
    for index in 0..page_count {
        pages.push(render_page(bytes.clone(), index, dpi)?);
        progress.on_event(ProgressEvent::PageRendered(PageProgress {
            completed_items: index + 1,
            total_items: page_count,
        }));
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
    let document = pdfium.load_pdf_from_byte_vec(bytes.to_vec(), None)?;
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

fn render_page(bytes: Arc<Vec<u8>>, index: usize, dpi: f64) -> Result<RenderedPage> {
    // Use an independent Pdfium handle per read/render task to avoid sharing
    // mutable state across threads.
    let pdfium = bind_pdfium()?;
    let document = pdfium.load_pdf_from_byte_vec((*bytes).clone(), None)?;
    let page = document.pages().get(index as PdfPageIndex)?;
    let config = render_config_for(&page, dpi);
    let image = page.render_with_config(&config)?.as_image()?.into_rgba8();

    Ok(RenderedPage { index, image })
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
