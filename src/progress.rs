use std::sync::Mutex;
use std::time::Duration;

use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageProgress {
    pub completed_items: usize,
    pub total_items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgressEvent {
    RenderStarted { total_pages: usize },
    PageRendered(PageProgress),
    RenderFinished,
    ImageLoadStarted { total_images: usize },
    ImageLoaded(PageProgress),
    ImageLoadFinished,
    PdfBuildStarted { total_pages: usize },
    PdfPageBuilt(PageProgress),
    PdfBuildFinished,
    PdfWriteStarted,
    PdfWriteFinished,
    PageWriteStarted { total_pages: usize },
    PageWritten(PageProgress),
    PageWriteFinished,
    GridComposeStarted { total_pages: usize },
    GridComposed(PageProgress),
    GridComposeFinished,
    GridWriteStarted,
    GridWriteFinished,
    ConvertStarted { total_inputs: usize },
    InputConverted(PageProgress),
    ConvertFinished,
}

pub trait ProgressSink: Send + Sync {
    fn on_event(&self, _event: ProgressEvent) {}

    /// 是否已请求取消；默认永不取消，可取消的 sink 覆写它。
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// 循环内统一调用：可取消的 sink 返回错误，其余为空操作。
pub fn check_cancelled(sink: &dyn ProgressSink) -> crate::Result<()> {
    if sink.is_cancelled() {
        Err(crate::AppError::Cancelled)
    } else {
        Ok(())
    }
}

#[derive(Default)]
pub struct NoopProgressSink;

impl ProgressSink for NoopProgressSink {}

pub struct TerminalProgressSink {
    progress_bar: Mutex<Option<ProgressBar>>,
}

impl TerminalProgressSink {
    pub fn new() -> Self {
        Self {
            progress_bar: Mutex::new(None),
        }
    }

    fn progress_bar_style() -> ProgressStyle {
        ProgressStyle::with_template("{spinner:.green} {msg} [{bar:40.cyan/blue}] {pos}/{len}")
            .expect("progress template is valid")
            .progress_chars("=> ")
    }

    fn spinner_style() -> ProgressStyle {
        ProgressStyle::with_template("{spinner:.green} {msg}").expect("spinner template is valid")
    }

    fn start_progress_bar(&self, message: &str, total_items: usize) {
        let progress_bar =
            ProgressBar::with_draw_target(Some(total_items as u64), ProgressDrawTarget::stderr());
        progress_bar.set_style(Self::progress_bar_style());
        progress_bar.set_message(message.to_string());
        progress_bar.set_position(0);
        progress_bar.enable_steady_tick(Duration::from_millis(100));
        self.replace_progress_bar(progress_bar);
    }

    fn start_spinner(&self, message: &str) {
        let progress_bar = ProgressBar::with_draw_target(None, ProgressDrawTarget::stderr());
        progress_bar.set_style(Self::spinner_style());
        progress_bar.set_message(message.to_string());
        progress_bar.enable_steady_tick(Duration::from_millis(100));
        self.replace_progress_bar(progress_bar);
    }

    fn replace_progress_bar(&self, progress_bar: ProgressBar) {
        let mut current = self
            .progress_bar
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(previous) = current.replace(progress_bar) {
            previous.finish_and_clear();
        }
    }

    fn current_progress_bar(&self) -> Option<ProgressBar> {
        self.progress_bar
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn finish_current(&self) {
        if let Some(progress_bar) = self
            .progress_bar
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            progress_bar.finish_and_clear();
        }
    }

    fn finish_current_with_message(&self, message: &str) {
        if let Some(progress_bar) = self
            .progress_bar
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            progress_bar.finish_with_message(message.to_string());
        }
    }
}

impl Default for TerminalProgressSink {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TerminalProgressSink {
    fn drop(&mut self) {
        if let Some(progress_bar) = self
            .progress_bar
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            progress_bar.finish_and_clear();
        }
    }
}

impl ProgressSink for TerminalProgressSink {
    fn on_event(&self, event: ProgressEvent) {
        match event {
            ProgressEvent::RenderStarted { total_pages } => {
                self.start_progress_bar("Rendering pages", total_pages)
            }
            ProgressEvent::PageRendered(progress)
            | ProgressEvent::PageWritten(progress)
            | ProgressEvent::GridComposed(progress)
            | ProgressEvent::ImageLoaded(progress)
            | ProgressEvent::InputConverted(progress)
            | ProgressEvent::PdfPageBuilt(progress) => {
                if let Some(progress_bar) = self.current_progress_bar() {
                    progress_bar.set_position(progress.completed_items as u64);
                }
            }
            ProgressEvent::RenderFinished
            | ProgressEvent::ImageLoadFinished
            | ProgressEvent::PdfBuildFinished
            | ProgressEvent::PageWriteFinished
            | ProgressEvent::ConvertFinished
            | ProgressEvent::GridComposeFinished => {
                self.finish_current();
            }
            ProgressEvent::GridWriteFinished => {
                self.finish_current_with_message("Writing PNG done")
            }
            ProgressEvent::PdfWriteFinished => self.finish_current_with_message("Writing PDF done"),
            ProgressEvent::ImageLoadStarted { total_images } => {
                self.start_progress_bar("Loading images", total_images)
            }
            ProgressEvent::PdfBuildStarted { total_pages } => {
                self.start_progress_bar("Building PDF pages", total_pages)
            }
            ProgressEvent::PdfWriteStarted => self.start_spinner("Writing PDF"),
            ProgressEvent::PageWriteStarted { total_pages } => {
                self.start_progress_bar("Writing pages", total_pages)
            }
            ProgressEvent::GridComposeStarted { total_pages } => {
                self.start_progress_bar("Composing grid", total_pages)
            }
            ProgressEvent::GridWriteStarted => self.start_spinner("Writing PNG"),
            ProgressEvent::ConvertStarted { total_inputs } => {
                self.start_progress_bar("Converting documents", total_inputs)
            }
        }
    }
}

pub fn render_progress_sink_for(stderr_is_terminal: bool) -> Box<dyn ProgressSink> {
    if stderr_is_terminal {
        return Box::new(TerminalProgressSink::new());
    }

    Box::new(NoopProgressSink)
}

/// 协作式取消：任务在循环里逐项检查 `is_cancelled()`，返回 `Cancelled` 错误。
#[derive(Default)]
pub struct CancellableProgressSink {
    cancelled: std::sync::atomic::AtomicBool,
}

impl CancellableProgressSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl ProgressSink for CancellableProgressSink {
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::Relaxed)
    }
}
