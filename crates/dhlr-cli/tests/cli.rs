use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use clap::Parser;
use image::GenericImageView;
use justpdf::{DocumentBuilder, PageBuilder};
use tempfile::tempdir;

#[test]
fn cli_parses_dhlr_subcommands() {
    let pdf2image = dhlr_cli::Cli::parse_from(["dhlr", "p2i", "fixture.pdf"]);
    let image2pdf = dhlr_cli::Cli::parse_from([
        "dhlr",
        "i2p",
        "page-1.png",
        "page-2.png",
        "--output",
        "merged.pdf",
        "--dpi",
        "150",
        "--page-size",
        "a4",
    ]);
    let image_merge = dhlr_cli::Cli::parse_from([
        "dhlr",
        "img-merge",
        "page-1.png",
        "page-2.png",
        "--output",
        "merged.png",
    ]);
    let image_crop = dhlr_cli::Cli::parse_from([
        "dhlr",
        "img-crop",
        "page-1.png",
        "--output",
        "cropped.png",
        "--crop-type",
        "ellipse",
        "--x",
        "12",
        "--y",
        "20",
        "--w",
        "88",
        "--h",
        "120",
    ]);
    let add_path = dhlr_cli::Cli::parse_from(["dhlr", "add-path"]);

    match pdf2image.command {
        dhlr_cli::Command::P2I(args) => {
            assert_eq!(args.input, PathBuf::from("fixture.pdf"));
            assert_eq!(args.dpi, 100.0);
        }
        other => panic!("expected pdf2image command, got {other:?}"),
    }

    match image2pdf.command {
        dhlr_cli::Command::I2P(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("page-1.png"), PathBuf::from("page-2.png")]
            );
            assert_eq!(args.output, Some(PathBuf::from("merged.pdf")));
            assert_eq!(args.dpi, 150.0);
            assert_eq!(args.page_size, dhlr_cli::ImagePdfPageSizeArg::A4);
        }
        other => panic!("expected image2pdf command, got {other:?}"),
    }

    match image_merge.command {
        dhlr_cli::Command::ImgMerge(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("page-1.png"), PathBuf::from("page-2.png")]
            );
            assert_eq!(args.output, PathBuf::from("merged.png"));
        }
        other => panic!("expected img-merge command, got {other:?}"),
    }

    match image_crop.command {
        dhlr_cli::Command::ImgCrop(args) => {
            assert_eq!(args.input, PathBuf::from("page-1.png"));
            assert_eq!(args.output, PathBuf::from("cropped.png"));
            assert_eq!(args.crop_type, dhlr_cli::CropTypeArg::Ellipse);
            assert_eq!(args.x, 12);
            assert_eq!(args.y, 20);
            assert_eq!(args.w, 88);
            assert_eq!(args.h, 120);
        }
        other => panic!("expected img-crop command, got {other:?}"),
    }

    match add_path.command {
        dhlr_cli::Command::AddPath => {}
        other => panic!("expected add-path command, got {other:?}"),
    }
}

#[test]
fn cli_parses_pdf_merge_and_split() {
    let merge =
        dhlr_cli::Cli::parse_from(["dhlr", "pdf-merge", "a.pdf", "b.pdf", "-o", "merged.pdf"]);
    let split = dhlr_cli::Cli::parse_from([
        "dhlr",
        "pdf-split",
        "input.pdf",
        "-o",
        "split-output",
        "--pages",
        "3,1,8,3",
    ]);

    match merge.command {
        dhlr_cli::Command::PdfMerge(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")]
            );
            assert_eq!(args.output, PathBuf::from("merged.pdf"));
        }
        other => panic!("expected pdf-merge command, got {other:?}"),
    }

    match split.command {
        dhlr_cli::Command::PdfSplit(args) => {
            assert_eq!(args.input, PathBuf::from("input.pdf"));
            assert_eq!(args.output, PathBuf::from("split-output"));
            assert_eq!(args.pages.as_deref(), Some("3,1,8,3"));
        }
        other => panic!("expected pdf-split command, got {other:?}"),
    }
}

#[test]
fn missing_input_fails() {
    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args(["p2i", "D:/definitely/missing/file.pdf"])
        .assert()
        .failure();
}

