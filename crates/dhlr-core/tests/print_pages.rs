use std::path::{Path, PathBuf};

use lopdf::{Document as LoDocument, Object, dictionary};
use dhlr_core::print::{
    PageRef, PageSize, compose_pages, extract_pages, page_sizes, parse_page_ranges, print_plan,
};
use tempfile::tempdir;

#[test]
fn parse_page_ranges_accepts_ranges_and_lists() {
    assert_eq!(parse_page_ranges("1-3,5", 10).unwrap(), vec![1, 2, 3, 5]);
    assert_eq!(parse_page_ranges("3,1,2", 10).unwrap(), vec![1, 2, 3]);
    assert_eq!(parse_page_ranges("5-3", 10).unwrap(), vec![3, 4, 5]);
    assert_eq!(parse_page_ranges(" 2 , 4-5 ", 10).unwrap(), vec![2, 4, 5]);
}

#[test]
fn parse_page_ranges_clamps_to_document_and_rejects_junk() {
    assert_eq!(parse_page_ranges("0,99", 5).unwrap(), Vec::<u32>::new());
    assert_eq!(parse_page_ranges("3-99", 5).unwrap(), vec![3, 4, 5]);
    assert_eq!(parse_page_ranges("", 5).unwrap(), Vec::<u32>::new());
    assert!(parse_page_ranges("1-2,x", 5).is_err());
    assert!(parse_page_ranges("1--2", 5).is_err());
}

#[test]
fn page_sizes_reads_media_boxes_without_rendering() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "sizes", &[(100.0, 200.0), (300.0, 400.0)]);

    assert_eq!(
        page_sizes(&input).unwrap(),
        vec![
            PageSize {
                width: 100.0,
                height: 200.0,
                rotation: 0
            },
            PageSize {
                width: 300.0,
                height: 400.0,
                rotation: 0
            },
        ]
    );
}

#[test]
fn page_sizes_swaps_dimensions_for_quarter_turns() {
    let temp = tempdir().expect("temp dir");
    let input = write_rotated_pdf(temp.path(), "rotated", (100.0, 200.0), 90);

    assert_eq!(
        page_sizes(&input).unwrap(),
        vec![PageSize {
            width: 200.0,
            height: 100.0,
            rotation: 90
        }]
    );
}

#[test]
fn extract_pages_keeps_selected_pages_in_order() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "extract",
        &[
            (100.0, 120.0),
            (200.0, 120.0),
            (300.0, 120.0),
            (400.0, 120.0),
        ],
    );
    let output = temp.path().join("selected.pdf");

    extract_pages(&input, &[4, 2], &output).expect("extract succeeds");

    let widths = page_sizes(&output)
        .unwrap()
        .into_iter()
        .map(|size| size.width)
        .collect::<Vec<_>>();
    assert_eq!(widths, vec![200.0, 400.0]);
}

#[test]
fn extract_pages_accepts_nonstandard_trailer_pdf() {
    use justpdf::{DocumentBuilder, PageBuilder};

    let temp = tempdir().expect("temp dir");
    let mut just = DocumentBuilder::new();
    let font = just.add_standard_font("Helvetica");
    for (width, height) in [(100.0, 120.0), (200.0, 120.0)] {
        let mut page = PageBuilder::new(width, height);
        page.add_font(&font, "Helvetica");
        page.begin_text();
        page.set_font(&font, 12.0);
        page.move_to(10.0, 20.0);
        page.show_text("page");
        page.end_text();
        just.add_page(page);
    }
    let input = temp.path().join("justpdf.pdf");
    std::fs::write(&input, just.build().expect("justpdf build")).expect("fixture written");
    assert!(
        LoDocument::load(&input).is_err(),
        "fixture should fail strict lopdf parsing"
    );

    let output = temp.path().join("picked.pdf");
    extract_pages(&input, &[2], &output).expect("extract succeeds via pdfium normalization");

    let sizes = page_sizes(&output).expect("output readable");
    assert_eq!(sizes.len(), 1);
    assert!((sizes[0].width - 200.0).abs() < 0.02);
    assert!((sizes[0].height - 120.0).abs() < 0.02);
}

