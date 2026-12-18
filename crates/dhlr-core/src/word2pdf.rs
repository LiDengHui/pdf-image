use std::fs;
use std::path::{Path, PathBuf};

use crate::browser::find_browser;
use crate::md2pdf::{InputKind, build_document, convert_single_input_html, print_to_pdf};
use crate::pandoc::find_pandoc;
use crate::progress::{PageProgress, ProgressEvent, ProgressSink};
use crate::word_layout;
use crate::word_toc;
use crate::{AppError, Result};

const WORD_EXTENSIONS: &[&str] = &["docx"];

#[derive(Debug, Clone)]
pub struct Word2PdfOptions {
    /// 输出到源文件同目录、同文件名（扩展名改为 .pdf）。
    pub same_location: bool,
    /// 已存在同名 PDF 时跳过；默认覆盖。
    pub skip_existing: bool,
    pub page_size: crate::md2pdf::Md2PdfPageSize,
    pub margin: f32,
    pub pandoc: Option<PathBuf>,
    pub browser: Option<PathBuf>,
}

impl Default for Word2PdfOptions {
    fn default() -> Self {
        Self {
            same_location: true,
            skip_existing: false,
            page_size: crate::md2pdf::Md2PdfPageSize::A4,
            margin: 18.0,
            pandoc: None,
            browser: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Word2PdfResult {
    pub converted: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
}

/// 默认输出路径：同目录、同文件名、扩展名换为 .pdf。
pub fn default_output_for(input: &Path) -> PathBuf {
    input.with_extension("pdf")
}

/// 收集输入：单文件必须是 .docx；目录输入收集其中所有 .docx（不递归），按文件名排序。
/// 多个输入时不允许文件与目录混用。
pub fn collect_word_inputs(inputs: &[PathBuf]) -> Result<Vec<PathBuf>> {
    if inputs.is_empty() {
        return Err(AppError::InvalidMd2PdfInputs);
    }
    let file_count = inputs.iter().filter(|path| path.is_file()).count();
    let dir_count = inputs.iter().filter(|path| path.is_dir()).count();
    if file_count + dir_count != inputs.len() {
        // 路径不存在或既不是文件也不是目录。
        let missing = inputs
            .iter()
            .find(|path| !path.is_file() && !path.is_dir())
            .cloned()
            .unwrap_or_else(|| inputs[0].clone());
        return Err(AppError::UnsupportedMd2PdfInput(missing));
    }
    if file_count > 0 && dir_count > 0 {
        return Err(AppError::InvalidMd2PdfInputs);
    }

    if dir_count == inputs.len() {
        if dir_count > 1 {
            return Err(AppError::InvalidMd2PdfInputs);
        }
        return collect_from_directory(&inputs[0]);
    }

    let mut collected = Vec::with_capacity(inputs.len());
    for input in inputs {
        if !input.is_file() {
            return Err(AppError::UnsupportedMd2PdfInput(input.clone()));
        }
        if !is_word(input) {
            return Err(AppError::UnsupportedMd2PdfInput(input.clone()));
        }
        collected.push(input.clone());
    }
    Ok(collected)
}

fn collect_from_directory(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut files = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_word(path) && !is_locked_word_sidecar(path))
        .collect::<Vec<_>>();
    files.sort();
    if files.is_empty() {
        return Err(AppError::NoSupportedMd2PdfInputs(directory.to_path_buf()));
    }
    Ok(files)
}

/// Word 打开文档时会生成 `~$xxx.docx` 临时文件，必须跳过。
fn is_locked_word_sidecar(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.starts_with("~$"))
        .unwrap_or(false)
}

fn is_word(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            WORD_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
        .unwrap_or(false)
}

pub fn run_with_progress(
    inputs: &[PathBuf],
    options: &Word2PdfOptions,
    progress: &dyn ProgressSink,
) -> Result<Word2PdfResult> {
    if options.margin < 0.0 {
        return Err(AppError::InvalidMd2PdfMargin(options.margin));
    }
    let files = collect_word_inputs(inputs)?;
    let pandoc = find_pandoc(options.pandoc.as_deref())?;
    let browser = find_browser(options.browser.as_deref())?;

    let total = files.len();
    progress.on_event(ProgressEvent::ConvertStarted {
        total_inputs: total,
    });

    let mut converted = Vec::new();
    let mut skipped = Vec::new();

    for (index, input) in files.iter().enumerate() {
        crate::progress::check_cancelled(progress)?;
        let output = default_output_for(input);

        if options.skip_existing && output.exists() {
            skipped.push(output);
            progress.on_event(ProgressEvent::InputConverted(PageProgress {
                completed_items: index + 1,
                total_items: total,
            }));
            continue;
        }

        let work_dir = tempfile::tempdir()?;
        let part = work_dir.path().join("part.html");
        let layout = word_layout::analyze_docx(input);
        let marked = work_dir.path().join("word-input.docx");
        let (pandoc_input, toc_plan) = match word_layout::write_marked_docx(input, &marked) {
            Ok(result) if result.changed => (marked, result.toc),
            _ => (input.clone(), None),
        };
        let resource_dir = input
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        convert_single_input_html(
            &pandoc,
            &pandoc_input,
            InputKind::Word,
            work_dir.path(),
            index,
            &part,
            Some(&resource_dir),
        )?;

        let section = crate::md2pdf::extract_body(&fs::read_to_string(&part)?);
        let section = if let Some(toc) = toc_plan.as_ref() {
            toc.apply_to_html(&section)
        } else {
            section
        };
        let (section, layout_css) = match layout {
            Some(layout) => {
                let wrapped = match word_layout::split_sections(&section, layout.sections.len()) {
                    Some(chunks) => word_layout::wrap_sections(&chunks),
                    None => word_layout::cleanup_markers(&section),
                };
                let css = word_layout::build_word_extra_css(
                    &layout,
                    options.page_size.clone(),
                    options.margin,
                );
                (wrapped, Some(css))
            }
            None => (section, None),
        };
        let mut extra_css = String::new();
        if let Some(css) = layout_css {
            extra_css.push_str(&css);
        }
        if let Some(toc) = toc_plan.as_ref() {
            extra_css.push_str(&toc.style_css);
            extra_css.push('\n');
        }
        let title = input
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("document")
            .to_string();
        let document = build_document(
            &title,
            &[section],
            options.page_size.clone(),
            options.margin,
            (!extra_css.is_empty()).then_some(extra_css.as_str()),
        );
        let html_path = work_dir.path().join("document.html");
        fs::write(&html_path, &document)?;
        if let Some(toc) = toc_plan.as_ref()
            && toc.has_entries()
        {
            let pass1_pdf = work_dir.path().join("toc-pass1.pdf");
            print_to_pdf(&browser, &html_path, &pass1_pdf, work_dir.path())?;
            let pages = word_toc::detect_heading_pages(&pass1_pdf, toc);
            let finalized = toc.finalize_html(&document, &pages);
            fs::write(&html_path, &finalized)?;
        }

        if let Some(parent) = output.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        print_to_pdf(&browser, &html_path, &output, work_dir.path())?;
        converted.push(output);

        progress.on_event(ProgressEvent::InputConverted(PageProgress {
            completed_items: index + 1,
            total_items: total,
        }));
    }

    progress.on_event(ProgressEvent::ConvertFinished);
    Ok(Word2PdfResult { converted, skipped })
}
