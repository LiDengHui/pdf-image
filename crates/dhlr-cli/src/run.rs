use std::io::{self, IsTerminal, Write};
use std::sync::Mutex;

use dhlr_core::image2pdf::Image2PdfOptions;
use dhlr_core::image_ops::ImageOperation;
use dhlr_core::md2docx::Md2DocxOptions;
use dhlr_core::md2pdf::Md2PdfOptions;
use dhlr_core::pdf2image::Pdf2ImageOptions;
use dhlr_core::pdf_ops::PdfOperation;
use dhlr_core::progress::{ProgressEvent, ProgressSink, render_progress_sink_for};
use dhlr_core::word2pdf::Word2PdfOptions;
use dhlr_core::Result;
use serde_json::json;

use crate::cli::{Cli, Command, ImageArgs, PdfArgs};

pub fn run(cli: Cli) -> Result<()> {
    let json = cli.json;
    let self_reporting = matches!(cli.command, Command::Word2Pdf(_));
    let progress: Box<dyn ProgressSink> = if json {
        Box::new(NdjsonProgressSink::stdout())
    } else {
        render_progress_sink_for(io::stderr().is_terminal())
    };

    let result = run_with_progress(cli, progress.as_ref());
    if json && result.is_ok() && !self_reporting {
        println!("{}", json!({ "type": "result" }));
    }
    result
}

pub fn run_with_progress(cli: Cli, progress: &dyn ProgressSink) -> Result<()> {
    let Cli { json, command } = cli;
    match command {
        Command::P2I(args) => dhlr_core::pdf2image::run_with_progress(
            Pdf2ImageOptions {
                input: args.input,
                output: args.output,
                mode: args.mode.into(),
                columns: args.columns,
                dpi: args.dpi,
                threads: args.threads,
            },
            progress,
        ),
        Command::I2P(args) => dhlr_core::image2pdf::run_with_progress(
            Image2PdfOptions {
                inputs: args.inputs,
                output: args.output,
                dpi: args.dpi,
                page_size: args.page_size.into(),
            },
            progress,
        ),
        Command::PdfMerge(args) => dhlr_core::pdf_ops::run_with_progress(
            PdfOperation::Merge {
                inputs: args.inputs,
                output: args.output,
            },
            progress,
        ),
        Command::PdfSplit(args) => dhlr_core::pdf_ops::run_with_progress(
            PdfOperation::Split {
                input: args.input,
                output: args.output,
                pages: args.pages,
            },
            progress,
        ),
        Command::ImgMerge(args) => dhlr_core::image_ops::run_with_progress(
            ImageOperation::Merge {
                inputs: args.inputs,
                output: args.output,
            },
            progress,
        ),
        Command::ImgCrop(args) => dhlr_core::image_ops::run_with_progress(
            ImageOperation::Crop {
                input: args.input,
                output: args.output,
                crop_type: args.crop_type.into(),
                x: args.x,
                y: args.y,
                w: args.w,
                h: args.h,
            },
            progress,
        ),
        Command::Pdf(args) => run_pdf(args, progress),
        Command::Image(args) => run_image(args, progress),
        Command::AddPath => {
            let status = dhlr_core::cli_install::install(&std::env::current_exe()?)?;
            println!(
                "dhlr 命令已加入 PATH：{}",
                status.entry_path.display()
            );
            Ok(())
        }
        Command::RemovePath => {
            let status = dhlr_core::cli_install::remove(&std::env::current_exe()?)?;
            println!(
                "dhlr 命令已从 PATH 移除：{}",
                status.entry_path.display()
            );
            Ok(())
        }
        Command::Md2Docx(args) => dhlr_core::md2docx::run_with_progress(
            Md2DocxOptions {
                input: args.input,
                output: args.output,
                pandoc: args.pandoc,
            },
            progress,
        ),
        Command::Md2Pdf(args) => dhlr_core::md2pdf::run_with_progress(
            Md2PdfOptions {
                inputs: args.inputs,
                output: args.output,
                pandoc: args.pandoc,
                browser: args.browser,
                page_size: args.page_size.into(),
                margin: args.margin,
                css: args.css,
                title: args.title,
                keep_html: args.keep_html,
            },
            progress,
        ),
        Command::Word2Pdf(args) => {
            let options = Word2PdfOptions {
                same_location: true,
                skip_existing: args.skip_existing,
                page_size: args.page_size.map(Into::into).unwrap_or_default(),
                margin: args.margin,
                pandoc: args.pandoc,
                browser: args.browser,
            };
            let result = dhlr_core::word2pdf::run_with_progress(&args.inputs, &options, progress)?;
            if json {
                println!(
                    "{}",
                    json!({
                        "type": "result",
                        "converted": result.converted.iter().map(|path| path.to_string_lossy()).collect::<Vec<_>>(),
                        "skipped": result.skipped.iter().map(|path| path.to_string_lossy()).collect::<Vec<_>>(),
                    })
                );
            } else {
                for path in &result.converted {
                    println!("Wrote pdf: {}", path.display());
                }
                for path in &result.skipped {
                    println!("Skipped existing: {}", path.display());
                }
            }
            Ok(())
        }
    }
}

