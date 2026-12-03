use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use clap::Parser;
use image::GenericImageView;
use justpdf::{DocumentBuilder, PageBuilder};
use tempfile::tempdir;

#[test]
fn cli_parses_dhlr_subcommands() {
    let pdf2image = pdf_to_image::Cli::parse_from(["dhlr", "p2i", "fixture.pdf"]);
    let image2pdf = pdf_to_image::Cli::parse_from([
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
    let image_merge = pdf_to_image::Cli::parse_from([
        "dhlr",
        "img-merge",
        "page-1.png",
        "page-2.png",
        "--output",
        "merged.png",
    ]);
    let image_crop = pdf_to_image::Cli::parse_from([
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
    let add_path = pdf_to_image::Cli::parse_from(["dhlr", "add-path"]);

    match pdf2image.command {
        pdf_to_image::Command::P2I(args) => {
            assert_eq!(args.input, PathBuf::from("fixture.pdf"));
            assert_eq!(args.dpi, 100.0);
        }
        other => panic!("expected pdf2image command, got {other:?}"),
    }

    match image2pdf.command {
        pdf_to_image::Command::I2P(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("page-1.png"), PathBuf::from("page-2.png")]
            );
            assert_eq!(args.output, Some(PathBuf::from("merged.pdf")));
            assert_eq!(args.dpi, 150.0);
            assert_eq!(args.page_size, pdf_to_image::ImagePdfPageSize::A4);
        }
        other => panic!("expected image2pdf command, got {other:?}"),
    }

    match image_merge.command {
        pdf_to_image::Command::ImgMerge(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("page-1.png"), PathBuf::from("page-2.png")]
            );
            assert_eq!(args.output, PathBuf::from("merged.png"));
        }
        other => panic!("expected img-merge command, got {other:?}"),
    }

    match image_crop.command {
        pdf_to_image::Command::ImgCrop(args) => {
            assert_eq!(args.input, PathBuf::from("page-1.png"));
            assert_eq!(args.output, PathBuf::from("cropped.png"));
            assert_eq!(args.crop_type, pdf_to_image::CropType::Ellipse);
            assert_eq!(args.x, 12);
            assert_eq!(args.y, 20);
            assert_eq!(args.w, 88);
            assert_eq!(args.h, 120);
        }
        other => panic!("expected img-crop command, got {other:?}"),
    }

    match add_path.command {
        pdf_to_image::Command::AddPath(_args) => {}
        other => panic!("expected add-path command, got {other:?}"),
    }
}

#[test]
fn cli_parses_pdf_merge_and_split() {
    let merge =
        pdf_to_image::Cli::parse_from(["dhlr", "pdf-merge", "a.pdf", "b.pdf", "-o", "merged.pdf"]);
    let split = pdf_to_image::Cli::parse_from([
        "dhlr",
        "pdf-split",
        "input.pdf",
        "-o",
        "split-output",
        "--pages",
        "3,1,8,3",
    ]);

    match merge.command {
        pdf_to_image::Command::PdfMerge(args) => {
            assert_eq!(
                args.inputs,
                vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")]
            );
            assert_eq!(args.output, PathBuf::from("merged.pdf"));
        }
        other => panic!("expected pdf-merge command, got {other:?}"),
    }

    match split.command {
        pdf_to_image::Command::PdfSplit(args) => {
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
    let cli = pdf_to_image::Cli::parse_from(["dhlr", "p2i", "fixture.pdf"]);

    match cli.command {
        pdf_to_image::Command::P2I(args) => assert_eq!(args.dpi, 100.0),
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
