//! 把 `dhlr` 命令安装到用户 PATH，或从 PATH 中移除。
//!
//! Windows 使用 `HKCU\Environment\Path`；macOS 使用 `/usr/local/bin/dhlr`
//! 符号链接；其他 Unix 使用 `~/.local/bin/dhlr`。

use std::path::{Path, PathBuf};

use crate::{AppError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliPathState {
    Installed,
    Missing,
    Conflict(PathBuf),
}

#[derive(Debug, Clone)]
pub struct CliPathStatus {
    pub cli_path: PathBuf,
    pub entry_path: PathBuf,
    pub state: CliPathState,
}

impl CliPathStatus {
    pub fn installed(&self) -> bool {
        self.state == CliPathState::Installed
    }
}

pub fn status(cli_path: &Path) -> Result<CliPathStatus> {
    let entry_path = entry_path(cli_path)?;
    let state = platform_status(&entry_path, cli_path)?;
    Ok(CliPathStatus {
        cli_path: cli_path.to_path_buf(),
        entry_path,
        state,
    })
}

pub fn install(cli_path: &Path) -> Result<CliPathStatus> {
    let current = status(cli_path)?;
    match &current.state {
        CliPathState::Installed => Ok(current),
        CliPathState::Conflict(path) => Err(AppError::PathConflict(path.clone())),
        CliPathState::Missing => {
            platform_install(&current.entry_path, cli_path)?;
            status(cli_path)
        }
    }
}

pub fn remove(cli_path: &Path) -> Result<CliPathStatus> {
    let current = status(cli_path)?;
    match &current.state {
        CliPathState::Missing => Ok(current),
        CliPathState::Conflict(path) => Err(AppError::PathConflict(path.clone())),
        CliPathState::Installed => {
            platform_remove(&current.entry_path, cli_path)?;
            status(cli_path)
        }
    }
}

fn entry_path(cli_path: &Path) -> Result<PathBuf> {
    #[cfg(windows)]
    {
        cli_path
            .parent()
            .map(Path::to_path_buf)
            .ok_or(AppError::ExecutableDirectoryNotFound)
    }

    #[cfg(target_os = "macos")]
    {
        let _ = cli_path;
        Ok(PathBuf::from("/usr/local/bin/dhlr"))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = cli_path;
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| AppError::PathUpdate("HOME is not set".to_string()))?;
        Ok(home.join(".local/bin/dhlr"))
    }

    #[cfg(not(any(windows, unix)))]
    {
        let _ = cli_path;
        Err(AppError::PathUnsupportedPlatform)
    }
}

#[cfg(windows)]
fn platform_status(entry: &Path, _cli_path: &Path) -> Result<CliPathState> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let environment = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Environment")
        .map_err(|error| AppError::PathUpdate(error.to_string()))?;
    let (path, _) = read_windows_path(&environment)?;
    if windows_path_contains(&path, entry) {
        Ok(CliPathState::Installed)
    } else {
        Ok(CliPathState::Missing)
    }
}

#[cfg(windows)]
fn platform_install(entry: &Path, _cli_path: &Path) -> Result<()> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let environment = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Environment")
        .map_err(|error| AppError::PathUpdate(error.to_string()))?
        .0;
    let (path, value_type) = read_windows_path(&environment)?;
    let updated = windows_path_add(&path, entry);
    if updated != path {
        write_windows_path(&environment, &updated, value_type)?;
        broadcast_environment_change();
    }
    Ok(())
}

#[cfg(windows)]
fn platform_remove(entry: &Path, _cli_path: &Path) -> Result<()> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let environment = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)
        .map_err(|error| AppError::PathUpdate(error.to_string()))?;
    let (path, value_type) = read_windows_path(&environment)?;
    let updated = windows_path_remove(&path, entry);
    if updated != path {
        write_windows_path(&environment, &updated, value_type)?;
        broadcast_environment_change();
    }
    Ok(())
}

#[cfg(windows)]
fn read_windows_path(
    environment: &winreg::RegKey,
) -> Result<(String, winreg::enums::RegType)> {
    use winreg::enums::REG_SZ;
    use winreg::types::FromRegValue;

    match environment.get_raw_value("Path") {
        Ok(raw) => {
            let value = String::from_reg_value(&raw)
                .map_err(|error| AppError::PathUpdate(error.to_string()))?;
            Ok((value, raw.vtype))
        }
        Err(_) => Ok((String::new(), REG_SZ)),
    }
}

#[cfg(windows)]
fn write_windows_path(
    environment: &winreg::RegKey,
    value: &str,
    value_type: winreg::enums::RegType,
) -> Result<()> {
    use winreg::RegValue;

    let bytes = value
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    environment
        .set_raw_value("Path", &RegValue { bytes, vtype: value_type })
        .map_err(|error| AppError::PathUpdate(error.to_string()))
}

#[cfg(windows)]
fn broadcast_environment_change() {
    use std::ffi::c_void;

    const HWND_BROADCAST: *mut c_void = 0xffff_usize as *mut c_void;
    const WM_SETTINGCHANGE: u32 = 0x001a;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageTimeoutW(
            hwnd: *mut c_void,
            msg: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    let environment: Vec<u16> = "Environment\0".encode_utf16().collect();
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            environment.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            &mut result,
        );
    }
}

