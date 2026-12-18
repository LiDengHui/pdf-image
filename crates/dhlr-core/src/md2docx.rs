use std::fs;
use std::path::{Path, PathBuf};

use crate::hidden_command;
use crate::mermaid::preprocess_mermaid;
use crate::pandoc::find_pandoc;
use crate::progress::ProgressSink;
use crate::{AppError, Result};

#[derive(Debug, Clone)]
pub struct Md2DocxOptions {
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub pandoc: Option<PathBuf>,
}

pub fn run_with_progress(args: Md2DocxOptions, _progress: &dyn ProgressSink) -> Result<()> {
    if !args.input.is_file() {
        return Err(AppError::MarkdownInputNotFound(args.input));
    }
    let output = args
        .output
        .unwrap_or_else(|| args.input.with_extension("docx"));
    let pandoc = find_pandoc(args.pandoc.as_deref())?;

    let markdown = fs::read_to_string(&args.input)?;
    let work_dir = tempfile::tempdir()?;
    let processed = preprocess_mermaid(&markdown, work_dir.path(), "md2docx");
    let processed_path = work_dir.path().join("input.md");
    fs::write(&processed_path, processed)?;

    run_pandoc(
        &pandoc,
        &args.input,
        &processed_path,
        work_dir.path(),
        &output,
    )?;
    println!("Wrote docx: {}", output.display());
    Ok(())
}

fn run_pandoc(
    pandoc: &Path,
    input: &Path,
    processed: &Path,
    work_dir: &Path,
    output: &Path,
) -> Result<()> {
    let mut resource_paths = vec![work_dir.to_path_buf()];
    if let Some(parent) = input.parent()
        && !parent.as_os_str().is_empty()
    {
        resource_paths.push(parent.to_path_buf());
    }
    let resource_path = std::env::join_paths(resource_paths)
        .map_err(|error| AppError::PandocFailed(error.to_string()))?;

    let status = hidden_command(pandoc)
        .arg("-f")
        .arg("gfm+tex_math_dollars")
        .arg("-t")
        .arg("docx")
        .arg(format!(
            "--resource-path={}",
            resource_path.to_string_lossy()
        ))
        .arg("-o")
        .arg(output)
        .arg(processed)
        .output()?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(AppError::PandocFailed(stderr.trim().to_string()));
    }
    Ok(())
}