#[test]
fn extract_pages_rejects_empty_selection() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "empty", &[(100.0, 120.0)]);
    let output = temp.path().join("out.pdf");

    assert!(extract_pages(&input, &[], &output).is_err());
}

#[cfg(unix)]
#[test]
fn print_plan_uses_lp_on_unix() {
    let plan = print_plan(Path::new("/tmp/a.pdf"), Some("Office"), 2);
    assert_eq!(plan.program, "lp");
    assert_eq!(
        plan.args,
        vec![
            "-n".to_string(),
            "2".to_string(),
            "-d".to_string(),
            "Office".to_string(),
            "/tmp/a.pdf".to_string()
        ]
    );
}

#[cfg(unix)]
#[test]
fn print_plan_omits_printer_when_defaulted() {
    let plan = print_plan(Path::new("/tmp/a.pdf"), None, 1);
    assert_eq!(plan.program, "lp");
    assert!(!plan.args.iter().any(|arg| arg == "-d"));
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

fn write_rotated_pdf(root: &Path, stem: &str, size: (f32, f32), rotation: i64) -> PathBuf {
    let mut doc = LoDocument::with_version("1.5");
    let pages_id = doc.new_object_id();
    let page_id = doc.new_object_id();
    doc.objects.insert(
        page_id,
        Object::Dictionary(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![
                0.into(),
                0.into(),
                (size.0 as i64).into(),
                (size.1 as i64).into()
            ],
            "Rotate" => rotation,
            "Resources" => dictionary! {},
            "Contents" => Object::Null
        }),
    );
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page_id)],
            "Count" => 1
        }),
    );
    let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    let path = root.join(format!("{stem}.pdf"));
    doc.save(&path).expect("fixture pdf written");
    path
}

#[test]
fn end_to_end_select_extract_and_render_real_pdf() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(
        temp.path(),
        "e2e",
        &[(200.0, 300.0), (200.0, 300.0), (200.0, 300.0)],
    );

    let sizes = page_sizes(&input).unwrap();
    let pages = parse_page_ranges("1,3", sizes.len() as u32).unwrap();
    assert_eq!(pages, vec![1, 3]);

    let picked = temp.path().join("picked.pdf");
    extract_pages(&input, &pages, &picked).unwrap();
    assert_eq!(page_sizes(&picked).unwrap().len(), 2);

    let preview = temp.path().join("preview.png");
    let (width, height) =
        dhlr_core::render::render_page_png(&input, 0, 800, &preview, false).unwrap();
    assert_eq!(width, 800);
    assert!(height > 800, "portrait page should be taller than wide");

    let plan = print_plan(&picked, None, 1);
    // 打印计划的生成是平台相关的：Unix（macOS/Linux）与 Windows 有系统打印工具，
    // 其他平台有意返回空计划表示不支持打印。
    #[cfg(any(unix, windows))]
    assert!(!plan.program.is_empty());
    #[cfg(not(any(unix, windows)))]
    assert!(plan.program.is_empty());
}

#[test]
fn extract_pages_rejects_out_of_range_selection_without_writing() {
    let temp = tempdir().expect("temp dir");
    let input = write_fixture_pdf(temp.path(), "invalid", &[(100.0, 100.0)]);
    let output = temp.path().join("should-not-exist.pdf");

    assert!(extract_pages(&input, &[99], &output).is_err());
    assert!(!output.exists());
}

