use std::path::{Path, PathBuf};

use dhlr_core::print_layout::{
    Orientation, PageRule, PaperSize, PrintSpec, ScaleMode, compile_print_document,
    parse_page_rule,
};
use lopdf::{Document as LoDocument, Object, Stream, dictionary};
use tempfile::tempdir;

#[test]
fn default_spec_preserves_page_sizes() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "keep",
        &[(100.0, 200.0, 0), (300.0, 400.0, 0), (200.0, 100.0, 0)],
    );
    let output = temp.path().join("out.pdf");

    let summary = compile_print_document(&input, &PrintSpec::default(), &output)
        .expect("compile succeeds");

    assert_eq!(summary.source_pages, vec![1, 2, 3]);
    assert_eq!(summary.output_pages, 3);
    assert_eq!(
        page_boxes(&output),
        vec![(100.0, 200.0, 0), (300.0, 400.0, 0), (200.0, 100.0, 0)]
    );
}

#[test]
fn rules_can_mix_orientation_and_later_rules_override() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "mixed",
        &[(200.0, 300.0, 0), (200.0, 300.0, 0), (200.0, 300.0, 0), (200.0, 300.0, 0)],
    );
    let output = temp.path().join("out.pdf");
    let spec = PrintSpec {
        pages: "1,3,4".to_string(),
        rules: vec![
            PageRule {
                pages: "1-4".to_string(),
                orientation: Orientation::Landscape,
                paper: PaperSize::A4,
                ..PageRule::default()
            },
            PageRule {
                pages: "3".to_string(),
                orientation: Orientation::Portrait,
                paper: PaperSize::A4,
                ..PageRule::default()
            },
        ],
        default: PageRule::default(),
    };

    let summary = compile_print_document(&input, &spec, &output).expect("compile succeeds");

    assert_eq!(summary.source_pages, vec![1, 3, 4]);
    let boxes = page_boxes(&output);
    assert_eq!(boxes.len(), 3);
    assert_close(boxes[0].0, a4().1);
    assert_close(boxes[0].1, a4().0);
    assert_close(boxes[1].0, a4().0);
    assert_close(boxes[1].1, a4().1);
    assert_close(boxes[2].0, a4().1);
    assert_close(boxes[2].1, a4().0);
    assert!(boxes.iter().all(|(_, _, rotation)| *rotation == 0));
}

#[test]
fn auto_rotation_turns_landscape_content_into_portrait_paper() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "rotate", &[(200.0, 100.0, 0)]);
    let output = temp.path().join("out.pdf");
    let spec = PrintSpec {
        pages: "all".to_string(),
        rules: Vec::new(),
        default: PageRule {
            paper: PaperSize::A4,
            orientation: Orientation::Portrait,
            ..PageRule::default()
        },
    };

    compile_print_document(&input, &spec, &output).expect("compile succeeds");

    let boxes = page_boxes(&output);
    assert_close(boxes[0].0, a4().0);
    assert_close(boxes[0].1, a4().1);
    let matrix = first_content_matrix(&output);
    let factor = (a4().0 / 100.0_f32).min(a4().1 / 200.0_f32);
    assert_close(matrix[0], 0.0);
    assert_close(matrix[1], factor);
    assert_close(matrix[2], -factor);
    assert_close(matrix[3], 0.0);
    assert_close(matrix[4], factor * 100.0 + (a4().0 - factor * 100.0) / 2.0);
    assert_close(matrix[5], (a4().1 - factor * 200.0) / 2.0);
}

#[test]
fn source_page_rotation_is_baked_into_content() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "baked", &[(100.0, 200.0, 90)]);
    let output = temp.path().join("out.pdf");

    compile_print_document(&input, &PrintSpec::default(), &output).expect("compile succeeds");

    let boxes = page_boxes(&output);
    assert_close(boxes[0].0, 200.0);
    assert_close(boxes[0].1, 100.0);
    assert_eq!(boxes[0].2, 0);
    let matrix = first_content_matrix(&output);
    assert_close(matrix[0], 0.0);
    assert_close(matrix[1], -1.0);
    assert_close(matrix[2], 1.0);
    assert_close(matrix[3], 0.0);
    assert_close(matrix[4], 0.0);
    assert_close(matrix[5], 100.0);
}

