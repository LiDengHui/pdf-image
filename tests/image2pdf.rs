use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command as AssertCommand;
use image::{ImageBuffer, Rgba};
use lopdf::Document as LoDocument;
use pdf_to_image::image2pdf::collect_image_paths;
use pdf_to_image::progress::NoopProgressSink;
use pdf_to_image::{Cli, Command, Image2PdfArgs, ImagePdfPageSize, run_with_progress};
use printpdf::{PdfDocument, PdfParseOptions};
use tempfile::tempdir;

#[test]
fn directory_input_is_sorted_by_filename() {
    let temp = tempdir().expect("temp dir");
    let image_dir = temp.path().join("images");
    fs::create_dir_all(&image_dir).expect("image dir created");

    let b = create_fixture_image(&image_dir, "b-page.png", [255, 0, 0, 255]);
    let a = create_fixture_image(&image_dir, "a-page.png", [0, 255, 0, 255]);
    let c = create_fixture_image(&image_dir, "c-page.png", [0, 0, 255, 255]);

    let paths = collect_image_paths(&Image2PdfArgs {
        inputs: vec![image_dir],
        output: Some(temp.path().join("merged.pdf")),
        dpi: 300.0,
        page_size: ImagePdfPageSize::Original,
    })
    .expect("directory inputs resolve");

    assert_eq!(paths, vec![a, b, c]);
}

#[test]
fn file_inputs_preserve_command_line_order() {
    let temp = tempdir().expect("temp dir");
    let first = create_fixture_image(temp.path(), "first.png", [255, 0, 0, 255]);
    let second = create_fixture_image(temp.path(), "second.png", [0, 255, 0, 255]);
    let third = create_fixture_image(temp.path(), "third.png", [0, 0, 255, 255]);

    let paths = collect_image_paths(&Image2PdfArgs {
        inputs: vec![second.clone(), first.clone(), third.clone()],
        output: Some(temp.path().join("merged.pdf")),
        dpi: 300.0,
        page_size: ImagePdfPageSize::Original,
    })
    .expect("file inputs resolve");

    assert_eq!(paths, vec![second, first, third]);
}

#[test]
fn mixed_directory_and_file_inputs_fail() {
    let temp = tempdir().expect("temp dir");
    let image_dir = temp.path().join("images");
    fs::create_dir_all(&image_dir).expect("image dir created");
    let file = create_fixture_image(temp.path(), "standalone.png", [255, 0, 0, 255]);

    let error = collect_image_paths(&Image2PdfArgs {
        inputs: vec![image_dir, file],
        output: Some(temp.path().join("merged.pdf")),
        dpi: 300.0,
        page_size: ImagePdfPageSize::Original,
    })
    .expect_err("mixed inputs should fail");

    assert_eq!(
        error.to_string(),
        "image2pdf inputs must be either one directory or one or more image files"
    );
}

#[test]
fn image2pdf_writes_pdf_from_images() {
    let temp = tempdir().expect("temp dir");
    let first = create_fixture_image(temp.path(), "page-1.png", [255, 0, 0, 255]);
    let second = create_fixture_image(temp.path(), "page-2.png", [0, 255, 0, 255]);
    let output = temp.path().join("merged.pdf");
    let progress = NoopProgressSink;

    run_with_progress(
        Cli {
            command: Command::I2P(Image2PdfArgs {
                inputs: vec![first, second],
                output: Some(output.clone()),
                dpi: 300.0,
                page_size: ImagePdfPageSize::Original,
            }),
        },
        &progress,
    )
    .expect("image2pdf succeeds");

    assert!(output.is_file(), "expected output pdf");

    let bytes = fs::read(&output).expect("pdf bytes readable");
    let mut warnings = Vec::new();
    let parsed =
        PdfDocument::parse(&bytes, &PdfParseOptions::default(), &mut warnings).expect("pdf parses");
    assert_eq!(parsed.page_count(), 2);
}

#[test]
fn image2pdf_success_stays_quiet_when_stderr_is_not_a_tty() {
    let temp = tempdir().expect("temp dir");
    let first = create_fixture_image(temp.path(), "page-1.png", [255, 0, 0, 255]);
    let second = create_fixture_image(temp.path(), "page-2.png", [0, 255, 0, 255]);
    let output = temp.path().join("merged.pdf");

    AssertCommand::cargo_bin("dhlr")
        .expect("binary exists")
        .args([
            "i2p",
            first.to_str().expect("utf8 path"),
            second.to_str().expect("utf8 path"),
            "--output",
            output.to_str().expect("utf8 path"),
        ])
        .assert()
        .success()
        .stderr("");
}

