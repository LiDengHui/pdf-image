//! Markdown 与 Word 的文本级互转，供图形界面的双栏编辑器使用。

use std::path::Path;

use crate::hidden_command;
use crate::pandoc::find_pandoc;
use crate::progress::NoopProgressSink;
use crate::md2docx::Md2DocxOptions;
use crate::{AppError, Result};

pub fn markdown_to_html(markdown: &str, pandoc: Option<&Path>) -> Result<String> {
    convert_text(
        markdown,
        "md",
        &[
            "-f",
            "gfm+tex_math_dollars-raw_html",
            "-t",
            "html",
            "--mathml",
        ],
        pandoc,
    )
}

pub fn html_to_markdown(html: &str, pandoc: Option<&Path>) -> Result<String> {
    convert_text(html, "html", &["-f", "html", "-t", "gfm"], pandoc)
}

pub fn docx_to_html(path: &Path, pandoc: Option<&Path>) -> Result<String> {
    let pandoc = find_pandoc(pandoc)?;
    run_pandoc(&pandoc, &["-f", "docx", "-t", "html", "--mathml"], path)
}

pub fn docx_to_markdown(path: &Path, pandoc: Option<&Path>) -> Result<String> {
    let pandoc = find_pandoc(pandoc)?;
    run_pandoc(&pandoc, &["-f", "docx", "-t", "gfm"], path)
}

/// 写临时 Markdown 后复用 md2docx，保留 mermaid 预处理等既有行为。
pub fn markdown_to_docx(markdown: &str, output: &Path) -> Result<()> {
    let work_dir = tempfile::tempdir()?;
    let input = work_dir.path().join("input.md");
    std::fs::write(&input, markdown)?;
    crate::md2docx::run_with_progress(
        Md2DocxOptions {
            input,
            output: Some(output.to_path_buf()),
            pandoc: None,
        },
        &NoopProgressSink,
    )
}

pub fn write_text_file(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

fn convert_text(
    text: &str,
    extension: &str,
    args: &[&str],
    pandoc: Option<&Path>,
) -> Result<String> {
    let pandoc = find_pandoc(pandoc)?;
    let work_dir = tempfile::tempdir()?;
    let input = work_dir.path().join(format!("input.{extension}"));
    std::fs::write(&input, text)?;
    run_pandoc(&pandoc, args, &input)
}

fn run_pandoc(pandoc: &Path, args: &[&str], input: &Path) -> Result<String> {
    let output = hidden_command(pandoc)
        .args(args)
        .arg(input)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::PandocFailed(stderr.trim().to_string()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
