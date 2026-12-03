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

// ---------- 粘贴文本解析 ----------

/// 从粘贴文本解析出的一条请假记录（尚未生成 id）
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParsedLeave {
    pub kind: String,
    pub date: String,
    pub start: Option<String>,
    pub end: Option<String>,
    pub hours: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Kind,
    Start,
    End,
    Duration,
}

#[derive(Default)]
struct RawBlock {
    kind: Option<String>,
    start: Option<String>,
    end: Option<String>,
    duration: Option<String>,
}

/// 去掉行尾的冒号与空白，便于匹配字段名
fn normalize_label(line: &str) -> String {
    line.trim()
        .trim_end_matches([':', '：'])
        .trim()
        .to_string()
}

fn classify(label: &str) -> Option<Field> {
    match label {
        "请假类型" | "假期类型" | "类型" => Some(Field::Kind),
        "开始时间" | "起始时间" | "开始" => Some(Field::Start),
        "结束时间" | "截止时间" | "结束" => Some(Field::End),
        "请假时长" | "请假时间" | "时长" => Some(Field::Duration),
        _ => None,
    }
}

/// 解析 "2026/7/7 08:00" / "2026-07-07 08:00" / "2026-07-07" 为 (日期, 时间)
/// 解析时间，容忍 "HH:MM:SS" 写法
fn parse_time_loose(raw: &str) -> Option<(u32, u32)> {
    if let Some(hm) = parse_hhmm(raw) {
        return Some(hm);
    }
    let mut parts = raw.trim().split(':');
    let hour: u32 = parts.next()?.trim().parse().ok()?;
    let minute: u32 = parts.next()?.trim().parse().ok()?;
    (hour < 24 && minute < 60).then_some((hour, minute))
}

fn parse_datetime(raw: &str) -> Result<(String, String), String> {
    let text = raw.trim();
    let (date_part, time_part) = match text.split_once(char::is_whitespace) {
        Some((d, t)) => (d.trim(), t.trim()),
        None => (text, ""),
    };
    let date = parse_date(date_part)
        .or_else(|| NaiveDate::parse_from_str(date_part, "%Y/%m/%d").ok())
        .ok_or_else(|| format!("格式应为「YYYY/M/D HH:MM」：{raw}"))?;
    let time = if time_part.is_empty() {
        "00:00".to_string()
    } else {
        let (h, m) = parse_time_loose(time_part)
            .ok_or_else(|| format!("时间格式应为「HH:MM」：{raw}"))?;
        format!("{h:02}:{m:02}")
    };
    Ok((date.format("%Y-%m-%d").to_string(), time))
}

/// 解析时长文本："8小时" / "4.5 小时" / "1天" / "8"
fn parse_duration_hours(raw: &str, hours_per_day: f64) -> Result<f64, String> {
    let text = raw.trim();
    let num_end = text
        .char_indices()
        .take_while(|(_, c)| c.is_ascii_digit() || *c == '.')
        .last()
        .map(|(i, c)| i + c.len_utf8())
        .ok_or_else(|| format!("无法识别时长：{raw}"))?;
    let value: f64 = text[..num_end]
        .parse()
        .map_err(|_| format!("无法识别时长：{raw}"))?;
    let unit = text[num_end..].trim().to_lowercase();
    let is_day = unit.contains('天') || unit.contains("day") || unit == "d";
    Ok(round2(if is_day { value * hours_per_day } else { value }))
}

/// 由开始/结束时间推算时长（跨天按 +24 小时处理）
fn duration_between(start: &(String, String), end: &(String, String)) -> Option<f64> {
    let (sh, sm) = parse_hhmm(&start.1)?;
    let (eh, em) = parse_hhmm(&end.1)?;
    let start_min = sh * 60 + sm;
    let end_min = eh * 60 + em;
    let diff = if end_min >= start_min {
        end_min - start_min
    } else {
        end_min + 24 * 60 - start_min
    };
    Some(round2(diff as f64 / 60.0))
}