#[test]
fn image2pdf_dpi_changes_original_page_size() {
    let temp = tempdir().expect("temp dir");
    let image = create_fixture_image(temp.path(), "page.png", [255, 0, 0, 255]);
    let output_300 = temp.path().join("merged-300.pdf");
    let output_150 = temp.path().join("merged-150.pdf");

    run_with_progress(
        Cli {
            command: Command::I2P(Image2PdfArgs {
                inputs: vec![image.clone()],
                output: Some(output_300.clone()),
                dpi: 300.0,
                page_size: ImagePdfPageSize::Original,
            }),
        },
        &NoopProgressSink,
    )
    .expect("image2pdf at 300 dpi succeeds");

    run_with_progress(
        Cli {
            command: Command::I2P(Image2PdfArgs {
                inputs: vec![image],
                output: Some(output_150.clone()),
                dpi: 150.0,
                page_size: ImagePdfPageSize::Original,
            }),
        },
        &NoopProgressSink,
    )
    .expect("image2pdf at 150 dpi succeeds");

    let (width_300, height_300) = load_first_page_size_points(&output_300);
    let (width_150, height_150) = load_first_page_size_points(&output_150);

    assert!(
        width_150 > width_300 * 1.9,
        "expected lower dpi to create a larger page"
    );
    assert!(
        height_150 > height_300 * 1.9,
        "expected lower dpi to create a larger page"
    );
}

#[test]
fn image2pdf_a4_page_size_writes_a4_page() {
    let temp = tempdir().expect("temp dir");
    let image = create_fixture_image(temp.path(), "page.png", [255, 0, 0, 255]);
    let output = temp.path().join("merged-a4.pdf");

    run_with_progress(
        Cli {
            command: Command::I2P(Image2PdfArgs {
                inputs: vec![image],
                output: Some(output.clone()),
                dpi: 300.0,
                page_size: ImagePdfPageSize::A4,
            }),
        },
        &NoopProgressSink,
    )
    .expect("image2pdf with a4 page succeeds");

    let (width, height) = load_first_page_size_points(&output);
    assert!(
        (width - 595.0).abs() < 2.0,
        "expected A4 width near 595pt, got {width}"
    );
    assert!(
        (height - 842.0).abs() < 2.0,
        "expected A4 height near 842pt, got {height}"
    );
}

#[test]
fn default_output_follows_the_first_input() {
    let temp = tempdir().expect("temp dir");
    let image_path = create_fixture_image(temp.path(), "page-1.png", [10, 20, 30, 255]);
    let directory = temp.path().join("pages");
    fs::create_dir_all(&directory).expect("image dir created");
    create_fixture_image(&directory, "page-2.png", [40, 50, 60, 255]);

    let resolve = |inputs: Vec<PathBuf>| {
        pdf_to_image::image2pdf::resolve_output(&Image2PdfArgs {
            inputs,
            output: None,
            dpi: 300.0,
            page_size: ImagePdfPageSize::Original,
        })
        .expect("output resolved")
    };

    assert_eq!(resolve(vec![image_path]), temp.path().join("page-1.pdf"));
    assert_eq!(resolve(vec![directory]), temp.path().join("pages.pdf"));
}

#[test]
fn explicit_output_still_has_to_end_with_pdf() {
    let temp = tempdir().expect("temp dir");
    let image_path = create_fixture_image(temp.path(), "page-1.png", [10, 20, 30, 255]);

    let result = pdf_to_image::image2pdf::resolve_output(&Image2PdfArgs {
        inputs: vec![image_path],
        output: Some(temp.path().join("merged.png")),
        dpi: 300.0,
        page_size: ImagePdfPageSize::Original,
    });

    assert!(result.is_err(), "expected a non-pdf output to be rejected");
}

fn create_fixture_image(root: &Path, name: &str, rgba: [u8; 4]) -> PathBuf {
    let path = root.join(name);
    let image = ImageBuffer::from_pixel(120, 200, Rgba(rgba));
    image.save(&path).expect("image fixture written");
    path
}

fn load_first_page_size_points(path: &Path) -> (f32, f32) {
    let document = LoDocument::load(path).expect("pdf loads");
    let (_, page_id) = document
        .get_pages()
        .into_iter()
        .next()
        .expect("at least one page");
    let page = document
        .get_object(page_id)
        .expect("page object")
        .as_dict()
        .expect("page dict");
    let media_box = page
        .get(b"MediaBox")
        .expect("MediaBox")
        .as_array()
        .expect("MediaBox array");
    let width = object_as_f32(&media_box[2]) - object_as_f32(&media_box[0]);
    let height = object_as_f32(&media_box[3]) - object_as_f32(&media_box[1]);
    (width, height)
}

fn object_as_f32(object: &lopdf::Object) -> f32 {
    match object {
        lopdf::Object::Integer(value) => *value as f32,
        lopdf::Object::Real(value) => *value,
        other => panic!("unexpected numeric object: {other:?}"),
    }
}
