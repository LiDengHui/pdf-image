//! 进程查询与结束（Windows netstat/tasklist/taskkill，其他平台返回不支持）。

#[derive(serde::Serialize, Clone, Debug)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub ports: Vec<u16>,
}

/// 构造一个不弹控制台窗口的子进程命令（Windows GUI 程序调用
/// netstat/tasklist/taskkill 等控制台程序时避免终端窗口闪现）
#[cfg(windows)]
fn background_command(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// 中文 Windows 的控制台输出是 GBK 编码，统一按 GBK 解码避免乱码
#[cfg(windows)]
fn decode_console_output(bytes: &[u8]) -> String {
    let (text, _, _) = encoding_rs::GBK.decode(bytes);
    text.into_owned()
}

/// tasklist /fo csv /nh 输出形如 "name.exe","1234","Console","1","12,345 K"
#[cfg(windows)]
fn tasklist_map() -> Result<std::collections::HashMap<u32, String>, String> {
    let output = background_command("tasklist")
        .args(["/fo", "csv", "/nh"])
        .output()
        .map_err(|e| format!("运行 tasklist 失败: {e}"))?;
    let text = decode_console_output(&output.stdout);
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, "\",\"");
        let name = parts.next().unwrap_or("").trim_matches('"').to_string();
        let pid_str = parts.next().unwrap_or("").trim_matches('"');
        if let Ok(pid) = pid_str.parse::<u32>() {
            map.insert(pid, name);
        }
    }
    Ok(map)
}

#[cfg(windows)]
fn query_by_port(ports: &[u16]) -> Result<Vec<ProcessInfo>, String> {
    let output = background_command("netstat")
        .args(["-ano"])
        .output()
        .map_err(|e| format!("运行 netstat 失败: {e}"))?;
    let text = decode_console_output(&output.stdout);
    let mut pid_ports: std::collections::HashMap<u32, Vec<u16>> = std::collections::HashMap::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 || (cols[0] != "TCP" && cols[0] != "UDP") {
            continue;
        }
        let Ok(pid) = cols[cols.len() - 1].parse::<u32>() else {
            continue;
        };
        if let Some((_, p)) = cols[1].rsplit_once(':') {
            if let Ok(port) = p.parse::<u16>() {
                if ports.contains(&port) && !pid_ports.get(&pid).is_some_and(|v| v.contains(&port))
                {
                    pid_ports.entry(pid).or_default().push(port);
                }
            }
        }
    }
    let names = tasklist_map()?;
    let mut list: Vec<ProcessInfo> = pid_ports
        .into_iter()
        .map(|(pid, ports)| ProcessInfo {
            pid,
            name: names
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| "未知进程".into()),
            ports,
        })
        .collect();
    list.sort_by_key(|p| p.pid);
    Ok(list)
}

#[cfg(windows)]
fn query_by_name(keywords: &[String]) -> Result<Vec<ProcessInfo>, String> {
    let keywords: Vec<String> = keywords.iter().map(|k| k.to_lowercase()).collect();
    let mut list: Vec<ProcessInfo> = tasklist_map()?
        .into_iter()
        .filter(|(_, name)| {
            let n = name.to_lowercase();
            keywords.iter().any(|q| n.contains(q))
        })
        .map(|(pid, name)| ProcessInfo {
            pid,
            name,
            ports: vec![],
        })
        .collect();
    list.sort_by_key(|p| p.pid);
    Ok(list)
}

#[tauri::command]
pub(crate) async fn query_processes(
    query: String,
    #[allow(unused_variables)] by: String,
) -> Result<Vec<ProcessInfo>, String> {
    // 支持多个值，用英文或中文逗号隔开
    let values: Vec<String> = query
        .split([',', '，'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if values.is_empty() {
        return Err("请输入端口号或程序名称".into());
    }
    #[cfg(windows)]
    {
        if by == "port" {
            let mut ports: Vec<u16> = Vec::with_capacity(values.len());
            for v in &values {
                let port: u16 = v
                    .parse()
                    .map_err(|_| format!("端口号必须是 1-65535 的数字: {v}"))?;
                if !ports.contains(&port) {
                    ports.push(port);
                }
            }
            query_by_port(&ports)
        } else {
            query_by_name(&values)
        }
    }
    #[cfg(not(windows))]
    {
        Err("进程查询目前仅支持 Windows".into())
    }
}

#[tauri::command]
pub(crate) async fn kill_processes(pids: Vec<u32>) -> Result<String, String> {
    if pids.is_empty() {
        return Err("未选择任何进程".into());
    }
    #[cfg(not(windows))]
    {
        Err("进程结束目前仅支持 Windows".into())
    }
    #[cfg(windows)]
    {
        let mut ok_count = 0usize;
        let mut failed: Vec<String> = vec![];
        for pid in &pids {
            let result = background_command("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .output();
            match result {
                Ok(o) if o.status.success() => ok_count += 1,
                Ok(o) => {
                    let detail = decode_console_output(&o.stderr);
                    let detail = detail.trim();
                    let detail = if detail.is_empty() {
                        decode_console_output(&o.stdout).trim().to_string()
                    } else {
                        detail.to_string()
                    };
                    failed.push(format!(
                        "PID {pid}: {}",
                        detail.chars().take(60).collect::<String>()
                    ));
                }
                Err(e) => failed.push(format!("PID {pid}: {e}")),
            }
        }
        if failed.is_empty() {
            Ok(format!("已成功结束 {ok_count} 个进程"))
        } else {
            Ok(format!(
                "已结束 {ok_count} 个进程，{} 个失败（{}）",
                failed.len(),
                failed.join("；")
            ))
        }
    }
}
