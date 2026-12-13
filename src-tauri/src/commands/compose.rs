//! PDF 页面编辑会话与合成保存命令。

use crate::progress::TauriProgressSink;
use crate::{
    ComposeSaveResult, FileSignatureDto, PanelSavePlan, PdfComposeItemPayload, PdfComposePayload,
    PdfComposeSavePayload, StageComposeFilePayload,
};
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
pub(crate) async fn pdf_compose(payload: PdfComposePayload) -> Result<(), String> {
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
pub(crate) async fn stage_compose_file(payload: StageComposeFilePayload) -> Result<String, String> {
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
pub(crate) async fn cleanup_compose_session(session: String) -> Result<(), String> {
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
pub(crate) async fn file_signature(path: String) -> Result<FileSignatureDto, String> {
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
pub(crate) async fn ensure_compose_doc(session: String, slot: String) -> Result<String, String> {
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
pub(crate) async fn pdf_compose_save(payload: PdfComposeSavePayload) -> Result<ComposeSaveResult, String> {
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

