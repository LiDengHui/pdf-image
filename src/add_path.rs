use crate::progress::ProgressSink;
use crate::{AddPathArgs, AppError, Result};

#[cfg(windows)]
use std::path::Path;

pub fn run_with_progress(_args: AddPathArgs, _progress: &dyn ProgressSink) -> Result<()> {
    #[cfg(windows)]
    {
        let executable = std::env::current_exe()?;
        let executable_dir = executable
            .parent()
            .ok_or(AppError::ExecutableDirectoryNotFound)?;
        add_current_executable_dir_to_path(executable_dir)
    }

    #[cfg(not(windows))]
    {
        Err(AppError::AddPathUnsupportedPlatform)
    }
}

#[cfg(windows)]
fn add_current_executable_dir_to_path(executable_dir: &Path) -> Result<()> {
    use std::env;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (environment, _) = hkcu.create_subkey("Environment")?;
    let existing_path: String = environment.get_value("Path").unwrap_or_default();
    let mut path_entries = env::split_paths(OsStr::new(&existing_path)).collect::<Vec<PathBuf>>();

    if path_entries
        .iter()
        .any(|entry| is_same_windows_path(entry.as_path(), executable_dir))
    {
        println!(
            "dhlr executable directory already exists in user PATH: {}",
            executable_dir.display()
        );
        return Ok(());
    }

    path_entries.push(executable_dir.to_path_buf());
    let merged = env::join_paths(path_entries)
        .map_err(|error| AppError::AddPathUpdate(error.to_string()))?;
    environment.set_value("Path", &merged.to_string_lossy().to_string())?;

    println!(
        "Added dhlr executable directory to user PATH: {}",
        executable_dir.display()
    );
    println!("Open a new terminal to use `dhlr` directly.");
    Ok(())
}

#[cfg(windows)]
fn is_same_windows_path(left: &Path, right: &Path) -> bool {
    normalize_for_compare(left) == normalize_for_compare(right)
}

#[cfg(windows)]
fn normalize_for_compare(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}