#[test]
fn percent_scale_centers_content_on_page() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "percent", &[(100.0, 100.0, 0)]);
    let output = temp.path().join("out.pdf");
    let spec = PrintSpec {
        pages: "all".to_string(),
        rules: Vec::new(),
        default: PageRule {
            scale: ScaleMode::Percent(50.0),
            ..PageRule::default()
        },
    };

    compile_print_document(&input, &spec, &output).expect("compile succeeds");

    let matrix = first_content_matrix(&output);
    assert_close(matrix[0], 0.5);
    assert_close(matrix[3], 0.5);
    assert_close(matrix[4], 25.0);
    assert_close(matrix[5], 25.0);
}

#[test]
fn oversized_margin_is_rejected() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "margin", &[(100.0, 100.0, 0)]);
    let output = temp.path().join("out.pdf");
    let spec = PrintSpec {
        pages: "all".to_string(),
        rules: Vec::new(),
        default: PageRule {
            margin_mm: 200.0,
            ..PageRule::default()
        },
    };

    assert!(compile_print_document(&input, &spec, &output).is_err());
    assert!(!output.exists());
}

#[test]
fn invalid_rule_selector_is_rejected() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "bad-rule", &[(100.0, 200.0, 0)]);
    let output = temp.path().join("out.pdf");
    let spec = PrintSpec {
        pages: "all".to_string(),
        rules: vec![PageRule {
            pages: "1-x".to_string(),
            ..PageRule::default()
        }],
        default: PageRule::default(),
    };

    assert!(compile_print_document(&input, &spec, &output).is_err());
}

#[test]
fn nonstandard_trailer_pdf_is_normalized_through_pdfium() {
    use justpdf::{DocumentBuilder, PageBuilder};

    let temp = tempdir().expect("temp dir");
    let mut just = DocumentBuilder::new();
    let font = just.add_standard_font("Helvetica");
    let mut page = PageBuilder::new(400.0, 600.0);
    page.add_font(&font, "Helvetica");
    page.begin_text();
    page.set_font(&font, 18.0);
    page.move_to(24.0, 568.0);
    page.show_text("Hello justpdf");
    page.end_text();
    just.add_page(page);
    let input = temp.path().join("justpdf.pdf");
    std::fs::write(&input, just.build().expect("justpdf build")).expect("fixture written");
    assert!(
        LoDocument::load(&input).is_err(),
        "fixture should fail strict lopdf parsing"
    );

    let output = temp.path().join("out.pdf");
    let spec = PrintSpec {
        pages: "all".to_string(),
        rules: Vec::new(),
        default: PageRule {
            paper: PaperSize::A4,
            orientation: Orientation::Portrait,
            ..PageRule::default()
        },
    };
    let summary = compile_print_document(&input, &spec, &output)
        .expect("nonstandard trailer pdf should be normalized and compiled");

    assert_eq!(summary.source_pages, vec![1]);
    let boxes = page_boxes(&output);
    assert_eq!(boxes.len(), 1);
    assert_close(boxes[0].0, a4().0);
    assert_close(boxes[0].1, a4().1);
    let document = LoDocument::load(&output).expect("output readable");
    let page_id = *document.get_pages().get(&1).expect("first page");
    let content = document
        .get_page_content(page_id)
        .expect("page content readable");
    let text = String::from_utf8_lossy(&content);
    assert!(
        text.contains("Hello justpdf"),
        "vector text should survive normalization, got {text:?}"
    );
}

