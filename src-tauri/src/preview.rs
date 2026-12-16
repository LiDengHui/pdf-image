use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{CropType, ImageArgs, PdfArgs};
use pdf_to_image::{
    Cli, Command,
    print::page_sizes,
    progress::NoopProgressSink,
    render::{read_image_size, render_pages_to_files},
    run_with_progress,
};

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreviewPayload {
    PdfMerge {
        inputs: Vec<String>,
    },
    PdfSplit {
        input: String,
        pages: Option<String>,
    },
    ImageMerge {
        inputs: Vec<String>,
    },
    ImageCrop {
        input: String,
        crop_type: String,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
}

#[derive(Serialize, Debug)]
pub struct PreviewItemDto {
    /// 显示名称，如 "合并结果 · 第 1 页"
    pub label: String,
    /// 图片文件路径（前端用 convertFileSrc 转换）
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Debug)]
pub struct PreviewResultDto {
    pub items: Vec<PreviewItemDto>,
    /// 生成的结果文件（PDF 或图片），便于复用
    pub outputs: Vec<String>,
}

fn parse_crop_type(t: &str) -> CropType {
    match t.to_ascii_lowercase().as_str() {
        "circle" => CropType::Circle,
        "ellipse" => CropType::Ellipse,
        _ => CropType::Rect,
    }
}

fn run_pdf(args: PdfArgs) -> Result<(), String> {
    run_with_progress(
        Cli {
            command: Command::Pdf(args),
        },
        &NoopProgressSink,
    )
    .map_err(|error| error.to_string())
}

fn run_image(args: ImageArgs) -> Result<(), String> {
    run_with_progress(
        Cli {
            command: Command::Image(args),
        },
        &NoopProgressSink,
    )
    .map_err(|error| error.to_string())
}

/// 把 PDF 每页渲染成 JPG 缩略图
fn render_pdf_pages(
    pdf: &Path,
    label: &str,
    root: &Path,
    stem: &str,
    width: u32,
    items: &mut Vec<PreviewItemDto>,
) -> Result<(), String> {
    let sizes = page_sizes(pdf).map_err(|error| error.to_string())?;
    let indices = (0..sizes.len()).collect::<Vec<_>>();
    let files = render_pages_to_files(pdf, &indices, width, root, stem, true)
        .map_err(|error| error.to_string())?;
    for (index, file) in files.into_iter().enumerate() {
        items.push(PreviewItemDto {
            label: format!("{} · 第 {} 页", label, index + 1),
            path: file.path.to_string_lossy().to_string(),
            width: file.width,
            height: file.height,
        });
    }
    Ok(())
}

fn add_image_item(path: &Path, label: String, items: &mut Vec<PreviewItemDto>) {
    let (width, height) = read_image_size(path).unwrap_or((0, 0));
    items.push(PreviewItemDto {
        label,
        path: path.to_string_lossy().to_string(),
        width,
        height,
    });
}

/// 生成结果到缓存目录并把内容渲染为图片项。
pub fn build_preview(
    cache_root: &Path,
    payload: PreviewPayload,
) -> Result<PreviewResultDto, String> {
    let root = cache_root.join("dhlr-preview");
    // 清空旧预览
    if root.exists() {
        std::fs::remove_dir_all(&root).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;

    let mut items = Vec::new();
    let mut outputs = Vec::new();

    match payload {
        PreviewPayload::PdfMerge { inputs } => {
            let out = root.join("merged.pdf");
            run_pdf(PdfArgs {
                merge: true,
                split: false,
                inputs: inputs.into_iter().map(PathBuf::from).collect(),
                output: out.clone(),
                pages: None,
            })?;
            render_pdf_pages(&out, "合并结果", &root, "merged", 720, &mut items)?;
            outputs.push(out.to_string_lossy().to_string());
        }
        PreviewPayload::PdfSplit { input, pages } => {
            let out_dir = root.join("split");
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            run_pdf(PdfArgs {
                merge: false,
                split: true,
                inputs: vec![PathBuf::from(&input)],
                output: out_dir.clone(),
                pages,
            })?;
            let mut parts = std::fs::read_dir(&out_dir)
                .map_err(|e| e.to_string())?
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|path| path.extension().and_then(|v| v.to_str()) == Some("pdf"))
                .collect::<Vec<_>>();
            parts.sort();
            for (index, part) in parts.iter().enumerate() {
                let name = part.file_stem().and_then(|v| v.to_str()).unwrap_or("part");
                render_pdf_pages(
                    part,
                    name,
                    &root,
                    &format!("split-{index}"),
                    720,
                    &mut items,
                )?;
                outputs.push(part.to_string_lossy().to_string());
            }
        }
        PreviewPayload::ImageMerge { inputs } => {
            let out = root.join("merged.png");
            run_image(ImageArgs {
                merge: true,
                crop: false,
                inputs: inputs.into_iter().map(PathBuf::from).collect(),
                output: out.clone(),
                crop_type: None,
                x: None,
                y: None,
                w: None,
                h: None,
            })?;
            add_image_item(&out, "拼接结果".into(), &mut items);
            outputs.push(out.to_string_lossy().to_string());
        }
        PreviewPayload::ImageCrop {
            input,
            crop_type,
            x,
            y,
            w,
            h,
        } => {
            let out = root.join("cropped.png");
            run_image(ImageArgs {
                merge: false,
                crop: true,
                inputs: vec![PathBuf::from(&input)],
                output: out.clone(),
                crop_type: Some(parse_crop_type(&crop_type)),
                x: Some(x),
                y: Some(y),
                w: Some(w),
                h: Some(h),
            })?;
            add_image_item(&out, "裁剪结果".into(), &mut items);
            outputs.push(out.to_string_lossy().to_string());
        }
    }

    if items.is_empty() {
        return Err("没有可预览的结果".to_string());
    }
    Ok(PreviewResultDto { items, outputs })
}
