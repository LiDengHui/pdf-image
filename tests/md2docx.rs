use std::fs;
use std::io::Read;
use std::path::PathBuf;

use assert_cmd::Command;
use clap::Parser;
use tempfile::tempdir;

const FIXTURE_MARKDOWN: &str = r#"# md2docx fixture

Euler's identity: $e^{i\pi}+1=0$

$$
\int_{-\infty}^{\infty} e^{-x^2} \, dx = \sqrt{\pi}
$$

```mermaid
graph TD;
    A-->B;
```
"#;

#[test]
fn cli_parses_md2docx() {
    let cli = pdf_to_image::Cli::parse_from(["dhlr", "md2docx", "input.md"]);

    match cli.command {
        pdf_to_image::Command::Md2Docx(args) => {
            assert_eq!(args.input, PathBuf::from("input.md"));
            assert_eq!(args.output, None);
            assert_eq!(args.pandoc, None);
        }
        other => panic!("expected md2docx command, got {other:?}"),
    }
}

#[test]
fn md2docx_converts_math_and_mermaid() {
    let pandoc = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tools")
        .join("pandoc")
        .join(pdf_to_image::tool_paths::primary_executable_name("pandoc"));
    if !pandoc.is_file() {
        eprintln!("skipping: {} not found", pandoc.display());
        return;
    }

    let temp = tempdir().expect("temp dir");
    let input_path = temp.path().join("fixture.md");
    fs::write(&input_path, FIXTURE_MARKDOWN).expect("markdown fixture written");
    let output_path = temp.path().join("fixture.docx");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "md2docx",
            input_path.to_str().expect("utf8 path"),
            "-o",
            output_path.to_str().expect("utf8 path"),
            "--pandoc",
            pandoc.to_str().expect("utf8 path"),
        ])
        .assert()
        .success();

    assert!(output_path.is_file(), "expected docx output");

    let file = fs::File::open(&output_path).expect("docx readable");
    let mut archive = zip::ZipArchive::new(file).expect("docx is a zip archive");

    let mut document_xml = String::new();
    archive
        .by_name("word/document.xml")
        .expect("word/document.xml exists")
        .read_to_string(&mut document_xml)
        .expect("document.xml readable");

    assert!(
        document_xml.contains("m:oMath"),
        "expected native OMML math in document.xml"
    );
    assert!(
        document_xml.contains("<w:drawing>"),
        "expected an embedded drawing in document.xml"
    );

    let media_files = (0..archive.len())
        .filter_map(|index| archive.by_index(index).ok().map(|entry| entry.name().to_string()))
        .filter(|name| name.starts_with("word/media/"))
        .collect::<Vec<_>>();
    assert!(
        media_files.iter().any(|name| name.ends_with(".png")),
        "expected an embedded PNG for the mermaid diagram, found {media_files:?}"
    );
}

#[test]
fn md2docx_missing_input_fails() {
    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args(["md2docx", "D:/definitely/missing/file.md"])
        .assert()
        .failure();
}