#[test]
fn default_dpi_is_100() {
    let cli = dhlr_cli::Cli::parse_from(["dhlr", "p2i", "fixture.pdf"]);

    match cli.command {
        dhlr_cli::Command::P2I(args) => assert_eq!(args.dpi, 100.0),
        other => panic!("expected pdf2image command, got {other:?}"),
    }
}

#[test]
fn pages_mode_writes_all_pages() {
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(
        temp.path(),
        "sample",
        &[(120.0, 200.0), (120.0, 200.0), (120.0, 200.0)],
    );
    let output_dir = temp.path().join("output");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "p2i",
            pdf_path.to_str().expect("utf8 path"),
            "--mode",
            "pages",
            "--dpi",
            "72",
            "--output",
            output_dir.to_str().expect("utf8 path"),
            "--threads",
            "1",
        ])
        .assert()
        .success();

    for name in ["page-0001.png", "page-0002.png", "page-0003.png"] {
        assert!(output_dir.join(name).is_file(), "expected {}", name);
    }
}

#[test]
fn successful_runs_stay_quiet_when_stderr_is_not_a_tty() {
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(temp.path(), "quiet", &[(120.0, 200.0), (120.0, 200.0)]);
    let output_dir = temp.path().join("quiet-output");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "p2i",
            pdf_path.to_str().expect("utf8 path"),
            "--mode",
            "grid",
            "--dpi",
            "72",
            "--output",
            output_dir.to_str().expect("utf8 path"),
            "--threads",
            "1",
        ])
        .assert()
        .success()
        .stderr("");
}

#[test]
fn default_mode_is_grid() {
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(
        temp.path(),
        "grid-default",
        &[(120.0, 200.0), (120.0, 200.0), (120.0, 200.0)],
    );
    let output_dir = temp.path().join("grid-output");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "p2i",
            pdf_path.to_str().expect("utf8 path"),
            "--dpi",
            "72",
            "--output",
            output_dir.to_str().expect("utf8 path"),
            "--threads",
            "1",
        ])
        .assert()
        .success();

    let output_path = output_dir.join("grid-default-grid.png");
    assert!(output_path.is_file(), "expected grid PNG");

    let image = image::open(output_path).expect("grid png readable");
    assert_eq!(image.dimensions(), (120, 600));
}

#[test]
fn columns_change_grid_dimensions() {
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(
        temp.path(),
        "grid-columns",
        &[(120.0, 200.0), (120.0, 200.0), (120.0, 200.0)],
    );
    let output_dir = temp.path().join("grid-columns-output");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "p2i",
            pdf_path.to_str().expect("utf8 path"),
            "--dpi",
            "72",
            "--columns",
            "2",
            "--output",
            output_dir.to_str().expect("utf8 path"),
            "--threads",
            "1",
        ])
        .assert()
        .success();

    let output_path = output_dir.join("grid-columns-grid.png");
    let image = image::open(output_path).expect("grid png readable");
    assert_eq!(image.dimensions(), (240, 400));
}

fn write_fixture_pdf(root: &Path, stem: &str, page_sizes: &[(f32, f32)]) -> PathBuf {
    let mut doc = DocumentBuilder::new();
    let font = doc.add_standard_font("Helvetica");

    for (index, (width, height)) in page_sizes.iter().enumerate() {
        let mut page = PageBuilder::new(f64::from(*width), f64::from(*height));
        page.add_font(&font, "Helvetica");
        page.begin_text();
        page.set_font(&font, 18.0);
        page.move_to(24.0, f64::from(*height) - 32.0);
        page.show_text(&format!("Page {}", index + 1));
        page.end_text();
        doc.add_page(page);
    }

    let pdf_path = root.join(format!("{stem}.pdf"));
    fs::write(&pdf_path, doc.build().expect("fixture pdf")).expect("pdf fixture written");
    pdf_path
}

