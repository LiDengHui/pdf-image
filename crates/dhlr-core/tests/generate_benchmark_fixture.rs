use std::fs;
use std::path::PathBuf;

use justpdf::{Document, DocumentBuilder, PageBuilder};

#[test]
fn generate_large_benchmark_pdf() {
    let page_count = std::env::var("BENCH_PAGE_COUNT")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1000);
    let output = PathBuf::from(format!(
        "D:/dhlx/pdf-to-image/output/pdf/benchmark-{}-pages-rust.pdf",
        page_count
    ));
    fs::create_dir_all(output.parent().expect("parent")).expect("create output dir");

    let mut doc = DocumentBuilder::new();
    let font = doc.add_standard_font("Helvetica");

    for index in 0..page_count {
        let mut page = PageBuilder::new(120.0, 200.0);
        page.add_font(&font, "Helvetica");
        page.begin_text();
        page.set_font(&font, 48.0);
        page.move_to(24.0, 96.0);
        page.show_text(&(index + 1).to_string());
        page.end_text();
        doc.add_page(page);
    }

    fs::write(&output, doc.build().expect("build benchmark pdf")).expect("write benchmark pdf");

    let document = Document::open(&output).expect("re-open benchmark pdf");
    assert_eq!(document.page_count(), page_count);
}
