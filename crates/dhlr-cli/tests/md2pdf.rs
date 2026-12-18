use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use clap::Parser;
use tempfile::tempdir;

const FIXTURE_MARKDOWN: &str = r#"# md2pdf fixture

中文段落，用于验证中日韩文本输出。

| 列 A | 列 B |
| --- | --- |
| 1 | 2 |

Inline math: $e^{i\pi}+1=0$

```mermaid
graph TD;
    A-->B;
```
"#;

#[test]
fn cli_parses_md2pdf() {
    let cli = dhlr_cli::Cli::parse_from([
        "dhlr", "md2pdf", "a.md", "b.docx", "-o", "out.pdf", "--page-size", "letter",
        "--margin", "20",
    ]);

    match cli.command {
        dhlr_cli::Command::Md2Pdf(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("a.md"), PathBuf::from("b.docx")]
            );
            assert_eq!(args.output, Some(PathBuf::from("out.pdf")));
            assert_eq!(args.page_size, dhlr_cli::Md2PdfPageSizeArg::Letter);
            assert_eq!(args.margin, 20.0);
            assert_eq!(args.pandoc, None);
            assert_eq!(args.browser, None);
            assert_eq!(args.css, None);
            assert_eq!(args.keep_html, None);
        }
        other => panic!("expected md2pdf command, got {other:?}"),
    }
}

#[test]
fn md2pdf_missing_input_fails() {
    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "md2pdf",
            "D:/definitely/missing/file.md",
            "-o",
            "D:/definitely/missing/out.pdf",
        ])
        .assert()
        .failure();
}

#[test]
fn md2pdf_non_pdf_output_fails() {
    let temp = tempdir().expect("temp dir");
    let markdown_path = temp.path().join("fixture.md");
    fs::write(&markdown_path, "# title\n").expect("markdown fixture written");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .arg("md2pdf")
        .arg(&markdown_path)
        .args(["-o"])
        .arg(temp.path().join("out.docx"))
        .assert()
        .failure();
}

#[test]
fn md2pdf_defaults_the_output_to_the_first_input() {
    let temp = tempdir().expect("temp dir");
    let markdown_path = temp.path().join("notes.md");
    fs::write(&markdown_path, "# title\n").expect("markdown fixture written");

    let options = dhlr_core::md2pdf::Md2PdfOptions {
        inputs: vec![markdown_path],
        output: None,
        pandoc: None,
        browser: None,
        page_size: dhlr_core::md2pdf::Md2PdfPageSize::A4,
        margin: 18.0,
        css: None,
        title: None,
        keep_html: None,
    };

    assert_eq!(
        dhlr_core::md2pdf::resolve_output(&options).expect("output resolved"),
        temp.path().join("notes.pdf")
    );
}

#[test]
fn md2pdf_defaults_the_output_beside_a_directory_input() {
    let temp = tempdir().expect("temp dir");
    let directory = temp.path().join("docs");
    fs::create_dir(&directory).expect("directory created");
    fs::write(directory.join("a.md"), "# a\n").expect("markdown fixture written");

    let options = dhlr_core::md2pdf::Md2PdfOptions {
        inputs: vec![directory],
        output: None,
        pandoc: None,
        browser: None,
        page_size: dhlr_core::md2pdf::Md2PdfPageSize::A4,
        margin: 18.0,
        css: None,
        title: None,
        keep_html: None,
    };

    assert_eq!(
        dhlr_core::md2pdf::resolve_output(&options).expect("output resolved"),
        temp.path().join("docs.pdf")
    );
}

#[test]
fn md2pdf_converts_markdown_word_and_image_into_one_pdf() {
    let pandoc = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tools")
        .join("pandoc")
        .join(dhlr_core::tool_paths::primary_executable_name("pandoc"));
    if !pandoc.is_file() {
        eprintln!("skipping: {} not found", pandoc.display());
        return;
    }

    let Ok(browser) = dhlr_core::browser::find_browser(None) else {
        eprintln!("skipping: no headless Chromium-based browser found");
        return;
    };

    let temp = tempdir().expect("temp dir");
    let markdown_path = temp.path().join("fixture.md");
    fs::write(&markdown_path, FIXTURE_MARKDOWN).expect("markdown fixture written");
    let image_path = temp.path().join("dot.png");
    write_png(&image_path);

    let docx_path = temp.path().join("fixture.docx");
    let status = StdCommand::new(&pandoc)
        .arg(&markdown_path)
        .arg("-o")
        .arg(&docx_path)
        .status()
        .expect("pandoc runs");
    assert!(status.success(), "expected the docx fixture to be built");

    let output_path = temp.path().join("out.pdf");
    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .arg("md2pdf")
        .arg(&markdown_path)
        .arg(&docx_path)
        .arg(&image_path)
        .args(["-o"])
        .arg(&output_path)
        .arg("--pandoc")
        .arg(&pandoc)
        .arg("--browser")
        .arg(&browser)
        .assert()
        .success();

    let page_count = assert_valid_pdf(&output_path);
    assert!(
        page_count >= 3,
        "expected at least one page per input, got {page_count}"
    );

    let directory_output = temp.path().join("directory.pdf");
    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .arg("md2pdf")
        .arg(temp.path())
        .args(["-o"])
        .arg(&directory_output)
        .arg("--pandoc")
        .arg(&pandoc)
        .arg("--browser")
        .arg(&browser)
        .assert()
        .success();

    assert_valid_pdf(&directory_output);

    let default_output = temp.path().join("fixture.pdf");
    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .arg("md2pdf")
        .arg(&markdown_path)
        .arg("--pandoc")
        .arg(&pandoc)
        .arg("--browser")
        .arg(&browser)
        .assert()
        .success();

    assert_valid_pdf(&default_output);
}

fn write_png(path: &Path) {
    let image = image::RgbImage::from_pixel(16, 16, image::Rgb([220, 40, 40]));
    image.save(path).expect("png fixture written");
}

fn assert_valid_pdf(path: &Path) -> usize {
    let bytes = fs::read(path).expect("pdf readable");
    assert!(bytes.starts_with(b"%PDF-"), "expected a PDF header");

    let document = lopdf::Document::load(path).expect("pdf parses");
    document.get_pages().len()
}
