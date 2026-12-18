use std::fs;
use std::path::{Path, PathBuf};

use crate::browser::find_browser;
use crate::hidden_command;
use crate::mermaid::preprocess_mermaid;
use crate::pandoc::find_pandoc;
use crate::progress::{PageProgress, ProgressEvent, ProgressSink};
use crate::{AppError, Result, default_pdf_output};

#[derive(Clone, Debug)]
pub struct Md2PdfOptions {
    pub inputs: Vec<PathBuf>,
    pub output: Option<PathBuf>,
    pub pandoc: Option<PathBuf>,
    pub browser: Option<PathBuf>,
    pub page_size: Md2PdfPageSize,
    pub margin: f32,
    pub css: Option<PathBuf>,
    pub title: Option<String>,
    pub keep_html: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Md2PdfPageSize {
    #[default]
    A4,
    Letter,
}

const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "txt"];
const WORD_EXTENSIONS: &[&str] = &["docx"];
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

const BASE_CSS: &str = r#"
html {
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
body {
  margin: 0;
  color: #1f2328;
  font-family: "Microsoft YaHei", "PingFang SC", "Noto Sans CJK SC", "Source Han Sans SC", "Hiragino Sans GB", "Segoe UI", Arial, sans-serif;
  font-size: 11pt;
  line-height: 1.65;
  word-wrap: break-word;
}
h1, h2, h3, h4, h5, h6 {
  line-height: 1.3;
  margin: 1.2em 0 0.6em;
  break-after: avoid;
}
h1 { font-size: 1.8em; border-bottom: 1px solid #d8dee4; padding-bottom: 0.3em; }
h2 { font-size: 1.5em; border-bottom: 1px solid #eaeef2; padding-bottom: 0.2em; }
h3 { font-size: 1.25em; }
h4 { font-size: 1.1em; }
p, ul, ol, table, pre, blockquote { margin: 0 0 1em; }
ul, ol { padding-left: 1.6em; }
li + li { margin-top: 0.25em; }
a { color: #0969da; text-decoration: none; }
code {
  font-family: Consolas, "Courier New", monospace;
  font-size: 0.9em;
  background: #f6f8fa;
  border-radius: 4px;
  padding: 0.15em 0.35em;
}
pre {
  background: #f6f8fa;
  border-radius: 6px;
  padding: 12px;
  white-space: pre-wrap;
  word-break: break-word;
  break-inside: avoid;
}
pre code { background: none; padding: 0; }
blockquote {
  padding-left: 1em;
  border-left: 4px solid #d0d7de;
  color: #57606a;
}
table {
  border-collapse: collapse;
  width: 100%;
  break-inside: auto;
}
th, td {
  border: 1px solid #d0d7de;
  padding: 6px 10px;
  text-align: left;
  vertical-align: top;
}
th { background: #f6f8fa; }
img { max-width: 100%; height: auto; }
hr { border: none; border-top: 1px solid #d8dee4; margin: 1.5em 0; }
section.dhlr-input + section.dhlr-input { break-before: page; }
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputKind {
    Markdown,
    Word,
    Image,
}

#[derive(Clone, Debug)]
struct InputFile {
    path: PathBuf,
    kind: InputKind,
}

pub fn run_with_progress(args: Md2PdfOptions, progress: &dyn ProgressSink) -> Result<()> {
    if args.margin < 0.0 {
        return Err(AppError::InvalidMd2PdfMargin(args.margin));
    }

    let inputs = collect_inputs(&args.inputs)?;
    let output = resolve_output(&args)?;
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let pandoc = find_pandoc(args.pandoc.as_deref())?;
    let browser = find_browser(args.browser.as_deref())?;
    let extra_css = match args.css.as_deref() {
        Some(path) => Some(fs::read_to_string(path)?),
        None => None,
    };

    let work_dir = tempfile::tempdir()?;
    let total_inputs = inputs.len();
    progress.on_event(ProgressEvent::ConvertStarted { total_inputs });

    let mut sections = Vec::with_capacity(total_inputs);
    for (index, input) in inputs.iter().enumerate() {
        let part_path = work_dir.path().join(format!("part-{index}.html"));
        convert_input(&pandoc, input, work_dir.path(), index, &part_path, None)?;
        sections.push(extract_body(&fs::read_to_string(&part_path)?));
        progress.on_event(ProgressEvent::InputConverted(PageProgress {
            completed_items: index + 1,
            total_items: total_inputs,
        }));
    }
    progress.on_event(ProgressEvent::ConvertFinished);

    let title = args.title.clone().unwrap_or_else(|| default_title(&inputs));
    let document = build_document(
        &title,
        &sections,
        args.page_size,
        args.margin,
        extra_css.as_deref(),
    );
    let html_path = work_dir.path().join("document.html");
    fs::write(&html_path, &document)?;
    if let Some(keep_html) = args.keep_html.as_deref() {
        fs::write(keep_html, &document)?;
    }

    progress.on_event(ProgressEvent::PdfWriteStarted);
    print_to_pdf(&browser, &html_path, &output, work_dir.path())?;
    progress.on_event(ProgressEvent::PdfWriteFinished);

    println!("Wrote pdf: {}", output.display());
    Ok(())
}

pub fn resolve_output(args: &Md2PdfOptions) -> Result<PathBuf> {
    if let Some(output) = args.output.as_deref() {
        validate_output_path(output)?;
        return Ok(output.to_path_buf());
    }

    let first = args.inputs.first().ok_or(AppError::InvalidMd2PdfInputs)?;
    Ok(default_pdf_output(first))
}

/// 单文档转换成 HTML 片段。`word2pdf` 复用同一套 pandoc 参数。
pub(crate) fn convert_single_input_html(
    pandoc: &Path,
    input: &Path,
    kind: InputKind,
    work_dir: &Path,
    index: usize,
    output: &Path,
    resource_dir_override: Option<&Path>,
) -> Result<()> {
    let input = InputFile {
        path: input.to_path_buf(),
        kind,
    };
    convert_input(pandoc, &input, work_dir, index, output, resource_dir_override)
}

fn convert_input(
    pandoc: &Path,
    input: &InputFile,
    work_dir: &Path,
    index: usize,
    output: &Path,
    resource_dir_override: Option<&Path>,
) -> Result<()> {
    let markdown_path = work_dir.join(format!("source-{index}.md"));
    let mut extra_args = Vec::<String>::new();

    let pandoc_input = match input.kind {
        InputKind::Word => input.path.clone(),
        InputKind::Markdown => {
            let markdown = fs::read_to_string(&input.path)?;
            let processed = preprocess_mermaid(&markdown, work_dir, &format!("input-{index}"));
            fs::write(&markdown_path, processed)?;
            extra_args.push("-f".to_string());
            extra_args.push("gfm+tex_math_dollars".to_string());
            markdown_path
        }
        InputKind::Image => {
            let absolute = absolute_path(&input.path)?;
            fs::write(
                &markdown_path,
                format!("![](<{}>)\n", slash_path(&absolute)),
            )?;
            extra_args.push("-f".to_string());
            extra_args.push("gfm+tex_math_dollars".to_string());
            markdown_path
        }
    };

    if input.kind == InputKind::Word {
        extra_args.push(format!(
            "--extract-media={}",
            work_dir.join(format!("media-{index}")).display()
        ));
    }

    let resource_dir = resource_dir_override
        .map(Path::to_path_buf)
        .unwrap_or_else(|| {
            input
                .path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        });

    run_pandoc(
        pandoc,
        &pandoc_input,
        &resource_dir,
        work_dir,
        &extra_args,
        output,
    )
}

fn run_pandoc(
    pandoc: &Path,
    input: &Path,
    resource_dir: &Path,
    work_dir: &Path,
    extra_args: &[String],
    output: &Path,
) -> Result<()> {
    let resource_path = std::env::join_paths([work_dir.to_path_buf(), resource_dir.to_path_buf()])
        .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;

    let result = hidden_command(pandoc)
        .args(extra_args)
        .arg("-t")
        .arg("html5")
        .arg("-s")
        .arg("--embed-resources")
        .arg("--mathml")
        .arg(format!(
            "--resource-path={}",
            resource_path.to_string_lossy()
        ))
        .arg("-o")
        .arg(output)
        .arg(input)
        .output()?;

    if !result.status.success() {
        return Err(AppError::HtmlBuildFailed(
            String::from_utf8_lossy(&result.stderr).trim().to_string(),
        ));
    }

    Ok(())
}

pub(crate) fn print_to_pdf(
    browser: &Path,
    html: &Path,
    output: &Path,
    work_dir: &Path,
) -> Result<()> {
    let profile_dir = work_dir.join("browser-profile");
    fs::create_dir_all(&profile_dir)?;
    let staged = work_dir.join("output.pdf");

    let result = hidden_command(browser)
        .arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--no-pdf-header-footer")
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--virtual-time-budget=15000")
        .arg(format!("--print-to-pdf={}", staged.display()))
        .arg(file_url(html)?)
        .output()?;

    if !result.status.success() {
        return Err(AppError::HtmlToPdfFailed(format!(
            "{} exited with {}: {}",
            browser.display(),
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }

    let bytes = fs::read(&staged).map_err(|error| {
        AppError::HtmlToPdfFailed(format!(
            "{} did not produce a PDF at {}: {error}",
            browser.display(),
            staged.display()
        ))
    })?;
    if !bytes.starts_with(b"%PDF-") {
        return Err(AppError::HtmlToPdfFailed(format!(
            "{} produced an invalid PDF at {}",
            browser.display(),
            staged.display()
        )));
    }

    fs::write(output, bytes)?;
    Ok(())
}

pub(crate) fn build_document(
    title: &str,
    sections: &[String],
    page_size: Md2PdfPageSize,
    margin_mm: f32,
    extra_css: Option<&str>,
) -> String {
    let page = match page_size {
        Md2PdfPageSize::A4 => "A4",
        Md2PdfPageSize::Letter => "letter",
    };

    let mut html = String::new();
    html.push_str("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n");
    html.push_str(&format!("<title>{}</title>\n", escape_html(title)));
    html.push_str("<style>\n");
    html.push_str(&format!(
        "@page {{ size: {page}; margin: {margin_mm}mm; }}\n"
    ));
    html.push_str(BASE_CSS);
    if let Some(css) = extra_css {
        html.push('\n');
        html.push_str(css);
        html.push('\n');
    }
    html.push_str("</style>\n</head>\n<body>\n");

    for section in sections {
        html.push_str("<section class=\"dhlr-input\">\n");
        html.push_str(section);
        html.push_str("\n</section>\n");
    }

    html.push_str("</body>\n</html>\n");
    html
}

pub(crate) fn extract_body(html: &str) -> String {
    let bytes = html.as_bytes();
    let Some(body_start) = find_ascii_ignore_case(bytes, b"<body") else {
        return html.to_string();
    };
    let Some(open_end) = bytes[body_start..].iter().position(|&byte| byte == b'>') else {
        return html.to_string();
    };
    let content_start = body_start + open_end + 1;
    let content_end = rfind_ascii_ignore_case(bytes, b"</body>").unwrap_or(html.len());
    if content_end <= content_start {
        return html.to_string();
    }

    html[content_start..content_end].to_string()
}

fn find_ascii_ignore_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

fn rfind_ascii_ignore_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .rposition(|window| window.eq_ignore_ascii_case(needle))
}

fn collect_inputs(inputs: &[PathBuf]) -> Result<Vec<InputFile>> {
    if inputs.is_empty() {
        return Err(AppError::InvalidMd2PdfInputs);
    }

    let directory_count = inputs.iter().filter(|path| path.is_dir()).count();
    if directory_count > 0 {
        if inputs.len() != 1 || directory_count != 1 {
            return Err(AppError::InvalidMd2PdfInputs);
        }
        return collect_from_directory(&inputs[0]);
    }

    inputs.iter().map(|path| classify(path)).collect()
}

fn collect_from_directory(directory: &Path) -> Result<Vec<InputFile>> {
    let mut files = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && kind_for(path).is_some())
        .collect::<Vec<_>>();

    files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));

    if files.is_empty() {
        return Err(AppError::NoSupportedMd2PdfInputs(directory.to_path_buf()));
    }

    files.iter().map(|path| classify(path)).collect()
}

fn classify(path: &Path) -> Result<InputFile> {
    match kind_for(path) {
        Some(kind) if path.is_file() => Ok(InputFile {
            path: path.to_path_buf(),
            kind,
        }),
        _ => Err(AppError::UnsupportedMd2PdfInput(path.to_path_buf())),
    }
}

fn kind_for(path: &Path) -> Option<InputKind> {
    let extension = path.extension()?.to_str()?;
    if matches_extension(extension, MARKDOWN_EXTENSIONS) {
        return Some(InputKind::Markdown);
    }
    if matches_extension(extension, WORD_EXTENSIONS) {
        return Some(InputKind::Word);
    }
    if matches_extension(extension, IMAGE_EXTENSIONS) {
        return Some(InputKind::Image);
    }
    None
}

fn matches_extension(extension: &str, supported: &[&str]) -> bool {
    supported
        .iter()
        .any(|candidate| extension.eq_ignore_ascii_case(candidate))
}

fn validate_output_path(output: &Path) -> Result<()> {
    let is_pdf = output
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false);
    if !is_pdf {
        return Err(AppError::InvalidMd2PdfOutput(output.to_path_buf()));
    }

    Ok(())
}

fn default_title(inputs: &[InputFile]) -> String {
    inputs
        .first()
        .and_then(|input| input.path.file_stem())
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "dhlr".to_string())
}

fn absolute_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    Ok(std::env::current_dir()?.join(path))
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn file_url(path: &Path) -> Result<String> {
    let absolute = absolute_path(path)?;
    let slashed = slash_path(&absolute);
    let relative = slashed.trim_start_matches('/');
    Ok(format!("file:///{}", percent_encode(relative)))
}

fn percent_encode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                encoded.push(byte as char)
            }
            _ => {
                encoded.push('%');
                encoded.push(HEX[(byte >> 4) as usize] as char);
                encoded.push(HEX[(byte & 0x0F) as usize] as char);
            }
        }
    }
    encoded
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_is_derived_from_extension() {
        assert_eq!(kind_for(Path::new("a.md")), Some(InputKind::Markdown));
        assert_eq!(kind_for(Path::new("a.MARKDOWN")), Some(InputKind::Markdown));
        assert_eq!(kind_for(Path::new("a.docx")), Some(InputKind::Word));
        assert_eq!(kind_for(Path::new("a.PNG")), Some(InputKind::Image));
        assert_eq!(kind_for(Path::new("a.pdf")), None);
        assert_eq!(kind_for(Path::new("a")), None);
    }

    #[test]
    fn body_content_is_extracted_from_standalone_html() {
        let html =
            "<!DOCTYPE html><html><head><title>t</title></head><body>\n<h1>Hi</h1>\n</body></html>";

        assert_eq!(extract_body(html), "\n<h1>Hi</h1>\n");
    }

    #[test]
    fn body_extraction_falls_back_to_the_whole_document() {
        assert_eq!(extract_body("<h1>Hi</h1>"), "<h1>Hi</h1>");
    }

    #[test]
    fn document_wraps_sections_with_page_breaks() {
        let sections = vec!["<h1>A</h1>".to_string(), "<h1>B</h1>".to_string()];
        let html = build_document("标题", &sections, Md2PdfPageSize::A4, 18.0, None);

        assert!(html.contains("@page { size: A4; margin: 18mm; }"));
        assert!(html.contains("<title>标题</title>"));
        assert_eq!(html.matches("class=\"dhlr-input\"").count(), 2);
    }

    #[test]
    fn extra_css_is_appended() {
        let html = build_document(
            "t",
            &[],
            Md2PdfPageSize::Letter,
            10.0,
            Some("h1{color:red}"),
        );

        assert!(html.contains("@page { size: letter; margin: 10mm; }"));
        assert!(html.contains("h1{color:red}"));
    }

    #[test]
    fn file_urls_encode_spaces_and_use_forward_slashes() {
        let input = if cfg!(windows) {
            "C:\\Users\\some user\\doc.html"
        } else {
            "/tmp/some user/doc.html"
        };
        let expected = if cfg!(windows) {
            "file:///C:/Users/some%20user/doc.html"
        } else {
            "file:///tmp/some%20user/doc.html"
        };
        let url = file_url(Path::new(input)).expect("file url");

        assert_eq!(url, expected);
    }

    #[test]
    fn html_special_characters_are_escaped_in_titles() {
        assert_eq!(escape_html("a<b>&\"c"), "a&lt;b&gt;&amp;&quot;c");
    }
}
