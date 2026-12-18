use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn tauri_bundle_does_not_require_windows_pandoc_executable() {
    let path = repo_root().join("src-tauri").join("tauri.conf.json");
    let config = fs::read_to_string(path).expect("tauri config readable");
    assert!(!config.contains("pandoc.exe"));
    assert!(!config.contains("\"resources\""));
}

#[test]
fn tauri_gui_source_has_non_windows_process_command_branches() {
    let root = repo_root();
    let proc_src = fs::read_to_string(root.join("src-tauri/src/commands/process.rs"))
        .expect("Tauri process command source readable");
    let net_dir = root.join("src-tauri/src/net_split");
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
        dhlr_core::tool_paths::primary_executable_name("pandoc"),
        "pandoc"
    );
}

#[test]
fn readme_documents_macos_setup() {
    let readme = fs::read_to_string(repo_root().join("README.md")).expect("README readable");

    assert!(readme.contains("## macOS"));
    assert!(readme.contains("brew install pandoc"));
    assert!(readme.contains("pnpm tauri build"));
}

#[test]
fn print_module_is_exposed_for_gui_commands() {
    // GUI 打印命令依赖这两个公开入口，缺失会导致 Tauri 命令无法编译。
    let _ = dhlr_core::print::print_plan;
    let _ = dhlr_core::print::parse_page_ranges;
    let _ = dhlr_core::render::render_page_png;
}
