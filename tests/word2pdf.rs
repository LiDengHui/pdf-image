use std::path::{Path, PathBuf};

use pdf_to_image::word2pdf::{Word2PdfOptions, collect_word_inputs, default_output_for};
use tempfile::tempdir;

#[cfg(unix)]
use std::sync::{LazyLock, Mutex};

/// 写入可执行脚本与随后 spawn 之间不能被同进程其它线程的 fork 打断，
/// 否则子进程会继承写 fd，Linux 上 exec 时会报 ETXTBSY（Text file busy）。
#[cfg(unix)]
static SCRIPT_SPAWN_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

#[cfg(unix)]
fn script_spawn_guard() -> std::sync::MutexGuard<'static, ()> {
    SCRIPT_SPAWN_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn default_output_is_sibling_with_same_stem() {
    let input = Path::new("/docs/报告/季度总结.docx");
    assert_eq!(
        default_output_for(input),
        PathBuf::from("/docs/报告/季度总结.pdf")
    );
}

#[test]
fn default_output_handles_uppercase_extension() {
    let input = Path::new("/docs/A.DOCX");
    assert_eq!(default_output_for(input), PathBuf::from("/docs/A.pdf"));
}

#[test]
fn collect_word_inputs_accepts_single_file() {
    let temp = tempdir().expect("temp dir");
    let file = write_word_file(temp.path(), "one.docx");
    let _ = write_word_file(temp.path(), "two.docx");

    let inputs = collect_word_inputs(std::slice::from_ref(&file)).unwrap();

    assert_eq!(inputs, vec![file]);
}

#[test]
fn collect_word_inputs_scans_directory_and_sorts() {
    let temp = tempdir().expect("temp dir");
    let dir = temp.path().join("batch");
    std::fs::create_dir_all(&dir).unwrap();
    write_word_file(&dir, "b.docx");
    write_word_file(&dir, "a.docx");
    write_word_file(&dir, "notes.txt");

    let inputs = collect_word_inputs(std::slice::from_ref(&dir)).unwrap();

    assert_eq!(
        inputs,
        vec![dir.join("a.docx"), dir.join("b.docx")],
        "directory input must be filtered to .docx and sorted by name"
    );
}

#[test]
fn collect_word_inputs_rejects_non_docx_and_empty_directory() {
    let temp = tempdir().expect("temp dir");
    let txt = temp.path().join("a.txt");
    std::fs::write(&txt, "x").unwrap();
    assert!(collect_word_inputs(&[txt]).is_err());

    let empty = temp.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert!(collect_word_inputs(&[empty]).is_err());
}

#[test]
fn mixed_file_and_directory_input_is_rejected() {
    let temp = tempdir().expect("temp dir");
    let file = write_word_file(temp.path(), "one.docx");
    let dir = temp.path().join("dir");
    std::fs::create_dir_all(&dir).unwrap();

    assert!(collect_word_inputs(&[file, dir]).is_err());
}

#[test]
fn options_default_to_same_location_and_overwrite() {
    let options = Word2PdfOptions::default();
    assert!(options.same_location);
    assert!(!options.skip_existing);
}

fn write_word_file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, b"PK\x03\x04placeholder").expect("write fixture");
    path
}

#[cfg(unix)]
#[test]
fn run_converts_each_docx_to_sibling_pdf_using_fake_pandoc_and_browser() {
    let _guard = script_spawn_guard();
    use pdf_to_image::progress::NoopProgressSink;
    use pdf_to_image::word2pdf::{Word2PdfOptions, run_with_progress};
    use std::os::unix::fs::PermissionsExt;

    let temp = tempdir().unwrap();
    let dir = temp.path().join("batch");
    std::fs::create_dir_all(&dir).unwrap();
    write_word_file(&dir, "b.docx");
    write_word_file(&dir, "a.docx");

    // 假 pandoc：把输入原样写成 HTML。
    let fake_pandoc = temp.path().join("fake-pandoc");
    std::fs::write(
        &fake_pandoc,
        "#!/bin/sh\nout=''\nfor a in \"$@\"; do case \"$prev\" in -o) out=\"$a\";; esac; prev=\"$a\"; done\nprintf '<html><body><p>ok</p></body></html>' > \"$out\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_pandoc, std::fs::Permissions::from_mode(0o755)).unwrap();

    // 假浏览器：把输出参数指向的 PDF 写成固定内容。
    let fake_browser = temp.path().join("fake-browser");
    std::fs::write(
        &fake_browser,
        "#!/bin/sh\npdf=''\nfor a in \"$@\"; do case \"$a\" in --print-to-pdf=*) pdf=\"${a#--print-to-pdf=}\";; esac; done\nprintf '%%PDF-1.4 fake' > \"$pdf\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_browser, std::fs::Permissions::from_mode(0o755)).unwrap();

    let options = Word2PdfOptions {
        same_location: true,
        skip_existing: false,
        page_size: pdf_to_image::Md2PdfPageSize::A4,
        margin: 18.0,
        pandoc: Some(fake_pandoc),
        browser: Some(fake_browser),
    };

    let result =
        run_with_progress(std::slice::from_ref(&dir), &options, &NoopProgressSink).unwrap();

    assert_eq!(
        result.converted.len(),
        2,
        "each docx should get its own pdf"
    );
    assert!(dir.join("a.pdf").is_file(), "pdf must sit beside the docx");
    assert!(dir.join("b.pdf").is_file());
    assert!(result.skipped.is_empty());
}

#[cfg(unix)]
#[test]
fn run_skips_existing_pdf_when_requested() {
    let _guard = script_spawn_guard();
    use pdf_to_image::progress::NoopProgressSink;
    use pdf_to_image::word2pdf::{Word2PdfOptions, run_with_progress};
    use std::os::unix::fs::PermissionsExt;

    let temp = tempdir().unwrap();
    let file = write_word_file(temp.path(), "keep.docx");
    std::fs::write(temp.path().join("keep.pdf"), "old").unwrap();

    let fake_pandoc = temp.path().join("fake-pandoc");
    std::fs::write(&fake_pandoc, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&fake_pandoc, std::fs::Permissions::from_mode(0o755)).unwrap();
    let fake_browser = temp.path().join("fake-browser");
    std::fs::write(&fake_browser, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&fake_browser, std::fs::Permissions::from_mode(0o755)).unwrap();

    let options = Word2PdfOptions {
        same_location: true,
        skip_existing: true,
        page_size: pdf_to_image::Md2PdfPageSize::A4,
        margin: 18.0,
        pandoc: Some(fake_pandoc),
        browser: Some(fake_browser),
    };

    let result = run_with_progress(&[file], &options, &NoopProgressSink).unwrap();

    assert_eq!(result.converted.len(), 0);
    assert_eq!(result.skipped.len(), 1);
    assert_eq!(
        std::fs::read_to_string(temp.path().join("keep.pdf")).unwrap(),
        "old"
    );
}

#[test]
fn collect_word_inputs_reports_missing_path() {
    let temp = tempdir().expect("temp dir");
    let missing = temp.path().join("nope.docx");

    let error = collect_word_inputs(&[missing]).unwrap_err().to_string();
    assert!(
        error.contains("nope.docx"),
        "error should name the missing path: {error}"
    );
}
