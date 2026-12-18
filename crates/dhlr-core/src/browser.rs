use std::path::{Path, PathBuf};

use crate::tool_paths::{executable_names, find_on_path};
use crate::{AppError, Result};

const BINARY_STEMS: &[&str] = &[
    "msedge",
    "microsoft-edge",
    "microsoft-edge-stable",
    "chrome",
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "brave-browser",
    "brave",
];

const INSTALLED_PATHS: &[&str] = &[
    "Microsoft/Edge/Application/msedge.exe",
    "Google/Chrome/Application/chrome.exe",
    "BraveSoftware/Brave-Browser/Application/brave.exe",
];

const MACOS_BUNDLES: &[&str] = &[
    "Google Chrome.app/Contents/MacOS/Google Chrome",
    "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "Chromium.app/Contents/MacOS/Chromium",
    "Brave Browser.app/Contents/MacOS/Brave Browser",
];

pub fn find_browser(explicit: Option<&Path>) -> Result<PathBuf> {
    let mut attempted = Vec::new();

    if let Some(path) = explicit {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        attempted.push(path.to_path_buf());
        return Err(AppError::BrowserNotFound { attempted });
    }

    if let Some(value) = std::env::var_os("DHLR_BROWSER") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Ok(path);
        }
        attempted.push(path);
    }

    let names = BINARY_STEMS
        .iter()
        .flat_map(|stem| executable_names(stem))
        .collect::<Vec<_>>();
    let name_refs = names.iter().map(String::as_str).collect::<Vec<_>>();
    if let Some(path) = find_on_path(&name_refs) {
        return Ok(path);
    }
    attempted.push(PathBuf::from("msedge/chrome/chromium on PATH"));

    for candidate in candidate_paths() {
        if candidate.is_file() {
            return Ok(candidate);
        }
        attempted.push(candidate);
    }

    Err(AppError::BrowserNotFound { attempted })
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    for root in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(root) else {
            continue;
        };
        let base = PathBuf::from(base);
        for relative in INSTALLED_PATHS {
            candidates.push(base.join(relative));
        }
    }

    for bundle in MACOS_BUNDLES {
        candidates.push(PathBuf::from("/Applications").join(bundle));
    }

    candidates
}
