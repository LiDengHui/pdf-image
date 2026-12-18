//! 系统命令：拖拽、任务取消、文件选择框、作息时间表与假期配置。

use crate::progress::CANCEL_FLAG;
use crate::{LeaveConfig, ScheduleConfig, leave, schedule};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub(crate) async fn dnd_log(message: String, data: Option<serde_json::Value>) {
    eprintln!("[dhlr-dnd] {} {:?}", message, data);
}

#[tauri::command]
pub(crate) async fn start_drag(app: AppHandle) -> Result<(), String> {
    app.get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?
        .start_dragging()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn cancel_task() -> Result<(), String> {
    let flag =
        CANCEL_FLAG.get_or_init(|| std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    flag.store(true, std::sync::atomic::Ordering::Relaxed);
    crate::cli_process::kill_running();
    Ok(())
}

#[tauri::command]
pub(crate) async fn reset_cancel() -> Result<(), String> {
    let flag =
        CANCEL_FLAG.get_or_init(|| std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    flag.store(false, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub(crate) async fn add_path() -> Result<(), String> {
    run_cli_install("add-path").await
}

#[tauri::command]
pub(crate) async fn remove_path() -> Result<(), String> {
    run_cli_install("remove-path").await
}

async fn run_cli_install(action: &'static str) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::cli_process::run_cli(&[action.to_string()], None)
    })
    .await
    .map_err(|error| error.to_string())?
    .map(|_| ())
}

#[tauri::command]
pub(crate) async fn select_file(
    app: tauri::AppHandle,
    filter: String,
) -> Result<Option<String>, String> {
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
pub(crate) async fn select_files(
    app: tauri::AppHandle,
    filter: String,
) -> Result<Vec<String>, String> {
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
pub(crate) async fn select_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let path = app.dialog().file().blocking_pick_folder();
    Ok(path.map(|p| p.to_string()))
}

#[tauri::command]
pub(crate) async fn select_save_file(
    app: tauri::AppHandle,
    filter: String,
    default_name: String,
) -> Result<Option<String>, String> {
    let mut builder = app.dialog().file().set_file_name(&default_name);
    if filter == "pdf" {
        builder = builder.add_filter("PDF", &["pdf"]);
    } else if filter == "png" {
        builder = builder.add_filter("PNG", &["png"]);
    } else if filter == "docx" {
        builder = builder.add_filter("Word 文档", &["docx"]);
    } else if filter == "markdown" {
        builder = builder.add_filter("Markdown", &["md", "markdown"]);
    }
    let path = builder.blocking_save_file();
    Ok(path.map(|p| p.to_string()))
}

// ---------- 作息时间表（到点提醒） ----------

/// 读取当前作息时间表配置
#[tauri::command]
pub(crate) async fn schedule_load(
    state: tauri::State<'_, Mutex<schedule::ScheduleState>>,
) -> Result<ScheduleConfig, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(st.cfg.clone())
}

/// 保存作息时间表配置并落盘；校验失败则返回错误（前端不落盘）
#[tauri::command]
pub(crate) async fn schedule_save(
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
pub(crate) async fn schedule_test(app: AppHandle) -> Result<(), String> {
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
pub(crate) async fn leave_load(
    state: tauri::State<'_, Mutex<LeaveConfig>>,
) -> Result<LeaveConfig, String> {
    let cfg = state.lock().map_err(|e| e.to_string())?;
    Ok(cfg.clone())
}

/// 保存假期配置并落盘；校验失败则返回错误（前端不落盘）
#[tauri::command]
pub(crate) async fn leave_save(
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
pub(crate) async fn leave_parse_records(
    text: String,
    hours_per_day: f64,
) -> Result<Vec<leave::ParsedLeave>, String> {
    leave::parse_pasted(&text, hours_per_day)
}
