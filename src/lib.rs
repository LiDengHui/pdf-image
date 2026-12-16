pub mod add_path;
pub mod browser;
mod error;
pub mod grid;
pub mod image2pdf;
pub mod image_ops;
pub mod image_utils;
pub mod md2docx;
pub mod md2pdf;
pub mod md_word;
pub mod mermaid;
pub mod pandoc;
pub mod pdf2image;
pub mod pdf_ops;
pub mod print;
pub mod progress;
pub mod render;
pub mod tool_paths;
pub mod word2pdf;

use std::io::{self, IsTerminal};
use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};
use progress::{ProgressSink, render_progress_sink_for};

pub use error::{AppError, Result};

/// 构造一个不弹控制台窗口的子进程命令。
/// Windows GUI 程序调用控制台子程序（pandoc、浏览器等）时，
/// 默认会闪现一个终端窗口，通过 CREATE_NO_WINDOW 禁止它。
pub fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(program)
    }
}

#[derive(Debug, Parser)]
#[command(name = "dhlr")]
#[command(about = "PDF and image conversion utilities.")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(name = "p2i")]
    P2I(Pdf2ImageArgs),
    #[command(name = "i2p")]
    I2P(Image2PdfArgs),
    #[command(name = "pdf-merge")]
    PdfMerge(PdfMergeArgs),
    #[command(name = "pdf-split")]
    PdfSplit(PdfSplitArgs),
    #[command(name = "img-merge")]
    ImgMerge(ImgMergeArgs),
    #[command(name = "img-crop")]
    ImgCrop(ImgCropArgs),
    #[command(name = "add-path")]
    AddPath(AddPathArgs),
    #[command(name = "md2docx")]
    Md2Docx(Md2DocxArgs),
    #[command(name = "md2pdf")]
    Md2Pdf(Md2PdfArgs),
    #[command(name = "word2pdf")]
    Word2Pdf(Word2PdfArgs),
    #[command(skip)]
    Pdf(PdfArgs),
    #[command(skip)]
    Image(ImageArgs),
}

#[derive(Debug, Args, Clone)]
pub struct Pdf2ImageArgs {
    pub input: PathBuf,
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = Mode::Grid)]
    pub mode: Mode,
    #[arg(long, default_value_t = 1)]
    pub columns: usize,
    #[arg(long, default_value_t = 100.0)]
    pub dpi: f64,
    #[arg(long, default_value = "auto", value_parser = parse_thread_count)]
    pub threads: ThreadCount,
}

#[derive(Debug, Args, Clone)]
pub struct Image2PdfArgs {
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f32,
    #[arg(long, value_enum, default_value_t = ImagePdfPageSize::Original)]
    pub page_size: ImagePdfPageSize,
}

#[derive(Debug, Args, Clone, Default)]
pub struct AddPathArgs {}

#[derive(Debug, Args, Clone)]
pub struct Md2DocxArgs {
    pub input: PathBuf,
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    #[arg(long)]
    pub pandoc: Option<PathBuf>,
}

#[derive(Debug, Args, Clone)]
pub struct Word2PdfArgs {
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    #[arg(long)]
    pub page_size: Option<Md2PdfPageSize>,
    #[arg(long, default_value_t = 18.0)]
    pub margin: f32,
    #[arg(long)]
    pub skip_existing: bool,
    #[arg(long)]
    pub pandoc: Option<PathBuf>,
    #[arg(long)]
    pub browser: Option<PathBuf>,
}

#[derive(Debug, Args, Clone)]
pub struct Md2PdfArgs {
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    #[arg(long)]
    pub pandoc: Option<PathBuf>,
    #[arg(long)]
    pub browser: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = Md2PdfPageSize::A4)]
    pub page_size: Md2PdfPageSize,
    #[arg(long, default_value_t = 18.0)]
    pub margin: f32,
    #[arg(long)]
    pub css: Option<PathBuf>,
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub keep_html: Option<PathBuf>,
}

#[derive(Debug, Args, Clone)]
pub struct PdfMergeArgs {
    pub inputs: Vec<PathBuf>,
    #[arg(short, long)]
    pub output: PathBuf,
}

#[derive(Debug, Args, Clone)]
pub struct PdfSplitArgs {
    pub input: PathBuf,
    #[arg(short, long)]
    pub output: PathBuf,
    #[arg(long)]
    pub pages: Option<String>,
}

#[derive(Debug, Args, Clone)]
pub struct ImgMergeArgs {
    pub inputs: Vec<PathBuf>,
    #[arg(short, long)]
    pub output: PathBuf,
}

#[derive(Debug, Args, Clone)]
pub struct ImgCropArgs {
    pub input: PathBuf,
    #[arg(short, long)]
    pub output: PathBuf,
    #[arg(long, value_enum, default_value_t = CropType::Rect)]
    pub crop_type: CropType,
    #[arg(long, default_value_t = 0)]
    pub x: u32,
    #[arg(long, default_value_t = 0)]
    pub y: u32,
    #[arg(long, default_value_t = 100)]
    pub w: u32,
    #[arg(long, default_value_t = 100)]
    pub h: u32,
}

