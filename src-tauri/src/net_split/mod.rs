//! 双网卡分流配置模块（Windows / macOS）。
//!
//! 目标：默认流量走有线网卡，指定网段（如 100.64.0.0/16）走 WiFi 网卡。
//! Windows：网络信息通过 PowerShell 读取（ConvertTo-Json），改动经 UAC 提权执行。
//! macOS：用 networksetup/ifconfig/netstat/route 采集与改动，经 osascript 管理员授权执行。
//! 两边都把采集结果归一成同一 JSON schema，由 serde_json 结构化解析（parse_snapshot）。

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

mod logic;
mod types;

pub use logic::{ParsedNet, compute_status, normalize_cidr, parse_ipv4, parse_snapshot};
pub(crate) use logic::{describe, same_subnet};
pub use types::*;

// ---------- 纯函数（可单测） ----------

/// "100.64.0.1" -> 0x6440_0001，非法返回 None

// ---------- PowerShell 执行 ----------

/// 读取网卡/路由信息的 PowerShell 脚本，输出 ConvertTo-Json -Compress
#[cfg(windows)]
const READ_SCRIPT: &str = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$adapters = @(Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
    [pscustomobject]@{ ifIndex = [int]$_.InterfaceIndex; name = $_.Name; alias = $_.InterfaceAlias; ifType = [int]$_.InterfaceType }
})
$addrs = @(Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' } | ForEach-Object {
    [pscustomobject]@{ ifIndex = [int]$_.InterfaceIndex; ip = $_.IPAddress; prefix = [int]$_.PrefixLength }
})
$gateways = @(Get-NetRoute -AddressFamily IPv4 -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | ForEach-Object {
    [pscustomobject]@{ ifIndex = [int]$_.InterfaceIndex; nextHop = $_.NextHop; routeMetric = [int]$_.RouteMetric; interfaceMetric = [int]$_.InterfaceMetric }
})
$ifaces = @(Get-NetIPInterface -AddressFamily IPv4 | ForEach-Object {
    [pscustomobject]@{ ifIndex = [int]$_.InterfaceIndex; metric = [int]$_.InterfaceMetric; auto = ($_.AutomaticMetric.ToString() -eq 'Enabled') }
})
$routes = @(Get-NetRoute -AddressFamily IPv4 -ErrorAction SilentlyContinue | ForEach-Object {
    [pscustomobject]@{ prefix = $_.DestinationPrefix; ifIndex = [int]$_.InterfaceIndex; nextHop = $_.NextHop; routeMetric = [int]$_.RouteMetric; interfaceMetric = [int]$_.InterfaceMetric }
})
[pscustomobject]@{ adapters = $adapters; addrs = $addrs; gateways = $gateways; ifaces = $ifaces; routes = $routes } | ConvertTo-Json -Depth 5 -Compress
"#;