#[test]
fn compose_pages_inserts_selected_pages_at_requested_position() {
    let temp = tempdir().expect("temp dir");
    let target = write_fixture_pdf(
        temp.path(),
        "target",
        &[(100.0, 100.0), (200.0, 100.0), (300.0, 100.0)],
    );
    let source = write_fixture_pdf(temp.path(), "source", &[(400.0, 100.0), (500.0, 100.0)]);
    let output = temp.path().join("composed.pdf");

    // 把 source 的第 2 页插到 target 第 2 页之后（即新文档第 3 位）
    compose_pages(
        &target,
        std::slice::from_ref(&source),
        &[
            PageRef { doc: 0, page: 1 },
            PageRef { doc: 0, page: 2 },
            PageRef { doc: 1, page: 2 },
            PageRef { doc: 0, page: 3 },
        ],
        &output,
    )
    .unwrap();

    let widths = page_sizes(&output)
        .unwrap()
        .into_iter()
        .map(|s| s.width)
        .collect::<Vec<_>>();
    assert_eq!(widths, vec![100.0, 200.0, 500.0, 300.0]);
}

#[test]
fn compose_pages_supports_deleting_by_omission() {
    let temp = tempdir().expect("temp dir");
    let target = write_fixture_pdf(
        temp.path(),
        "delete",
        &[(100.0, 100.0), (200.0, 100.0), (300.0, 100.0)],
    );
    let output = temp.path().join("deleted.pdf");

    compose_pages(
        &target,
        &[],
        &[PageRef { doc: 0, page: 1 }, PageRef { doc: 0, page: 3 }],
        &output,
    )
    .unwrap();

    let widths = page_sizes(&output)
        .unwrap()
        .into_iter()
        .map(|s| s.width)
        .collect::<Vec<_>>();
    assert_eq!(widths, vec![100.0, 300.0]);
}

#[test]
fn compose_pages_inserts_pages_from_two_documents_and_saves() {
    let temp = tempdir().expect("temp dir");
    let primary = write_fixture_pdf(temp.path(), "primary", &[(111.0, 100.0), (222.0, 100.0)]);
    let secondary = write_fixture_pdf(temp.path(), "secondary", &[(333.0, 100.0), (444.0, 100.0)]);
    let output = temp.path().join("merged-manual.pdf");

    compose_pages(
        &primary,
        std::slice::from_ref(&secondary),
        &[
            PageRef { doc: 0, page: 1 },
            PageRef { doc: 1, page: 2 },
            PageRef { doc: 1, page: 1 },
            PageRef { doc: 0, page: 2 },
        ],
        &output,
    )
    .unwrap();

    let widths = page_sizes(&output)
        .unwrap()
        .into_iter()
        .map(|s| s.width)
        .collect::<Vec<_>>();
    assert_eq!(widths, vec![111.0, 444.0, 333.0, 222.0]);
}

#[test]
fn cancellable_sink_reports_cancellation_to_callers() {
    use dhlr_core::progress::{CancellableProgressSink, ProgressSink, check_cancelled};

    let sink = CancellableProgressSink::new();
    assert!(!sink.is_cancelled());
    assert!(check_cancelled(&sink).is_ok());

    sink.cancel();
    assert!(sink.is_cancelled());
    let error = check_cancelled(&sink).unwrap_err().to_string();
    assert!(error.contains("取消"), "unexpected error: {error}");
}

#[test]
fn cancel_stops_batch_conversion_between_items() {
    use dhlr_core::progress::CancellableProgressSink;
    use dhlr_core::progress::check_cancelled;

    // 批量场景：第一项完成后取消，第二项开始前必须退出。
    let sink = CancellableProgressSink::new();
    let mut processed = 0;
    for index in 0..5 {
        if check_cancelled(&sink).is_err() {
            break;
        }
        processed += 1;
        if index == 0 {
            sink.cancel();
        }
    }

    assert_eq!(processed, 1, "cancellation must stop before the next item");
}

