use std::fs;
use std::path::Path;

#[test]
fn tauri_bundle_does_not_require_windows_pandoc_executable() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src-tauri")
        .join("tauri.conf.json");
    let config = fs::read_to_string(path).expect("tauri config readable");
    assert!(!config.contains("pandoc.exe"));
    assert!(!config.contains("\"resources\""));
}

#[cfg(not(windows))]
#[test]
fn add_path_reports_unsupported_platform_on_macos() {
    let output = assert_cmd::Command::cargo_bin("dhlr")
        .expect("binary exists")
        .arg("add-path")
        .output()
        .expect("dhlr runs");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("add-path command is only supported on Windows"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn tauri_gui_source_has_non_windows_process_command_branches() {
    let proc_src = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src-tauri/src/commands/process.rs"),
    )
    .expect("Tauri process command source readable");
    let net_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src-tauri/src/net_split");
    let net_mod = fs::read_to_string(net_dir.join("mod.rs"))
        .expect("Tauri net_split mod source readable");
    let net_macos = fs::read_to_string(net_dir.join("macos.rs"))
        .expect("Tauri net_split macos source readable");
    let net = format!("{net_mod}\n{net_macos}");

    assert!(proc_src.contains("#[cfg(not(windows))]"));
    // net_split 已提供真实 macOS 实现分支（替代原先的非 Windows 桩）
    assert!(net.contains("#[cfg(target_os = \"macos\")]"));
}

#[cfg(not(windows))]
#[test]
fn pandoc_binary_name_has_no_windows_extension_on_macos() {
    assert_eq!(
        pdf_to_image::tool_paths::primary_executable_name("pandoc"),
        "pandoc"
    );
}

#[test]
fn readme_documents_macos_setup() {
    let readme =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
            .expect("README readable");

    assert!(readme.contains("## macOS"));
    assert!(readme.contains("brew install pandoc"));
    assert!(readme.contains("pnpm tauri build"));
}

#[test]
fn print_module_is_exposed_for_gui_commands() {
    // GUI 打印命令依赖这两个公开入口，缺失会导致 Tauri 命令无法编译。
    let _ = pdf_to_image::print::print_plan;
    let _ = pdf_to_image::print::parse_page_ranges;
    let _ = pdf_to_image::render::render_page_png;
}
