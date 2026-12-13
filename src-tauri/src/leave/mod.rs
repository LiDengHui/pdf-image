use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// 五种假期类型的固定标识，中文名由前端映射展示
pub const LEAVE_KINDS: [&str; 5] = ["annual", "parental", "sick", "personal", "bereavement"];

/// 类型标识是否为已知假期类型
pub fn is_known_kind(kind: &str) -> bool {
    LEAVE_KINDS.contains(&kind)
}

/// 类型标识对应的中文名（用于错误提示）
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "annual" => "年假",
        "parental" => "育儿假",
        "sick" => "病假",
        "personal" => "事假",
        "bereavement" => "丧假",
        _ => "未知类型",
    }
}

/// 中文名/英文标识 -> 类型标识
pub fn kind_from_label(label: &str) -> Option<&'static str> {
    let text = label.trim();
    if is_known_kind(text) {
        return LEAVE_KINDS.iter().find(|k| **k == text).copied();
    }
    match text {
        "年假" | "年休假" => Some("annual"),
        "育儿假" | "育儿" => Some("parental"),
        "病假" => Some("sick"),
        "事假" => Some("personal"),
        "丧假" => Some("bereavement"),
        _ => None,
    }
}

/// 保留两位小数，避免浮点误差扩散
pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// 某年度某假期类型的总额度（小时）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaveQuota {
    pub year: i32,
    pub kind: String,
    /// 总额度，单位统一为小时
    pub hours: f64,
}

/// 一条请假记录
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaveRecord {
    pub id: String,
    pub kind: String,
    /// 请假日期 "YYYY-MM-DD"
    pub date: String,
    /// 开始时间 "HH:MM"，可选
    #[serde(default)]
    pub start: Option<String>,
    /// 结束时间 "HH:MM"，可选
    #[serde(default)]
    pub end: Option<String>,
    /// 时长（小时），支持小数以表达按小时请假
    pub hours: f64,
    pub note: String,
}

/// 假期配置：额度按 (年, 类型) 存，记录按日期归年，跨年自然重置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaveConfig {
    /// 每天折算小时数，用于「天 / 小时」换算
    pub hours_per_day: f64,
    pub quotas: Vec<LeaveQuota>,
    pub records: Vec<LeaveRecord>,
}

impl Default for LeaveConfig {
    fn default() -> Self {
        Self {
            hours_per_day: 8.0,
            quotas: Vec::new(),
            records: seed_records(),
        }
    }
}

/// 内置示例数据：首次运行时预填的几条育儿假记录，可在页面直接删除
pub fn seed_records() -> Vec<LeaveRecord> {
    [
        ("2026-07-07", "08:00", "17:30", 8.0),
        ("2026-07-09", "12:00", "18:00", 4.5),
        ("2026-08-28", "13:00", "18:00", 4.5),
        ("2026-09-11", "16:00", "17:30", 1.5),
    ]
    .iter()
    .enumerate()
    .map(|(i, (date, start, end, hours))| LeaveRecord {
        id: format!("seed-{}", i + 1),
        kind: "parental".into(),
        date: (*date).into(),
        start: Some((*start).into()),
        end: Some((*end).into()),
        hours: *hours,
        note: "内置示例数据".into(),
    })
    .collect()
}

/// 解析 "YYYY-MM-DD"
pub fn parse_date(date: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").ok()
}

/// 解析 "HH:MM" 为 (时, 分)
pub fn parse_hhmm(value: &str) -> Option<(u32, u32)> {
    let (h, m) = value.trim().split_once(':')?;
    let hour: u32 = h.trim().parse().ok()?;
    let minute: u32 = m.trim().parse().ok()?;
    if hour < 24 && minute < 60 {
        Some((hour, minute))
    } else {
        None
    }
}

/// 校验整套配置：类型合法、日期可解析、时长与额度非负、额度不重复
pub fn validate_config(cfg: &LeaveConfig) -> Result<(), String> {
    if !(cfg.hours_per_day.is_finite() && cfg.hours_per_day > 0.0) {
        return Err("每天折算小时数必须大于 0".into());
    }

    for quota in &cfg.quotas {
        if !is_known_kind(&quota.kind) {
            return Err(format!("未知的假期类型：{}", quota.kind));
        }
        if !(quota.hours.is_finite() && quota.hours >= 0.0) {
            return Err(format!(
                "{} 年{}的总额度不能为负数",
                quota.year,
                kind_label(&quota.kind)
            ));
        }
    }
    for (i, a) in cfg.quotas.iter().enumerate() {
        if cfg.quotas[i + 1..]
            .iter()
            .any(|b| b.year == a.year && b.kind == a.kind)
        {
            return Err(format!(
                "{} 年{}的额度重复设置",
                a.year,
                kind_label(&a.kind)
            ));
        }
    }

    for record in &cfg.records {
        if !is_known_kind(&record.kind) {
            return Err(format!("未知的假期类型：{}", record.kind));
        }
        if record.id.trim().is_empty() {
            return Err("请假记录缺少标识".into());
        }
        if parse_date(&record.date).is_none() {
            return Err(format!("日期格式应为 YYYY-MM-DD：{}", record.date));
        }
        for (name, value) in [("开始时间", &record.start), ("结束时间", &record.end)] {
            if let Some(time) = value
                && parse_hhmm(time).is_none()
            {
                return Err(format!("{name}格式应为 HH:MM：{time}"));
            }
        }
        if !(record.hours.is_finite() && record.hours > 0.0) {
            return Err(format!(
                "{} 的请假时长必须大于 0",
                kind_label(&record.kind)
            ));
        }
    }

    Ok(())
}

// ---------- 持久化 ----------

/// 配置文件路径：<app_config_dir>/leave.json
pub fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|p| p.join("leave.json"))
        .map_err(|e| format!("获取配置目录失败: {e}"))
}

/// 从磁盘加载配置，文件不存在或损坏时回落到默认值
pub fn load_from_disk(app: &AppHandle) -> LeaveConfig {
    let Ok(path) = config_path(app) else {
        return LeaveConfig::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => LeaveConfig::default(),
    }
}

/// 把配置写入磁盘；失败静默（下次启动仍可用内存中的配置）
pub fn save_to_disk(app: &AppHandle, cfg: &LeaveConfig) {
    let Ok(path) = config_path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests;

mod parser;
pub use parser::*;
