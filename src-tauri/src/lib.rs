use pdf_to_image::progress::{PageProgress, ProgressEvent, ProgressSink};
use pdf_to_image::{
    Cli, Command, CropType, Image2PdfArgs, ImageArgs, ImagePdfPageSize, Mode, Pdf2ImageArgs,
    PdfArgs, ThreadCount,
};
use leave::LeaveConfig;
use schedule::ScheduleConfig;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

mod leave;
mod net_split;
mod preview;
mod schedule;

#[derive(serde::Serialize, Clone, Debug)]
pub struct ProgressPayload {
    pub stage: String,
    pub detail: String,
    pub progress: Option<f32>,
}

struct TauriProgressSink {
    app: AppHandle,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl TauriProgressSink {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
}

/// 前端调用取消时置位；执行中的任务在下一个循环检查点退出。
static CANCEL_FLAG: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicBool>> =
    std::sync::OnceLock::new();

impl ProgressSink for TauriProgressSink {
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::Relaxed)
            || CANCEL_FLAG
                .get()
                .map(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
                .unwrap_or(false)
    }

    fn on_event(&self, event: ProgressEvent) {
        let payload = match event {
            ProgressEvent::RenderStarted { total_pages } => ProgressPayload {
                stage: "正在渲染页面".into(),
                detail: format!("0/{total_pages}"),
                progress: Some(0.0),
            },
            ProgressEvent::PageRendered(progress) => {
                progress_payload("正在渲染页面", &progress)
            }
            ProgressEvent::ImageLoadStarted { total_images } => ProgressPayload {
                stage: "正在载入图片".into(),
                detail: format!("0/{total_images}"),
                progress: Some(0.0),
            },
            ProgressEvent::ImageLoaded(progress) => {
                progress_payload("正在载入图片", &progress)
            }
            ProgressEvent::PdfBuildStarted { total_pages } => ProgressPayload {
                stage: "正在构建 PDF".into(),
                detail: format!("0/{total_pages}"),
                progress: Some(0.0),
            },
            ProgressEvent::PdfPageBuilt(progress) => {
                progress_payload("正在构建 PDF", &progress)
            }
            ProgressEvent::PdfWriteStarted => ProgressPayload {
                stage: "正在写入 PDF".into(),
                detail: "请稍候...".into(),
                progress: None,
            },
            ProgressEvent::PdfWriteFinished => ProgressPayload {
                stage: "PDF 写入完成".into(),
                detail: "输出文件已生成".into(),
                progress: Some(1.0),
            },
            ProgressEvent::PageWriteStarted { total_pages } => ProgressPayload {
                stage: "正在写入 PNG 页面".into(),
                detail: format!("0/{total_pages}"),
                progress: Some(0.0),
            },
            ProgressEvent::PageWritten(progress) => {
                progress_payload("正在写入 PNG 页面", &progress)
            }
            ProgressEvent::GridComposeStarted { total_pages } => ProgressPayload {
                stage: "正在拼接网格图".into(),
                detail: format!("0/{total_pages}"),
                progress: Some(0.0),
            },
            ProgressEvent::GridComposed(progress) => {
                progress_payload("正在拼接网格图", &progress)
            }
            _ => ProgressPayload {
                stage: "正在处理".into(),
                detail: String::new(),
                progress: None,
            },
        };
        let _ = self.app.emit("progress", payload);
    }
}

fn progress_payload(prefix: &str, progress: &PageProgress) -> ProgressPayload {
    let fraction = if progress.total_items == 0 {
        0.0
    } else {
        progress.completed_items as f32 / progress.total_items as f32
    };
    ProgressPayload {
        stage: prefix.into(),
        detail: format!("{}/{}", progress.completed_items, progress.total_items),
        progress: Some(fraction.clamp(0.0, 1.0)),
    }
}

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
pub struct PdfPageRefPayload {
    pub doc: usize,
    pub page: u32,
}

#[derive(serde::Deserialize, Debug)]
pub struct PdfPrintPayload {
    pub input: String,
    pub pages: String,
    pub printer: Option<String>,
    pub copies: Option<u32>,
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
        value.parse::<usize>().map(ThreadCount::Fixed).unwrap_or(ThreadCount::Auto)
    }
}

