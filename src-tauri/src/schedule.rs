use chrono::{Datelike, Local, Timelike, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// 应用内提醒事件名：Rust 引擎触发时发给前端（兜底展示渠道）
pub const SCHEDULE_REMINDER_EVENT: &str = "schedule-reminder";

/// 单个提醒点
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScheduleItem {
    /// 24 小时制 "HH:MM"
    pub time: String,
    /// 提醒文案（如“上午工作/学习开始”）
    pub label: String,
    /// 该项是否启用
    pub enabled: bool,
}

/// 整套作息时间表配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleConfig {
    /// 总开关
    pub enabled: bool,
    /// 仅工作日（周一 ~ 周五）重复
    pub workdays_only: bool,
    pub items: Vec<ScheduleItem>,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            workdays_only: false,
            items: vec![
                ScheduleItem {
                    time: "08:00".into(),
                    label: "提前提醒 · 距上午开始还有 1 小时".into(),
                    enabled: true,
                },
                ScheduleItem {
                    time: "09:00".into(),
                    label: "上午工作/学习开始（09:00–12:00）".into(),
                    enabled: true,
                },
                ScheduleItem {
                    time: "12:00".into(),
                    label: "上午结束 · 午间休息".into(),
                    enabled: true,
                },
                ScheduleItem {
                    time: "13:00".into(),
                    label: "下午开始前 1 小时提醒".into(),
                    enabled: true,
                },
                ScheduleItem {
                    time: "14:00".into(),
                    label: "下午工作/学习开始（14:00–18:00）".into(),
                    enabled: true,
                },
                ScheduleItem {
                    time: "18:00".into(),
                    label: "下午工作/学习结束".into(),
                    enabled: true,
                },
            ],
        }
    }
}

/// 引擎运行态
#[derive(Default)]
pub struct ScheduleState {
    pub cfg: ScheduleConfig,
    /// 当日已触发的时间点（按 date + "HH:MM" 去重，跨天自动清空）
    fired: HashSet<(String, String)>,
    /// 引擎当前感知的日期（用于跨天清空）
    today: String,
}

impl ScheduleState {
    pub fn with_config(cfg: ScheduleConfig) -> Self {
        Self {
            cfg,
            fired: HashSet::new(),
            today: String::new(),
        }
    }
}

/// 解析 "HH:MM" -> 当日分钟数（0..=1439），非法返回 None
pub fn parse_hhmm(time: &str) -> Option<u32> {
    let (h, m) = time.split_once(':')?;
    let hour: u32 = h.trim().parse().ok()?;
    let minute: u32 = m.trim().parse().ok()?;
    if hour < 24 && minute < 60 {
        Some(hour * 60 + minute)
    } else {
        None
    }
}

/// 到点判定：当前分钟数已越过目标，且刚跨过（2 分钟内），避免应用迟到启动时补触发
pub fn is_due(now_minutes: u32, item_minutes: u32) -> bool {
    now_minutes >= item_minutes && now_minutes - item_minutes < 2
}

/// 周一(0)~周日(6)，返回是否为工作日
pub fn is_workday(weekday: Weekday) -> bool {
    weekday.num_days_from_monday() < 5
}