fn finish_block(block: RawBlock, hours_per_day: f64, index: usize) -> Result<ParsedLeave, String> {
    let kind_text = block.kind.as_deref().unwrap_or("").trim().to_string();
    if kind_text.is_empty() {
        return Err(format!("第 {index} 条缺少「请假类型」"));
    }
    let kind = kind_from_label(&kind_text)
        .ok_or_else(|| format!("第 {index} 条的请假类型无法识别：{kind_text}"))?;

    let start = block
        .start
        .as_deref()
        .map(parse_datetime)
        .transpose()
        .map_err(|e| format!("第 {index} 条的开始时间{e}"))?;
    let end = block
        .end
        .as_deref()
        .map(parse_datetime)
        .transpose()
        .map_err(|e| format!("第 {index} 条的结束时间{e}"))?;

    let date = start
        .as_ref()
        .map(|(d, _)| d.clone())
        .or_else(|| end.as_ref().map(|(d, _)| d.clone()))
        .ok_or_else(|| format!("第 {index} 条缺少开始/结束时间，无法确定请假日期"))?;

    let hours = match block.duration.as_deref() {
        Some(raw) => {
            parse_duration_hours(raw, hours_per_day).map_err(|e| format!("第 {index} 条的{e}"))?
        }
        None => match (&start, &end) {
            (Some(s), Some(e)) => duration_between(s, e)
                .ok_or_else(|| format!("第 {index} 条无法由开始/结束时间推算时长"))?,
            _ => return Err(format!("第 {index} 条缺少「请假时长」")),
        },
    };

    if !(hours > 0.0) {
        return Err(format!("第 {index} 条的请假时长必须大于 0"));
    }

    Ok(ParsedLeave {
        kind: kind.into(),
        date,
        start: start.map(|(_, t)| t),
        end: end.map(|(_, t)| t),
        hours,
    })
}

/// 解析粘贴文本。字段按「字段名一行、取值一行」排布，多条记录之间可用空行分隔。
pub fn parse_pasted(text: &str, hours_per_day: f64) -> Result<Vec<ParsedLeave>, String> {
    let hpd = if hours_per_day.is_finite() && hours_per_day > 0.0 {
        hours_per_day
    } else {
        8.0
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut records: Vec<ParsedLeave> = Vec::new();
    let mut cur = RawBlock::default();
    let mut started = false;

    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i].trim();
        // 兼容两种写法：「字段名：取值」同一行，或「字段名一行、取值一行」
        let (label, inline_value) = match line.split_once([':', '：']) {
            Some((left, right)) => (normalize_label(left), Some(right.trim().to_string())),
            None => (normalize_label(line), None),
        };
        let Some(field) = classify(&label) else {
            i += 1;
            continue;
        };

        let (value, next) = match inline_value.filter(|v| !v.is_empty()) {
            Some(v) => (v, i + 1),
            None => {
                // 取值在下一个非空行；若下一行本身是字段名，说明这条取值缺失，从该行重新解析
                let mut j = i + 1;
                while j < lines.len() && lines[j].trim().is_empty() {
                    j += 1;
                }
                if j >= lines.len() {
                    break;
                }
                let v = lines[j].trim().to_string();
                if classify(&normalize_label(&v)).is_some() {
                    i = j;
                    continue;
                }
                (v, j + 1)
            }
        };

        // 遇到新的「请假类型」说明上一条记录结束
        if field == Field::Kind && started {
            records.push(finish_block(std::mem::take(&mut cur), hpd, records.len() + 1)?);
        }
        started = true;
        match field {
            Field::Kind => cur.kind = Some(value),
            Field::Start => cur.start = Some(value),
            Field::End => cur.end = Some(value),
            Field::Duration => cur.duration = Some(value),
        }
        i = next;
    }

    if started {
        records.push(finish_block(cur, hpd, records.len() + 1)?);
    }

    if records.is_empty() {
        return Err("没有解析到请假记录，请确认粘贴内容包含「请假类型 / 开始时间 / 结束时间 / 请假时长」".into());
    }
    Ok(records)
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
mod tests {
    use super::*;

    /// 用户粘贴的真实格式
    const PASTED: &str = "\
请假类型
育儿假
开始时间
2026/7/7 08:00
结束时间
2026/7/7 17:30
请假时长
8小时


请假类型
育儿假
开始时间
2026/7/9 12:00
结束时间
2026/7/9 18:00
请假时长
4.5小时

请假类型
育儿假
开始时间
2026/8/28 13:00
结束时间
2026/8/28 18:00
请假时长
4.5小时


请假类型
育儿假
开始时间
2026/9/11 16:00
结束时间
2026/9/11 17:30
请假时长
1.5小时";

    fn quota(year: i32, kind: &str, hours: f64) -> LeaveQuota {
        LeaveQuota {
            year,
            kind: kind.into(),
            hours,
        }
    }

    fn record(kind: &str, date: &str, hours: f64) -> LeaveRecord {
        LeaveRecord {
            id: format!("id-{date}-{kind}"),
            kind: kind.into(),
            date: date.into(),
            start: None,
            end: None,
            hours,
            note: String::new(),
        }
    }

