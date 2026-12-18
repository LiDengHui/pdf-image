use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use printpdf::{
    Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, PdfWarnMsg, Pt, Px, RawImage, XObjectTransform,
};
use rayon::prelude::*;

use crate::image_utils::{ensure_output_parent, images_in_directory, is_supported_image};
use crate::progress::{PageProgress, ProgressEvent, ProgressSink};
use crate::{AppError, Result, default_pdf_output};

const A4_WIDTH_MM: f32 = 210.0;
const A4_HEIGHT_MM: f32 = 297.0;

#[derive(Debug, Clone)]
pub struct Image2PdfOptions {
    pub inputs: Vec<PathBuf>,
    pub output: Option<PathBuf>,
    pub dpi: f32,
    pub page_size: ImagePdfPageSize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ImagePdfPageSize {
    #[default]
    Original,
    A4,
}

pub fn run_with_progress(args: Image2PdfOptions, progress: &dyn ProgressSink) -> Result<()> {
    validate_options(&args)?;

    let image_paths = collect_image_paths(&args)?;
    let total_images = image_paths.len();
    if total_images == 0 {
        return Err(AppError::MissingImage2PdfInputs);
    }

    let output = resolve_output(&args)?;
    ensure_output_parent(&output)?;

    progress.on_event(ProgressEvent::ImageLoadStarted { total_images });

    let mut warnings = Vec::<PdfWarnMsg>::new();
    let mut document = PdfDocument::new("dhlr image2pdf");
    let completed = AtomicUsize::new(0);

    // 先并行读取/解码，再串行写入文档（add_image 需要 &mut document）。
    let decoded = image_paths
        .par_iter()
        .map(|path| {
            let bytes = fs::read(path)?;
            let mut local_warnings = Vec::<PdfWarnMsg>::new();
            let raw_image = RawImage::decode_from_bytes(&bytes, &mut local_warnings)
                .map_err(|error| AppError::PrintPdf(error.to_string()))?;
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            progress.on_event(ProgressEvent::ImageLoaded(PageProgress {
                completed_items: done,
                total_items: total_images,
            }));
            Ok::<_, AppError>((raw_image, local_warnings))
        })
        .collect::<Vec<_>>();

    let mut raw_images = Vec::with_capacity(total_images);
    for result in decoded {
        let (raw_image, local_warnings) = result?;
        raw_images.push(raw_image);
        warnings.extend(local_warnings);
    }
    let mut pages = Vec::with_capacity(total_images);

    progress.on_event(ProgressEvent::ImageLoadFinished);
    progress.on_event(ProgressEvent::PdfBuildStarted {
        total_pages: total_images,
    });

    for (index, raw_image) in raw_images.iter().enumerate() {
        let image_id = document.add_image(raw_image);
        let (page_width, page_height, transform) =
            page_layout_for(raw_image, args.dpi, args.page_size.clone());

        pages.push(PdfPage::new(
            page_width,
            page_height,
            vec![Op::UseXobject {
                id: image_id,
                transform,
            }],
        ));

        progress.on_event(ProgressEvent::PdfPageBuilt(PageProgress {
            completed_items: index + 1,
            total_items: total_images,
        }));
    }

    progress.on_event(ProgressEvent::PdfBuildFinished);
    document.with_pages(pages);

    progress.on_event(ProgressEvent::PdfWriteStarted);
    let bytes = document.save(&PdfSaveOptions::default(), &mut warnings);
    fs::write(&output, bytes)?;
    progress.on_event(ProgressEvent::PdfWriteFinished);

    Ok(())
}

pub fn resolve_output(args: &Image2PdfOptions) -> Result<PathBuf> {
    if let Some(output) = args.output.as_deref() {
        validate_output_path(output)?;
        return Ok(output.to_path_buf());
    }

    let first = args
        .inputs
        .first()
        .ok_or(AppError::MissingImage2PdfInputs)?;
    Ok(default_pdf_output(first))
}

fn validate_options(args: &Image2PdfOptions) -> Result<()> {
    if args.dpi <= 0.0 {
        return Err(AppError::InvalidDpi(f64::from(args.dpi)));
    }

    Ok(())
}

pub fn collect_image_paths(args: &Image2PdfOptions) -> Result<Vec<PathBuf>> {
    if args.inputs.is_empty() {
        return Err(AppError::MissingImage2PdfInputs);
    }

    let directory_count = args.inputs.iter().filter(|path| path.is_dir()).count();
    if directory_count > 0 {
        if args.inputs.len() != 1 || directory_count != 1 {
            return Err(AppError::InvalidImage2PdfInputs);
        }
        return collect_from_directory(&args.inputs[0]);
    }

    args.inputs
        .iter()
        .map(|path| validate_image_file(path.as_path()))
        .collect()
}

fn collect_from_directory(directory: &Path) -> Result<Vec<PathBuf>> {
    let images = images_in_directory(directory)?;
    if images.is_empty() {
        return Err(AppError::NoSupportedImagesFound(directory.to_path_buf()));
    }

    Ok(images)
}

fn validate_image_file(path: &Path) -> Result<PathBuf> {
    if !path.exists() || !path.is_file() || !is_supported_image(path) {
        return Err(AppError::UnsupportedImageInput(path.to_path_buf()));
    }

    Ok(path.to_path_buf())
}

fn validate_output_path(output: &Path) -> Result<()> {
    let is_pdf = output
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false);
    if !is_pdf {
        return Err(AppError::InvalidImage2PdfOutput(output.to_path_buf()));
    }

    Ok(())
}

pub(crate) fn page_layout_for(
    raw_image: &RawImage,
    dpi: f32,
    page_size: ImagePdfPageSize,
) -> (Mm, Mm, XObjectTransform) {
    let image_width_pt = Px(raw_image.width).into_pt(dpi);
    let image_height_pt = Px(raw_image.height).into_pt(dpi);

    match page_size {
        ImagePdfPageSize::Original => (
            Mm::from(image_width_pt),
            Mm::from(image_height_pt),
            XObjectTransform {
                dpi: Some(dpi),
                ..Default::default()
            },
        ),
        ImagePdfPageSize::A4 => {
            let page_width = Mm(A4_WIDTH_MM);
            let page_height = Mm(A4_HEIGHT_MM);
            let page_width_pt: Pt = page_width.into();
            let page_height_pt: Pt = page_height.into();
            let scale = f32::min(
                page_width_pt.0 / image_width_pt.0,
                page_height_pt.0 / image_height_pt.0,
            );
            let rendered_width_pt = image_width_pt.0 * scale;
            let rendered_height_pt = image_height_pt.0 * scale;
            let offset_x = (page_width_pt.0 - rendered_width_pt) / 2.0;
            let offset_y = (page_height_pt.0 - rendered_height_pt) / 2.0;

            (
                page_width,
                page_height,
                XObjectTransform {
                    translate_x: Some(Pt(offset_x)),
                    translate_y: Some(Pt(offset_y)),
                    scale_x: Some(scale),
                    scale_y: Some(scale),
                    dpi: Some(dpi),
                    ..Default::default()
                },
            )
        }
    }
}