fn run_pdf(args: PdfArgs, progress: &dyn ProgressSink) -> Result<()> {
    let operation = if args.merge {
        PdfOperation::Merge {
            inputs: args.inputs,
            output: args.output,
        }
    } else {
        if args.inputs.len() != 1 {
            return Err(dhlr_core::AppError::InvalidPdfSplitInputCount);
        }
        let input = args.inputs.into_iter().next().expect("checked length");
        PdfOperation::Split {
            input,
            output: args.output,
            pages: args.pages,
        }
    };
    dhlr_core::pdf_ops::run_with_progress(operation, progress)
}

fn run_image(args: ImageArgs, progress: &dyn ProgressSink) -> Result<()> {
    if args.merge {
        return dhlr_core::image_ops::run_with_progress(
            ImageOperation::Merge {
                inputs: args.inputs,
                output: args.output,
            },
            progress,
        );
    }

    if args.inputs.len() != 1 {
        return Err(dhlr_core::AppError::InvalidImageCropInputCount);
    }
    let input = args.inputs.into_iter().next().expect("checked length");
    dhlr_core::image_ops::run_with_progress(
        ImageOperation::Crop {
            input,
            output: args.output,
            crop_type: args.crop_type.unwrap_or_default().into(),
            x: args.x.unwrap_or(0),
            y: args.y.unwrap_or(0),
            w: args.w.unwrap_or(100),
            h: args.h.unwrap_or(100),
        },
        progress,
    )
}

/// 把进度事件编码为一行 NDJSON，供 GUI 等子进程调用方解析。
pub fn event_to_json(event: &ProgressEvent) -> String {
    let value = match event {
        ProgressEvent::RenderStarted { total_pages } => {
            json!({ "type": "progress", "event": "render_started", "total_pages": total_pages })
        }
        ProgressEvent::PageRendered(progress) => {
            json!({ "type": "progress", "event": "page_rendered", "completed_items": progress.completed_items, "total_items": progress.total_items })
        }
        ProgressEvent::RenderFinished => json!({ "type": "progress", "event": "render_finished" }),
        ProgressEvent::ImageLoadStarted { total_images } => {
            json!({ "type": "progress", "event": "image_load_started", "total_images": total_images })
        }
        ProgressEvent::ImageLoaded(progress) => {
            json!({ "type": "progress", "event": "image_loaded", "completed_items": progress.completed_items, "total_items": progress.total_items })
        }
        ProgressEvent::ImageLoadFinished => {
            json!({ "type": "progress", "event": "image_load_finished" })
        }
        ProgressEvent::PdfBuildStarted { total_pages } => {
            json!({ "type": "progress", "event": "pdf_build_started", "total_pages": total_pages })
        }
        ProgressEvent::PdfPageBuilt(progress) => {
            json!({ "type": "progress", "event": "pdf_page_built", "completed_items": progress.completed_items, "total_items": progress.total_items })
        }
        ProgressEvent::PdfBuildFinished => {
            json!({ "type": "progress", "event": "pdf_build_finished" })
        }
        ProgressEvent::PdfWriteStarted => {
            json!({ "type": "progress", "event": "pdf_write_started" })
        }
        ProgressEvent::PdfWriteFinished => {
            json!({ "type": "progress", "event": "pdf_write_finished" })
        }
        ProgressEvent::PageWriteStarted { total_pages } => {
            json!({ "type": "progress", "event": "page_write_started", "total_pages": total_pages })
        }
        ProgressEvent::PageWritten(progress) => {
            json!({ "type": "progress", "event": "page_written", "completed_items": progress.completed_items, "total_items": progress.total_items })
        }
        ProgressEvent::PageWriteFinished => {
            json!({ "type": "progress", "event": "page_write_finished" })
        }
        ProgressEvent::GridComposeStarted { total_pages } => {
            json!({ "type": "progress", "event": "grid_compose_started", "total_pages": total_pages })
        }
        ProgressEvent::GridComposed(progress) => {
            json!({ "type": "progress", "event": "grid_composed", "completed_items": progress.completed_items, "total_items": progress.total_items })
        }
        ProgressEvent::GridComposeFinished => {
            json!({ "type": "progress", "event": "grid_compose_finished" })
        }
        ProgressEvent::GridWriteStarted => {
            json!({ "type": "progress", "event": "grid_write_started" })
        }
        ProgressEvent::GridWriteFinished => {
            json!({ "type": "progress", "event": "grid_write_finished" })
        }
        ProgressEvent::ConvertStarted { total_inputs } => {
            json!({ "type": "progress", "event": "convert_started", "total_inputs": total_inputs })
        }
        ProgressEvent::InputConverted(progress) => {
            json!({ "type": "progress", "event": "input_converted", "completed_items": progress.completed_items, "total_items": progress.total_items })
        }
        ProgressEvent::ConvertFinished => {
            json!({ "type": "progress", "event": "convert_finished" })
        }
    };
    value.to_string()
}

/// 把进度事件按 NDJSON 写到指定输出（通常是 stdout）。
pub struct NdjsonProgressSink {
    out: Mutex<Box<dyn Write + Send>>,
}

impl NdjsonProgressSink {
    pub fn new(out: Box<dyn Write + Send>) -> Self {
        Self {
            out: Mutex::new(out),
        }
    }

    pub fn stdout() -> Self {
        Self::new(Box::new(io::stdout()))
    }
}

impl ProgressSink for NdjsonProgressSink {
    fn on_event(&self, event: ProgressEvent) {
        let line = event_to_json(&event);
        if let Ok(mut out) = self.out.lock() {
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        }
    }
}