    #[test]
    fn default_config_carries_seed_records() {
        let cfg = LeaveConfig::default();
        assert_eq!(cfg.hours_per_day, 8.0);
        assert!(cfg.quotas.is_empty());
        assert_eq!(cfg.records.len(), 4);
        assert!(cfg.records.iter().all(|r| r.kind == "parental"));
        assert!(validate_config(&cfg).is_ok());

        let total: f64 = cfg.records.iter().map(|r| r.hours).sum();
        assert_eq!(round2(total), 18.5);
        assert_eq!(cfg.records[0].start.as_deref(), Some("08:00"));
        assert_eq!(cfg.records[0].end.as_deref(), Some("17:30"));
    }

    #[test]
    fn parses_the_pasted_format() {
        let parsed = parse_pasted(PASTED, 8.0).unwrap();
        assert_eq!(parsed.len(), 4);

        let expected = [
            ("2026-07-07", "08:00", "17:30", 8.0),
            ("2026-07-09", "12:00", "18:00", 4.5),
            ("2026-08-28", "13:00", "18:00", 4.5),
            ("2026-09-11", "16:00", "17:30", 1.5),
        ];
        for (item, (date, start, end, hours)) in parsed.iter().zip(expected) {
            assert_eq!(item.kind, "parental");
            assert_eq!(item.date, date);
            assert_eq!(item.start.as_deref(), Some(start));
            assert_eq!(item.end.as_deref(), Some(end));
            assert_eq!(item.hours, hours);
        }

        let total: f64 = parsed.iter().map(|p| p.hours).sum();
        assert_eq!(round2(total), 18.5);
    }

