use std::path::{Path, PathBuf};

use crate::tool_paths::{executable_names, find_on_path, primary_executable_name};
use crate::{AppError, Result};

const BINARY_STEM: &str = "pandoc";

pub fn find_pandoc(explicit: Option<&Path>) -> Result<PathBuf> {
    let mut attempted = Vec::new();

    if let Some(path) = explicit {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        attempted.push(path.to_path_buf());
        return Err(AppError::PandocNotFound { attempted });
    }

    if let Some(value) = std::env::var_os("PANDOC") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Ok(path);
        }
        attempted.push(path);
    }

    let path_names = executable_names(BINARY_STEM);
    let path_refs = path_names.iter().map(String::as_str).collect::<Vec<_>>();
    if let Some(path) = find_on_path(&path_refs) {
        return Ok(path);
    }
    attempted.push(PathBuf::from(format!("{BINARY_STEM} on PATH")));

    let candidate_names = [primary_executable_name(BINARY_STEM)];
    for candidate in candidate_paths(&candidate_names) {
        if candidate.is_file() {
            return Ok(candidate);
        }
        attempted.push(candidate);
    }

    Err(AppError::PandocNotFound { attempted })
}

fn candidate_paths(names: &[String]) -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            for segments in [
                &["tools", "pandoc"][..],
                &[][..],
                &["resources", "tools", "pandoc"][..],
                &["..", "Resources", "tools", "pandoc"][..],
            ] {
                push_relative(&mut candidates, names, directory, segments);
            }
        }
        for ancestor in executable.ancestors().skip(2) {
            push_relative(&mut candidates, names, ancestor, &["tools", "pandoc"]);
        }
    }

    for directory in system_directories() {
        for name in names {
            candidates.push(directory.join(name));
        }
    }

    candidates
}

fn push_relative(candidates: &mut Vec<PathBuf>, names: &[String], base: &Path, segments: &[&str]) {
    let mut directory = base.to_path_buf();
    for segment in segments {
        directory.push(segment);
    }
    for name in names {
        candidates.push(directory.join(name));
    }
}

fn system_directories() -> Vec<PathBuf> {
    let mut directories = Vec::new();

    #[cfg(windows)]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            directories.push(PathBuf::from(local_app_data).join("Pandoc"));
        }
        for key in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(program_files) = std::env::var_os(key) {
                directories.push(PathBuf::from(program_files).join("Pandoc"));
            }
        }
    }

    #[cfg(not(windows))]
    {
        directories.push(PathBuf::from("/usr/local/bin"));
        directories.push(PathBuf::from("/usr/bin"));
        directories.push(PathBuf::from("/opt/homebrew/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            directories.push(PathBuf::from(home).join(".local").join("bin"));
        }
    }

    directories
}