#[cfg(windows)]
fn background_command(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// 中文 Windows 控制台输出是 GBK 编码，统一按 GBK 解码避免乱码
#[cfg(windows)]
fn decode_gbk(bytes: &[u8]) -> String {
    let (text, _, _) = encoding_rs::GBK.decode(bytes);
    text.into_owned()
}

/// 只读查询：直接跑 PowerShell，按退出码判定成败
#[cfg(windows)]
fn run_readonly(script: &str) -> Result<String, String> {
    let output = background_command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("运行 PowerShell 失败: {e}"))?;
    if !output.status.success() {
        let err = decode_gbk(&output.stderr);
        let err = err.trim();
        return Err(if err.is_empty() {
            format!("PowerShell 退出码异常: {}", output.status)
        } else {
            format!(
                "PowerShell 执行失败: {}",
                err.chars().take(300).collect::<String>()
            )
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
fn read_net() -> Result<ParsedNet, String> {
    parse_snapshot(&run_readonly(READ_SCRIPT)?)
}

#[cfg(target_os = "macos")]
fn read_net() -> Result<ParsedNet, String> {
    macos::read_net()
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn read_net() -> Result<ParsedNet, String> {
    Err("网络分流配置目前仅支持 Windows 与 macOS".into())
}

struct ScriptOutcome {
    ok: bool,
    data: Option<serde_json::Value>,
    error: Option<String>,
}

/// 提权执行改动脚本：用 runas crate（ShellExecuteEx runas 动词）弹 UAC，
/// 脚本结果写入 JSON 文件回传。body 中可用变量 $out（结果文件路径）与 $data（结果对象）。
#[cfg(windows)]
fn run_action_script(body: &str) -> Result<ScriptOutcome, String> {
    use std::io::Write;

    let temp = std::env::temp_dir();
    let unique = format!(
        "{}-{}",
        std::process::id(),
        chrono::Local::now().timestamp_millis()
    );
    let script_path = temp.join(format!("dhlr-net-split-{unique}.ps1"));
    let out_path = temp.join(format!("dhlr-net-split-out-{unique}.json"));

    let wrapper = r#"$ErrorActionPreference = 'Stop'
$out = '__OUT__'
try {
__BODY__
    @{ ok = $true; data = $data } | ConvertTo-Json -Depth 8 -Compress | ForEach-Object { [System.IO.File]::WriteAllText($out, $_) }
    exit 0
} catch {
    @{ ok = $false; error = $_.Exception.Message } | ConvertTo-Json -Compress | ForEach-Object { [System.IO.File]::WriteAllText($out, $_) }
    exit 1
}
"#;
    let script = wrapper
        .replace("__OUT__", &out_path.to_string_lossy().replace('\'', "''"))
        .replace("__BODY__", body);
    // 带 BOM 的 UTF-8，保证 Windows PowerShell 5.1 正确解析
    let mut file =
        std::fs::File::create(&script_path).map_err(|e| format!("创建临时脚本失败: {e}"))?;
    file.write_all(&[0xEF, 0xBB, 0xBF])
        .and_then(|_| file.write_all(script.as_bytes()))
        .map_err(|e| format!("写入临时脚本失败: {e}"))?;
    drop(file);

    // runas：已是管理员则直接执行；否则弹 UAC 提权。
    // runas 把 ShellExecuteEx 失败/用户取消统一返回为退出码 0xFFFFFFFF。
    let status = runas::Command::new("powershell")
        .args(&[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .status()
        .map_err(|e| format!("请求管理员权限失败: {e}"))?;

    let _ = std::fs::remove_file(&script_path);

    if status.code() == Some(-1) {
        return Err("已请求管理员权限，但 UAC 弹窗被取消或提权失败。如要应用配置，请重试并在弹窗中点击「是」。".into());
    }
    let text = std::fs::read_to_string(&out_path).map_err(|_| {
        "未能获取提权执行结果（未生成结果文件）。可能原因：UAC 弹窗被拒绝，或系统拦截了无窗口进程的提权请求。建议以管理员身份重启本程序后再试。".to_string()
    })?;
    let _ = std::fs::remove_file(&out_path);
    let parsed: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("解析脚本结果失败: {e}"))?;
    Ok(ScriptOutcome {
        ok: parsed["ok"].as_bool().unwrap_or(false),
        data: parsed.get("data").cloned(),
        error: parsed["error"].as_str().map(|s| s.to_string()),
    })
}

#[cfg(target_os = "macos")]
fn run_action_script(body: &str) -> Result<ScriptOutcome, String> {
    macos::run_action_script(body)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn run_action_script(_body: &str) -> Result<ScriptOutcome, String> {
    Ok(ScriptOutcome {
        ok: false,
        data: None,
        error: Some("网络分流配置目前仅支持 Windows 与 macOS".into()),
    })
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…(截断)", s.chars().take(max).collect::<String>())
    }
}

/// 一条分流规则计划出的出口网卡与网关（apply 时由共享逻辑算出，脚本生成用）
#[derive(Clone)]
struct PlannedRoute {
    rule: SplitRule,
    if_index: u32,
    gateway: String,
}

/// 平台改动脚本 + 供审计展示的人类可读命令列表
struct ActionScript {
    body: String,
    commands: Vec<String>,
}

mod store;

pub use store::load_state;
pub(crate) use store::{append_audit, read_audit, save_state};

// ---------- 快照/脚本构造 ----------

#[cfg(windows)]
fn route_snapshot_body(var: &str) -> String {
    format!(
        "${var} = (Get-NetRoute -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object DestinationPrefix, InterfaceIndex, NextHop, RouteMetric, InterfaceMetric | ConvertTo-Json -Depth 3 -Compress)"
    )
}

fn audit_entry(
    op: &str,
    ok: bool,
    commands: Vec<String>,
    error: Option<String>,
    before: String,
    after: String,
) -> AuditEntry {
    AuditEntry {
        time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        op: op.into(),
        ok,
        commands,
        error,
        before: truncate(&before, 4000),
        after: truncate(&after, 4000),
    }
}

// ---------- 平台改动脚本生成 ----------

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::*;

pub(crate) mod commands;

// ---------- macOS 实现 ----------

#[cfg(target_os = "macos")]
mod macos;

/// macOS 生成 apply 脚本：route add/delete 分流路由（不持久，重启失效）+
/// networksetup -ordernetworkservices 把有线服务排到最前（默认流量走有线）。
#[cfg(target_os = "macos")]
fn build_apply_script(
    wired: &NetAdapterInfo,
    wifi: &NetAdapterInfo,
    planned: &[PlannedRoute],
) -> ActionScript {
    let device_of = |idx: u32| -> String {
        if idx == wired.if_index {
            wired.name.clone()
        } else {
            wifi.name.clone()
        }
    };
    let mut commands = Vec::new();
    let mut body = String::new();
    body.push_str("netstat -rn -f inet > \"$BEFORE\"\n");
    for p in planned {
        let dev = device_of(p.if_index);
        body.push_str(&format!(
            "route delete -net {prefix} -ifscope {dev} 2>/dev/null || true\nroute add -net {prefix} {gw} -ifscope {dev} || fail \"route add -net {prefix} via {gw} on {dev} failed\"\n",
            prefix = p.rule.prefix,
            dev = dev,
            gw = p.gateway,
        ));
        commands.push(format!(
            "route add -net {} {} -ifscope {}",
            p.rule.prefix, p.gateway, dev
        ));
    }
    // 默认出口优先级：把有线服务排到最前（macOS 服务顺序决定默认路由优先级）
    if let Some(mut order) = macos::current_service_order() {
        let w = macos::shq(&wired.alias);
        let f = macos::shq(&wifi.alias);
        order.retain(|s| *s != wired.alias && *s != wifi.alias);
        let mut args = vec![w, f];
        args.extend(order.iter().map(|s| macos::shq(s)));
        body.push_str(&format!(
            "networksetup -ordernetworkservices {} || true\n",
            args.join(" ")
        ));
        commands.push(format!(
            "networksetup -ordernetworkservices {}",
            args.join(" ")
        ));
    }
    body.push_str("netstat -rn -f inet > \"$AFTER\"\nprintf '{\"ok\":true}' > \"$OUT\"\n");
    ActionScript { body, commands }
}

#[cfg(target_os = "macos")]
fn build_restore_script(snapshot: &ApplySnapshot) -> Result<ActionScript, String> {
    let parsed = read_net()?;
    let device_of = |idx: u32| -> String {
        parsed
            .adapters
            .iter()
            .find(|a| a.if_index == idx)
            .map(|a| a.name.clone())
            .unwrap_or_default()
    };
    let mut commands = Vec::new();
    let mut body = String::new();
    body.push_str("netstat -rn -f inet > \"$BEFORE\"\n");
    for route in &snapshot.routes {
        let dev = device_of(route.if_index);
        if dev.is_empty() {
            continue;
        }
        body.push_str(&format!(
            "route delete -net {prefix} -ifscope {dev} 2>/dev/null || true\n",
            prefix = route.prefix,
            dev = dev
        ));
        commands.push(format!(
            "route delete -net {} -ifscope {}",
            route.prefix, dev
        ));
    }
    if let Some(order) = &snapshot.service_order {
        let args: Vec<String> = order.iter().map(|s| macos::shq(s)).collect();
        body.push_str(&format!(
            "networksetup -ordernetworkservices {} || true\n",
            args.join(" ")
        ));
        commands.push(format!(
            "networksetup -ordernetworkservices {}",
            args.join(" ")
        ));
    }
    body.push_str("netstat -rn -f inet > \"$AFTER\"\nprintf '{\"ok\":true}' > \"$OUT\"\n");
    Ok(ActionScript { body, commands })
}

#[cfg(target_os = "macos")]
fn build_static_ip_script(payload: &StaticIpPayload) -> Result<ActionScript, String> {
    let parsed = read_net()?;
    let adapter = parsed
        .adapters
        .iter()
        .find(|a| a.if_index == payload.if_index)
        .ok_or_else(|| {
            format!(
                "找不到 ifIndex 为 {} 的网卡，请刷新后重试",
                payload.if_index
            )
        })?;
    let mask = macos::prefix_to_netmask(payload.prefix_len);
    let body = format!(
        "networksetup -setmanual {port} {ip} {mask} {gw} || fail \"networksetup -setmanual {port} failed\"\nprintf '{{\"ok\":true}}' > \"$OUT\"\n",
        port = macos::shq(&adapter.alias),
        ip = payload.ip,
        mask = mask,
        gw = payload.gateway,
    );
    let commands = vec![format!(
        "networksetup -setmanual {} {}/{} {}",
        adapter.alias, payload.ip, payload.prefix_len, payload.gateway
    )];
    Ok(ActionScript { body, commands })
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn build_apply_script(
    _w: &NetAdapterInfo,
    _f: &NetAdapterInfo,
    _p: &[PlannedRoute],
) -> ActionScript {
    ActionScript {
        body: String::new(),
        commands: vec!["不支持的平台".into()],
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn build_restore_script(_s: &ApplySnapshot) -> Result<ActionScript, String> {
    Ok(ActionScript {
        body: String::new(),
        commands: vec!["不支持的平台".into()],
    })
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn build_static_ip_script(_p: &StaticIpPayload) -> Result<ActionScript, String> {
    Ok(ActionScript {
        body: String::new(),
        commands: vec!["不支持的平台".into()],
    })
}

// ---------- 单测 ----------

#[cfg(test)]
mod tests;
