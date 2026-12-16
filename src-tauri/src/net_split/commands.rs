//! 双网卡分流模块的 Tauri 命令。

use super::*;

// ---------- Tauri 命令 ----------

#[tauri::command]
pub async fn net_split_adapters() -> Result<Vec<NetAdapterInfo>, String> {
    Ok(read_net()?.adapters)
}

#[tauri::command]
pub async fn net_split_check(
    wired_if_index: u32,
    wifi_if_index: u32,
) -> Result<ConflictCheck, String> {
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
        format!(
            "两块网卡网段不同（{} 与 {}），可以直接应用分流配置。",
            wired.ip, wifi.ip
        )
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
        let prefix = normalize_cidr(&rule.prefix).ok_or_else(|| {
            format!(
                "第 {} 条规则的目标网段格式不正确（{}），应为 CIDR 格式，如 100.64.0.0/16",
                i + 1,
                rule.prefix
            )
        })?;
        if rule.outlet != "wired" && rule.outlet != "wifi" {
            return Err(format!(
                "第 {} 条规则的出口必须是 wired（有线）或 wifi（无线）",
                i + 1
            ));
        }
        rules.push(SplitRule {
            prefix,
            outlet: rule.outlet.clone(),
        });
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
            describe(&wired),
            describe(&wifi)
        ));
    }

    // 每条规则解析出口网卡与网关（运行时从本机读取）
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
    let mut snapshot = ApplySnapshot {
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
        service_order: None,
    };
    #[cfg(target_os = "macos")]
    {
        snapshot.service_order = macos::current_service_order();
    }

    let script = build_apply_script(&wired, &wifi, &planned);
    let body = script.body;
    let commands = script.commands;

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
        append_audit(
            &app,
            &audit_entry("apply", false, commands, Some(error.clone()), before, after),
        );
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
    append_audit(
        &app,
        &audit_entry("apply", true, commands, None, before, after),
    );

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

    let script = build_restore_script(&snapshot)?;
    let body = script.body;
    let commands = script.commands;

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
        append_audit(
            &app,
            &audit_entry(
                "restore",
                false,
                commands,
                Some(error.clone()),
                before,
                after,
            ),
        );
        return Err(format!("还原默认配置失败: {error}"));
    }

    {
        let mut st = state.lock().map_err(|e| e.to_string())?;
        st.snapshot = None;
        save_state(&app, &st);
    }
    append_audit(
        &app,
        &audit_entry("restore", true, commands, None, before, after),
    );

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

    let script = build_static_ip_script(&payload)?;
    let body = script.body;
    let commands = script.commands;

    let outcome = run_action_script(&body)?;
    if !outcome.ok {
        let error = outcome.error.unwrap_or_else(|| "未知错误".into());
        append_audit(
            &app,
            &audit_entry(
                "static_ip",
                false,
                commands,
                Some(error.clone()),
                String::new(),
                String::new(),
            ),
        );
        return Err(format!("设置静态 IP 失败: {error}"));
    }
    append_audit(
        &app,
        &audit_entry(
            "static_ip",
            true,
            commands,
            None,
            String::new(),
            String::new(),
        ),
    );
    Ok(format!(
        "已为 ifIndex {} 设置静态 IP {}/{}，网关 {}",
        payload.if_index, payload.ip, payload.prefix_len, payload.gateway
    ))
}

#[tauri::command]
pub async fn net_split_audit(app: AppHandle) -> Result<Vec<AuditEntry>, String> {
    read_audit(&app)
}
