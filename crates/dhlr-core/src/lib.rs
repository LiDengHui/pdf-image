mod pdf_load;
pub mod browser;
pub mod cli_install;
mod error;
pub mod grid;
pub mod image2pdf;
pub mod image_ops;
pub mod image_utils;
pub mod md2docx;
pub mod md2pdf;
pub mod md_word;
pub mod mermaid;
pub mod pandoc;
pub mod pdf2image;
pub mod pdf_ops;
pub mod print;
pub mod print_layout;
pub mod progress;
pub mod render;
pub mod tool_paths;
mod word_layout;
mod word_toc;
pub mod word2pdf;

use std::path::PathBuf;

pub use error::{AppError, Result};
pub use image2pdf::ImagePdfPageSize;
pub use image_ops::CropType;
pub use md2pdf::Md2PdfPageSize;
pub use pdf2image::{Mode, ThreadCount};

/// 构造一个不弹控制台窗口的子进程命令。
/// Windows GUI 程序调用控制台子程序（pandoc、浏览器等）时，
/// 默认会闪现一个终端窗口，通过 CREATE_NO_WINDOW 禁止它。
pub fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(program)
    }
}

pub(crate) fn default_pdf_output(input: &std::path::Path) -> PathBuf {
    if input.is_dir() {
        let name = input
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "output".to_string());
        let parent = input.parent().unwrap_or_else(|| std::path::Path::new(""));
        return parent.join(format!("{name}.pdf"));
    }

    input.with_extension("pdf")
}
