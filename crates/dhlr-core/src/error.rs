use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("input PDF not found: {0}")]
    InputNotFound(PathBuf),
    #[error("input path is not a file: {0}")]
    InputNotAFile(PathBuf),
    #[error("could not derive a file stem from input path: {0}")]
    InvalidInputStem(PathBuf),
    #[error("output path must be a directory: {0}")]
    OutputPathNotDirectory(PathBuf),
    #[error("dpi must be greater than 0, got {0}")]
    InvalidDpi(f64),
    #[error("grid columns must be at least 1")]
    InvalidColumns,
    #[error("image2pdf inputs must be either one directory or one or more image files")]
    InvalidImage2PdfInputs,
    #[error("image2pdf requires at least one input")]
    MissingImage2PdfInputs,
    #[error("unsupported image input: {0}")]
    UnsupportedImageInput(PathBuf),
    #[error("no supported image files found in directory: {0}")]
    NoSupportedImagesFound(PathBuf),
    #[error("image2pdf output must end with .pdf: {0}")]
    InvalidImage2PdfOutput(PathBuf),
    #[error("could not determine executable directory for installation")]
    ExecutableDirectoryNotFound,
    #[error("failed to update PATH: {0}")]
    PathUpdate(String),
    #[error("PATH entry already exists and points elsewhere: {0}")]
    PathConflict(PathBuf),
    #[error("PATH installation is not supported on this platform")]
    PathUnsupportedPlatform,
    #[error("image command requires one input file for crop mode")]
    InvalidImageCropInputCount,
    #[error("image command requires at least one input file for merge mode")]
    InvalidImageMergeInputCount,
    #[error("image command requires either --merge or --crop")]
    InvalidImageOperation,
    #[error("--type, --x, --y, --w, and --h are only supported with --crop")]
    ImageCropArgsOnlyWithCrop,
    #[error("image merge inputs must be either one directory or one or more image files")]
    InvalidImageMergeInputs,
    #[error("unsupported image input: {0}")]
    UnsupportedImageCommandInput(PathBuf),
    #[error("no supported image files found in directory: {0}")]
    NoSupportedImageCommandInputs(PathBuf),
    #[error("image output must end with .png, .jpg, or .jpeg: {0}")]
    InvalidImageOutput(PathBuf),
    #[error("crop mode requires --type, --x, --y, --w, and --h")]
    MissingCropArguments,
    #[error("crop width and height must be greater than 0")]
    InvalidCropSize,
    #[error("crop rectangle is outside the image bounds")]
    CropOutOfBounds,
    #[error("image dimensions overflow during merge")]
    MergedImageTooLarge,
    #[error("invalid RGBA buffer for {width}x{height} image")]
    InvalidImageBuffer { width: u32, height: u32 },
    #[error("pdf command requires one input file for split mode")]
    InvalidPdfSplitInputCount,
    #[error("pdf command requires at least one input file for merge mode")]
    InvalidPdfMergeInputCount,
    #[error("unsupported PDF input: {0}")]
    UnsupportedPdfInput(PathBuf),
    #[error("Pdfium could not parse this PDF even after normalization: {0}")]
    UnsupportedPdfRenderFormat(PathBuf),
    #[error("pdf merge output must end with .pdf: {0}")]
    InvalidPdfMergeOutput(PathBuf),
    #[error("split page markers must be >= 1")]
    InvalidSplitPageMarker,
    #[error("invalid split page marker: {0}")]
    InvalidSplitPageMarkerFormat(String),
    #[error("PDF contains no pages")]
    EmptyDocument,
    #[error("could not find a compatible Pdfium runtime library; looked in: {attempted:?}")]
    PdfiumLibraryNotFound { attempted: Vec<PathBuf> },
    #[error(
        "grid output would be too large ({width}x{height}px, {pixels} pixels); lower --dpi or reduce page count"
    )]
    GridTooLarge {
        width: u32,
        height: u32,
        pixels: u64,
    },
    #[error(
        "pandoc not found; install pandoc, set the PANDOC environment variable, pass --pandoc <path>, or place pandoc in a tools/pandoc/ directory next to the dhlr executable; looked in: {attempted:?}"
    )]
    PandocNotFound { attempted: Vec<PathBuf> },
    #[error("pandoc failed: {0}")]
    PandocFailed(String),
    #[error("input markdown file not found: {0}")]
    MarkdownInputNotFound(PathBuf),
    #[error(
        "no headless Chromium-based browser found; install Edge, Chrome, or Chromium, set the DHLR_BROWSER environment variable, or pass --browser <path>; looked in: {attempted:?}"
    )]
    BrowserNotFound { attempted: Vec<PathBuf> },
    #[error("unsupported md2pdf input: {0}")]
    UnsupportedMd2PdfInput(PathBuf),
    #[error(
        "md2pdf inputs must be either one directory or one or more markdown, docx, or image files"
    )]
    InvalidMd2PdfInputs,
    #[error("md2pdf margin must not be negative, got {0}")]
    InvalidMd2PdfMargin(f32),
    #[error("md2pdf output must end with .pdf: {0}")]
    InvalidMd2PdfOutput(PathBuf),
    #[error("no supported input files found in directory: {0}")]
    NoSupportedMd2PdfInputs(PathBuf),
    #[error("could not build the intermediate HTML: {0}")]
    HtmlBuildFailed(String),
    #[error("could not convert the intermediate HTML to PDF: {0}")]
    HtmlToPdfFailed(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    PdfiumAuto(#[from] pdfium_auto::PdfiumAutoError),
    #[error(transparent)]
    Pdfium(#[from] pdfium_render::prelude::PdfiumError),
    #[error(transparent)]
    ThreadPoolBuild(#[from] rayon::ThreadPoolBuildError),
    #[error("failed to build PDF: {0}")]
    PrintPdf(String),
    #[error("操作已取消")]
    Cancelled,
    #[error(transparent)]
    Lopdf(#[from] lopdf::Error),
}

pub type Result<T> = std::result::Result<T, AppError>;
