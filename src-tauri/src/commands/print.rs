//! PDF 打印与预览命令。

use crate::preview;
use crate::{PageSizeDto, PdfPrintPayload, PrintResultDto, RenderedPageDto};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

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
    for byte in path
        .iter()
        .chain(stamp.to_le_bytes().iter())
        .chain(size.to_le_bytes().iter())
    {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[tauri::command]
pub(crate) async fn pdf_print_page_sizes(input: String) -> Result<Vec<PageSizeDto>, String> {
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
pub(crate) async fn pdf_print_render_page(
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
            let (width, height) =
                pdf_to_image::render::read_image_size(&target).unwrap_or((width, 0));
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
pub(crate) async fn pdf_print_list_printers() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        pdf_to_image::print::list_printers().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn pdf_print(
    app: AppHandle,
    payload: PdfPrintPayload,
) -> Result<PrintResultDto, String> {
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
pub(crate) async fn pdf_print_clear_cache(app: AppHandle, input: String) -> Result<(), String> {
    let dir = print_cache_dir(&app, std::path::Path::new(&input))?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn preview_operation(
    app: AppHandle,
    payload: preview::PreviewPayload,
) -> Result<preview::PreviewResultDto, String> {
    let cache_root = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || preview::build_preview(&cache_root, payload))
        .await
        .map_err(|error| error.to_string())?
}
