//! 双网卡分流模块的对外数据结构。

use serde::{Deserialize, Serialize};

#[cfg(windows)]
pub const WIRED_METRIC: u32 = 10;
#[cfg(windows)]
pub const WIFI_METRIC: u32 = 50;
#[cfg(windows)]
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
    pub(crate) if_index: u32,
    pub(crate) automatic_metric: bool,
    pub(crate) interface_metric: u32,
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
    /// macOS：应用前的网络服务顺序（还原时恢复；Windows 恒为 None）
    #[serde(default)]
    pub service_order: Option<Vec<String>>,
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