/// 校验整套配置：时间必须能解析为合法 "HH:MM"
pub fn validate_config(cfg: &ScheduleConfig) -> Result<(), String> {
    for item in &cfg.items {
        if parse_hhmm(&item.time).is_none() {
            return Err(format!("时间格式应为 HH:MM（如 09:00）：{}", item.time));
        }
        if item.label.trim().is_empty() {
            return Err(format!("{} 的提醒文案不能为空", item.time));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct ScheduleReminderPayload {
    pub time: String,
    pub label: String,
}

/// 配置文件路径：<app_config_dir>/schedule.json
pub fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|p| p.join("schedule.json"))
        .map_err(|e| format!("获取配置目录失败: {e}"))
}

/// 从磁盘加载配置，文件不存在或损坏时回落到默认值
pub fn load_from_disk(app: &AppHandle) -> ScheduleConfig {
    let Ok(path) = config_path(app) else {
        return ScheduleConfig::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => ScheduleConfig::default(),
    }
}

/// 把配置写入磁盘；失败静默（下次启动仍可用内存中的配置）
pub fn save_to_disk(app: &AppHandle, cfg: &ScheduleConfig) {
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

pub fn fire_reminder(app: &AppHandle, item: &ScheduleItem) {
    // 应用内通知（通过事件下发，前端 ElNotification 展示）
    let _ = app.emit(
        SCHEDULE_REMINDER_EVENT,
        ScheduleReminderPayload {
            time: item.time.clone(),
            label: item.label.clone(),
        },
    );
    // 系统 Toast：已安装（NSIS/MSI）环境下可用；dev 未打包时可能不显示，属已知限制
    let body = format!("{} {}", item.time, item.label);
    let _ = app
        .notification()
        .builder()
        .title("作息提醒")
        .body(body)
        .show();
}

/// 启动后台提醒线程：每 15s 轮询本地时间，到点触发一次（按 date+time 去重）
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(15));
            let now = Local::now();
            let date = now.format("%Y-%m-%d").to_string();
            let now_minutes = now.hour() * 60 + now.minute();

            let mut due: Vec<ScheduleItem> = Vec::new();
            {
                let state = app.state::<Mutex<ScheduleState>>();
                let mut st = match state.lock() {
                    Ok(st) => st,
                    Err(_) => continue,
                };
                // 跨天清空当日已触发记录
                if st.today != date {
                    st.today = date.clone();
                    st.fired.clear();
                }
                if !st.cfg.enabled {
                    continue;
                }
                if st.cfg.workdays_only && !is_workday(now.weekday()) {
                    continue;
                }
                let items = st.cfg.items.clone();
                for item in &items {
                    if !item.enabled {
                        continue;
                    }
                    let Some(item_minutes) = parse_hhmm(&item.time) else {
                        continue;
                    };
                    let key = (date.clone(), item.time.clone());
                    if is_due(now_minutes, item_minutes) && !st.fired.contains(&key) {
                        st.fired.insert(key);
                        due.push(item.clone());
                    }
                }
            }
            for item in due {
                fire_reminder(&app, &item);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hhmm_accepts_valid_times() {
        assert_eq!(parse_hhmm("08:00"), Some(8 * 60));
        assert_eq!(parse_hhmm("09:00"), Some(9 * 60));
        assert_eq!(parse_hhmm("12:00"), Some(12 * 60));
        assert_eq!(parse_hhmm("18:00"), Some(18 * 60));
        assert_eq!(parse_hhmm("00:00"), Some(0));
        assert_eq!(parse_hhmm("23:59"), Some(23 * 60 + 59));
        assert_eq!(parse_hhmm(" 9:05"), Some(9 * 60 + 5));
    }

    #[test]
    fn parse_hhmm_rejects_invalid_times() {
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("12:60"), None);
        assert_eq!(parse_hhmm("12"), None);
        assert_eq!(parse_hhmm("ab:cd"), None);
        assert_eq!(parse_hhmm(""), None);
        assert_eq!(parse_hhmm("12:3x"), None);
    }

    #[test]
    fn is_due_only_in_two_minute_window() {
        // 刚跨过目标分钟（<2 分钟）才算到点
        assert!(is_due(8 * 60, 8 * 60));
        assert!(is_due(8 * 60 + 1, 8 * 60));
        // 迟到超过 2 分钟不再补触发
        assert!(!is_due(8 * 60 + 2, 8 * 60));
        assert!(!is_due(10 * 60, 9 * 60));
        // 还没到
        assert!(!is_due(7 * 60, 8 * 60));
    }

    #[test]
    fn workday_check() {
        use chrono::Weekday::*;
        assert!(is_workday(Mon));
        assert!(is_workday(Fri));
        assert!(!is_workday(Sat));
        assert!(!is_workday(Sun));
    }

    #[test]
    fn default_config_matches_spec_times() {
        let cfg = ScheduleConfig::default();
        let times: Vec<&str> = cfg.items.iter().map(|i| i.time.as_str()).collect();
        assert_eq!(
            times,
            vec!["08:00", "09:00", "12:00", "13:00", "14:00", "18:00"]
        );
        assert!(cfg.items.iter().all(|i| i.enabled));
        assert!(validate_config(&cfg).is_ok());
    }

    #[test]
    fn validate_config_rejects_bad_time_and_empty_label() {
        let mut cfg = ScheduleConfig::default();
        cfg.items[0].time = "25:00".into();
        assert!(validate_config(&cfg).is_err());

        let mut cfg = ScheduleConfig::default();
        cfg.items[0].label = "   ".into();
        assert!(validate_config(&cfg).is_err());
    }

    #[test]
    fn config_roundtrip_through_json() {
        let cfg = ScheduleConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let back: ScheduleConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.items.len(), cfg.items.len());
        assert_eq!(back.items[0].time, "08:00");
    }
}
