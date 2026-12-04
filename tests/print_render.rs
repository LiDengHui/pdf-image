use std::path::{Path, PathBuf};

use lopdf::{Document as LoDocument, Object, dictionary};
use pdf_to_image::render::{page_count, render_page_png};
use tempfile::tempdir;

#[test]
fn render_page_png_writes_requested_width_and_keeps_aspect_ratio() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "render", &[(100.0, 200.0), (300.0, 100.0)]);
    let output = temp.path().join("page-2.png");

    let (width, height) = render_page_png(&input, 1, 600, &output, false).expect("render succeeds");

    assert!(output.is_file());
    let image = image::open(&output).expect("png readable");
    assert_eq!((width, height), (image.width(), image.height()));
    assert_eq!(width, 600);
    assert_eq!(height, 200);
}

#[test]
fn render_page_png_rejects_out_of_range_page() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "range", &[(100.0, 200.0)]);
    let output = temp.path().join("page-9.png");

    assert!(render_page_png(&input, 9, 400, &output, false).is_err());
    assert!(!output.exists());
}

#[test]
fn render_page_png_can_write_jpeg() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "jpeg", &[(100.0, 200.0)]);
    let output = temp.path().join("thumb.jpg");

    render_page_png(&input, 0, 120, &output, true).expect("render succeeds");

    let bytes = std::fs::read(&output).expect("thumb readable");
    assert_eq!(&bytes[..2], &[0xFF, 0xD8], "expected JPEG magic");
}

#[test]
fn page_count_matches_document_pages() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "count", &[(100.0, 200.0); 5]);

    assert_eq!(page_count(&input).unwrap(), 5);
}

fn write_fixture_pdf(root: &Path, stem: &str, pages: &[(f32, f32)]) -> PathBuf {
    let mut doc = LoDocument::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut refs = Vec::new();
    for (width, height) in pages {
        let id = doc.new_object_id();
        refs.push(Object::Reference(id));
        doc.objects.insert(
            id,
            Object::Dictionary(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![
                    0.into(),
                    0.into(),
                    (*width as i64).into(),
                    (*height as i64).into()
                ],
                "Resources" => dictionary! {},
                "Contents" => Object::Null
            }),
        );
    }
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => refs,
            "Count" => pages.len() as i64
        }),
    );
    let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    let path = root.join(format!("{stem}.pdf"));
    doc.save(&path).expect("fixture pdf written");
    path
}
