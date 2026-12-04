use std::collections::BTreeSet;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

use lopdf::{Dictionary, Document as LoDocument, Object};

use crate::{AppError, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
    pub rotation: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrintPlan {
    pub program: String,
    pub args: Vec<String>,
    pub silent: bool,
}

/// 解析 `1-3,5` 这类页码表达式，去重升序并裁剪到文档范围内。
pub fn parse_page_ranges(raw: &str, page_count: u32) -> Result<Vec<u32>> {
    if page_count == 0 {
        return Err(AppError::EmptyDocument);
    }
    let mut pages = BTreeSet::new();
    for token in raw.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((start, end)) = token.split_once('-') {
            let start = parse_marker(start, token)?;
            let end = parse_marker(end, token)?;
            let (low, high) = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            for page in low.max(1)..=high.min(page_count) {
                pages.insert(page);
            }
        } else {
            let page = parse_marker(token, token)?;
            if (1..=page_count).contains(&page) {
                pages.insert(page);
            }
        }
    }
    Ok(pages.into_iter().collect())
}

fn parse_marker(raw: &str, token: &str) -> Result<u32> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| AppError::InvalidSplitPageMarkerFormat(token.to_string()))
}

/// 只读取页面的 MediaBox / Rotate，不做任何渲染。
pub fn page_sizes(input: &Path) -> Result<Vec<PageSize>> {
    let document = LoDocument::load(input)?;
    let mut sizes = Vec::new();
    for page_id in document.get_pages().into_values() {
        let page = document.get_object(page_id)?.as_dict()?;
        let media_box = inherited(&document, page, b"MediaBox")
            .ok_or_else(|| AppError::PrintPdf(format!("page {page_id:?} has no MediaBox")))?;
        let values = media_box.as_array()?;
        if values.len() < 4 {
            return Err(AppError::PrintPdf("MediaBox must have four numbers".into()));
        }
        let x1 = number(&values[0]);
        let y1 = number(&values[1]);
        let x2 = number(&values[2]);
        let y2 = number(&values[3]);
        let mut width = (x2 - x1).abs();
        let mut height = (y2 - y1).abs();
        let rotation = inherited(&document, page, b"Rotate")
            .and_then(|value| value.as_i64().ok())
            .unwrap_or(0)
            .rem_euclid(360);
        if rotation == 90 || rotation == 270 {
            std::mem::swap(&mut width, &mut height);
        }
        sizes.push(PageSize {
            width,
            height,
            rotation,
        });
    }
    if sizes.is_empty() {
        return Err(AppError::EmptyDocument);
    }
    Ok(sizes)
}

fn number(object: &Object) -> f32 {
    match object {
        Object::Integer(value) => *value as f32,
        Object::Real(value) => *value,
        _ => 0.0,
    }
}

/// 沿 Parent 链查找可继承的页面属性（MediaBox / Rotate 等）。
fn inherited<'a>(
    document: &'a LoDocument,
    mut dictionary: &'a Dictionary,
    key: &[u8],
) -> Option<&'a Object> {
    loop {
        if let Ok(value) = dictionary.get_deref(key, document) {
            return Some(value);
        }
        match dictionary.get_deref(b"Parent", document) {
            Ok(Object::Dictionary(parent)) => dictionary = parent,
            _ => return None,
        }
    }
}

/// 只保留 `pages` 中的页，按原文档顺序输出；保留矢量内容，不做栅格化。
pub fn extract_pages(input: &Path, pages: &[u32], output: &Path) -> Result<()> {
    let wanted = pages.iter().copied().collect::<BTreeSet<_>>();
    if wanted.is_empty() {
        return Err(AppError::PrintPdf("no pages selected".into()));
    }

    let mut document = LoDocument::load(input)?;
    let available = document.get_pages();
    if available.is_empty() {
        return Err(AppError::EmptyDocument);
    }
    if !wanted.iter().any(|page| available.contains_key(page)) {
        return Err(AppError::PrintPdf(format!(
            "selected pages are outside 1..={}",
            available.len()
        )));
    }

    let to_delete = available
        .keys()
        .filter(|page| !wanted.contains(page))
        .copied()
        .collect::<Vec<_>>();
    document.delete_pages(&to_delete);
    document.prune_objects();
    document.renumber_objects();
    document.adjust_zero_pages();

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    document.save(output)?;
    Ok(())
}

