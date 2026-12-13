//! Tauri 进度事件与任务取消状态。

use pdf_to_image::progress::{PageProgress, ProgressEvent, ProgressSink};
use tauri::{AppHandle, Emitter};

#[derive(serde::Serialize, Clone, Debug)]
pub struct ProgressPayload {
    pub stage: String,
    pub detail: String,
    pub progress: Option<f32>,
}

pub(crate) struct TauriProgressSink {
    app: AppHandle,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl TauriProgressSink {
    pub(crate) fn new(app: AppHandle) -> Self {
        Self {
            app,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
}

/// 前端调用取消时置位；执行中的任务在下一个循环检查点退出。
pub(crate) static CANCEL_FLAG: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicBool>> =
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