#[cfg(any(windows, test))]
fn windows_path_entries(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(any(windows, test))]
fn normalize_windows_path(value: &str) -> String {
    value
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

#[cfg(any(windows, test))]
fn windows_path_contains(value: &str, directory: &Path) -> bool {
    let needle = normalize_windows_path(&directory.to_string_lossy());
    windows_path_entries(value)
        .iter()
        .any(|entry| normalize_windows_path(entry) == needle)
}

#[cfg(any(windows, test))]
fn windows_path_add(value: &str, directory: &Path) -> String {
    if windows_path_contains(value, directory) {
        return value.to_string();
    }
    let mut entries = windows_path_entries(value);
    entries.push(directory.to_string_lossy().to_string());
    entries.join(";")
}

#[cfg(any(windows, test))]
fn windows_path_remove(value: &str, directory: &Path) -> String {
    let needle = normalize_windows_path(&directory.to_string_lossy());
    windows_path_entries(value)
        .into_iter()
        .filter(|entry| normalize_windows_path(entry) != needle)
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(unix)]
fn platform_status(entry: &Path, cli_path: &Path) -> Result<CliPathState> {
    use std::io::ErrorKind;

    match std::fs::symlink_metadata(entry) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                let target = std::fs::read_link(entry)?;
                if same_file(&target, cli_path) {
                    Ok(CliPathState::Installed)
                } else {
                    Ok(CliPathState::Conflict(target))
                }
            } else {
                Ok(CliPathState::Conflict(entry.to_path_buf()))
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(CliPathState::Missing),
        Err(error) => Err(error.into()),
    }
}

#[cfg(unix)]
fn same_file(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

#[cfg(unix)]
fn platform_install(entry: &Path, cli_path: &Path) -> Result<()> {
    use std::io::ErrorKind;

    if let Some(parent) = entry.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::os::unix::fs::symlink(cli_path, entry) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            elevate_symlink(entry, cli_path)
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(unix)]
fn platform_remove(entry: &Path, _cli_path: &Path) -> Result<()> {
    use std::io::ErrorKind;

    match std::fs::remove_file(entry) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) if error.kind() == ErrorKind::PermissionDenied => elevate_remove(entry),
        Err(error) => Err(error.into()),
    }
}

#[cfg(target_os = "macos")]
fn elevate_symlink(entry: &Path, cli_path: &Path) -> Result<()> {
    let parent = entry.parent().unwrap_or_else(|| Path::new("/usr/local/bin"));
    let command = format!(
        "mkdir -p {} && ln -sfn {} {}",
        shell_quote(&parent.to_string_lossy()),
        shell_quote(&cli_path.to_string_lossy()),
        shell_quote(&entry.to_string_lossy()),
    );
    run_osascript_admin(&command)
}

#[cfg(target_os = "macos")]
fn elevate_remove(entry: &Path) -> Result<()> {
    let command = format!("rm -f {}", shell_quote(&entry.to_string_lossy()));
    run_osascript_admin(&command)
}

#[cfg(target_os = "macos")]
fn run_osascript_admin(command: &str) -> Result<()> {
    let escaped = command.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("do shell script \"{escaped}\" with administrator privileges");
    let status = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(AppError::PathUpdate(
            "administrator authorization was cancelled or failed".to_string(),
        ))
    }
}

#[cfg(target_os = "macos")]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn elevate_symlink(_entry: &Path, _cli_path: &Path) -> Result<()> {
    Err(AppError::PathUpdate(
        "permission denied; create the symlink manually with sudo".to_string(),
    ))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn elevate_remove(_entry: &Path) -> Result<()> {
    Err(AppError::PathUpdate(
        "permission denied; remove the symlink manually with sudo".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_path_add_is_idempotent_and_case_insensitive() {
        let original = r"C:\Windows;C:\Tools";
        let added = windows_path_add(original, Path::new(r"c:/tools/"));
        assert_eq!(added, original);

        let added = windows_path_add(original, Path::new(r"D:\dhlr"));
        assert_eq!(added, r"C:\Windows;C:\Tools;D:\dhlr");
    }

    #[test]
    fn windows_path_remove_only_removes_exact_entry() {
        let original = r"C:\Windows;D:\dhlr;C:\Tools;d:\DHLR\";
        let removed = windows_path_remove(original, Path::new(r"D:\dhlr"));
        assert_eq!(removed, r"C:\Windows;C:\Tools");
    }

    #[cfg(unix)]
    #[test]
    fn unix_status_and_install_use_symlink() {
        let temp = tempfile::tempdir().unwrap();
        let cli = temp.path().join("dhlr");
        std::fs::write(&cli, b"binary").unwrap();
        let entry = temp.path().join("bin/dhlr");

        assert_eq!(platform_status(&entry, &cli).unwrap(), CliPathState::Missing);
        platform_install(&entry, &cli).unwrap();
        assert_eq!(
            platform_status(&entry, &cli).unwrap(),
            CliPathState::Installed
        );
        platform_remove(&entry, &cli).unwrap();
        assert_eq!(platform_status(&entry, &cli).unwrap(), CliPathState::Missing);
    }
}