#[test]
fn cli_parses_pdf_layout_and_print() {
    let layout = dhlr_cli::Cli::parse_from([
        "dhlr",
        "pdf-layout",
        "input.pdf",
        "-o",
        "out.pdf",
        "--pages",
        "1-3,5",
        "--rule",
        "4:landscape,a4",
    ]);
    let print = dhlr_cli::Cli::parse_from([
        "dhlr",
        "pdf-print",
        "input.pdf",
        "--rule",
        "1-2:portrait,a4",
        "--printer",
        "Office",
        "--copies",
        "2",
    ]);

    match layout.command {
        dhlr_cli::Command::PdfLayout(args) => {
            assert_eq!(args.input, PathBuf::from("input.pdf"));
            assert_eq!(args.output, PathBuf::from("out.pdf"));
            assert_eq!(args.pages.as_deref(), Some("1-3,5"));
            assert_eq!(args.rules, vec!["4:landscape,a4".to_string()]);
        }
        other => panic!("expected pdf-layout command, got {other:?}"),
    }

    match print.command {
        dhlr_cli::Command::PdfPrint(args) => {
            assert_eq!(args.input, PathBuf::from("input.pdf"));
            assert_eq!(args.rules, vec!["1-2:portrait,a4".to_string()]);
            assert_eq!(args.printer.as_deref(), Some("Office"));
            assert_eq!(args.copies, 2);
        }
        other => panic!("expected pdf-print command, got {other:?}"),
    }
}

#[test]
fn pdf_layout_writes_mixed_orientation_pages() {
    let temp = tempdir().expect("temp dir");
    let input = write_lopdf_fixture(temp.path(), "mixed", &[(595.0, 842.0), (595.0, 842.0)]);
    let output = temp.path().join("print.pdf");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "pdf-layout",
            input.to_str().expect("utf8 path"),
            "-o",
            output.to_str().expect("utf8 path"),
            "--rule",
            "1:landscape,a4",
            "--rule",
            "2:portrait,a4",
        ])
        .assert()
        .success();

    let sizes = dhlr_core::print::page_sizes(&output).expect("output readable");
    assert_eq!(sizes.len(), 2);
    assert!((sizes[0].width - 841.89).abs() < 0.1);
    assert!((sizes[0].height - 595.28).abs() < 0.1);
    assert!((sizes[1].width - 595.28).abs() < 0.1);
    assert!((sizes[1].height - 841.89).abs() < 0.1);
    assert_eq!(sizes[0].rotation, 0);
    assert_eq!(sizes[1].rotation, 0);
}

#[test]
fn pdf_layout_reads_rules_file() {
    let temp = tempdir().expect("temp dir");
    let input = write_lopdf_fixture(temp.path(), "rules", &[(595.0, 842.0), (595.0, 842.0)]);
    let output = temp.path().join("print.pdf");
    let rules = temp.path().join("rules.json");
    fs::write(
        &rules,
        r#"{
            "pages": "2",
            "rules": [
                { "pages": "2", "orientation": "landscape", "paper": "a4" }
            ],
            "default": {}
        }"#,
    )
    .expect("rules written");

    Command::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "pdf-layout",
            input.to_str().expect("utf8 path"),
            "-o",
            output.to_str().expect("utf8 path"),
            "--rules-file",
            rules.to_str().expect("utf8 path"),
        ])
        .assert()
        .success();

    let sizes = dhlr_core::print::page_sizes(&output).expect("output readable");
    assert_eq!(sizes.len(), 1);
    assert!((sizes[0].width - 841.89).abs() < 0.1);
    assert!((sizes[0].height - 595.28).abs() < 0.1);
}

fn write_lopdf_fixture(root: &Path, stem: &str, page_sizes: &[(f32, f32)]) -> PathBuf {
    use lopdf::{Document, Object, Stream};

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut refs = Vec::new();
    for (width, height) in page_sizes {
        let page_id = doc.new_object_id();
        refs.push(Object::Reference(page_id));
        let content_id = doc.add_object(Object::Stream(Stream::new(
            lopdf::dictionary!(),
            format!("q 0 0 {width} {height} re S Q").into_bytes(),
        )));
        doc.objects.insert(
            page_id,
            Object::Dictionary(lopdf::dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![
                    0.into(),
                    0.into(),
                    Object::Real(*width),
                    Object::Real(*height)
                ],
                "Resources" => lopdf::dictionary! {},
                "Contents" => content_id
            }),
        );
    }
    doc.objects.insert(
        pages_id,
        Object::Dictionary(lopdf::dictionary! {
            "Type" => "Pages",
            "Kids" => refs,
            "Count" => page_sizes.len() as i64
        }),
    );
    let catalog_id = doc.add_object(lopdf::dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog_id);
    let path = root.join(format!("{stem}.pdf"));
    doc.save(&path).expect("fixture pdf written");
    path
}
