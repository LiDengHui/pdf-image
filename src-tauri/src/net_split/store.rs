//! net_split 状态与审计的持久化。

use super::*;
use std::io::Write;

// ---------- 持久化 ----------

fn state_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|p| p.join("net-split.json"))
        .map_err(|e| format!("获取配置目录失败: {e}"))
}

fn audit_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|p| p.join("net-split-audit.log"))
        .map_err(|e| format!("获取配置目录失败: {e}"))
}

pub(crate) fn save_state(app: &AppHandle, st: &NetSplitState) {
    let Ok(path) = state_path(app) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(st) {
        let _ = std::fs::write(path, text);
    }
}

pub fn load_state(app: &AppHandle) -> NetSplitState {
    let Ok(path) = state_path(app) else {
        return NetSplitState::default();
    };
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn append_audit(app: &AppHandle, entry: &AuditEntry) {
    let Ok(path) = audit_path(app) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        && let Ok(line) = serde_json::to_string(entry)
    {
        let _ = writeln!(file, "{line}");
    }
}

pub(crate) fn read_audit(app: &AppHandle) -> Result<Vec<AuditEntry>, String> {
    let path = audit_path(app)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    Ok(text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .rev()
        .take(50)
        .collect())
}
