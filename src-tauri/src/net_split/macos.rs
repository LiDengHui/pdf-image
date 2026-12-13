//! macOS 网络分流实现：networksetup / ifconfig / netstat / route 采集与改动。

    use super::*;

    fn run(program: &str, args: &[&str]) -> Result<String, String> {
        let output = std::process::Command::new(program)
            .args(args)
            .output()
            .map_err(|e| format!("运行 {program} 失败: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "{program} 退出码异常: {}",
                output.status
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// 设备名 → 稳定 if_index（FNV-1a；同一台机器上恒定，用于持久化与回滚匹配）
    pub(super) fn device_if_index(name: &str) -> u32 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in name.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        (hash & 0x7fff_ffff) as u32
    }

    /// networksetup -listallhardwareports 输出 → [(硬件端口名, 设备名)]
    pub(super) fn parse_hardware_ports(text: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut port: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("Hardware Port:") {
                port = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Device:") {
                if let Some(p) = port.take() {
                    out.push((p, v.trim().to_string()));
                }
            }
        }
        out
    }

    /// 0xffffff00 → 24
    pub(super) fn netmask_to_prefix(hex: &str) -> Option<u8> {
        let v = u32::from_str_radix(hex.trim_start_matches("0x"), 16).ok()?;
        Some(v.count_ones() as u8)
    }

    /// ifconfig 单网卡输出 → (ip, prefix)
    pub(super) fn parse_ifconfig_inet(text: &str) -> Option<(String, u8)> {
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("inet ") {
                let mut it = rest.split_whitespace();
                let ip = it.next()?.to_string();
                let prefix = it
                    .find(|w| w.starts_with("netmask"))
                    .and_then(|_| t.split("netmask").nth(1))
                    .map(|s| s.split_whitespace().next().unwrap_or(""))
                    .and_then(netmask_to_prefix)?;
                if !ip.starts_with("127.") {
                    return Some((ip, prefix));
                }
            }
        }
        None
    }

    /// route -n get default 输出 → 主默认网卡设备名
    pub(super) fn parse_route_get_default(text: &str) -> Option<String> {
        for line in text.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("interface:") {
                return Some(v.trim().to_string());
            }
        }
        None
    }

    /// netstat -rn -f inet 输出 → (默认路由[(设备,网关,顺序)], 其他路由[(前缀,设备,网关)])
    pub(super) fn parse_netstat(text: &str) -> (Vec<(String, String, u32)>, Vec<(String, String, String)>) {
        let mut defaults = Vec::new();
        let mut others = Vec::new();
        let mut default_order = 0u32;
        for line in text.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 {
                continue;
            }
            let dest = cols[0];
            let gateway = cols[1].to_string();
            let device = cols[3].to_string();
            if dest == "default" {
                defaults.push((device, gateway, default_order));
                default_order += 1;
            } else if dest.contains('/') || dest.parse::<u32>().is_ok() {
                others.push((dest.to_string(), device, gateway));
            }
        }
        (defaults, others)
    }

    /// networksetup -listallnetworkservices 输出 → 服务名列表（去掉禁用标记 * 与说明行）
    pub(super) fn parse_service_order(text: &str) -> Vec<String> {
        text.lines()
            .skip(1) // "An asterisk (*) denotes..."
            .map(|l| l.trim().trim_start_matches('*').trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    pub(super) fn port_if_type(port: &str) -> i64 {
        if port.contains("Wi-Fi") || port.contains("AirPort") {
            71
        } else if port.contains("Ethernet") || port.contains("LAN") {
            6
        } else {
            0
        }
    }

    pub fn current_service_order() -> Option<Vec<String>> {
        let out = run("networksetup", &["-listallnetworkservices"]).ok()?;
        let list = parse_service_order(&out);
        if list.is_empty() { None } else { Some(list) }
    }

    /// 读取网卡/路由：macOS 用 networksetup/ifconfig/netstat/route 采集，
    /// 组装成与 Windows 相同的 JSON schema，复用 parse_snapshot 结构化解析。
    pub fn read_net() -> Result<ParsedNet, String> {
        let ports_out = run("networksetup", &["-listallhardwareports"])
            .map_err(|e| format!("读取硬件端口失败: {e}"))?;
        let netstat_out = run("netstat", &["-rn", "-f", "inet"])
            .map_err(|e| format!("读取路由表失败: {e}"))?;
        let primary = run("route", &["-n", "get", "default"])
            .ok()
            .and_then(|o| parse_route_get_default(&o));

        let ports = parse_hardware_ports(&ports_out);
        let (defaults, others) = parse_netstat(&netstat_out);

        let mut adapters = Vec::new();
        let mut addrs = Vec::new();
        let mut gateways = Vec::new();
        let mut ifaces = Vec::new();
        for (port, device) in &ports {
            let idx = device_if_index(device);
            let ifconfig = run("ifconfig", &[device.as_str()]).unwrap_or_default();
            let Some((ip, prefix)) = parse_ifconfig_inet(&ifconfig) else {
                continue; // 未配置 IPv4 的网卡不参与分流
            };
            if ip.starts_with("169.254.") {
                continue;
            }
            adapters.push(serde_json::json!({
                "ifIndex": idx,
                "name": device,
                "alias": port,
                "ifType": port_if_type(port),
            }));
            addrs.push(serde_json::json!({ "ifIndex": idx, "ip": ip, "prefix": prefix }));
            ifaces.push(serde_json::json!({ "ifIndex": idx, "metric": 0, "auto": true }));
        }

        for (device, gw, order) in &defaults {
            let idx = device_if_index(device);
            // 主默认网卡（route get default 所指）给最低 routeMetric，保证状态校验准确
            let metric = if Some(device) == primary.as_ref() { -100i64 } else { i64::from(*order) };
            gateways.push(serde_json::json!({
                "ifIndex": idx,
                "nextHop": gw,
                "routeMetric": metric,
                "interfaceMetric": 0,
            }));
        }

        let mut routes = Vec::new();
        for (prefix, device, gw) in &others {
            routes.push(serde_json::json!({
                "prefix": prefix,
                "ifIndex": device_if_index(device),
                "nextHop": gw,
                "routeMetric": 1,
                "interfaceMetric": 0,
            }));
        }

        let snapshot = serde_json::json!({
            "adapters": adapters,
            "addrs": addrs,
            "gateways": gateways,
            "ifaces": ifaces,
            "routes": routes,
        });
        let text = serde_json::to_string(&snapshot).map_err(|e| e.to_string())?;
        parse_snapshot(&text)
    }

    /// 改动类脚本：写临时 shell 脚本，经 osascript 弹管理员密码提权执行。
    /// 脚本内可用变量：$OUT（结果 json 路径）、$BEFORE/$AFTER（路由快照文件）、fail() 报错。
    pub fn run_action_script(body: &str) -> Result<ScriptOutcome, String> {
        let temp = std::env::temp_dir();
        let unique = format!("{}-{}", std::process::id(), chrono::Local::now().timestamp_millis());
        let script_path = temp.join(format!("dhlr-net-split-{unique}.sh"));
        let out_path = temp.join(format!("dhlr-net-split-out-{unique}.json"));
        let before_path = temp.join(format!("dhlr-net-split-before-{unique}.txt"));
        let after_path = temp.join(format!("dhlr-net-split-after-{unique}.txt"));

        let wrapper = format!(
            r#"#!/bin/bash
out='{out}'
BEFORE='{before}'
AFTER='{after}'
fail() {{
  msg=$(printf '%s' "$1" | sed 's/["\\]//g')
  printf '{{"ok":false,"error":"%s"}}' "$msg" > "$out"
  exit 1
}}
{body}
"#,
            out = out_path.to_string_lossy(),
            before = before_path.to_string_lossy(),
            after = after_path.to_string_lossy(),
            body = body
        );
        std::fs::write(&script_path, wrapper).map_err(|e| format!("创建临时脚本失败: {e}"))?;

        let script_escaped = script_path.to_string_lossy().replace('\'', "'\\''");
        let applescript = format!(
            "do shell script \"bash '{script_escaped}'\" with administrator privileges"
        );
        let output = std::process::Command::new("osascript")
            .args(["-e", &applescript])
            .output()
            .map_err(|e| format!("请求管理员权限失败: {e}"))?;

        let _ = std::fs::remove_file(&script_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("User cancelled") || stderr.contains("cancel") {
                return Err("已请求管理员权限，但授权被取消。如要应用配置，请重试并输入管理员密码。".into());
            }
            return Err(format!("提权执行失败: {}", stderr.trim().chars().take(300).collect::<String>()));
        }

        let text = std::fs::read_to_string(&out_path).map_err(|_| {
            "未能获取执行结果（未生成结果文件）。请重试，或确认已授予管理员权限。".to_string()
        })?;
        let _ = std::fs::remove_file(&out_path);
        let parsed: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("解析执行结果失败: {e}"))?;

        // macOS 脚本把 before/after 路由快照写在独立文件里，读回来填进 data
        let before = std::fs::read_to_string(&before_path).unwrap_or_default();
        let after = std::fs::read_to_string(&after_path).unwrap_or_default();
        let _ = std::fs::remove_file(&before_path);
        let _ = std::fs::remove_file(&after_path);

        Ok(ScriptOutcome {
            ok: parsed["ok"].as_bool().unwrap_or(false),
            data: Some(serde_json::json!({ "before": before, "after": after })),
            error: parsed["error"].as_str().map(|s| s.to_string()),
        })
    }

    /// shell 单引号包裹（内部单引号用 '\'' 转义）
    pub fn shq(s: &str) -> String {
        format!("'{}'", s.replace('\'', "'\\''"))
    }

    pub fn prefix_to_netmask(prefix: u8) -> String {
        let mask: u32 = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
        format!(
            "{}.{}.{}.{}",
            (mask >> 24) & 0xff,
            (mask >> 16) & 0xff,
            (mask >> 8) & 0xff,
            mask & 0xff
        )
    }
