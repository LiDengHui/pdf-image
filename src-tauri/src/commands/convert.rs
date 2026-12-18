//! 文档转换命令：统一调用随包附带的 `dhlr` 命令。

use std::path::PathBuf;

use dhlr_core::image2pdf::{Image2PdfOptions, ImagePdfPageSize};
use dhlr_core::md2pdf::{Md2PdfOptions, Md2PdfPageSize};
use tauri::AppHandle;

use crate::cli_process::{CliOutput, run_cli};
use crate::{
    Image2PdfPayload, ImageCropPayload, ImageMergePayload, Md2DocxPayload, Md2PdfPayload,
    Pdf2ImagePayload, PdfMergePayload, PdfSplitPayload, Word2PdfPayload, Word2PdfResultDto,
};

fn pair(args: &mut Vec<String>, flag: &str, value: impl ToString) {
    args.push(flag.to_string());
    args.push(value.to_string());
}

async fn run_with_progress(app: AppHandle, args: Vec<String>) -> Result<CliOutput, String> {
    tauri::async_runtime::spawn_blocking(move || run_cli(&args, Some(&app)))
        .await
        .map_err(|error| error.to_string())?
}

async fn run_quiet(args: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || run_cli(&args, None))
        .await
        .map_err(|error| error.to_string())?
        .map(|_| ())
}

fn parse_image_page_size(value: &str) -> ImagePdfPageSize {
    if value.eq_ignore_ascii_case("a4") {
        ImagePdfPageSize::A4
    } else {
        ImagePdfPageSize::Original
    }
}

fn parse_md2pdf_page_size(value: Option<&str>) -> Md2PdfPageSize {
    match value {
        Some(value) if value.eq_ignore_ascii_case("letter") => Md2PdfPageSize::Letter,
        _ => Md2PdfPageSize::A4,
    }
}

fn string_list(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[tauri::command]
pub(crate) async fn pdf2image(app: AppHandle, payload: Pdf2ImagePayload) -> Result<(), String> {
    let mut args = vec!["p2i".to_string(), payload.input];
    if let Some(output) = payload.output {
        pair(&mut args, "--output", output);
    }
    pair(&mut args, "--mode", payload.mode.to_ascii_lowercase());
    pair(&mut args, "--columns", payload.columns);
    pair(&mut args, "--dpi", payload.dpi);
    pair(&mut args, "--threads", payload.threads);
    run_with_progress(app, args).await.map(|_| ())
}

#[tauri::command]
pub(crate) async fn image2pdf(app: AppHandle, payload: Image2PdfPayload) -> Result<String, String> {
    let options = Image2PdfOptions {
        inputs: payload.inputs.iter().map(PathBuf::from).collect(),
        output: payload.output.clone().map(PathBuf::from),
        dpi: payload.dpi,
        page_size: parse_image_page_size(&payload.page_size),
    };
    let output = dhlr_core::image2pdf::resolve_output(&options).map_err(|e| e.to_string())?;

    let mut args = vec!["i2p".to_string()];
    args.extend(payload.inputs);
    if let Some(output) = payload.output {
        pair(&mut args, "--output", output);
    }
    pair(&mut args, "--dpi", payload.dpi);
    pair(&mut args, "--page-size", payload.page_size.to_ascii_lowercase());
    run_with_progress(app, args).await?;

    Ok(output.to_string_lossy().to_string())
}

#[tauri::command]
pub(crate) async fn word2pdf(
    app: AppHandle,
    payload: Word2PdfPayload,
) -> Result<Word2PdfResultDto, String> {
    let mut args = vec!["word2pdf".to_string()];
    args.extend(payload.inputs);
    if payload.skip_existing.unwrap_or(false) {
        args.push("--skip-existing".to_string());
    }
    if let Some(page_size) = payload.page_size {
        pair(&mut args, "--page-size", page_size.to_ascii_lowercase());
    }
    if let Some(margin) = payload.margin {
        pair(&mut args, "--margin", margin);
    }

    let output = run_with_progress(app, args).await?;
    let mut result = Word2PdfResultDto {
        converted: Vec::new(),
        skipped: Vec::new(),
    };
    for line in &output.stdout_lines {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value.get("type").and_then(|value| value.as_str()) == Some("result") {
            result.converted = string_list(&value["converted"]);
            result.skipped = string_list(&value["skipped"]);
        }
    }
    Ok(result)
}

#[tauri::command]
pub(crate) async fn pdf_merge(payload: PdfMergePayload) -> Result<(), String> {
    let mut args = vec!["pdf-merge".to_string()];
    args.extend(payload.inputs);
    pair(&mut args, "--output", payload.output);
    run_quiet(args).await
}

#[tauri::command]
pub(crate) async fn pdf_split(payload: PdfSplitPayload) -> Result<(), String> {
    let mut args = vec!["pdf-split".to_string(), payload.input];
    pair(&mut args, "--output", payload.output);
    if let Some(pages) = payload.pages {
        pair(&mut args, "--pages", pages);
    }
    run_quiet(args).await
}

#[tauri::command]
pub(crate) async fn image_merge(payload: ImageMergePayload) -> Result<(), String> {
    let mut args = vec!["img-merge".to_string()];
    args.extend(payload.inputs);
    pair(&mut args, "--output", payload.output);
    run_quiet(args).await
}

#[tauri::command]
pub(crate) async fn image_crop(payload: ImageCropPayload) -> Result<(), String> {
    let mut args = vec!["img-crop".to_string(), payload.input];
    pair(&mut args, "--output", payload.output);
    pair(&mut args, "--crop-type", payload.crop_type.to_ascii_lowercase());
    pair(&mut args, "--x", payload.x);
    pair(&mut args, "--y", payload.y);
    pair(&mut args, "--w", payload.w);
    pair(&mut args, "--h", payload.h);
    run_quiet(args).await
}

#[tauri::command]
pub(crate) async fn md2docx(payload: Md2DocxPayload) -> Result<(), String> {
    let mut args = vec!["md2docx".to_string(), payload.input];
    if let Some(output) = payload.output {
        pair(&mut args, "--output", output);
    }
    run_quiet(args).await
}

#[tauri::command]
pub(crate) async fn md2pdf(payload: Md2PdfPayload) -> Result<String, String> {
    let options = Md2PdfOptions {
        inputs: payload.inputs.iter().map(PathBuf::from).collect(),
        output: payload.output.clone().map(PathBuf::from),
        pandoc: None,
        browser: None,
        page_size: parse_md2pdf_page_size(payload.page_size.as_deref()),
        margin: payload.margin.unwrap_or(18.0),
        css: None,
        title: None,
        keep_html: None,
    };
    let output = dhlr_core::md2pdf::resolve_output(&options).map_err(|e| e.to_string())?;

    let mut args = vec!["md2pdf".to_string()];
    args.extend(payload.inputs);
    if let Some(output) = payload.output {
        pair(&mut args, "--output", output);
    }
    if let Some(page_size) = payload.page_size {
        pair(&mut args, "--page-size", page_size.to_ascii_lowercase());
    }
    if let Some(margin) = payload.margin {
        pair(&mut args, "--margin", margin);
    }
    run_quiet(args).await?;

    Ok(output.to_string_lossy().to_string())
}
