//! 运行随包附带的 `dhlr` 命令，并把 NDJSON 进度转发给前端。

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::Mutex;

use tauri::{AppHandle, Emitter};

use crate::progress::{CANCEL_FLAG, payload_from_cli_event};

/// 当前正在运行的 CLI 子进程；取消任务时直接 kill 它。
static RUNNING_CLI: Mutex<Option<Child>> = Mutex::new(None);

pub(crate) struct CliOutput {
    pub stdout_lines: Vec<String>,
}

/// 定位随包附带的 `dhlr` 可执行文件。
///
/// 依次尝试：`DHLR_CLI` 环境变量、主程序同目录（安装包中的 sidecar）、
/// 开发目录 `src-tauri/binaries/dhlr-<target-triple>`、PATH。
pub(crate) fn cli_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("DHLR_CLI") {
        return Ok(PathBuf::from(path));
    }

    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    if let Some(dir) = exe.parent() {
        for name in dhlr_core::tool_paths::executable_names("dhlr") {
            let candidate = dir.join(&name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("binaries");
    if let Ok(entries) = std::fs::read_dir(&dev_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("dhlr-") && !name.ends_with(".pdb") {
                return Ok(entry.path());
            }
        }
    }

    dhlr_core::tool_paths::find_on_path(&["dhlr"])
        .ok_or_else(|| "找不到 dhlr 命令，请重新安装应用".to_string())
}

/// 停止当前正在运行的 CLI 子进程。
pub(crate) fn kill_running() {
    if let Ok(mut guard) = RUNNING_CLI.lock() {
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
    }
}

/// 执行 `dhlr`；`progress` 为 `Some` 时加 `--json` 并把进度事件发给该窗口。
pub(crate) fn run_cli(
    args: &[String],
    progress: Option<&AppHandle>,
) -> Result<CliOutput, String> {
    if RUNNING_CLI
        .lock()
        .map(|guard| guard.is_some())
        .unwrap_or(false)
    {
        return Err("已有转换任务在运行，请等待完成或先取消".to_string());
    }

    let path = cli_path()?;
    let mut command = dhlr_core::hidden_command(&path);
    if progress.is_some() {
        command.arg("--json");
    }
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|error| format!("无法启动 dhlr 命令（{}）：{error}", path.display()))?;
    let stdout = child.stdout.take().ok_or("无法读取 dhlr 输出")?;
    let mut stderr_pipe = child.stderr.take().ok_or("无法读取 dhlr 错误输出")?;
    let stderr_reader = std::thread::spawn(move || {
        let mut stderr = String::new();
        let _ = stderr_pipe.read_to_string(&mut stderr);
        stderr
    });

    if let Ok(mut guard) = RUNNING_CLI.lock() {
        *guard = Some(child);
    }

    let mut stdout_lines = Vec::new();
    for line in BufReader::new(stdout).lines() {
        let line = line.map_err(|error| error.to_string())?;
        if let Some(app) = progress {
            if let Some(payload) = payload_from_cli_event(&line) {
                let _ = app.emit("progress", payload);
            }
        }
        stdout_lines.push(line);
    }

    let stderr = stderr_reader.join().unwrap_or_default();

    let status = {
        let mut guard = RUNNING_CLI.lock().map_err(|error| error.to_string())?;
        let status = guard
            .as_mut()
            .ok_or("dhlr 进程状态丢失")?
            .wait()
            .map_err(|error| error.to_string())?;
        *guard = None;
        status
    };

    if status.success() {
        return Ok(CliOutput { stdout_lines });
    }

    let cancelled = status.code() == Some(130)
        || CANCEL_FLAG
            .get()
            .map(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
            .unwrap_or(false);
    if cancelled {
        return Err("操作已取消".to_string());
    }

    let message = stdout_lines
        .iter()
        .find_map(|line| {
            let value: serde_json::Value = serde_json::from_str(line).ok()?;
            (value.get("type")?.as_str()? == "error")
                .then(|| value.get("message")?.as_str().map(str::to_string))
                .flatten()
        })
        .or_else(|| {
            let stderr = stderr.trim();
            (!stderr.is_empty()).then(|| stderr.to_string())
        })
        .unwrap_or_else(|| format!("dhlr 退出码 {:?}", status.code()));
    Err(message)
}
