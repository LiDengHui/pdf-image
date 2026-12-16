use std::sync::Mutex;
use tauri::Manager;

mod commands;
mod leave;
mod net_split;
mod preview;
pub(crate) mod progress;
mod schedule;

use commands::*;

mod dto;
pub(crate) use dto::*;

pub(crate) use leave::LeaveConfig;
pub(crate) use pdf_to_image::{
    Cli, Command, CropType, Image2PdfArgs, ImageArgs, ImagePdfPageSize, Mode, Pdf2ImageArgs,
    PdfArgs, ThreadCount,
};
pub(crate) use schedule::ScheduleConfig;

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
            md_text_to_html,
            html_text_to_md,
            docx_to_html,
            docx_to_md,
            md_text_to_docx,
            write_text_file,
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
            net_split::commands::net_split_adapters,
            net_split::commands::net_split_check,
            net_split::commands::net_split_apply,
            net_split::commands::net_split_status,
            net_split::commands::net_split_restore,
            net_split::commands::net_split_set_static_ip,
            net_split::commands::net_split_audit,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
