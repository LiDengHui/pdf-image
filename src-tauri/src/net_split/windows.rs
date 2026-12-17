//! Windows 网络分流脚本生成（PowerShell）。

use super::*;

#[cfg(windows)]
pub(crate) fn build_apply_script(
    wired: &NetAdapterInfo,
    wifi: &NetAdapterInfo,
    planned: &[PlannedRoute],
) -> ActionScript {
    let mut commands = vec![
        format!(
            "Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIRED_METRIC}",
            wired.if_index
        ),
        format!(
            "Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIFI_METRIC}",
            wifi.if_index
        ),
        format!(
            "Set-NetRoute -DestinationPrefix 0.0.0.0/0 -InterfaceIndex {} -RouteMetric 0（使默认路由有效跃点 = InterfaceMetric）",
            wired.if_index
        ),
        format!(
            "Set-NetRoute -DestinationPrefix 0.0.0.0/0 -InterfaceIndex {} -RouteMetric 0",
            wifi.if_index
        ),
    ];
    // 幂等：先清掉每条规则对应网卡上的同前缀旧路由，再重新添加
    let mut body = String::new();
    body.push_str(&route_snapshot_body("before"));
    body.push('\n');
    body.push_str(&format!(
        "Set-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIRED_METRIC} -ErrorAction Stop\nSet-NetIPInterface -InterfaceIndex {} -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric {WIFI_METRIC} -ErrorAction Stop\nGet-NetRoute -DestinationPrefix '0.0.0.0/0' -InterfaceIndex {} -ErrorAction SilentlyContinue | Set-NetRoute -RouteMetric 0 -ErrorAction Stop\nGet-NetRoute -DestinationPrefix '0.0.0.0/0' -InterfaceIndex {} -ErrorAction SilentlyContinue | Set-NetRoute -RouteMetric 0 -ErrorAction Stop\n",
        wired.if_index, wifi.if_index, wired.if_index, wifi.if_index
    ));
    for p in planned {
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
    for p in planned {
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
    ActionScript { body, commands }
}

#[cfg(windows)]
pub(crate) fn build_restore_script(snapshot: &ApplySnapshot) -> Result<ActionScript, String> {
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
    Ok(ActionScript { body, commands })
}

#[cfg(windows)]
pub(crate) fn build_static_ip_script(payload: &StaticIpPayload) -> Result<ActionScript, String> {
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
    Ok(ActionScript { body, commands })
}
