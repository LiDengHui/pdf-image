use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use justpdf::{DocumentBuilder, PageBuilder};
use pdf_to_image::progress::{PageProgress, ProgressEvent, ProgressSink};
use pdf_to_image::render::render_pdf_with_progress;
use pdf_to_image::{Cli, Command, Mode, Pdf2ImageArgs, ThreadCount, run_with_progress};
use tempfile::tempdir;

#[derive(Default)]
struct RecordingProgressSink {
    events: Mutex<Vec<ProgressEvent>>,
}

static PDFIUM_TEST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

impl RecordingProgressSink {
    fn events(&self) -> Vec<ProgressEvent> {
        self.events.lock().expect("events lock").clone()
    }
}

impl ProgressSink for RecordingProgressSink {
    fn on_event(&self, event: ProgressEvent) {
        self.events.lock().expect("events lock").push(event);
    }
}

#[test]
fn render_pdf_reports_progress_for_each_page() {
    let _guard = PDFIUM_TEST_LOCK.lock().expect("pdfium test lock");
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(
        temp.path(),
        "progress",
        &[(120.0, 200.0), (120.0, 200.0), (120.0, 200.0)],
    );
    let sink = RecordingProgressSink::default();

    let pages = render_pdf_with_progress(&pdf_path, 72.0, 1, &sink).expect("render succeeds");

    assert_eq!(pages.len(), 3);
    assert_eq!(
        sink.events(),
        vec![
            ProgressEvent::RenderStarted { total_pages: 3 },
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 1,
                total_items: 3,
            }),
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 2,
                total_items: 3,
            }),
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 3,
                total_items: 3,
            }),
            ProgressEvent::RenderFinished,
        ]
    );
}

#[test]
fn pages_mode_reports_render_then_write_progress() {
    let _guard = PDFIUM_TEST_LOCK.lock().expect("pdfium test lock");
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(
        temp.path(),
        "pages-progress",
        &[(120.0, 200.0), (120.0, 200.0), (120.0, 200.0)],
    );
    let output_dir = temp.path().join("pages-output");
    let sink = RecordingProgressSink::default();

    run_with_progress(
        Cli {
            command: Command::P2I(Pdf2ImageArgs {
                input: pdf_path,
                output: Some(output_dir),
                mode: Mode::Pages,
                columns: 1,
                dpi: 72.0,
                threads: ThreadCount::Fixed(1),
            }),
        },
        &sink,
    )
    .expect("pages mode succeeds");

    assert_eq!(
        sink.events(),
        vec![
            ProgressEvent::RenderStarted { total_pages: 3 },
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 1,
                total_items: 3,
            }),
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 2,
                total_items: 3,
            }),
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 3,
                total_items: 3,
            }),
            ProgressEvent::RenderFinished,
            ProgressEvent::PageWriteStarted { total_pages: 3 },
            ProgressEvent::PageWritten(PageProgress {
                completed_items: 1,
                total_items: 3,
            }),
            ProgressEvent::PageWritten(PageProgress {
                completed_items: 2,
                total_items: 3,
            }),
            ProgressEvent::PageWritten(PageProgress {
                completed_items: 3,
                total_items: 3,
            }),
            ProgressEvent::PageWriteFinished,
        ]
    );
}

#[test]
fn grid_mode_reports_render_compose_and_write_progress() {
    let _guard = PDFIUM_TEST_LOCK.lock().expect("pdfium test lock");
    let temp = tempdir().expect("temp dir");
    let pdf_path = write_fixture_pdf(
        temp.path(),
        "grid-progress",
        &[(120.0, 200.0), (120.0, 200.0), (120.0, 200.0)],
    );
    let output_dir = temp.path().join("grid-output");
    let sink = RecordingProgressSink::default();

    run_with_progress(
        Cli {
            command: Command::P2I(Pdf2ImageArgs {
                input: pdf_path,
                output: Some(output_dir),
                mode: Mode::Grid,
                columns: 1,
                dpi: 72.0,
                threads: ThreadCount::Fixed(1),
            }),
        },
        &sink,
    )
    .expect("grid mode succeeds");

    assert_eq!(
        sink.events(),
        vec![
            ProgressEvent::RenderStarted { total_pages: 3 },
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 1,
                total_items: 3,
            }),
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 2,
                total_items: 3,
            }),
            ProgressEvent::PageRendered(PageProgress {
                completed_items: 3,
                total_items: 3,
            }),
            ProgressEvent::RenderFinished,
            ProgressEvent::GridComposeStarted { total_pages: 3 },
            ProgressEvent::GridComposed(PageProgress {
                completed_items: 1,
                total_items: 3,
            }),
            ProgressEvent::GridComposed(PageProgress {
                completed_items: 2,
                total_items: 3,
            }),
            ProgressEvent::GridComposed(PageProgress {
                completed_items: 3,
                total_items: 3,
            }),
            ProgressEvent::GridComposeFinished,
            ProgressEvent::GridWriteStarted,
            ProgressEvent::GridWriteFinished,
        ]
    );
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
