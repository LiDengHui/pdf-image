//! 粘贴文本解析：把微信群/表格复制的请假文本结构化。

use super::*;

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
    line.trim().trim_end_matches([':', '：']).trim().to_string()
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
        let (h, m) =
            parse_time_loose(time_part).ok_or_else(|| format!("时间格式应为「HH:MM」：{raw}"))?;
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

    if hours.is_nan() || hours <= 0.0 {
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
            records.push(finish_block(
                std::mem::take(&mut cur),
                hpd,
                records.len() + 1,
            )?);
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
        return Err(
            "没有解析到请假记录，请确认粘贴内容包含「请假类型 / 开始时间 / 结束时间 / 请假时长」"
                .into(),
        );
    }
    Ok(records)
}
