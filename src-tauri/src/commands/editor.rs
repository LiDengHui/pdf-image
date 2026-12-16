//! Word/Markdown 双栏编辑器命令：文本级互转与文件读写。

use std::path::PathBuf;

#[tauri::command]
pub(crate) async fn md_text_to_html(markdown: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::md_word::markdown_to_html(&markdown, None).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn html_text_to_md(html: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::md_word::html_to_markdown(&html, None).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn docx_to_html(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::md_word::docx_to_html(&PathBuf::from(path), None).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn docx_to_md(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::md_word::docx_to_markdown(&PathBuf::from(path), None)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn md_text_to_docx(markdown: String, output: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let output = PathBuf::from(output);
        pdf_to_image::md_word::markdown_to_docx(&markdown, &output)?;
        Ok::<_, pdf_to_image::AppError>(output.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn write_text_file(path: String, content: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_to_image::md_word::write_text_file(&PathBuf::from(path), &content)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