    #[test]
    fn parses_dash_dates_colon_labels_and_day_units() {
        let text = "请假类型：年假\n开始时间：2026-09-30 09:00\n结束时间：2026-09-30 18:00\n请假时长：1天";
        let parsed = parse_pasted(text, 7.5).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].kind, "annual");
        assert_eq!(parsed[0].date, "2026-09-30");
        assert_eq!(parsed[0].hours, 7.5);
    }

    #[test]
    fn parses_two_line_and_one_line_styles_together() {
        let text = "\
请假类型：事假
开始时间：2026-10-01 09:00
结束时间
2026-10-01 12:00
请假时长：3小时

请假类型
丧假
开始时间
2026-10-08 09:00
结束时间：2026-10-08 18:00
请假时长
8小时";
        let parsed = parse_pasted(text, 8.0).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].kind, "personal");
        assert_eq!(parsed[0].hours, 3.0);
        assert_eq!(parsed[0].start.as_deref(), Some("09:00"));
        assert_eq!(parsed[0].end.as_deref(), Some("12:00"));
        assert_eq!(parsed[1].kind, "bereavement");
        assert_eq!(parsed[1].date, "2026-10-08");
        assert_eq!(parsed[1].hours, 8.0);
    }

    #[test]
    fn parses_seconds_in_time() {
        let text = "请假类型：病假\n开始时间：2026/10/01 09:00:00\n结束时间：2026/10/01 12:00:00\n请假时长：3小时";
        let parsed = parse_pasted(text, 8.0).unwrap();
        assert_eq!(parsed[0].start.as_deref(), Some("09:00"));
        assert_eq!(parsed[0].end.as_deref(), Some("12:00"));
    }

    #[test]
    fn falls_back_to_time_range_when_duration_missing() {
        let text = "请假类型\n病假\n开始时间\n2026/7/7 13:00\n结束时间\n2026/7/7 17:30";
        let parsed = parse_pasted(text, 8.0).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].kind, "sick");
        assert_eq!(parsed[0].hours, 4.5);
    }

    #[test]
    fn parse_rejects_unknown_kind_and_bad_values() {
        let text = "请假类型\n调休\n开始时间\n2026/7/7 08:00\n结束时间\n2026/7/7 17:30\n请假时长\n8小时";
        let err = parse_pasted(text, 8.0).unwrap_err();
        assert!(err.contains("请假类型无法识别"), "{err}");
        let text = "请假类型\n年假\n开始时间\n2026/7/7 08:00\n结束时间\n2026/7/7 17:30\n请假时长\n0小时";
        assert!(parse_pasted(text, 8.0).is_err());

        let text = "请假类型\n年假\n开始时间\n2026/7/7 8点\n结束时间\n2026/7/7 17:30\n请假时长\n8小时";
        assert!(parse_pasted(text, 8.0).is_err());
    }

    #[test]
    fn parse_rejects_empty_text() {
        assert!(parse_pasted("", 8.0).is_err());
        assert!(parse_pasted("   \n\n  ", 8.0).is_err());
    }

    #[test]
    fn parse_hhmm_accepts_and_rejects() {
        assert_eq!(parse_hhmm("08:00"), Some((8, 0)));
        assert_eq!(parse_hhmm(" 17:30 "), Some((17, 30)));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("12:60"), None);
        assert_eq!(parse_hhmm("8点"), None);
    }

    #[test]
    fn parse_date_accepts_iso_and_rejects_others() {
        assert!(parse_date("2026-09-30").is_some());
        assert!(parse_date(" 2026-01-01 ").is_some());
        assert!(parse_date("2026/09/30").is_none());
        assert!(parse_date("2026-13-01").is_none());
        assert!(parse_date("").is_none());
    }

    #[test]
    fn known_kinds_cover_the_five_types() {
        assert_eq!(LEAVE_KINDS.len(), 5);
        for kind in ["annual", "parental", "sick", "personal", "bereavement"] {
            assert!(is_known_kind(kind), "{kind} 应为合法类型");
        }
        assert!(!is_known_kind("vacation"));
        assert_eq!(kind_label("annual"), "年假");
        assert_eq!(kind_label("bereavement"), "丧假");
        assert_eq!(kind_from_label("育儿假"), Some("parental"));
        assert_eq!(kind_from_label("丧假"), Some("bereavement"));
        assert_eq!(kind_from_label("调休"), None);
    }

    #[test]
    fn valid_config_with_hourly_records_passes() {
        let mut rec = record("annual", "2026-09-30", 2.5);
        rec.start = Some("09:00".into());
        rec.end = Some("11:30".into());
        let cfg = LeaveConfig {
            hours_per_day: 8.0,
            quotas: vec![quota(2026, "annual", 80.0), quota(2026, "sick", 24.0)],
            records: vec![rec],
        };
        assert!(validate_config(&cfg).is_ok());
    }

    #[test]
    fn validate_rejects_unknown_kind() {
        let mut cfg = LeaveConfig::default();
        cfg.quotas.push(quota(2026, "vacation", 8.0));
        assert!(validate_config(&cfg).is_err());

        let mut cfg = LeaveConfig::default();
        cfg.records = vec![record("vacation", "2026-09-30", 8.0)];
        assert!(validate_config(&cfg).is_err());
    }

    #[test]
    fn validate_rejects_bad_date_time_and_non_positive_hours() {
        let mut cfg = LeaveConfig::default();
        cfg.records = vec![record("annual", "2026/09/30", 8.0)];
        assert!(validate_config(&cfg).is_err());

        let mut cfg = LeaveConfig::default();
        let mut rec = record("annual", "2026-09-30", 8.0);
        rec.start = Some("8点".into());
        cfg.records = vec![rec];
        assert!(validate_config(&cfg).is_err());

        let mut cfg = LeaveConfig::default();
        cfg.records = vec![record("annual", "2026-09-30", 0.0)];
        assert!(validate_config(&cfg).is_err());

        let mut cfg = LeaveConfig::default();
        cfg.records = vec![record("annual", "2026-09-30", -1.0)];
        assert!(validate_config(&cfg).is_err());
    }

    #[test]
    fn validate_rejects_duplicate_quota_and_bad_hours_per_day() {
        let mut cfg = LeaveConfig::default();
        cfg.quotas.push(quota(2026, "annual", 80.0));
        cfg.quotas.push(quota(2026, "annual", 40.0));
        assert!(validate_config(&cfg).is_err());

        // 同一类型不同年度是允许的
        let mut cfg = LeaveConfig::default();
        cfg.quotas.push(quota(2026, "annual", 80.0));
        cfg.quotas.push(quota(2027, "annual", 80.0));
        assert!(validate_config(&cfg).is_ok());

        let mut cfg = LeaveConfig::default();
        cfg.hours_per_day = 0.0;
        assert!(validate_config(&cfg).is_err());
    }

    #[test]
    fn config_roundtrip_through_json() {
        let cfg = LeaveConfig {
            hours_per_day: 7.5,
            quotas: vec![quota(2026, "parental", 80.0)],
            records: vec![LeaveRecord {
                id: "abc".into(),
                kind: "parental".into(),
                date: "2026-09-30".into(),
                start: Some("13:00".into()),
                end: Some("17:30".into()),
                hours: 4.5,
                note: "下午半天".into(),
            }],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let back: LeaveConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.hours_per_day, 7.5);
        assert_eq!(back.quotas[0].hours, 80.0);
        assert_eq!(back.records[0].hours, 4.5);
        assert_eq!(back.records[0].start.as_deref(), Some("13:00"));
        assert_eq!(back.records[0].note, "下午半天");
        assert!(validate_config(&back).is_ok());
    }

    #[test]
    fn legacy_records_without_times_still_deserialize() {
        let json = r#"{
            "hours_per_day": 8.0,
            "quotas": [],
            "records": [
                {"id":"a","kind":"annual","date":"2026-01-02","hours":8.0,"note":""}
            ]
        }"#;
        let cfg: LeaveConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.records[0].start, None);
        assert_eq!(cfg.records[0].end, None);
        assert!(validate_config(&cfg).is_ok());
    }
}
