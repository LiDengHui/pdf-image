//! leave 模块单元测试。

use super::*;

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
