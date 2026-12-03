use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops};

use crate::progress::ProgressSink;
use crate::{AppError, CropType, ImageArgs, Result};

const SUPPORTED_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

pub fn run_with_progress(args: ImageArgs, _progress: &dyn ProgressSink) -> Result<()> {
    if args.merge {
        return run_merge(args);
    }
    if args.crop {
        return run_crop(args);
    }
    Err(AppError::InvalidImageOperation)
}

fn run_merge(args: ImageArgs) -> Result<()> {
    if args.inputs.is_empty() {
        return Err(AppError::InvalidImageMergeInputCount);
    }
    if has_crop_arguments(&args) {
        return Err(AppError::ImageCropArgsOnlyWithCrop);
    }

    let image_paths = collect_image_paths_for_merge(&args.inputs)?;
    ensure_output_image_path(&args.output)?;
    ensure_output_parent(&args.output)?;

    let mut images = Vec::with_capacity(image_paths.len());
    for path in image_paths {
        images.push(image::open(path)?.to_rgba8());
    }

    let merged = merge_images_vertically(&images)?;
    merged.save(&args.output)?;
    Ok(())
}

fn run_crop(args: ImageArgs) -> Result<()> {
    if args.inputs.len() != 1 {
        return Err(AppError::InvalidImageCropInputCount);
    }

    let crop_type = args.crop_type.ok_or(AppError::MissingCropArguments)?;
    let x = args.x.ok_or(AppError::MissingCropArguments)?;
    let y = args.y.ok_or(AppError::MissingCropArguments)?;
    let w = args.w.ok_or(AppError::MissingCropArguments)?;
    let h = args.h.ok_or(AppError::MissingCropArguments)?;

    if w == 0 || h == 0 {
        return Err(AppError::InvalidCropSize);
    }

    let input = validate_image_file(args.inputs[0].as_path())?;
    ensure_output_image_path(&args.output)?;
    ensure_output_parent(&args.output)?;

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

    output.save(&args.output)?;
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

    let center_x = width as f32 / 2.0;
    let center_y = height as f32 / 2.0;
    let radius = width.min(height) as f32 / 2.0;
    let radius_squared = radius * radius;

    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 + 0.5 - center_x;
            let dy = y as f32 + 0.5 - center_y;
            if dx * dx + dy * dy <= radius_squared {
                output.put_pixel(x, y, *source.get_pixel(x, y));
            }
        }
    }

    output
}

fn apply_ellipse_mask(source: &RgbaImage) -> RgbaImage {
    let width = source.width();
    let height = source.height();
    let mut output = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));

    let center_x = width as f32 / 2.0;
    let center_y = height as f32 / 2.0;
    let radius_x = width as f32 / 2.0;
    let radius_y = height as f32 / 2.0;
    let radius_x_squared = radius_x * radius_x;
    let radius_y_squared = radius_y * radius_y;

    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 + 0.5 - center_x;
            let dy = y as f32 + 0.5 - center_y;
            let normalized = (dx * dx) / radius_x_squared + (dy * dy) / radius_y_squared;
            if normalized <= 1.0 {
                output.put_pixel(x, y, *source.get_pixel(x, y));
            }
        }
    }

    output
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
    let mut images = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_supported_image(path))
        .collect::<Vec<_>>();

    images.sort_by(|left, right| left.file_name().cmp(&right.file_name()));

    if images.is_empty() {
        return Err(AppError::NoSupportedImageCommandInputs(
            directory.to_path_buf(),
        ));
    }

    Ok(images)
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

fn ensure_output_parent(output: &Path) -> Result<()> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn has_crop_arguments(args: &ImageArgs) -> bool {
    args.crop_type.is_some()
        || args.x.is_some()
        || args.y.is_some()
        || args.w.is_some()
        || args.h.is_some()
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
        .unwrap_or(false)
}