#[test]
fn compose_pages_accepts_image_page_in_order() {
    use dhlr_core::print::{ComposeItem, compose_items};
    use std::process::Command;

    let temp = tempdir().expect("temp dir");
    let primary = write_fixture_pdf(temp.path(), "p", &[(100.0, 100.0), (200.0, 100.0)]);
    let image = temp.path().join("shot.png");
    // 用系统 python 生成一张合法的 4x4 PNG，避免手写字节 CRC 出错
    let script = r#"
import struct, zlib
w=h=4
raw=b''.join(b'\x00'+bytes([255,0,0,255])*w for _ in range(h))
def chunk(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw))+chunk(b'IEND',b'')
open(__import__('sys').argv[1],'wb').write(png)
"#;
    let status = Command::new("python3")
        .args(["-c", script, image.to_str().unwrap()])
        .status()
        .expect("python3 available");
    assert!(status.success());
    let out = temp.path().join("out.pdf");

    compose_items(
        &primary,
        &[],
        &[
            ComposeItem::Pdf(PageRef { doc: 0, page: 1 }),
            ComposeItem::Image(image.clone()),
            ComposeItem::Pdf(PageRef { doc: 0, page: 2 }),
        ],
        &out,
    )
    .unwrap();

    let sizes = page_sizes(&out).unwrap();
    assert_eq!(sizes.len(), 3, "image must become a page");
    assert_eq!(sizes[0].width, 100.0);
    assert_eq!(sizes[2].width, 200.0);
}

#[test]
fn compose_items_inserts_multiple_images_at_requested_position() {
    use dhlr_core::print::{ComposeItem, compose_items};
    use std::process::Command;

    let temp = tempdir().expect("temp dir");
    let primary = write_fixture_pdf(temp.path(), "p", &[(100.0, 100.0), (200.0, 100.0)]);
    let a = temp.path().join("a.png");
    let b = temp.path().join("b.png");
    let script = r#"
import struct, zlib, sys
w=h=4
raw=b''.join(b'\x00'+bytes([0,0,255,255])*w for _ in range(h))
def c(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
png=b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6,0,0,0))+c(b'IDAT',zlib.compress(raw))+c(b'IEND',b'')
for p in sys.argv[1:]: open(p,'wb').write(png)
"#;
    assert!(
        Command::new("python3")
            .args(["-c", script, a.to_str().unwrap(), b.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let out = temp.path().join("out.pdf");

    compose_items(
        &primary,
        &[],
        &[
            ComposeItem::Pdf(PageRef { doc: 0, page: 1 }),
            ComposeItem::Image(a),
            ComposeItem::Image(b),
            ComposeItem::Pdf(PageRef { doc: 0, page: 2 }),
        ],
        &out,
    )
    .unwrap();

    let sizes = page_sizes(&out).unwrap();
    assert_eq!(sizes.len(), 4);
    assert_eq!(sizes[0].width, 100.0);
    assert_eq!(sizes[3].width, 200.0);
}

#[test]
fn page_sizes_falls_back_to_pdfium_when_lopdf_rejects_trailer() {
    // 用户实际拖入的 1000 页 PDF：trailer 完整但 lopdf 0.40 报 InvalidTrailer。
    // 若文件不存在（清理过构建产物）则跳过，避免把本地产物当测试依赖。
    let path = std::path::Path::new(
        "/Users/yanqi/work/pdf-image/D:/dhlx/pdf-to-image/output/pdf/benchmark-1000-pages-rust.pdf",
    );
    if !path.is_file() {
        return;
    }
    assert!(
        lopdf::Document::load(path).is_err(),
        "fixture must reproduce lopdf failure"
    );
    let sizes = page_sizes(path).expect("page_sizes falls back to pdfium");
    assert_eq!(sizes.len(), 1000);
    assert!(sizes[0].width > 0.0 && sizes[0].height > 0.0);
}

#[test]
fn compose_pages_accepts_pdf_lopdf_cannot_parse() {
    let path = std::path::Path::new(
        "/Users/yanqi/work/pdf-image/D:/dhlx/pdf-to-image/output/pdf/benchmark-1000-pages-rust.pdf",
    );
    if !path.is_file() {
        return;
    }
    assert!(
        lopdf::Document::load(path).is_err(),
        "fixture must reproduce lopdf failure"
    );
    let temp = tempdir().expect("temp dir");
    let out = temp.path().join("compose-normalized.pdf");
    let refs = [PageRef { doc: 0, page: 1 }];
    compose_pages(path, &[], &refs, &out).expect("compose normalizes via pdfium");
    assert_eq!(page_sizes(&out).expect("output readable").len(), 1);
}
