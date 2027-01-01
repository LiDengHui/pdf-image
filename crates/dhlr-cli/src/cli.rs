use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};
use dhlr_core::image2pdf::ImagePdfPageSize;
use dhlr_core::image_ops::CropType;
use dhlr_core::md2pdf::Md2PdfPageSize;
use dhlr_core::pdf2image::ThreadCount;

#[derive(Debug, Parser)]
#[command(name = "dhlr")]
#[command(version)]
#[command(about = "PDF and image conversion utilities.")]
pub struct Cli {
    /// 以 NDJSON 输出机器可读的进度与结果（供 GUI 等程序调用）。
    #[arg(long, global = true)]
    pub json: bool,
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
    #[command(name = "pdf-layout")]
    PdfLayout(PdfLayoutArgs),
    #[command(name = "pdf-print")]
    PdfPrint(PdfPrintArgs),
    #[command(name = "img-merge")]
    ImgMerge(ImgMergeArgs),
    #[command(name = "img-crop")]
    ImgCrop(ImgCropArgs),
    #[command(name = "add-path")]
    AddPath,
    #[command(name = "remove-path")]
    RemovePath,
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
    #[arg(long, value_enum, default_value_t = ModeArg::Grid)]
    pub mode: ModeArg,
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
    #[arg(long, value_enum, default_value_t = ImagePdfPageSizeArg::Original)]
    pub page_size: ImagePdfPageSizeArg,
}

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
    #[arg(long, value_enum)]
    pub page_size: Option<Md2PdfPageSizeArg>,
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
    #[arg(long, value_enum, default_value_t = Md2PdfPageSizeArg::A4)]
    pub page_size: Md2PdfPageSizeArg,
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
pub struct PdfLayoutArgs {
    pub input: PathBuf,
    #[arg(short, long)]
    pub output: PathBuf,
    #[arg(long)]
    pub pages: Option<String>,
    /// 页面规则，可重复，例如 --rule "1-3:landscape,a4,margin=10"
    #[arg(long = "rule")]
    pub rules: Vec<String>,
    /// JSON 规则文件（PrintSpec 结构）
    #[arg(long)]
    pub rules_file: Option<PathBuf>,
}

#[derive(Debug, Args, Clone)]
pub struct PdfPrintArgs {
    pub input: PathBuf,
    #[arg(long)]
    pub pages: Option<String>,
    /// 页面规则，可重复，例如 --rule "4:landscape,a4"
    #[arg(long = "rule")]
    pub rules: Vec<String>,
    /// JSON 规则文件（PrintSpec 结构）
    #[arg(long)]
    pub rules_file: Option<PathBuf>,
    #[arg(long)]
    pub printer: Option<String>,
    #[arg(long, default_value_t = 1)]
    pub copies: u32,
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
    #[arg(long, value_enum, default_value_t = CropTypeArg::Rect)]
    pub crop_type: CropTypeArg,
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
    pub crop_type: Option<CropTypeArg>,
    #[arg(long)]
    pub x: Option<u32>,
    #[arg(long)]
    pub y: Option<u32>,
    #[arg(long)]
    pub w: Option<u32>,
    #[arg(long)]
    pub h: Option<u32>,
}

#[derive(Clone, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum ModeArg {
    #[default]
    Grid,
    Pages,
}

impl From<ModeArg> for dhlr_core::pdf2image::Mode {
    fn from(value: ModeArg) -> Self {
        match value {
            ModeArg::Grid => Self::Grid,
            ModeArg::Pages => Self::Pages,
        }
    }
}

#[derive(Clone, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum CropTypeArg {
    #[default]
    Rect,
    Circle,
    Ellipse,
}

impl From<CropTypeArg> for CropType {
    fn from(value: CropTypeArg) -> Self {
        match value {
            CropTypeArg::Rect => Self::Rect,
            CropTypeArg::Circle => Self::Circle,
            CropTypeArg::Ellipse => Self::Ellipse,
        }
    }
}

#[derive(Clone, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum ImagePdfPageSizeArg {
    #[default]
    Original,
    A4,
}

impl From<ImagePdfPageSizeArg> for ImagePdfPageSize {
    fn from(value: ImagePdfPageSizeArg) -> Self {
        match value {
            ImagePdfPageSizeArg::Original => Self::Original,
            ImagePdfPageSizeArg::A4 => Self::A4,
        }
    }
}

#[derive(Clone, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum Md2PdfPageSizeArg {
    #[default]
    A4,
    Letter,
}

impl From<Md2PdfPageSizeArg> for Md2PdfPageSize {
    fn from(value: Md2PdfPageSizeArg) -> Self {
        match value {
            Md2PdfPageSizeArg::A4 => Self::A4,
            Md2PdfPageSizeArg::Letter => Self::Letter,
        }
    }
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