#[derive(Debug, Args, Clone)]
#[command(group(
    ArgGroup::new("pdf_operation")
        .required(true)
        .args(["merge", "split"])
))]
pub struct PdfArgs {
    #[arg(short = 'm', long, group = "pdf_operation")]
    pub merge: bool,
    #[arg(short = 's', long, group = "pdf_operation")]
    pub split: bool,
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    #[arg(short, long)]
    pub output: PathBuf,
    #[arg(long)]
    pub pages: Option<String>,
}

#[derive(Debug, Args, Clone)]
#[command(group(
    ArgGroup::new("image_operation")
        .required(true)
        .args(["merge", "crop"])
))]
pub struct ImageArgs {
    #[arg(short = 'm', long, group = "image_operation")]
    pub merge: bool,
    #[arg(short = 'c', long, group = "image_operation")]
    pub crop: bool,
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    #[arg(short, long)]
    pub output: PathBuf,
    #[arg(long = "type", value_enum)]
    pub crop_type: Option<CropType>,
    #[arg(long)]
    pub x: Option<u32>,
    #[arg(long)]
    pub y: Option<u32>,
    #[arg(long)]
    pub w: Option<u32>,
    #[arg(long)]
    pub h: Option<u32>,
}

#[derive(Clone, Debug, ValueEnum, PartialEq, Eq)]
pub enum Mode {
    Grid,
    Pages,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadCount {
    Auto,
    Fixed(usize),
}

#[derive(Clone, Debug, ValueEnum, PartialEq, Eq)]
pub enum CropType {
    Rect,
    Circle,
    Ellipse,
}

#[derive(Clone, Debug, ValueEnum, PartialEq, Eq)]
pub enum ImagePdfPageSize {
    Original,
    A4,
}

#[derive(Clone, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum Md2PdfPageSize {
    #[default]
    A4,
    Letter,
}

pub fn run(cli: Cli) -> Result<()> {
    let progress = render_progress_sink_for(io::stderr().is_terminal());
    run_with_progress(cli, progress.as_ref())
}

pub fn run_with_progress(cli: Cli, progress: &dyn ProgressSink) -> Result<()> {
    match cli.command {
        Command::P2I(args) => pdf2image::run_with_progress(args, progress),
        Command::I2P(args) => image2pdf::run_with_progress(args, progress),
        Command::PdfMerge(args) => pdf_ops::run_with_progress(
            PdfArgs {
                merge: true,
                split: false,
                inputs: args.inputs,
                output: args.output,
                pages: None,
            },
            progress,
        ),
        Command::PdfSplit(args) => pdf_ops::run_with_progress(
            PdfArgs {
                merge: false,
                split: true,
                inputs: vec![args.input],
                output: args.output,
                pages: args.pages,
            },
            progress,
        ),
        Command::ImgMerge(args) => image_ops::run_with_progress(
            ImageArgs {
                merge: true,
                crop: false,
                inputs: args.inputs,
                output: args.output,
                crop_type: None,
                x: None,
                y: None,
                w: None,
                h: None,
            },
            progress,
        ),
        Command::ImgCrop(args) => image_ops::run_with_progress(
            ImageArgs {
                merge: false,
                crop: true,
                inputs: vec![args.input],
                output: args.output,
                crop_type: Some(args.crop_type),
                x: Some(args.x),
                y: Some(args.y),
                w: Some(args.w),
                h: Some(args.h),
            },
            progress,
        ),
        Command::Pdf(args) => pdf_ops::run_with_progress(args, progress),
        Command::Image(args) => image_ops::run_with_progress(args, progress),
        Command::AddPath(args) => add_path::run_with_progress(args, progress),
        Command::Md2Docx(args) => md2docx::run_with_progress(args, progress),
        Command::Md2Pdf(args) => md2pdf::run_with_progress(args, progress),
        Command::Word2Pdf(args) => {
            let options = word2pdf::Word2PdfOptions {
                same_location: true,
                skip_existing: args.skip_existing,
                page_size: args.page_size.unwrap_or_default(),
                margin: args.margin,
                pandoc: args.pandoc,
                browser: args.browser,
            };
            let result = word2pdf::run_with_progress(&args.inputs, &options, progress)?;
            for path in &result.converted {
                println!("Wrote pdf: {}", path.display());
            }
            for path in &result.skipped {
                println!("Skipped existing: {}", path.display());
            }
            Ok(())
        }
    }
}

pub(crate) fn default_pdf_output(input: &std::path::Path) -> PathBuf {
    if input.is_dir() {
        let name = input
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "output".to_string());
        let parent = input.parent().unwrap_or_else(|| std::path::Path::new(""));
        return parent.join(format!("{name}.pdf"));
    }

    input.with_extension("pdf")
}

fn parse_thread_count(value: &str) -> std::result::Result<ThreadCount, String> {
    if value.eq_ignore_ascii_case("auto") {
        return Ok(ThreadCount::Auto);
    }

    let parsed = value.parse::<usize>().map_err(|_| {
        format!("invalid thread count '{value}', expected 'auto' or a positive integer")
    })?;
    if parsed == 0 {
        return Err("thread count must be at least 1".to_string());
    }

    Ok(ThreadCount::Fixed(parsed))
}

impl ThreadCount {
    pub(crate) fn resolve(&self) -> usize {
        match self {
            ThreadCount::Auto => std::thread::available_parallelism()
                .map(|parallelism| parallelism.get())
                .unwrap_or(1)
                .clamp(1, 8),
            ThreadCount::Fixed(count) => (*count).max(1),
        }
    }
}
