//! Tauri 命令的序列化 DTO。

#[derive(serde::Deserialize, Debug)]
pub struct Pdf2ImagePayload {
    pub input: String,
    pub output: Option<String>,
    pub mode: String,
    pub columns: usize,
    pub dpi: f64,
    pub threads: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct Image2PdfPayload {
    pub inputs: Vec<String>,
    pub output: Option<String>,
    pub dpi: f32,
    pub page_size: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct PdfMergePayload {
    pub inputs: Vec<String>,
    pub output: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct PdfSplitPayload {
    pub input: String,
    pub output: String,
    pub pages: Option<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct Word2PdfPayload {
    pub inputs: Vec<String>,
    pub skip_existing: Option<bool>,
    pub page_size: Option<String>,
    pub margin: Option<f32>,
}

#[derive(serde::Serialize, Debug)]
pub struct Word2PdfResultDto {
    pub converted: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct PdfComposePayload {
    pub primary: String,
    pub extra: Vec<String>,
    pub order: Vec<PdfComposeItemPayload>,
    pub output: String,
}

#[derive(serde::Deserialize, Debug)]
#[serde(tag = "kind")]
pub enum PdfComposeItemPayload {
    #[serde(rename = "pdf")]
    Pdf { doc: usize, page: u32 },
    #[serde(rename = "image")]
    Image { path: String },
}

#[derive(serde::Deserialize, Debug)]
pub struct PdfPrintPayload {
    pub input: String,
    pub pages: String,
    pub printer: Option<String>,
    pub copies: Option<u32>,
    #[serde(default)]
    pub rules: Vec<dhlr_core::print_layout::PageRule>,
    #[serde(default)]
    pub default_rule: Option<dhlr_core::print_layout::PageRule>,
}

#[derive(serde::Serialize, Debug)]
pub struct PageSizeDto {
    pub width: f32,
    pub height: f32,
    pub rotation: i64,
}

#[derive(serde::Serialize, Debug)]
pub struct RenderedPageDto {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub cached: bool,
}

#[derive(serde::Serialize, Debug)]
pub struct PrintResultDto {
    pub printed_pages: usize,
    pub printer: Option<String>,
    pub silent: bool,
    pub hint: Option<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct ImageMergePayload {
    pub inputs: Vec<String>,
    pub output: String,
}

#[derive(serde::Deserialize, Debug)]
pub struct Md2DocxPayload {
    pub input: String,
    pub output: Option<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct Md2PdfPayload {
    pub inputs: Vec<String>,
    pub output: Option<String>,
    pub page_size: Option<String>,
    pub margin: Option<f32>,
}

#[derive(serde::Deserialize, Debug)]
pub struct ImageCropPayload {
    pub input: String,
    pub output: String,
    pub crop_type: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
