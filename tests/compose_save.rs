use pdf_to_image::print::remap_source_doc;

#[test]
fn remap_source_doc_maps_target_panel_to_zero_and_other_to_one() {
    assert_eq!(remap_source_doc(0, 0), 0);
    assert_eq!(remap_source_doc(0, 1), 1);
    assert_eq!(remap_source_doc(1, 1), 0);
    assert_eq!(remap_source_doc(1, 0), 1);
}

#[test]
fn remapped_compose_items_preserve_page_order_and_sources() {
    use pdf_to_image::print::{ComposeItem, PageRef, remap_compose_items};

    let items = vec![
        ComposeItem::Pdf(PageRef { doc: 0, page: 1 }),
        ComposeItem::Pdf(PageRef { doc: 1, page: 3 }),
        ComposeItem::Pdf(PageRef { doc: 0, page: 2 }),
        ComposeItem::Image(std::path::PathBuf::from("/tmp/a.png")),
    ];
    let mapped = remap_compose_items(1, &items);
    assert_eq!(
        mapped,
        vec![
            ComposeItem::Pdf(PageRef { doc: 1, page: 1 }),
            ComposeItem::Pdf(PageRef { doc: 0, page: 3 }),
            ComposeItem::Pdf(PageRef { doc: 1, page: 2 }),
            ComposeItem::Image(std::path::PathBuf::from("/tmp/a.png")),
        ]
    );
}

#[test]
fn save_panel_sequence_composes_other_document_page_and_image() {
    use lopdf::{Document as LoDocument, Object, dictionary};
    use pdf_to_image::print::{ComposeItem, PageRef, compose_items, page_sizes, remap_compose_items};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use tempfile::tempdir;

    fn fixture(root: &Path, stem: &str, widths: &[f32]) -> PathBuf {
        let mut doc = LoDocument::with_version("1.5");
        let pages_id = doc.new_object_id();
        let mut refs = Vec::new();
        for width in widths {
            let id = doc.new_object_id();
            refs.push(Object::Reference(id));
            doc.objects.insert(
                id,
                Object::Dictionary(dictionary! {
                    "Type" => "Page",
                    "Parent" => pages_id,
                    "MediaBox" => vec![0.into(), 0.into(), (*width as i64).into(), 100.into()],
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
                "Count" => widths.len() as i64
            }),
        );
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        doc.trailer.set("Root", catalog);
        doc.compress();
        let path = root.join(format!("{stem}.pdf"));
        doc.save(&path).unwrap();
        path
    }

    let temp = tempdir().unwrap();
    let left = fixture(temp.path(), "left", &[100.0, 200.0, 300.0]);
    let right = fixture(temp.path(), "right", &[400.0, 500.0]);
    let image = temp.path().join("shot.png");
    let script = r#"
import struct, zlib, sys
w=h=4
raw=b''.join(b'\x00'+bytes([0,180,0,255])*w for _ in range(h))
def c(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
png=b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6,0,0,0))+c(b'IDAT',zlib.compress(raw))+c(b'IEND',b'')
open(sys.argv[1],'wb').write(png)
"#;
    assert!(Command::new("python3")
        .args(["-c", script, image.to_str().unwrap()])
        .status()
        .unwrap()
        .success());

    // 左面板序列：自身1、对方2、图片、自身3
    let left_items = vec![
        ComposeItem::Pdf(PageRef { doc: 0, page: 1 }),
        ComposeItem::Pdf(PageRef { doc: 1, page: 2 }),
        ComposeItem::Image(image.clone()),
        ComposeItem::Pdf(PageRef { doc: 0, page: 3 }),
    ];
    let mapped = remap_compose_items(0, &left_items);
    let out = temp.path().join("left-saved.pdf");
    compose_items(&left, &[right], &mapped, &out).unwrap();

    let sizes = page_sizes(&out).unwrap();
    assert_eq!(sizes.len(), 4);
    assert_eq!(sizes[0].width, 100.0);
    assert_eq!(sizes[1].width, 500.0);
    assert_eq!(sizes[3].width, 300.0);
}

#[test]
fn composing_from_staged_copy_leaves_original_untouched() {
    use lopdf::{Document as LoDocument, Object, dictionary};
    use pdf_to_image::print::{ComposeItem, PageRef, compose_items, page_sizes};
    use tempfile::tempdir;

    let temp = tempdir().unwrap();
    let mut doc = LoDocument::with_version("1.5");
    let pages_id = doc.new_object_id();
    let page_id = doc.new_object_id();
    doc.objects.insert(
        page_id,
        Object::Dictionary(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 420.into(), 595.into()],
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
    let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
    doc.trailer.set("Root", catalog);
    doc.compress();

    let original = temp.path().join("original.pdf");
    doc.save(&original).unwrap();
    let before = std::fs::read(&original).unwrap();

    // 模拟 stage_compose_file：先复制到临时工作区
    let work_dir = temp.path().join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let work = work_dir.join("document.pdf");
    std::fs::copy(&original, &work).unwrap();

    // 在复制体上编辑：插入自身页，输出到独立目标
    let items = vec![
        ComposeItem::Pdf(PageRef { doc: 0, page: 1 }),
        ComposeItem::Pdf(PageRef { doc: 0, page: 1 }),
    ];
    let target = temp.path().join("target.pdf");
    compose_items(&work, &[], &items, &target).unwrap();

    assert_eq!(std::fs::read(&original).unwrap(), before, "原文件不应被修改");
    assert_eq!(page_sizes(&target).unwrap().len(), 2);
}

#[test]
fn backup_existing_creates_timestamped_copy_and_skips_missing() {
    use pdf_to_image::print::{backup_existing, backup_path_for};
    use std::path::Path;
    use tempfile::tempdir;

    let temp = tempdir().unwrap();
    let original = temp.path().join("doc.pdf");
    std::fs::write(&original, b"original bytes").unwrap();

    let stamp = "20261205-120000";
    let backup = backup_existing(&original, stamp).unwrap().unwrap();
    assert_eq!(backup, backup_path_for(Path::new(&original), stamp));
    assert_eq!(std::fs::read(&backup).unwrap(), b"original bytes");

    // 同一时间戳的第二次备份不能覆盖第一次
    let second = backup_existing(&original, stamp).unwrap().unwrap();
    assert_eq!(
        second,
        backup_path_for(Path::new(&original), &format!("{stamp}-1"))
    );
    assert_eq!(std::fs::read(&backup).unwrap(), b"original bytes");
    assert_eq!(std::fs::read(&second).unwrap(), b"original bytes");

    let missing = temp.path().join("missing.pdf");
    assert!(backup_existing(&missing, stamp).unwrap().is_none());
}
