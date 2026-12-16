//! 文档转换命令：PDF/图片/Word/Markdown 互转。

use crate::progress::TauriProgressSink;
use crate::{
    Cli, Command, CropType, Image2PdfArgs, Image2PdfPayload, ImageArgs, ImageCropPayload,
    ImageMergePayload, ImagePdfPageSize, Md2DocxPayload, Md2PdfPayload, Mode, Pdf2ImageArgs,
    Pdf2ImagePayload, PdfArgs, PdfMergePayload, PdfSplitPayload, ThreadCount, Word2PdfPayload,
    Word2PdfResultDto,
};
use std::path::PathBuf;
use tauri::AppHandle;

fn parse_mode(mode: &str) -> Mode {
    if mode.eq_ignore_ascii_case("pages") {
        Mode::Pages
    } else {
        Mode::Grid
    }
}

fn parse_page_size(size: &str) -> ImagePdfPageSize {
    if size.eq_ignore_ascii_case("a4") {
        ImagePdfPageSize::A4
    } else {
        ImagePdfPageSize::Original
    }
}

fn parse_crop_type(t: &str) -> CropType {
    match t.to_ascii_lowercase().as_str() {
        "circle" => CropType::Circle,
        "ellipse" => CropType::Ellipse,
        _ => CropType::Rect,
    }
}

fn parse_thread_count(value: &str) -> ThreadCount {
    if value.eq_ignore_ascii_case("auto") {
        ThreadCount::Auto
    } else {
        value
            .parse::<usize>()
            .map(ThreadCount::Fixed)
            .unwrap_or(ThreadCount::Auto)
    }
}

#[tauri::command]
pub(crate) async fn pdf2image(app: AppHandle, payload: Pdf2ImagePayload) -> Result<(), String> {
    let args = Pdf2ImageArgs {
        input: PathBuf::from(payload.input),
        output: payload.output.map(PathBuf::from),
        mode: parse_mode(&payload.mode),
        columns: payload.columns,
        dpi: payload.dpi,
        threads: parse_thread_count(&payload.threads),
    };
    let sink = TauriProgressSink::new(app);
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::P2I(args),
            },
            &sink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn image2pdf(app: AppHandle, payload: Image2PdfPayload) -> Result<String, String> {
    let args = Image2PdfArgs {
        inputs: payload.inputs.into_iter().map(PathBuf::from).collect(),
        output: payload.output.map(PathBuf::from),
        dpi: payload.dpi,
        page_size: parse_page_size(&payload.page_size),
    };
    let output = pdf_to_image::image2pdf::resolve_output(&args).map_err(|e| e.to_string())?;
    let sink = TauriProgressSink::new(app);
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::I2P(args),
            },
            &sink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(output.to_string_lossy().to_string())
}

#[tauri::command]
pub(crate) async fn word2pdf(
    app: AppHandle,
    payload: Word2PdfPayload,
) -> Result<Word2PdfResultDto, String> {
    let sink = TauriProgressSink::new(app);
    tauri::async_runtime::spawn_blocking(move || {
        let options = pdf_to_image::word2pdf::Word2PdfOptions {
            same_location: true,
            skip_existing: payload.skip_existing.unwrap_or(false),
            page_size: if payload
                .page_size
                .as_deref()
                .map(|value| value.eq_ignore_ascii_case("letter"))
                .unwrap_or(false)
            {
                pdf_to_image::Md2PdfPageSize::Letter
            } else {
                pdf_to_image::Md2PdfPageSize::A4
            },
            margin: payload.margin.unwrap_or(18.0),
            pandoc: None,
            browser: None,
        };
        let inputs = payload
            .inputs
            .into_iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        pdf_to_image::word2pdf::run_with_progress(&inputs, &options, &sink)
            .map(|result| Word2PdfResultDto {
                converted: result
                    .converted
                    .into_iter()
                    .map(|path| path.to_string_lossy().to_string())
                    .collect(),
                skipped: result
                    .skipped
                    .into_iter()
                    .map(|path| path.to_string_lossy().to_string())
                    .collect(),
            })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn pdf_merge(payload: PdfMergePayload) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let args = PdfArgs {
            merge: true,
            split: false,
            inputs: payload.inputs.into_iter().map(PathBuf::from).collect(),
            output: PathBuf::from(payload.output),
            pages: None,
        };
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::Pdf(args),
            },
            &pdf_to_image::progress::NoopProgressSink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn pdf_split(payload: PdfSplitPayload) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let args = PdfArgs {
            merge: false,
            split: true,
            inputs: vec![PathBuf::from(payload.input)],
            output: PathBuf::from(payload.output),
            pages: payload.pages,
        };
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::Pdf(args),
            },
            &pdf_to_image::progress::NoopProgressSink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn image_merge(payload: ImageMergePayload) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let args = ImageArgs {
            merge: true,
            crop: false,
            inputs: payload.inputs.into_iter().map(PathBuf::from).collect(),
            output: PathBuf::from(payload.output),
            crop_type: None,
            x: None,
            y: None,
            w: None,
            h: None,
        };
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::Image(args),
            },
            &pdf_to_image::progress::NoopProgressSink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn image_crop(payload: ImageCropPayload) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let args = ImageArgs {
            merge: false,
            crop: true,
            inputs: vec![PathBuf::from(payload.input)],
            output: PathBuf::from(payload.output),
            crop_type: Some(parse_crop_type(&payload.crop_type)),
            x: Some(payload.x),
            y: Some(payload.y),
            w: Some(payload.w),
            h: Some(payload.h),
        };
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::Image(args),
            },
            &pdf_to_image::progress::NoopProgressSink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn md2docx(payload: Md2DocxPayload) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let args = pdf_to_image::Md2DocxArgs {
            input: PathBuf::from(payload.input),
            output: payload.output.map(PathBuf::from),
            pandoc: None,
        };
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::Md2Docx(args),
            },
            &pdf_to_image::progress::NoopProgressSink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn md2pdf(payload: Md2PdfPayload) -> Result<String, String> {
    let args = pdf_to_image::Md2PdfArgs {
        inputs: payload.inputs.into_iter().map(PathBuf::from).collect(),
        output: payload.output.map(PathBuf::from),
        pandoc: None,
        browser: None,
        page_size: parse_md2pdf_page_size(payload.page_size.as_deref()),
        margin: payload.margin.unwrap_or(18.0),
        css: None,
        title: None,
        keep_html: None,
    };
    let output = pdf_to_image::md2pdf::resolve_output(&args).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::run_with_progress(
            Cli {
                command: Command::Md2Pdf(args),
            },
            &pdf_to_image::progress::NoopProgressSink,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(output.to_string_lossy().to_string())
}

fn parse_md2pdf_page_size(page_size: Option<&str>) -> pdf_to_image::Md2PdfPageSize {
    match page_size {
        Some(value) if value.eq_ignore_ascii_case("letter") => pdf_to_image::Md2PdfPageSize::Letter,
        _ => pdf_to_image::Md2PdfPageSize::A4,
    }
}
