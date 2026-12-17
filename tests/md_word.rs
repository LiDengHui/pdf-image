//! md_word 文本级互转测试：用假 pandoc 脚本验证参数传递与输出处理。

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use pdf_to_image::{AppError, md_word};
use tempfile::tempdir;

/// 写入可执行脚本与随后 spawn 之间不能被同进程其它线程的 fork 打断，
/// 否则子进程会继承写 fd，Linux 上 exec 时会报 ETXTBSY（Text file busy）。
static SPAWN_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

fn spawn_guard() -> std::sync::MutexGuard<'static, ()> {
    SPAWN_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 假 pandoc：输出收到的参数、`-t` 目标格式，再回显输入文件内容。
const ECHO_SCRIPT: &str = r#"
mode=""
prev=""
input=""
for arg in "$@"; do
  if [ "$prev" = "-t" ]; then mode="$arg"; fi
  prev="$arg"
  input="$arg"
done
printf 'args=%s\n' "$*"
printf 'mode=%s\n' "$mode"
cat "$input"
"#;

fn fake_pandoc(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("pandoc");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write fake pandoc");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("chmod fake pandoc");
    path
}

#[test]
fn markdown_to_html_uses_gfm_and_returns_pandoc_stdout() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let pandoc = fake_pandoc(temp.path(), ECHO_SCRIPT);
    let html = md_word::markdown_to_html("# 标题\n\n公式 $E=mc^2$", Some(&pandoc))
        .expect("markdown to html");
    assert!(html.contains("mode=html"), "unexpected output: {html}");
    assert!(
        html.contains("gfm+tex_math_dollars-raw_html"),
        "raw html must be disabled: {html}"
    );
    assert!(html.contains("--mathml"), "math must be kept: {html}");
    assert!(html.contains("# 标题"));
    assert!(html.contains("$E=mc^2$"));
}

#[test]
fn html_to_markdown_uses_gfm_target() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let pandoc = fake_pandoc(temp.path(), ECHO_SCRIPT);
    let markdown =
        md_word::html_to_markdown("<h1>标题</h1><p>正文</p>", Some(&pandoc)).expect("html to md");
    assert!(
        markdown.contains("mode=gfm"),
        "unexpected output: {markdown}"
    );
    assert!(markdown.contains("-t gfm"), "unexpected output: {markdown}");
    assert!(markdown.contains("<h1>标题</h1>"));
}

#[test]
fn docx_to_html_reads_docx_file() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let pandoc = fake_pandoc(temp.path(), ECHO_SCRIPT);
    let docx = temp.path().join("input.docx");
    std::fs::write(&docx, "docx-bytes").expect("write docx");
    let html = md_word::docx_to_html(&docx, Some(&pandoc)).expect("docx to html");
    assert!(html.contains("mode=html"), "unexpected output: {html}");
    assert!(html.contains("docx-bytes"));
}

#[test]
fn docx_to_markdown_reads_docx_file() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let pandoc = fake_pandoc(temp.path(), ECHO_SCRIPT);
    let docx = temp.path().join("input.docx");
    std::fs::write(&docx, "docx-bytes").expect("write docx");
    let markdown = md_word::docx_to_markdown(&docx, Some(&pandoc)).expect("docx to md");
    assert!(
        markdown.contains("mode=gfm"),
        "unexpected output: {markdown}"
    );
    assert!(markdown.contains("docx-bytes"));
}

#[test]
fn pandoc_failure_is_reported_with_stderr() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let pandoc = fake_pandoc(temp.path(), "echo 'boom' >&2\nexit 2");
    let err = md_word::markdown_to_html("text", Some(&pandoc)).expect_err("must fail");
    match err {
        AppError::PandocFailed(message) => assert!(message.contains("boom"), "{message}"),
        other => panic!("expected PandocFailed, got {other:?}"),
    }
}

#[test]
fn missing_pandoc_is_reported() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let missing = temp.path().join("no-pandoc");
    match md_word::markdown_to_html("text", Some(&missing)) {
        Err(AppError::PandocNotFound { attempted }) => {
            assert!(attempted.iter().any(|path| path == &missing));
        }
        other => panic!("expected PandocNotFound, got {other:?}"),
    }
}

#[test]
fn write_text_file_creates_parent_dirs() {
    let _guard = spawn_guard();
    let temp = tempdir().expect("temp dir");
    let path = temp.path().join("nested").join("dir").join("out.md");
    md_word::write_text_file(&path, "# 内容").expect("write file");
    assert_eq!(std::fs::read_to_string(&path).expect("read back"), "# 内容");
}