/// 生成打印命令。纯逻辑，便于按平台断言。
pub fn print_plan(file: &Path, printer: Option<&str>, copies: u32) -> PrintPlan {
    let copies = copies.max(1);
    let path = file.to_string_lossy().to_string();

    #[cfg(target_os = "macos")]
    {
        let mut args = vec!["-n".to_string(), copies.to_string()];
        if let Some(printer) = printer {
            args.push("-d".to_string());
            args.push(printer.to_string());
        }
        args.push(path);
        PrintPlan {
            program: "lp".to_string(),
            args,
            silent: true,
        }
    }

    #[cfg(windows)]
    {
        match windows_print_tool() {
            Some(program) => PrintPlan {
                program,
                args: windows_tool_args(printer, copies).into_iter().chain([path]).collect(),
                silent: true,
            },
            None => PrintPlan {
                program: "powershell".to_string(),
                args: vec![
                    "-NoProfile".to_string(),
                    "-Command".to_string(),
                    format!(
                        "Start-Process -FilePath '{path}' -Verb Print",
                    ),
                ],
                silent: false,
            },
        }
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (printer, path);
        PrintPlan {
            program: String::new(),
            args: Vec::new(),
            silent: false,
        }
    }
}

#[cfg(windows)]
fn windows_tool_args(printer: Option<&str>, copies: u32) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(printer) = printer {
        args.push("-print-to".to_string());
        args.push(printer.to_string());
    } else {
        args.push("-print-to-default".to_string());
    }
    if copies > 1 {
        args.push("-copies".to_string());
        args.push(copies.to_string());
    }
    args.push("-silent".to_string());
    args
}

#[cfg(windows)]
fn windows_print_tool() -> Option<String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(root) else {
            continue;
        };
        let base = PathBuf::from(base);
        candidates.push(base.join("SumatraPDF").join("SumatraPDF.exe"));
        candidates.push(base.join("SumatraPDF").join("SumatraPDF-3.5.2-64.exe"));
        candidates.push(base.join("Adobe").join("Acrobat DC").join("Acrobat").join("Acrobat.exe"));
        candidates.push(base.join("Adobe").join("Acrobat Reader DC").join("Reader").join("AcroRd32.exe"));
    }
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().to_string())
}

/// 执行打印命令。
pub fn run_print(plan: &PrintPlan) -> Result<()> {
    if plan.program.is_empty() {
        return Err(AppError::PrintPdf(
            "printing is not supported on this platform".into(),
        ));
    }
    let status = crate::hidden_command(&plan.program)
        .args(&plan.args)
        .status()
        .map_err(|error| AppError::PrintPdf(format!("failed to run {}: {error}", plan.program)))?;
    if !status.success() {
        return Err(AppError::PrintPdf(format!(
            "{} exited with {status}",
            plan.program
        )));
    }
    Ok(())
}

/// 列出可用打印机：macOS 用 `lpstat -a`，Windows 用 PowerShell。
pub fn list_printers() -> Result<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        let output = crate::hidden_command("lpstat")
            .arg("-a")
            .output()
            .map_err(|error| AppError::PrintPdf(format!("failed to run lpstat: {error}")))?;
        if !output.status.success() {
            return Ok(Vec::new());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut printers = text
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_string)
            .collect::<Vec<_>>();
        printers.sort();
        printers.dedup();
        Ok(printers)
    }

    #[cfg(windows)]
    {
        let output = crate::hidden_command("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-Printer | Select-Object -ExpandProperty Name",
            ])
            .output()
            .map_err(|error| AppError::PrintPdf(format!("failed to run PowerShell: {error}")))?;
        if !output.status.success() {
            return Ok(Vec::new());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut printers = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        printers.sort();
        printers.dedup();
        Ok(printers)
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Ok(Vec::new())
    }
}
