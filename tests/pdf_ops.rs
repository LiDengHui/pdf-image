use std::fs;
use std::path::{Path, PathBuf};

use lopdf::{Document as LoDocument, Object, dictionary};
use pdf_to_image::progress::NoopProgressSink;
use pdf_to_image::{Cli, Command, PdfArgs, run_with_progress};
use tempfile::tempdir;

#[test]
fn merge_pdfs_preserves_input_order() {
    let temp = tempdir().expect("temp dir");
    let first = write_fixture_pdf(temp.path(), "first", &[(100.0, 120.0)]);
    let second = write_fixture_pdf(temp.path(), "second", &[(200.0, 120.0), (200.0, 120.0)]);
    let output = temp.path().join("merged.pdf");

    run_with_progress(
        Cli {
            command: Command::Pdf(PdfArgs {
                merge: true,
                split: false,
                inputs: vec![first, second],
                output: output.clone(),
                pages: None,
            }),
        },
        &NoopProgressSink,
    )
    .expect("merge succeeds");

    let page_widths = load_page_widths(&output);
    assert_eq!(page_widths, vec![100.0, 200.0, 200.0]);
}

#[test]
fn split_without_pages_splits_every_page() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "split-all",
        &[(100.0, 120.0), (110.0, 120.0), (120.0, 120.0)],
    );
    let output_dir = temp.path().join("parts");

    run_with_progress(
        Cli {
            command: Command::Pdf(PdfArgs {
                merge: false,
                split: true,
                inputs: vec![input.clone()],
                output: output_dir.clone(),
                pages: None,
            }),
        },
        &NoopProgressSink,
    )
    .expect("split succeeds");

    let parts = list_pdf_files(&output_dir);
    assert_eq!(
        parts,
        vec![
            output_dir.join("split-all-part-0001.pdf"),
            output_dir.join("split-all-part-0002.pdf"),
            output_dir.join("split-all-part-0003.pdf")
        ]
    );
    assert_eq!(load_page_count(&parts[0]), 1);
    assert_eq!(load_page_count(&parts[1]), 1);
    assert_eq!(load_page_count(&parts[2]), 1);
}

#[test]
fn split_pages_are_sorted_and_out_of_range_values_are_ignored() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "split-markers",
        &[
            (100.0, 120.0),
            (110.0, 120.0),
            (120.0, 120.0),
            (130.0, 120.0),
            (140.0, 120.0),
            (150.0, 120.0),
        ],
    );
    let output_dir = temp.path().join("parts");

    run_with_progress(
        Cli {
            command: Command::Pdf(PdfArgs {
                merge: false,
                split: true,
                inputs: vec![input.clone()],
                output: output_dir.clone(),
                pages: Some("3,1,8,3".to_string()),
            }),
        },
        &NoopProgressSink,
    )
    .expect("split succeeds");

    let parts = list_pdf_files(&output_dir);
    assert_eq!(parts.len(), 3);
    assert_eq!(load_page_count(&parts[0]), 1);
    assert_eq!(load_page_count(&parts[1]), 2);
    assert_eq!(load_page_count(&parts[2]), 3);
}

#[test]
fn split_rejects_page_numbers_below_one() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "split-invalid",
        &[(100.0, 120.0), (110.0, 120.0)],
    );
    let output_dir = temp.path().join("parts");

    let error = run_with_progress(
        Cli {
            command: Command::Pdf(PdfArgs {
                merge: false,
                split: true,
                inputs: vec![input],
                output: output_dir,
                pages: Some("0,1".to_string()),
            }),
        },
        &NoopProgressSink,
    )
    .expect_err("split should fail");

    assert_eq!(error.to_string(), "split page markers must be >= 1");
}

#[test]
fn merge_rejects_non_pdf_input() {
    let temp = tempdir().expect("temp dir");
    let not_pdf = temp.path().join("not-pdf.txt");
    fs::write(&not_pdf, "hello").expect("fixture text file");
    let output = temp.path().join("merged.pdf");

    let error = run_with_progress(
        Cli {
            command: Command::Pdf(PdfArgs {
                merge: true,
                split: false,
                inputs: vec![not_pdf.clone()],
                output,
                pages: None,
            }),
        },
        &NoopProgressSink,
    )
    .expect_err("merge should fail");

    assert_eq!(
        error.to_string(),
        format!("unsupported PDF input: {}", not_pdf.display())
    );
}

fn write_fixture_pdf(root: &Path, stem: &str, page_sizes: &[(f32, f32)]) -> PathBuf {
    let mut doc = LoDocument::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut page_refs = Vec::new();

    for (width, height) in page_sizes {
        let page_id = doc.new_object_id();
        page_refs.push(Object::Reference(page_id));

        let page = dictionary! {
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
        };

        doc.objects.insert(page_id, Object::Dictionary(page));
    }

    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => page_refs,
        "Count" => page_sizes.len() as i64
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();

    let pdf_path = root.join(format!("{stem}.pdf"));
    doc.save(&pdf_path).expect("fixture pdf written");
    pdf_path
}

fn list_pdf_files(output_dir: &Path) -> Vec<PathBuf> {
    let mut files = fs::read_dir(output_dir)
        .expect("output dir exists")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        })
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn load_page_count(path: &Path) -> usize {
    LoDocument::load(path).expect("pdf loads").get_pages().len()
}

fn load_page_widths(path: &Path) -> Vec<f32> {
    let document = LoDocument::load(path).expect("pdf loads");
    let mut widths = Vec::new();

    for (_, page_id) in document.get_pages() {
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
        widths.push(width);
    }

    widths
}

fn object_as_f32(object: &lopdf::Object) -> f32 {
    match object {
        lopdf::Object::Integer(value) => *value as f32,
        lopdf::Object::Real(value) => *value,
        other => panic!("unexpected numeric object: {other:?}"),
    }
}