#[test]
fn parse_page_rule_supports_cli_syntax() {
    let rule = parse_page_rule("1-3,5:landscape,a4,shrink,margin=10,rotate=90").unwrap();
    assert_eq!(rule.pages, "1-3,5");
    assert_eq!(rule.orientation, Orientation::Landscape);
    assert_eq!(rule.paper, PaperSize::A4);
    assert!(matches!(rule.scale, ScaleMode::Shrink));
    assert_eq!(rule.margin_mm, 10.0);
    assert_eq!(rule.rotate, Some(90));

    let percent = parse_page_rule("odd:竖版,percent=80").unwrap();
    assert_eq!(percent.pages, "odd");
    assert_eq!(percent.orientation, Orientation::Portrait);
    assert!(matches!(percent.scale, ScaleMode::Percent(value) if (value - 80.0).abs() < f32::EPSILON));

    assert!(parse_page_rule("1-3").is_err());
    assert!(parse_page_rule("1-3:landscape,unknown").is_err());
    assert!(parse_page_rule("1-3:rotate=45").is_err());
    assert!(parse_page_rule("1-3:margin=-1").is_err());
}

fn a4() -> (f32, f32) {
    (210.0 * 72.0 / 25.4, 297.0 * 72.0 / 25.4)
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.02,
        "expected {expected}, got {actual}"
    );
}

fn page_boxes(path: &Path) -> Vec<(f32, f32, i64)> {
    let document = LoDocument::load(path).expect("output readable");
    document
        .get_pages()
        .into_values()
        .map(|page_id| {
            let page = document
                .get_object(page_id)
                .expect("page exists")
                .as_dict()
                .expect("page dict");
            let media = page
                .get(b"MediaBox")
                .expect("MediaBox")
                .as_array()
                .expect("MediaBox array");
            let width = number(&media[2]) - number(&media[0]);
            let height = number(&media[3]) - number(&media[1]);
            let rotation = page
                .get(b"Rotate")
                .ok()
                .and_then(|value| value.as_i64().ok())
                .unwrap_or(0);
            (width, height, rotation)
        })
        .collect()
}

fn first_content_matrix(path: &Path) -> [f32; 6] {
    let document = LoDocument::load(path).expect("output readable");
    let page_id = *document.get_pages().get(&1).expect("first page");
    let page = document
        .get_object(page_id)
        .expect("page exists")
        .as_dict()
        .expect("page dict");
    let contents = page
        .get(b"Contents")
        .expect("Contents")
        .as_array()
        .expect("Contents array");
    let first_id = contents[0].as_reference().expect("stream reference");
    let stream = document
        .get_object(first_id)
        .expect("prefix stream")
        .as_stream()
        .expect("prefix stream object");
    let bytes = if stream.dict.get(b"Filter").is_ok() {
        stream.decompressed_content().expect("decompressed")
    } else {
        stream.content.clone()
    };
    let text = String::from_utf8(bytes).expect("utf8 prefix");
    let line = text
        .lines()
        .find(|line| line.trim_end().ends_with(" cm"))
        .expect("cm line");
    let parts = line
        .split_whitespace()
        .take(6)
        .map(|part| part.parse::<f32>().expect("matrix number"))
        .collect::<Vec<_>>();
    assert_eq!(parts.len(), 6);
    [
        parts[0], parts[1], parts[2], parts[3], parts[4], parts[5],
    ]
}

fn number(object: &Object) -> f32 {
    match object {
        Object::Integer(value) => *value as f32,
        Object::Real(value) => *value,
        _ => 0.0,
    }
}

fn write_fixture_pdf(root: &Path, stem: &str, pages: &[(f32, f32, i64)]) -> PathBuf {
    let mut doc = LoDocument::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut refs = Vec::new();
    for (width, height, rotation) in pages {
        let page_id = doc.new_object_id();
        refs.push(Object::Reference(page_id));
        let content = format!("q 0 0 {width} {height} re S Q");
        let content_id = doc.add_object(Object::Stream(Stream::new(
            dictionary!(),
            content.into_bytes(),
        )));
        doc.objects.insert(
            page_id,
            Object::Dictionary(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![
                    0.into(),
                    0.into(),
                    Object::Real(*width),
                    Object::Real(*height)
                ],
                "Rotate" => *rotation,
                "Resources" => dictionary! {},
                "Contents" => content_id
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
    let path = root.join(format!("{stem}.pdf"));
    doc.save(&path).expect("fixture pdf written");
    path
}
