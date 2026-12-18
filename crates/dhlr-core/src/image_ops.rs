use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops};
use rayon::prelude::*;

use crate::image_utils::{ensure_output_parent, images_in_directory, is_supported_image};
use crate::progress::ProgressSink;
use crate::{AppError, Result};

#[derive(Debug, Clone)]
pub enum ImageOperation {
    Merge {
        inputs: Vec<PathBuf>,
        output: PathBuf,
    },
    Crop {
        input: PathBuf,
        output: PathBuf,
        crop_type: CropType,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CropType {
    #[default]
    Rect,
    Circle,
    Ellipse,
}

pub fn run_with_progress(operation: ImageOperation, _progress: &dyn ProgressSink) -> Result<()> {
    match operation {
        ImageOperation::Merge { inputs, output } => run_merge(inputs, output),
        ImageOperation::Crop {
            input,
            output,
            crop_type,
            x,
            y,
            w,
            h,
        } => run_crop(input, output, crop_type, x, y, w, h),
    }
}

fn run_merge(inputs: Vec<PathBuf>, output: PathBuf) -> Result<()> {
    if inputs.is_empty() {
        return Err(AppError::InvalidImageMergeInputCount);
    }

    let image_paths = collect_image_paths_for_merge(&inputs)?;
    ensure_output_image_path(&output)?;
    ensure_output_parent(&output)?;

    let images = image_paths
        .par_iter()
        .map(|path| image::open(path).map(|image| image.to_rgba8()))
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let merged = merge_images_vertically(&images)?;
    merged.save(&output)?;
    Ok(())
}

fn run_crop(
    input: PathBuf,
    output_path: PathBuf,
    crop_type: CropType,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<()> {
    if w == 0 || h == 0 {
        return Err(AppError::InvalidCropSize);
    }

    let input = validate_image_file(input.as_path())?;
    ensure_output_image_path(&output_path)?;
    ensure_output_parent(&output_path)?;

    let source = image::open(input)?.to_rgba8();
    let source_width = source.width();
    let source_height = source.height();
    let right = x.checked_add(w).ok_or(AppError::CropOutOfBounds)?;
    let bottom = y.checked_add(h).ok_or(AppError::CropOutOfBounds)?;

    if x >= source_width || y >= source_height || right > source_width || bottom > source_height {
        return Err(AppError::CropOutOfBounds);
    }

    let cropped = imageops::crop_imm(&source, x, y, w, h).to_image();
    let output = match crop_type {
        CropType::Rect => cropped,
        CropType::Circle => apply_circle_mask(&cropped),
        CropType::Ellipse => apply_ellipse_mask(&cropped),
    };

    output.save(&output_path)?;
    Ok(())
}

fn merge_images_vertically(images: &[RgbaImage]) -> Result<RgbaImage> {
    if images.is_empty() {
        return Err(AppError::InvalidImageMergeInputCount);
    }

    let width = images.iter().map(|image| image.width()).max().unwrap_or(0);
    let height = images.iter().try_fold(0_u64, |sum, image| {
        sum.checked_add(u64::from(image.height()))
            .ok_or(AppError::MergedImageTooLarge)
    })?;

    let height = u32::try_from(height).map_err(|_| AppError::MergedImageTooLarge)?;
    let mut merged = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    let mut y_offset = 0_i64;

    for image in images {
        imageops::overlay(&mut merged, image, 0, y_offset);
        y_offset += i64::from(image.height());
    }

    Ok(merged)
}

fn apply_circle_mask(source: &RgbaImage) -> RgbaImage {
    let width = source.width();
    let height = source.height();
    let mut output = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));

    let center_x = width as f64 / 2.0;
    let center_y = height as f64 / 2.0;
    let radius = width.min(height) as f64 / 2.0;
    let radius_squared = radius * radius;

    for y in 0..height {
        let dy = y as f64 + 0.5 - center_y;
        let remaining = radius_squared - dy * dy;
        if remaining <= 0.0 {
            continue;
        }
        let half_span = remaining.sqrt();
        copy_row_span(source, &mut output, y, center_x, half_span);
    }

    output
}

fn apply_ellipse_mask(source: &RgbaImage) -> RgbaImage {
    let width = source.width();
    let height = source.height();
    let mut output = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));

    let center_x = width as f64 / 2.0;
    let center_y = height as f64 / 2.0;
    let radius_x = width as f64 / 2.0;
    let radius_y = height as f64 / 2.0;

    for y in 0..height {
        let dy = y as f64 + 0.5 - center_y;
        let normalized_y = (dy * dy) / (radius_y * radius_y);
        if normalized_y > 1.0 {
            continue;
        }
        let half_span = radius_x * (1.0 - normalized_y).sqrt();
        copy_row_span(source, &mut output, y, center_x, half_span);
    }

    output
}

/// 只复制一行中落在遮罩内的连续像素区间，避免逐像素浮点判定。
fn copy_row_span(
    source: &RgbaImage,
    output: &mut RgbaImage,
    y: u32,
    center_x: f64,
    half_span: f64,
) {
    let width = source.width() as i64;
    let left = center_x - half_span - 0.5;
    let right = center_x + half_span - 0.5;
    let start = (left.ceil() as i64).max(0);
    let end = (right.floor() as i64).min(width - 1);
    if end < start {
        return;
    }

    let start = start as usize;
    let end = end as usize + 1;
    let row_stride = width as usize;
    let offset = y as usize * row_stride;
    let channels = std::mem::size_of::<Rgba<u8>>();
    let range = (offset + start) * channels..(offset + end) * channels;
    output.as_mut()[range.clone()].copy_from_slice(&source.as_raw()[range]);
}

fn collect_image_paths_for_merge(inputs: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let directory_count = inputs.iter().filter(|path| path.is_dir()).count();
    if directory_count > 0 {
        if inputs.len() != 1 || directory_count != 1 {
            return Err(AppError::InvalidImageMergeInputs);
        }
        return collect_from_directory(&inputs[0]);
    }

    inputs
        .iter()
        .map(|path| validate_image_file(path.as_path()))
        .collect()
}

fn collect_from_directory(directory: &Path) -> Result<Vec<PathBuf>> {
    let images = images_in_directory(directory)?;

    if images.is_empty() {
        return Err(AppError::NoSupportedImageCommandInputs(
            directory.to_path_buf(),
        ));
    }

    Ok(images)
}

pub fn save_rgba_png(width: u32, height: u32, rgba: Vec<u8>, output: &Path) -> Result<()> {
    let image = RgbaImage::from_raw(width, height, rgba)
        .ok_or(AppError::InvalidImageBuffer { width, height })?;
    ensure_output_parent(output)?;
    image.save(output)?;
    Ok(())
}

fn validate_image_file(path: &Path) -> Result<PathBuf> {
    if !path.exists() || !path.is_file() || !is_supported_image(path) {
        return Err(AppError::UnsupportedImageCommandInput(path.to_path_buf()));
    }

    Ok(path.to_path_buf())
}

fn ensure_output_image_path(output: &Path) -> Result<()> {
    if !is_supported_image(output) {
        return Err(AppError::InvalidImageOutput(output.to_path_buf()));
    }
    Ok(())
}
