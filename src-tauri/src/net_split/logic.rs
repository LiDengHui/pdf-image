//! 双网卡分流模块的纯逻辑：IP/CIDR 解析、快照解析与状态校验。

use super::types::{NetAdapterInfo, RuleStatus, SplitRule, SplitStatus};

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
    Some(if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    })
}

/// 按 IP+掩码计算网络号比对：两卡网络号相同即视为同网段冲突
pub(crate) fn same_subnet(a_ip: &str, a_prefix: u8, b_ip: &str, b_prefix: u8) -> bool {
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
        6 => "wired", // Ethernet
        71 => "wifi", // IEEE 802.11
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
    v[key]
        .as_i64()
        .or_else(|| v[key].as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0)
}

#[allow(dead_code)]
fn v_str(v: &serde_json::Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

#[allow(dead_code)]
pub fn parse_snapshot(json: &str) -> Result<ParsedNet, String> {
    let root: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("解析网卡信息失败: {e}"))?;

    let arr =
        |key: &str| -> Vec<serde_json::Value> { root[key].as_array().cloned().unwrap_or_default() };

    let addrs = arr("addrs");
    let gateways = arr("gateways");
    let ifaces = arr("ifaces");
    let routes = arr("routes");

    let mut adapters: Vec<NetAdapterInfo> = Vec::new();
    for a in arr("adapters") {
        let if_index = v_i64(&a, "ifIndex") as u32;
        // 每张网卡取第一个 IPv4 地址
        let addr = addrs
            .iter()
            .find(|x| v_i64(x, "ifIndex") as u32 == if_index);
        let (ip, prefix_len) = match addr {
            Some(x) => (v_str(x, "ip"), v_i64(x, "prefix") as u8),
            None => continue, // 未配置 IPv4 的网卡不参与分流
        };
        let iface = ifaces
            .iter()
            .find(|x| v_i64(x, "ifIndex") as u32 == if_index);
        let (interface_metric, automatic_metric) = match iface {
            Some(x) => (
                v_i64(x, "metric") as u32,
                x["auto"].as_bool().unwrap_or(true),
            ),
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
        .map(|g| {
            (
                v_i64(g, "ifIndex") as u32,
                v_i64(g, "routeMetric") + v_i64(g, "interfaceMetric"),
            )
        })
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

    Ok(ParsedNet {
        adapters,
        default_routes,
        default_route_metrics,
        routes: parsed_routes,
    })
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
                .map(|r| {
                    format!(
                        "{}→{}",
                        r.prefix,
                        if r.outlet == "wired" {
                            "有线"
                        } else {
                            "WiFi"
                        }
                    )
                })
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

pub(crate) fn describe(a: &NetAdapterInfo) -> String {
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
