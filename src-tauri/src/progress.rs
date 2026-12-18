//! Tauri 进度事件与任务取消状态。

use dhlr_core::progress::PageProgress;

#[derive(serde::Serialize, Clone, Debug)]
pub struct ProgressPayload {
    pub stage: String,
    pub detail: String,
    pub progress: Option<f32>,
}

/// 前端调用取消时置位；执行中的任务在下一个循环检查点退出。
pub(crate) static CANCEL_FLAG: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicBool>> =
    std::sync::OnceLock::new();

pub(crate) fn progress_payload(prefix: &str, progress: &PageProgress) -> ProgressPayload {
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

fn started_payload(prefix: &str, total: u64) -> ProgressPayload {
    ProgressPayload {
        stage: prefix.into(),
        detail: format!("0/{total}"),
        progress: Some(0.0),
    }
}

fn counted_payload(value: &serde_json::Value) -> Option<PageProgress> {
    Some(PageProgress {
        completed_items: usize::try_from(value.get("completed_items")?.as_u64()?).ok()?,
        total_items: usize::try_from(value.get("total_items")?.as_u64()?).ok()?,
    })
}

fn total_of(value: &serde_json::Value, field: &str) -> u64 {
    value.get(field).and_then(serde_json::Value::as_u64).unwrap_or(0)
}

/// 把 `dhlr --json` 的一行 NDJSON 进度事件转换为前端使用的进度载荷。
pub(crate) fn payload_from_cli_event(line: &str) -> Option<ProgressPayload> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    if value.get("type")?.as_str()? != "progress" {
        return None;
    }

    let payload = match value.get("event")?.as_str()? {
        "render_started" => started_payload("正在渲染页面", total_of(&value, "total_pages")),
        "page_rendered" => progress_payload("正在渲染页面", &counted_payload(&value)?),
        "image_load_started" => started_payload("正在载入图片", total_of(&value, "total_images")),
        "image_loaded" => progress_payload("正在载入图片", &counted_payload(&value)?),
        "pdf_build_started" => started_payload("正在构建 PDF", total_of(&value, "total_pages")),
        "pdf_page_built" => progress_payload("正在构建 PDF", &counted_payload(&value)?),
        "pdf_write_started" => ProgressPayload {
            stage: "正在写入 PDF".into(),
            detail: "请稍候...".into(),
            progress: None,
        },
        "pdf_write_finished" => ProgressPayload {
            stage: "PDF 写入完成".into(),
            detail: "输出文件已生成".into(),
            progress: Some(1.0),
        },
        "page_write_started" => started_payload("正在写入 PNG 页面", total_of(&value, "total_pages")),
        "page_written" => progress_payload("正在写入 PNG 页面", &counted_payload(&value)?),
        "grid_compose_started" => {
            started_payload("正在拼接网格图", total_of(&value, "total_pages"))
        }
        "grid_composed" => progress_payload("正在拼接网格图", &counted_payload(&value)?),
        "grid_write_started" => ProgressPayload {
            stage: "正在写入图片".into(),
            detail: "请稍候...".into(),
            progress: None,
        },
        "grid_write_finished" => ProgressPayload {
            stage: "图片写入完成".into(),
            detail: "输出文件已生成".into(),
            progress: Some(1.0),
        },
        "convert_started" => started_payload("正在转换文档", total_of(&value, "total_inputs")),
        "input_converted" => progress_payload("正在转换文档", &counted_payload(&value)?),
        _ => return None,
    };
    Some(payload)
}