#[tauri::command]
async fn pdf2image(app: AppHandle, payload: Pdf2ImagePayload) -> Result<(), String> {
    let args = Pdf2ImageArgs {
        input: PathBuf::from(payload.input),
        output: payload.output.map(PathBuf::from),
        mode: parse_mode(&payload.mode),
        columns: payload.columns,
        dpi: payload.dpi,
        threads: parse_thread_count(&payload.threads),
    };
    let sink = TauriProgressSink::new(app);
    pdf_to_image::run_with_progress(
        Cli {
            command: Command::P2I(args),
        },
        &sink,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn image2pdf(app: AppHandle, payload: Image2PdfPayload) -> Result<String, String> {
    let args = Image2PdfArgs {
        inputs: payload.inputs.into_iter().map(PathBuf::from).collect(),
        output: payload.output.map(PathBuf::from),
        dpi: payload.dpi,
        page_size: parse_page_size(&payload.page_size),
    };
    let output = pdf_to_image::image2pdf::resolve_output(&args).map_err(|e| e.to_string())?;
    let sink = TauriProgressSink::new(app);
    pdf_to_image::run_with_progress(
        Cli {
            command: Command::I2P(args),
        },
        &sink,
    )
    .map_err(|e| e.to_string())?;

    Ok(output.to_string_lossy().to_string())
}

/// 缓存目录：<app_cache_dir>/pdf-print/<文件指纹>/
fn print_cache_dir(app: &AppHandle, input: &std::path::Path) -> Result<PathBuf, String> {
    let meta = std::fs::metadata(input).map_err(|e| format!("读取文件信息失败: {e}"))?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let fingerprint = format!(
        "{:x}",
        fnv1a(input.to_string_lossy().as_bytes(), stamp as u64, meta.len())
    );
    app.path()
        .app_cache_dir()
        .map_err(|e| e.to_string())
        .map(|dir| dir.join("pdf-print").join(fingerprint))
}

fn fnv1a(path: &[u8], stamp: u64, size: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in path.iter().chain(stamp.to_le_bytes().iter()).chain(size.to_le_bytes().iter()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[tauri::command]
async fn word2pdf(app: AppHandle, payload: Word2PdfPayload) -> Result<Word2PdfResultDto, String> {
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
        let inputs = payload.inputs.into_iter().map(PathBuf::from).collect::<Vec<_>>();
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
async fn pdf_compose(payload: PdfComposePayload) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if payload.output.trim().is_empty() {
            return Err("请选择输出文件".to_string());
        }
        let order = payload
            .order
            .into_iter()
            .map(|item| match item {
                PdfComposeItemPayload::Pdf { doc, page } => {
                    pdf_to_image::print::ComposeItem::Pdf(
                        pdf_to_image::print::PageRef { doc, page },
                    )
                }
                PdfComposeItemPayload::Image { path } => {
                    pdf_to_image::print::ComposeItem::Image(PathBuf::from(path))
                }
            })
            .collect::<Vec<_>>();
        pdf_to_image::print::compose_items(
            std::path::Path::new(&payload.primary),
            &payload
                .extra
                .iter()
                .map(PathBuf::from)
                .collect::<Vec<_>>(),
            &order,
            std::path::Path::new(&payload.output),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(serde::Deserialize, Debug)]
pub struct PanelSavePlan {
    pub source_path: String,
    pub items: Vec<PdfComposeItemPayload>,
    pub output: Option<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct PdfComposeSavePayload {
    pub left: Option<PanelSavePlan>,
    pub right: Option<PanelSavePlan>,
    pub left_source: String,
    pub right_source: String,
    #[serde(default)]
    pub backup: bool,
}

#[derive(serde::Serialize, Debug)]
pub struct ComposeSaveResult {
    pub written: Vec<String>,
    #[serde(default)]
    pub backups: Vec<String>,
}

fn compose_session_component(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "default".to_string()
    } else {
        trimmed.to_string()
    }
}

fn compose_session_dir(session: &str) -> PathBuf {
    std::env::temp_dir()
        .join("dhlr-compose")
        .join(compose_session_component(session))
}

#[derive(serde::Deserialize, Debug)]
pub struct StageComposeFilePayload {
    pub source: String,
    pub session: String,
    pub slot: String,
}

#[tauri::command]
async fn stage_compose_file(payload: StageComposeFilePayload) -> Result<String, String> {
    eprintln!(
        "[dhlr-compose] stage source={} session={} slot={}",
        payload.source, payload.session, payload.slot
    );
    tauri::async_runtime::spawn_blocking(move || {
        let source = PathBuf::from(&payload.source);
        if !source.is_file() {
            return Err(format!("源文件不存在：{}", payload.source));
        }
        let dir = compose_session_dir(&payload.session);
        std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        let extension = source
            .extension()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("pdf");
        let target = dir.join(format!(
            "{}.{}",
            compose_session_component(&payload.slot),
            compose_session_component(extension),
        ));
        std::fs::copy(&source, &target).map_err(|error| error.to_string())?;
        Ok(target.to_string_lossy().to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn cleanup_compose_session(session: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = compose_session_dir(&session);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|error| error.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(serde::Serialize, Debug)]
pub struct FileSignatureDto {
    pub mtime: i64,
    pub size: u64,
}

#[tauri::command]
async fn file_signature(path: String) -> Result<FileSignatureDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Ok(FileSignatureDto {
            mtime,
            size: meta.len(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn ensure_compose_doc(session: String, slot: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = compose_session_dir(&session);
        std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        let target = dir.join(format!("{}.pdf", compose_session_component(&slot)));
        if !target.exists() {
            pdf_to_image::print::create_blank_pdf(&target)
                .map_err(|error| error.to_string())?;
        }
        Ok(target.to_string_lossy().to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn pdf_compose_save(payload: PdfComposeSavePayload) -> Result<ComposeSaveResult, String> {
    eprintln!(
        "[dhlr-compose] save called: left={:?} right={:?} backup={}",
        payload.left.as_ref().map(|p| (&p.source_path, p.output.clone())),
        payload.right.as_ref().map(|p| (&p.source_path, p.output.clone())),
        payload.backup
    );
    tauri::async_runtime::spawn_blocking(move || {
        use pdf_to_image::print::{ComposeItem, PageRef, compose_items, remap_compose_items};

        fn to_items(target: usize, raw: &[PdfComposeItemPayload]) -> Vec<ComposeItem> {
            let items = raw
                .iter()
                .map(|item| match item {
                    PdfComposeItemPayload::Pdf { doc, page } => {
                        ComposeItem::Pdf(PageRef { doc: *doc, page: *page })
                    }
                    PdfComposeItemPayload::Image { path } => {
                        ComposeItem::Image(PathBuf::from(path))
                    }
                })
                .collect::<Vec<_>>();
            remap_compose_items(target, &items)
        }

        let plans: Vec<(usize, &PanelSavePlan)> = [
            payload.left.as_ref().map(|p| (0usize, p)),
            payload.right.as_ref().map(|p| (1usize, p)),
        ]
        .into_iter()
        .flatten()
        .collect();

        if plans.is_empty() {
            return Err("没有需要保存的更改".to_string());
        }

        // 先全部写到临时文件；任何一个失败都不触碰原文件。
        let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (target, plan) in &plans {
            let source = PathBuf::from(&plan.source_path);
            let other = if *target == 0 {
                payload.right_source.clone()
            } else {
                payload.left_source.clone()
            };
            let items = to_items(*target, &plan.items);
            let final_path = plan
                .output
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| source.clone());
            let tmp = final_path.with_extension(format!(
                "tmp-{}.pdf",
                std::process::id()
            ));
            compose_items(
                &source,
                &[PathBuf::from(other)],
                &items,
                &tmp,
            )
            .map_err(|error| error.to_string())?;
            staged.push((tmp, final_path));
        }

        // 全部生成成功后统一替换，避免一侧成功一侧失败。
        // 覆盖前先备份原文件，让不可逆操作可恢复。
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let mut backups = Vec::new();
        if payload.backup {
            for (_, final_path) in &staged {
                match pdf_to_image::print::backup_existing(final_path, &stamp) {
                    Ok(Some(path)) => {
                        backups.push(path.to_string_lossy().to_string());
                    }
                    Ok(None) => {}
                    Err(error) => return Err(format!("备份失败：{error}")),
                }
            }
        }
        let mut written = Vec::new();
        for (tmp, final_path) in &staged {
            std::fs::rename(tmp, final_path).map_err(|error| error.to_string())?;
            written.push(final_path.to_string_lossy().to_string());
        }
        Ok(ComposeSaveResult { written, backups })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn dnd_log(message: String, data: Option<serde_json::Value>) {
    eprintln!("[dhlr-dnd] {} {:?}", message, data);
}

#[tauri::command]
async fn start_drag(app: AppHandle) -> Result<(), String> {
    app.get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?
        .start_dragging()
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cancel_task() -> Result<(), String> {
    let flag = CANCEL_FLAG.get_or_init(|| {
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
    });
    flag.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn reset_cancel() -> Result<(), String> {
    let flag = CANCEL_FLAG.get_or_init(|| {
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
    });
    flag.store(false, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn pdf_print_page_sizes(input: String) -> Result<Vec<PageSizeDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::print::page_sizes(std::path::Path::new(&input))
            .map(|sizes| {
                sizes
                    .into_iter()
                    .map(|size| PageSizeDto {
                        width: size.width,
                        height: size.height,
                        rotation: size.rotation,
                    })
                    .collect()
            })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_print_render_page(
    app: AppHandle,
    input: String,
    page: u32,
    width: u32,
    quality: String,
) -> Result<RenderedPageDto, String> {
    let cache_root = print_cache_dir(&app, std::path::Path::new(&input))?;
    let jpeg = quality.eq_ignore_ascii_case("thumb");
    let width = width.clamp(80, 2400);
    let extension = if jpeg { "jpg" } else { "png" };
    let target = cache_root.join(format!("p{page:05}-w{width}.{extension}"));

    tauri::async_runtime::spawn_blocking(move || {
        if target.is_file() {
            // 缓存命中：复用渲染时写入的尺寸信息，必要时读图回退。
            let (width, height) = pdf_to_image::render::read_image_size(&target)
                .unwrap_or((width, 0));
            return Ok(RenderedPageDto {
                path: target.to_string_lossy().to_string(),
                width,
                height,
                cached: true,
            });
        }
        let index = page.saturating_sub(1) as usize;
        let (rendered_width, rendered_height) = pdf_to_image::render::render_page_png(
            std::path::Path::new(&input),
            index,
            width,
            &target,
            jpeg,
        )
        .map_err(|e| e.to_string())?;
        Ok(RenderedPageDto {
            path: target.to_string_lossy().to_string(),
            width: rendered_width,
            height: rendered_height,
            cached: false,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_print_list_printers() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        pdf_to_image::print::list_printers().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_print(app: AppHandle, payload: PdfPrintPayload) -> Result<PrintResultDto, String> {
    let input = PathBuf::from(payload.input);
    let printer = payload.printer.filter(|value| !value.trim().is_empty());
    let copies = payload.copies.unwrap_or(1).max(1);
    let cache_root = print_cache_dir(&app, &input)?;

    tauri::async_runtime::spawn_blocking(move || {
        let page_count = pdf_to_image::render::page_count(&input).map_err(|e| e.to_string())?;
        let pages = pdf_to_image::print::parse_page_ranges(&payload.pages, page_count)
            .map_err(|e| e.to_string())?;
        if pages.is_empty() {
            return Err("请至少选择一页".to_string());
        }

        let job = cache_root.join("print-job.pdf");
        pdf_to_image::print::extract_pages(&input, &pages, &job).map_err(|e| e.to_string())?;

        let plan = pdf_to_image::print::print_plan(&job, printer.as_deref(), copies);
        pdf_to_image::print::run_print(&plan).map_err(|e| e.to_string())?;

        Ok(PrintResultDto {
            printed_pages: pages.len(),
            printer: printer.clone(),
            silent: plan.silent,
            hint: if plan.silent {
                None
            } else {
                Some("系统默认打印窗口已打开，请在窗口中确认并打印。".into())
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_print_clear_cache(app: AppHandle, input: String) -> Result<(), String> {
    let dir = print_cache_dir(&app, std::path::Path::new(&input))?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn preview_operation(
    app: AppHandle,
    payload: preview::PreviewPayload,
) -> Result<preview::PreviewResultDto, String> {
    let cache_root = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        preview::build_preview(&cache_root, payload)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn pdf_merge(payload: PdfMergePayload) -> Result<(), String> {    let args = PdfArgs {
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
}

#[tauri::command]
async fn pdf_split(payload: PdfSplitPayload) -> Result<(), String> {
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
}

#[tauri::command]
async fn image_merge(payload: ImageMergePayload) -> Result<(), String> {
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
}

#[tauri::command]
async fn image_crop(payload: ImageCropPayload) -> Result<(), String> {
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
}

#[tauri::command]
async fn md2docx(payload: Md2DocxPayload) -> Result<(), String> {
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
}

#[tauri::command]
async fn md2pdf(payload: Md2PdfPayload) -> Result<String, String> {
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
    pdf_to_image::run_with_progress(
        Cli {
            command: Command::Md2Pdf(args),
        },
        &pdf_to_image::progress::NoopProgressSink,
    )
    .map_err(|e| e.to_string())?;

    Ok(output.to_string_lossy().to_string())
}

fn parse_md2pdf_page_size(page_size: Option<&str>) -> pdf_to_image::Md2PdfPageSize {
    match page_size {
        Some(value) if value.eq_ignore_ascii_case("letter") => pdf_to_image::Md2PdfPageSize::Letter,
        _ => pdf_to_image::Md2PdfPageSize::A4,
    }
}

#[tauri::command]
async fn add_path() -> Result<(), String> {
    pdf_to_image::run_with_progress(
        Cli {
            command: Command::AddPath(pdf_to_image::AddPathArgs::default()),
        },
        &pdf_to_image::progress::NoopProgressSink,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn select_file(app: tauri::AppHandle, filter: String) -> Result<Option<String>, String> {
    let mut builder = app.dialog().file();
    if filter == "pdf" {
        builder = builder.add_filter("PDF", &["pdf"]);
    } else if filter == "images" {
        builder = builder.add_filter("Images", &["png", "jpg", "jpeg"]);
    } else if filter == "markdown" {
        builder = builder.add_filter("Markdown", &["md", "markdown"]);
    }
    let path = builder.blocking_pick_file();
    Ok(path.map(|p| p.to_string()))
}

#[tauri::command]
async fn select_files(app: tauri::AppHandle, filter: String) -> Result<Vec<String>, String> {
    let mut builder = app.dialog().file();
    if filter == "pdf" {
        builder = builder.add_filter("PDF", &["pdf"]);
    } else if filter == "images" {
        builder = builder.add_filter("Images", &["png", "jpg", "jpeg"]);
    } else if filter == "markdown" {
        builder = builder.add_filter("Markdown", &["md", "markdown"]);
    } else if filter == "docx" {
        builder = builder.add_filter("Word 文档", &["docx"]);
    } else if filter == "all" {
        builder = builder.add_filter(
            "支持的文档",
            &["pdf", "docx", "md", "markdown", "txt", "png", "jpg", "jpeg"],
        );
    } else if filter == "md2pdf" {
        builder = builder.add_filter(
            "支持的文档",
            &["md", "markdown", "txt", "docx", "png", "jpg", "jpeg"],
        );
    }
    let paths = builder.blocking_pick_files();
    Ok(paths.into_iter().flatten().map(|p| p.to_string()).collect())
}

#[tauri::command]
async fn select_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let path = app.dialog().file().blocking_pick_folder();
    Ok(path.map(|p| p.to_string()))
}

#[tauri::command]
async fn select_save_file(app: tauri::AppHandle, filter: String, default_name: String) -> Result<Option<String>, String> {
    let mut builder = app.dialog().file().set_file_name(&default_name);
    if filter == "pdf" {
        builder = builder.add_filter("PDF", &["pdf"]);
    } else if filter == "png" {
        builder = builder.add_filter("PNG", &["png"]);
    } else if filter == "docx" {
        builder = builder.add_filter("Word 文档", &["docx"]);
    }
    let path = builder.blocking_save_file();
    Ok(path.map(|p| p.to_string()))
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub ports: Vec<u16>,
}

/// 构造一个不弹控制台窗口的子进程命令（Windows GUI 程序调用
/// netstat/tasklist/taskkill 等控制台程序时避免终端窗口闪现）
#[cfg(windows)]
fn background_command(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// 中文 Windows 的控制台输出是 GBK 编码，统一按 GBK 解码避免乱码
#[cfg(windows)]
fn decode_console_output(bytes: &[u8]) -> String {
    let (text, _, _) = encoding_rs::GBK.decode(bytes);
    text.into_owned()
}

/// tasklist /fo csv /nh 输出形如 "name.exe","1234","Console","1","12,345 K"
#[cfg(windows)]
fn tasklist_map() -> Result<std::collections::HashMap<u32, String>, String> {
    let output = background_command("tasklist")
        .args(["/fo", "csv", "/nh"])
        .output()
        .map_err(|e| format!("运行 tasklist 失败: {e}"))?;
    let text = decode_console_output(&output.stdout);
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, "\",\"");
        let name = parts.next().unwrap_or("").trim_matches('"').to_string();
        let pid_str = parts.next().unwrap_or("").trim_matches('"');
        if let Ok(pid) = pid_str.parse::<u32>() {
            map.insert(pid, name);
        }
    }
    Ok(map)
}

#[cfg(windows)]
fn query_by_port(ports: &[u16]) -> Result<Vec<ProcessInfo>, String> {
    let output = background_command("netstat")
        .args(["-ano"])
        .output()
        .map_err(|e| format!("运行 netstat 失败: {e}"))?;
    let text = decode_console_output(&output.stdout);
    let mut pid_ports: std::collections::HashMap<u32, Vec<u16>> = std::collections::HashMap::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 || (cols[0] != "TCP" && cols[0] != "UDP") {
            continue;
        }
        let Ok(pid) = cols[cols.len() - 1].parse::<u32>() else {
            continue;
        };
        if let Some((_, p)) = cols[1].rsplit_once(':') {
            if let Ok(port) = p.parse::<u16>() {
                if ports.contains(&port) && !pid_ports.get(&pid).is_some_and(|v| v.contains(&port)) {
                    pid_ports.entry(pid).or_default().push(port);
                }
            }
        }
    }
    let names = tasklist_map()?;
    let mut list: Vec<ProcessInfo> = pid_ports
        .into_iter()
        .map(|(pid, ports)| ProcessInfo {
            pid,
            name: names.get(&pid).cloned().unwrap_or_else(|| "未知进程".into()),
            ports,
        })
        .collect();
    list.sort_by_key(|p| p.pid);
    Ok(list)
}

#[cfg(windows)]
fn query_by_name(keywords: &[String]) -> Result<Vec<ProcessInfo>, String> {
    let keywords: Vec<String> = keywords.iter().map(|k| k.to_lowercase()).collect();
    let mut list: Vec<ProcessInfo> = tasklist_map()?
        .into_iter()
        .filter(|(_, name)| {
            let n = name.to_lowercase();
            keywords.iter().any(|q| n.contains(q))
        })
        .map(|(pid, name)| ProcessInfo {
            pid,
            name,
            ports: vec![],
        })
        .collect();
    list.sort_by_key(|p| p.pid);
    Ok(list)
}

#[tauri::command]
async fn query_processes(query: String, #[allow(unused_variables)] by: String) -> Result<Vec<ProcessInfo>, String> {
    // 支持多个值，用英文或中文逗号隔开
    let values: Vec<String> = query
        .split([',', '，'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if values.is_empty() {
        return Err("请输入端口号或程序名称".into());
    }
    #[cfg(windows)]
    {
        if by == "port" {
            let mut ports: Vec<u16> = Vec::with_capacity(values.len());
            for v in &values {
                let port: u16 = v
                    .parse()
                    .map_err(|_| format!("端口号必须是 1-65535 的数字: {v}"))?;
                if !ports.contains(&port) {
                    ports.push(port);
                }
            }
            query_by_port(&ports)
        } else {
            query_by_name(&values)
        }
    }
    #[cfg(not(windows))]
    {
        Err("进程查询目前仅支持 Windows".into())
    }
}

#[tauri::command]
async fn kill_processes(pids: Vec<u32>) -> Result<String, String> {
    if pids.is_empty() {
        return Err("未选择任何进程".into());
    }
    #[cfg(not(windows))]
    {
        Err("进程结束目前仅支持 Windows".into())
    }
    #[cfg(windows)]
    {
        let mut ok_count = 0usize;
        let mut failed: Vec<String> = vec![];
        for pid in &pids {
            let result = background_command("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .output();
            match result {
                Ok(o) if o.status.success() => ok_count += 1,
                Ok(o) => {
                    let detail = decode_console_output(&o.stderr);
                    let detail = detail.trim();
                    let detail = if detail.is_empty() {
                        decode_console_output(&o.stdout).trim().to_string()
                    } else {
                        detail.to_string()
                    };
                    failed.push(format!(
                        "PID {pid}: {}",
                        detail.chars().take(60).collect::<String>()
                    ));
                }
                Err(e) => failed.push(format!("PID {pid}: {e}")),
            }
        }
        if failed.is_empty() {
            Ok(format!("已成功结束 {ok_count} 个进程"))
        } else {
            Ok(format!(
                "已结束 {ok_count} 个进程，{} 个失败（{}）",
                failed.len(),
                failed.join("；")
            ))
        }
    }
}

// ---------- 作息时间表（到点提醒） ----------

/// 读取当前作息时间表配置
#[tauri::command]
async fn schedule_load(state: tauri::State<'_, Mutex<schedule::ScheduleState>>) -> Result<ScheduleConfig, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(st.cfg.clone())
}

/// 保存作息时间表配置并落盘；校验失败则返回错误（前端不落盘）
#[tauri::command]
async fn schedule_save(
    app: AppHandle,
    state: tauri::State<'_, Mutex<schedule::ScheduleState>>,
    cfg: ScheduleConfig,
) -> Result<(), String> {
    schedule::validate_config(&cfg)?;
    {
        let mut st = state.lock().map_err(|e| e.to_string())?;
        st.cfg = cfg.clone();
    }
    schedule::save_to_disk(&app, &cfg);
    Ok(())
}

/// 立即发送一条测试提醒，用于验证系统通知与应用内通知是否可用
#[tauri::command]
async fn schedule_test(app: AppHandle) -> Result<(), String> {
    let now = chrono::Local::now();
    schedule::fire_reminder(
        &app,
        &schedule::ScheduleItem {
            time: now.format("%H:%M").to_string(),
            label: "测试提醒：通知通道可用".into(),
            enabled: true,
        },
    );
    Ok(())
}

// ---------- 假期请假（额度 + 请假记录） ----------

/// 读取假期配置（额度与请假记录）
#[tauri::command]
async fn leave_load(state: tauri::State<'_, Mutex<LeaveConfig>>) -> Result<LeaveConfig, String> {
    let cfg = state.lock().map_err(|e| e.to_string())?;
    Ok(cfg.clone())
}

/// 保存假期配置并落盘；校验失败则返回错误（前端不落盘）
#[tauri::command]
async fn leave_save(
    app: AppHandle,
    state: tauri::State<'_, Mutex<LeaveConfig>>,
    cfg: LeaveConfig,
) -> Result<(), String> {
    leave::validate_config(&cfg)?;
    {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        *guard = cfg.clone();
    }
    leave::save_to_disk(&app, &cfg);
    Ok(())
}

/// 解析粘贴的请假文本，返回待确认的记录列表（不落盘，由前端确认后再保存）
#[tauri::command]
async fn leave_parse_records(
    text: String,
    hours_per_day: f64,
) -> Result<Vec<leave::ParsedLeave>, String> {
    leave::parse_pasted(&text, hours_per_day)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // 第二次启动时，直接把已有实例的主窗口显示并聚焦，
            // 避免同时跑多个 dhlr-tauri.exe 导致 WebView2 数据目录冲突。
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .on_page_load(|_window, payload| {
            eprintln!("[dhlr] page loaded: {:?}", payload.event());
        })
        .setup(|app| {
            // 诊断：Rust 侧也监听窗口拖放，确认 Tauri 是否真的产生事件
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(|event| {
                    if let tauri::WindowEvent::DragDrop(drop_event) = event {
                        eprintln!("[dhlr-rust-drop] {:?}", drop_event);
                    }
                });
            }
            let cfg = schedule::load_from_disk(app.handle());
            app.manage(Mutex::new(schedule::ScheduleState::with_config(cfg)));
            schedule::spawn(app.handle().clone());
            let leave_cfg = leave::load_from_disk(app.handle());
            app.manage(Mutex::new(leave_cfg));
            app.manage(Mutex::new(net_split::load_state(app.handle())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pdf2image,
            image2pdf,
            pdf_merge,
            pdf_split,
            word2pdf,
            cancel_task,
            reset_cancel,
            start_drag,
            dnd_log,
            pdf_compose,
            pdf_compose_save,
            preview_operation,
            stage_compose_file,
            cleanup_compose_session,
            file_signature,
            ensure_compose_doc,
            pdf_print_page_sizes,
            pdf_print_render_page,
            pdf_print_list_printers,
            pdf_print,
            pdf_print_clear_cache,
            image_merge,
            image_crop,
            md2docx,
            md2pdf,
            add_path,
            select_file,
            select_files,
            select_folder,
            select_save_file,
            query_processes,
            kill_processes,
            schedule_load,
            schedule_save,
            schedule_test,
            leave_load,
            leave_save,
            leave_parse_records,
            net_split::net_split_adapters,
            net_split::net_split_check,
            net_split::net_split_apply,
            net_split::net_split_status,
            net_split::net_split_restore,
            net_split::net_split_set_static_ip,
            net_split::net_split_audit,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
