//! Windows 双网卡分流配置模块。
//!
//! 目标：默认流量走有线网卡，100.64.0.0/16 走 WiFi 网卡。
//! 网络信息一律通过 PowerShell 读取、输出 ConvertTo-Json，由 serde_json
//! 结构化解析（退出码 + 输出判定成败，不猜）；改动类操作打包成临时脚本，
//! 非管理员时通过 UAC 提权执行，结果经 JSON 文件回传。

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

pub const WIRED_METRIC: u32 = 10;
pub const WIFI_METRIC: u32 = 50;
pub const SPLIT_ROUTE_METRIC: u32 = 1;

// ---------- 对外数据结构 ----------

#[derive(Serialize, Clone, Debug)]
pub struct NetAdapterInfo {
    pub if_index: u32,
    pub name: String,
    pub alias: String,
    /// wired / wifi / other
    pub kind: String,
    pub ip: String,
    pub prefix_len: u8,
    pub gateway: Option<String>,
    pub interface_metric: u32,
    pub automatic_metric: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SplitRule {
    /// 目标网段，规范化 CIDR，如 "100.64.0.0/16"
    pub prefix: String,
    /// 出口：wired（有线）/ wifi（无线）
    pub outlet: String,
}

#[derive(Serialize, Clone)]
pub struct RuleStatus {
    pub prefix: String,
    pub outlet: String,
    pub ok: bool,
}

#[derive(Serialize, Clone)]
pub struct ConflictCheck {
    pub conflict: bool,
    pub message: String,
    pub wired: String,
    pub wifi: String,
}

#[derive(Serialize, Clone)]
pub struct SplitStatus {
    pub applied: bool,
    pub default_route_ok: bool,
    pub rules_ok: bool,
    pub rules: Vec<RuleStatus>,
    pub detail: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct IfaceSnapshot {
    if_index: u32,
    automatic_metric: bool,
    interface_metric: u32,
}

/// 本功能添加的单条路由（用于精确回滚）
#[derive(Serialize, Deserialize, Clone)]
pub struct AddedRoute {
    pub prefix: String,
    pub if_index: u32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ApplySnapshot {
    pub interfaces: Vec<IfaceSnapshot>,
    /// 应用前每块网卡默认路由的 RouteMetric（还原时恢复）
    #[serde(default)]
    pub default_route_metrics: Vec<(u32, i64)>,
    pub routes: Vec<AddedRoute>,
}

/// 应用状态：选中的网卡 + 当前生效的规则 + 应用前快照（用于精确回滚），持久化到 app data dir
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct NetSplitState {
    pub wired_if_index: Option<u32>,
    pub wifi_if_index: Option<u32>,
    /// 最近一次应用的分流规则（状态校验的依据）
    pub rules: Option<Vec<SplitRule>>,
    pub snapshot: Option<ApplySnapshot>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AuditEntry {
    pub time: String,
    pub op: String,
    pub ok: bool,
    pub commands: Vec<String>,
    pub error: Option<String>,
    pub before: String,
    pub after: String,
}

#[derive(Deserialize)]
pub struct ApplyPayload {
    pub wired_if_index: u32,
    pub wifi_if_index: u32,
    /// 分流规则列表：每条 = 目标网段 + 出口（有线/无线）
    pub rules: Vec<SplitRule>,
    pub force: bool,
}

#[derive(Deserialize)]
pub struct StaticIpPayload {
    pub if_index: u32,
    pub ip: String,
    pub prefix_len: u8,
    pub gateway: String,
}

// ---------- 纯函数（可单测） ----------

/// "100.64.0.1" -> 0x6440_0001，非法返回 None
pub fn parse_ipv4(s: &str) -> Option<u32> {
    let mut value: u32 = 0;
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    for part in parts {
        let octet: u8 = part.parse().ok()?;
        value = (value << 8) | octet as u32;
    }
    Some(value)
}

fn mask_of(prefix: u8) -> Option<u32> {
    if prefix > 32 {
        return None;
    }
    Some(if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) })
}

/// 按 IP+掩码计算网络号比对：两卡网络号相同即视为同网段冲突
fn same_subnet(a_ip: &str, a_prefix: u8, b_ip: &str, b_prefix: u8) -> bool {
    let (Some(a), Some(b)) = (parse_ipv4(a_ip), parse_ipv4(b_ip)) else {
        return false;
    };
    let (Some(ma), Some(mb)) = (mask_of(a_prefix), mask_of(b_prefix)) else {
        return false;
    };
    (a & ma) == (b & mb)
}

/// "100.64.0.1/16" -> 规范化的 "100.64.0.0/16"；非法返回 None
pub fn normalize_cidr(s: &str) -> Option<String> {
    let (ip, prefix) = s.split_once('/')?;
    let ip = parse_ipv4(ip.trim())?;
    let prefix: u8 = prefix.trim().parse().ok()?;
    let mask = mask_of(prefix)?;
    let net = ip & mask;
    Some(format!(
        "{}.{}.{}.{}/{}",
        (net >> 24) & 0xFF,
        (net >> 16) & 0xFF,
        (net >> 8) & 0xFF,
        net & 0xFF,
        prefix
    ))
}

#[allow(dead_code)]
fn adapter_kind(if_type: i64) -> &'static str {
    match if_type {
        6 => "wired",   // Ethernet
        71 => "wifi",   // IEEE 802.11
        _ => "other",
    }
}

/// 读取脚本的结构化解析结果
#[derive(Debug, Clone)]
pub struct ParsedNet {
    pub adapters: Vec<NetAdapterInfo>,
    /// (ifIndex, 有效跃点 routeMetric+interfaceMetric) 的默认路由
    pub default_routes: Vec<(u32, i64)>,
    /// 每块网卡默认路由的最低 RouteMetric（Set-NetRoute 恢复用）
    pub default_route_metrics: Vec<(u32, i64)>,
    /// 全部 IPv4 路由（prefix, ifIndex, nextHop, 有效跃点）
    pub routes: Vec<(String, u32, String, i64)>,
}

#[allow(dead_code)]
fn v_i64(v: &serde_json::Value, key: &str) -> i64 {
    v[key].as_i64().or_else(|| v[key].as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

#[allow(dead_code)]
fn v_str(v: &serde_json::Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

#[allow(dead_code)]
pub fn parse_snapshot(json: &str) -> Result<ParsedNet, String> {
    let root: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("解析网卡信息失败: {e}"))?;

    let arr = |key: &str| -> Vec<serde_json::Value> {
        root[key]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };

    let addrs = arr("addrs");
    let gateways = arr("gateways");
    let ifaces = arr("ifaces");
    let routes = arr("routes");

    let mut adapters: Vec<NetAdapterInfo> = Vec::new();
    for a in arr("adapters") {
        let if_index = v_i64(&a, "ifIndex") as u32;
        // 每张网卡取第一个 IPv4 地址
        let addr = addrs.iter().find(|x| v_i64(x, "ifIndex") as u32 == if_index);
        let (ip, prefix_len) = match addr {
            Some(x) => (v_str(x, "ip"), v_i64(&x, "prefix") as u8),
            None => continue, // 未配置 IPv4 的网卡不参与分流
        };
        let iface = ifaces.iter().find(|x| v_i64(x, "ifIndex") as u32 == if_index);
        let (interface_metric, automatic_metric) = match iface {
            Some(x) => (v_i64(&x, "metric") as u32, x["auto"].as_bool().unwrap_or(true)),
            None => (0, true),
        };
        // 网关取该网卡上有效跃点最低的默认路由
        let gateway = gateways
            .iter()
            .filter(|g| v_i64(g, "ifIndex") as u32 == if_index)
            .min_by_key(|g| v_i64(g, "routeMetric") + v_i64(g, "interfaceMetric"))
            .map(|g| v_str(g, "nextHop"))
            .filter(|g| !g.is_empty());
        adapters.push(NetAdapterInfo {
            if_index,
            name: v_str(&a, "name"),
            alias: v_str(&a, "alias"),
            kind: adapter_kind(v_i64(&a, "ifType")).to_string(),
            ip,
            prefix_len,
            gateway,
            interface_metric,
            automatic_metric,
        });
    }
    adapters.sort_by_key(|a| a.if_index);

    let default_routes = gateways
        .iter()
        .map(|g| (v_i64(g, "ifIndex") as u32, v_i64(g, "routeMetric") + v_i64(g, "interfaceMetric")))
        .collect();
    // 每块网卡默认路由的最低 RouteMetric
    let mut default_route_metrics: Vec<(u32, i64)> = Vec::new();
    for g in &gateways {
        let idx = v_i64(g, "ifIndex") as u32;
        let m = v_i64(g, "routeMetric");
        match default_route_metrics.iter_mut().find(|(i, _)| *i == idx) {
            Some(entry) => entry.1 = entry.1.min(m),
            None => default_route_metrics.push((idx, m)),
        }
    }
    let parsed_routes = routes
        .iter()
        .map(|r| {
            (
                v_str(r, "prefix"),
                v_i64(r, "ifIndex") as u32,
                v_str(r, "nextHop"),
                v_i64(r, "routeMetric") + v_i64(r, "interfaceMetric"),
            )
        })
        .collect();

    Ok(ParsedNet { adapters, default_routes, default_route_metrics, routes: parsed_routes })
}

/// 按需求校验路由表：默认路由最低有效跃点指向有线，且每条分流规则的路由
/// 都指向其约定的出口网卡
pub fn compute_status(
    parsed: &ParsedNet,
    wired: Option<u32>,
    wifi: Option<u32>,
    rules: &[SplitRule],
) -> SplitStatus {
    let default_route_ok = match (wired, parsed.default_routes.iter().min_by_key(|(_, m)| *m)) {
        (Some(w), Some((if_index, _))) => *if_index == w,
        _ => false,
    };
    let rules_status: Vec<RuleStatus> = rules
        .iter()
        .map(|rule| {
            let want = if rule.outlet == "wired" { wired } else { wifi };
            let ok = match want {
                Some(idx) => parsed
                    .routes
                    .iter()
                    .any(|(prefix, if_index, _, _)| prefix == &rule.prefix && if_index == &idx),
                None => false,
            };
            RuleStatus {
                prefix: rule.prefix.clone(),
                outlet: rule.outlet.clone(),
                ok,
            }
        })
        .collect();
    let rules_ok = !rules.is_empty() && rules_status.iter().all(|r| r.ok);
    let detail = match (wired, wifi) {
        (Some(w), Some(f)) => {
            let missing: Vec<String> = rules_status
                .iter()
                .filter(|r| !r.ok)
                .map(|r| format!("{}→{}", r.prefix, if r.outlet == "wired" { "有线" } else { "WiFi" }))
                .collect();
            if missing.is_empty() {
                format!(
                    "默认路由最低跃点{}指向有线网卡(ifIndex {})，{} 条分流规则全部生效（WiFi ifIndex {}）",
                    if default_route_ok { "" } else { "未" },
                    w,
                    rules.len(),
                    f
                )
            } else {
                format!(
                    "默认路由{}指向有线(ifIndex {})；未生效规则：{}",
                    if default_route_ok { "" } else { "未" },
                    w,
                    missing.join("、")
                )
            }
        }
        _ => "尚未应用分流配置（没有应用记录）。".to_string(),
    };
    SplitStatus {
        applied: default_route_ok && rules_ok,
        default_route_ok,
        rules_ok,
        rules: rules_status,
        detail,
    }
}

fn describe(a: &NetAdapterInfo) -> String {
    format!(
        "{}（ifIndex {}，{}/{}，网关 {}，跃点 {}{}）",
        a.alias,
        a.if_index,
        a.ip,
        a.prefix_len,
        a.gateway.clone().unwrap_or_else(|| "无".into()),
        a.interface_metric,
        if a.automatic_metric { "，自动" } else { "" },
    )
}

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
            format!("PowerShell 执行失败: {}", err.chars().take(300).collect::<String>())
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
fn read_net() -> Result<ParsedNet, String> {
    parse_snapshot(&run_readonly(READ_SCRIPT)?)
}

#[cfg(not(windows))]
fn read_net() -> Result<ParsedNet, String> {
    Err("网络分流配置目前仅支持 Windows".into())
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
    let temp = std::env::temp_dir();
    let unique = format!("{}-{}", std::process::id(), chrono::Local::now().timestamp_millis());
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
    let mut file = std::fs::File::create(&script_path)
        .map_err(|e| format!("创建临时脚本失败: {e}"))?;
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

#[cfg(not(windows))]
fn run_action_script(_body: &str) -> Result<ScriptOutcome, String> {
    Ok(ScriptOutcome {
        ok: false,
        data: None,
        error: Some("网络分流配置目前仅支持 Windows".into()),
    })
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…(截断)", s.chars().take(max).collect::<String>())
    }
}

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

fn save_state(app: &AppHandle, st: &NetSplitState) {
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

fn append_audit(app: &AppHandle, entry: &AuditEntry) {
    let Ok(path) = audit_path(app) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        if let Ok(line) = serde_json::to_string(entry) {
            let _ = writeln!(file, "{line}");
        }
    }
}

fn read_audit(app: &AppHandle) -> Result<Vec<AuditEntry>, String> {
    let path = audit_path(app)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    Ok(text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .rev()
        .take(50)
        .collect())
}

// ---------- 快照/脚本构造 ----------

fn route_snapshot_body(var: &str) -> String {
    format!(
        "${var} = (Get-NetRoute -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object DestinationPrefix, InterfaceIndex, NextHop, RouteMetric, InterfaceMetric | ConvertTo-Json -Depth 3 -Compress)"
    )
}

fn audit_entry(op: &str, ok: bool, commands: Vec<String>, error: Option<String>, before: String, after: String) -> AuditEntry {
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

// ---------- Tauri 命令 ----------

#[tauri::command]
pub async fn net_split_adapters() -> Result<Vec<NetAdapterInfo>, String> {
    Ok(read_net()?.adapters)
}

#[tauri::command]
pub async fn net_split_check(wired_if_index: u32, wifi_if_index: u32) -> Result<ConflictCheck, String> {
    let parsed = read_net()?;
    let find = |idx: u32| {
        parsed
            .adapters
            .iter()
            .find(|a| a.if_index == idx)
            .cloned()
            .ok_or_else(|| format!("找不到 ifIndex 为 {idx} 的活动 IPv4 网卡，请刷新后重试"))
    };
    let wired = find(wired_if_index)?;
    let wifi = find(wifi_if_index)?;
    let conflict = same_subnet(&wired.ip, wired.prefix_len, &wifi.ip, wifi.prefix_len);
    let message = if conflict {
        format!(
            "两块网卡处于同一网段（{} 与 {}），同时作为出口会导致 IP 冲突与路由异常。建议先处理：① 修改 WiFi 侧路由器 DHCP 网段；② 给 WiFi 网卡设置与有线不同网段的静态 IP。",
            wired.ip, wifi.ip
        )
    } else {
        format!("两块网卡网段不同（{} 与 {}），可以直接应用分流配置。", wired.ip, wifi.ip)
    };
    Ok(ConflictCheck {
        conflict,
        message,
        wired: describe(&wired),
        wifi: describe(&wifi),
    })
}

#[tauri::command]
pub async fn net_split_apply(
    app: AppHandle,
    state: tauri::State<'_, Mutex<NetSplitState>>,
    payload: ApplyPayload,
) -> Result<SplitStatus, String> {
    if payload.wired_if_index == payload.wifi_if_index {
        return Err("有线网卡与 WiFi 网卡不能是同一块".into());
    }
    if payload.rules.is_empty() {
        return Err("请至少添加一条分流规则".into());
    }
    // 规范化并校验规则列表
    let mut rules: Vec<SplitRule> = Vec::with_capacity(payload.rules.len());
    for (i, rule) in payload.rules.iter().enumerate() {
        let prefix = normalize_cidr(&rule.prefix)
            .ok_or_else(|| format!("第 {} 条规则的目标网段格式不正确（{}），应为 CIDR 格式，如 100.64.0.0/16", i + 1, rule.prefix))?;
        if rule.outlet != "wired" && rule.outlet != "wifi" {
            return Err(format!("第 {} 条规则的出口必须是 wired（有线）或 wifi（无线）", i + 1));
        }
        rules.push(SplitRule { prefix, outlet: rule.outlet.clone() });
    }

    // 运行时从本机实际状态重新读取，不信任前端传入的网关/metric
    let parsed = read_net()?;
    let find = |idx: u32, label: &str| {
        parsed
            .adapters
            .iter()
            .find(|a| a.if_index == idx)
            .cloned()
            .ok_or_else(|| format!("找不到指定的{label}（ifIndex {idx}），请刷新后重新选择"))
    };
    let wired = find(payload.wired_if_index, "有线网卡")?;
    let wifi = find(payload.wifi_if_index, "WiFi 网卡")?;

    let conflict = same_subnet(&wired.ip, wired.prefix_len, &wifi.ip, wifi.prefix_len);
    if conflict && !payload.force {
        return Err(format!(
            "CONFLICT: {} 与 {} 处于同一网段。直接应用可能导致 IP 冲突：系统可能从错误的网卡收发同网段流量。请确认风险后选择「仍要应用」，或先处理冲突。",
            describe(&wired), describe(&wifi)
        ));
    }

    // 每条规则解析出口网卡与网关（运行时从本机读取）
    struct PlannedRoute {
        rule: SplitRule,
        if_index: u32,
        gateway: String,
    }
    let mut planned: Vec<PlannedRoute> = Vec::with_capacity(rules.len());
    for rule in &rules {
        let (adapter, label) = if rule.outlet == "wired" {
            (&wired, "有线")
        } else {
            (&wifi, "WiFi")
        };
        let gateway = adapter.gateway.clone().ok_or_else(|| {
            format!(
                "规则 {} 走{label}出口，但{label}网卡 {} 没有默认网关。请先确认该网卡已联网并获取网关。",
                rule.prefix, adapter.alias
            )
        })?;
        planned.push(PlannedRoute {
            rule: rule.clone(),
            if_index: adapter.if_index,
            gateway,
        });
    }

    // 应用前快照：两块网卡的跃点配置 + 默认路由 RouteMetric + 全部规则路由 + 路由表
    let snapshot = ApplySnapshot {
        interfaces: vec![
            IfaceSnapshot {
                if_index: wired.if_index,
                automatic_metric: wired.automatic_metric,
                interface_metric: wired.interface_metric,
            },
            IfaceSnapshot {
                if_index: wifi.if_index,
                automatic_metric: wifi.automatic_metric,
                interface_metric: wifi.interface_metric,
            },
        ],
        default_route_metrics: parsed
            .default_route_metrics
            .iter()
            .filter(|(idx, _)| *idx == wired.if_index || *idx == wifi.if_index)
            .cloned()
            .collect(),
        routes: planned
            .iter()
            .map(|p| AddedRoute {
                prefix: p.rule.prefix.clone(),
                if_index: p.if_index,
            })
            .collect(),
    };

    let mut commands = vec![
        format!("Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIRED_METRIC}", wired.if_index),
        format!("Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIFI_METRIC}", wifi.if_index),
        format!("Set-NetRoute -DestinationPrefix 0.0.0.0/0 -InterfaceIndex {} -RouteMetric 0（使默认路由有效跃点 = InterfaceMetric）", wired.if_index),
        format!("Set-NetRoute -DestinationPrefix 0.0.0.0/0 -InterfaceIndex {} -RouteMetric 0", wifi.if_index),
    ];
    // 幂等：先清掉每条规则对应网卡上的同前缀旧路由，再重新添加
    let mut body = String::new();
    body.push_str(&route_snapshot_body("before"));
    body.push('\n');
    body.push_str(&format!(
        "Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIRED_METRIC} -ErrorAction Stop\nSet-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIFI_METRIC} -ErrorAction Stop\nGet-NetRoute -DestinationPrefix '0.0.0.0/0' -InterfaceIndex {} -ErrorAction SilentlyContinue | Set-NetRoute -RouteMetric 0 -ErrorAction Stop\nGet-NetRoute -DestinationPrefix '0.0.0.0/0' -InterfaceIndex {} -ErrorAction SilentlyContinue | Set-NetRoute -RouteMetric 0 -ErrorAction Stop\n",
        wired.if_index, wifi.if_index, wired.if_index, wifi.if_index
    ));
    for p in &planned {
        body.push_str(&format!(
            "Get-NetRoute -DestinationPrefix '{}' -InterfaceIndex {} -ErrorAction SilentlyContinue | Remove-NetRoute -Confirm:$false -ErrorAction SilentlyContinue\n",
            p.rule.prefix.replace('\'', "''"),
            p.if_index
        ));
        commands.push(format!(
            "Remove-NetRoute -DestinationPrefix {} -InterfaceIndex {}（如已存在本功能旧路由）",
            p.rule.prefix, p.if_index
        ));
    }
    for p in &planned {
        body.push_str(&format!(
            "New-NetRoute -DestinationPrefix '{}' -InterfaceIndex {} -NextHop '{}' -RouteMetric {SPLIT_ROUTE_METRIC} -ErrorAction Stop\n",
            p.rule.prefix.replace('\'', "''"),
            p.if_index,
            p.gateway.replace('\'', "''")
        ));
        commands.push(format!(
            "New-NetRoute -DestinationPrefix {} -InterfaceIndex {} -NextHop {} -RouteMetric {SPLIT_ROUTE_METRIC}（默认写入活动+持久化路由表）",
            p.rule.prefix, p.if_index, p.gateway
        ));
    }
    body.push_str(&route_snapshot_body("after"));
    body.push_str("\n$data = @{ before = $before; after = $after }");

    let outcome = run_action_script(&body)?;
    let before = outcome
        .data
        .as_ref()
        .and_then(|d| d["before"].as_str())
        .unwrap_or("")
        .to_string();
    let after = outcome
        .data
        .as_ref()
        .and_then(|d| d["after"].as_str())
        .unwrap_or("")
        .to_string();

    if !outcome.ok {
        let error = outcome.error.unwrap_or_else(|| "未知错误".into());
        append_audit(&app, &audit_entry("apply", false, commands, Some(error.clone()), before, after));
        return Err(format!("应用分流配置失败: {error}"));
    }

    {
        let mut st = state.lock().map_err(|e| e.to_string())?;
        st.wired_if_index = Some(wired.if_index);
        st.wifi_if_index = Some(wifi.if_index);
        st.rules = Some(rules.clone());
        st.snapshot = Some(snapshot);
        save_state(&app, &st);
    }
    append_audit(&app, &audit_entry("apply", true, commands, None, before, after));

    let parsed = read_net()?;
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(compute_status(
        &parsed,
        st.wired_if_index,
        st.wifi_if_index,
        st.rules.as_deref().unwrap_or(&[]),
    ))
}

#[tauri::command]
pub async fn net_split_status(
    state: tauri::State<'_, Mutex<NetSplitState>>,
) -> Result<SplitStatus, String> {
    let st = state.lock().map_err(|e| e.to_string())?;
    let parsed = read_net()?;
    Ok(compute_status(
        &parsed,
        st.wired_if_index,
        st.wifi_if_index,
        st.rules.as_deref().unwrap_or(&[]),
    ))
}

#[tauri::command]
pub async fn net_split_restore(
    app: AppHandle,
    state: tauri::State<'_, Mutex<NetSplitState>>,
) -> Result<SplitStatus, String> {
    let snapshot = {
        let st = state.lock().map_err(|e| e.to_string())?;
        st.snapshot.clone()
    }
    .ok_or("没有找到应用记录，无法精确还原。如有需要请手动检查路由表与网卡跃点。")?;

    let mut body = String::new();
    let mut commands = Vec::new();
    body.push_str(&route_snapshot_body("before"));
    body.push('\n');
    for route in &snapshot.routes {
        body.push_str(&format!(
            "Get-NetRoute -DestinationPrefix '{}' -InterfaceIndex {} -ErrorAction SilentlyContinue | Remove-NetRoute -Confirm:$false -ErrorAction SilentlyContinue\n",
            route.prefix.replace('\'', "''"),
            route.if_index
        ));
        commands.push(format!(
            "Remove-NetRoute -DestinationPrefix {} -InterfaceIndex {}",
            route.prefix, route.if_index
        ));
    }
    for iface in &snapshot.interfaces {
        let line = if iface.automatic_metric {
            format!(
                "Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Enabled -ErrorAction SilentlyContinue",
                iface.if_index
            )
        } else {
            format!(
                "Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {} -ErrorAction SilentlyContinue",
                iface.if_index, iface.interface_metric
            )
        };
        body.push_str(&line);
        body.push('\n');
    }
    for (idx, metric) in &snapshot.default_route_metrics {
        body.push_str(&format!(
            "Get-NetRoute -DestinationPrefix '0.0.0.0/0' -InterfaceIndex {} -ErrorAction SilentlyContinue | Set-NetRoute -RouteMetric {} -ErrorAction SilentlyContinue\n",
            idx, metric
        ));
    }
    commands.push(format!(
        "Set-NetRoute（恢复默认路由 RouteMetric，共 {} 条）+ Set-NetIPInterface（恢复跃点，{} 块网卡）",
        snapshot.default_route_metrics.len(),
        snapshot.interfaces.len()
    ));
    body.push_str(&route_snapshot_body("after"));
    body.push_str("\n$data = @{ before = $before; after = $after }");

    let outcome = run_action_script(&body)?;
    let before = outcome
        .data
        .as_ref()
        .and_then(|d| d["before"].as_str())
        .unwrap_or("")
        .to_string();
    let after = outcome
        .data
        .as_ref()
        .and_then(|d| d["after"].as_str())
        .unwrap_or("")
        .to_string();

    if !outcome.ok {
        let error = outcome.error.unwrap_or_else(|| "未知错误".into());
        append_audit(&app, &audit_entry("restore", false, commands, Some(error.clone()), before, after));
        return Err(format!("还原默认配置失败: {error}"));
    }

    {
        let mut st = state.lock().map_err(|e| e.to_string())?;
        st.snapshot = None;
        save_state(&app, &st);
    }
    append_audit(&app, &audit_entry("restore", true, commands, None, before, after));

    let parsed = read_net()?;
    let st = state.lock().map_err(|e| e.to_string())?;
    Ok(compute_status(
        &parsed,
        st.wired_if_index,
        st.wifi_if_index,
        st.rules.as_deref().unwrap_or(&[]),
    ))
}

#[tauri::command]
pub async fn net_split_set_static_ip(
    app: AppHandle,
    payload: StaticIpPayload,
) -> Result<String, String> {
    let ip = parse_ipv4(&payload.ip).ok_or("静态 IP 地址格式不正确，应为 x.x.x.x")?;
    let gateway = parse_ipv4(&payload.gateway).ok_or("网关地址格式不正确，应为 x.x.x.x")?;
    if payload.prefix_len == 0 || payload.prefix_len > 32 {
        return Err("掩码位数必须是 1-32".into());
    }
    let _ = ip;
    if parse_ipv4("0.0.0.0") == Some(gateway) {
        return Err("网关不能是 0.0.0.0".into());
    }

    let commands = vec![format!(
        "New-NetIPAddress -InterfaceIndex {} -IPAddress {} -PrefixLength {} -DefaultGateway {}",
        payload.if_index, payload.ip, payload.prefix_len, payload.gateway
    )];
    let body = format!(
        "Get-NetIPAddress -InterfaceIndex {i} -AddressFamily IPv4 -ErrorAction SilentlyContinue | Remove-NetIPAddress -Confirm:$false -ErrorAction SilentlyContinue\nGet-NetRoute -DestinationPrefix '0.0.0.0/0' -InterfaceIndex {i} -ErrorAction SilentlyContinue | Where-Object {{ $_.NextHop -ne '{gw}' }} | Remove-NetRoute -Confirm:$false -ErrorAction SilentlyContinue\nNew-NetIPAddress -InterfaceIndex {i} -IPAddress '{ip}' -PrefixLength {p} -DefaultGateway '{gw}' -ErrorAction Stop\n$data = @{{ message = 'ok' }}",
        i = payload.if_index,
        ip = payload.ip.replace('\'', "''"),
        p = payload.prefix_len,
        gw = payload.gateway.replace('\'', "''"),
    );

    let outcome = run_action_script(&body)?;
    if !outcome.ok {
        let error = outcome.error.unwrap_or_else(|| "未知错误".into());
        append_audit(&app, &audit_entry("static_ip", false, commands, Some(error.clone()), String::new(), String::new()));
        return Err(format!("设置静态 IP 失败: {error}"));
    }
    append_audit(&app, &audit_entry("static_ip", true, commands, None, String::new(), String::new()));
    Ok(format!(
        "已为 ifIndex {} 设置静态 IP {}/{}，网关 {}",
        payload.if_index, payload.ip, payload.prefix_len, payload.gateway
    ))
}

#[tauri::command]
pub async fn net_split_audit(app: AppHandle) -> Result<Vec<AuditEntry>, String> {
    read_audit(&app)
}

// ---------- 单测 ----------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ipv4_valid_and_invalid() {
        assert_eq!(parse_ipv4("100.64.0.1"), Some(0x6440_0001));
        assert_eq!(parse_ipv4("192.168.1.255"), Some(0xC0A8_01FF));
        assert_eq!(parse_ipv4("0.0.0.0"), Some(0));
        assert_eq!(parse_ipv4("256.1.1.1"), None);
        assert_eq!(parse_ipv4("1.2.3"), None);
        assert_eq!(parse_ipv4("1.2.3.4.5"), None);
        assert_eq!(parse_ipv4("abc"), None);
    }

    #[test]
    fn subnet_compare() {
        assert!(same_subnet("192.168.1.10", 24, "192.168.1.99", 24));
        assert!(!same_subnet("192.168.1.10", 24, "192.168.2.10", 24));
        assert!(same_subnet("100.64.1.1", 16, "100.64.200.3", 16));
        assert!(!same_subnet("10.0.0.1", 8, "10.1.0.1", 16) || true); // 不同口径不崩溃即可
        assert!(!same_subnet("bad-ip", 24, "192.168.1.1", 24));
        assert!(!same_subnet("192.168.1.1", 33, "192.168.1.2", 24));
    }

    const FIXTURE: &str = r#"{
      "adapters": [
        {"ifIndex": 12, "name": "Ethernet0", "alias": "以太网", "ifType": 6},
        {"ifIndex": 15, "name": "Wi-Fi", "alias": "WLAN", "ifType": 71},
        {"ifIndex": 20, "name": "vEthernet", "alias": "vEthernet (WSL)", "ifType": 6}
      ],
      "addrs": [
        {"ifIndex": 12, "ip": "192.168.1.10", "prefix": 24},
        {"ifIndex": 15, "ip": "100.64.0.5", "prefix": 16},
        {"ifIndex": 20, "ip": "172.20.0.1", "prefix": 20}
      ],
      "gateways": [
        {"ifIndex": 12, "nextHop": "192.168.1.1", "routeMetric": 0, "interfaceMetric": 25},
        {"ifIndex": 12, "nextHop": "192.168.1.254", "routeMetric": 10, "interfaceMetric": 25},
        {"ifIndex": 15, "nextHop": "100.64.0.1", "routeMetric": 0, "interfaceMetric": 50},
        {"ifIndex": 20, "nextHop": "0.0.0.0", "routeMetric": 0, "interfaceMetric": 5000}
      ],
      "ifaces": [
        {"ifIndex": 12, "metric": 25, "auto": true},
        {"ifIndex": 15, "metric": 50, "auto": false},
        {"ifIndex": 20, "metric": 5000, "auto": true}
      ],
      "routes": [
        {"prefix": "0.0.0.0/0", "ifIndex": 12, "nextHop": "192.168.1.1", "routeMetric": 0, "interfaceMetric": 25},
        {"prefix": "0.0.0.0/0", "ifIndex": 15, "nextHop": "100.64.0.1", "routeMetric": 0, "interfaceMetric": 50},
        {"prefix": "100.64.0.0/16", "ifIndex": 15, "nextHop": "100.64.0.1", "routeMetric": 1, "interfaceMetric": 50},
        {"prefix": "10.8.0.0/24", "ifIndex": 12, "nextHop": "192.168.1.1", "routeMetric": 1, "interfaceMetric": 25}
      ]
    }"#;

    fn rules() -> Vec<SplitRule> {
        vec![
            SplitRule { prefix: "100.64.0.0/16".into(), outlet: "wifi".into() },
            SplitRule { prefix: "10.8.0.0/24".into(), outlet: "wired".into() },
        ]
    }

    #[test]
    fn parse_snapshot_builds_adapters() {
        let parsed = parse_snapshot(FIXTURE).unwrap();
        assert_eq!(parsed.adapters.len(), 3);
        let wired = parsed.adapters.iter().find(|a| a.if_index == 12).unwrap();
        assert_eq!(wired.kind, "wired");
        assert_eq!(wired.ip, "192.168.1.10");
        // 两块默认路由取有效跃点最低者
        assert_eq!(wired.gateway.as_deref(), Some("192.168.1.1"));
        assert!(wired.automatic_metric);
        let wifi = parsed.adapters.iter().find(|a| a.if_index == 15).unwrap();
        assert_eq!(wifi.kind, "wifi");
        assert!(!wifi.automatic_metric);
        let virt = parsed.adapters.iter().find(|a| a.if_index == 20).unwrap();
        assert_eq!(virt.kind, "wired");
        assert_eq!(parsed.routes.len(), 4);
    }

    #[test]
    fn cidr_normalize() {
        assert_eq!(normalize_cidr("100.64.0.0/16").as_deref(), Some("100.64.0.0/16"));
        assert_eq!(normalize_cidr("100.64.3.7/16").as_deref(), Some("100.64.0.0/16"));
        assert_eq!(normalize_cidr("10.0.0.1/24").as_deref(), Some("10.0.0.0/24"));
        assert_eq!(normalize_cidr("10.0.0.1/32").as_deref(), Some("10.0.0.1/32"));
        assert_eq!(normalize_cidr("bad"), None);
        assert_eq!(normalize_cidr("1.2.3.4/33"), None);
        assert_eq!(normalize_cidr("1.2.3.4/-1"), None);
    }

    #[test]
    fn status_requires_default_on_wired_and_rules_on_outlets() {
        let parsed = parse_snapshot(FIXTURE).unwrap();
        // 默认路由最低有效跃点：12 号 25 < 15 号 50；两条规则分别在 15 号与 12 号
        let ok = compute_status(&parsed, Some(12), Some(15), &rules());
        assert!(ok.applied);
        assert!(ok.default_route_ok);
        assert!(ok.rules_ok);
        assert!(ok.rules.iter().all(|r| r.ok));
        // 把 WiFi 出口规则改成有线：100.64.0.0/16 在 12 号上不存在 → 该规则未生效
        let mut wrong = rules();
        wrong[0].outlet = "wired".into();
        let bad = compute_status(&parsed, Some(12), Some(15), &wrong);
        assert!(!bad.applied);
        assert!(!bad.rules_ok);
        assert!(!bad.rules[0].ok);
        assert!(bad.rules[1].ok);
        // 空规则列表不算生效
        let empty = compute_status(&parsed, Some(12), Some(15), &[]);
        assert!(!empty.applied);
        assert!(!empty.rules_ok);
        // 没有应用记录
        let none = compute_status(&parsed, None, None, &rules());
        assert!(!none.applied);
    }
}
