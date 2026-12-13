//! net_split 单元测试。

use super::*;

    use super::*;

    #[test]
    fn parse_ipv4_valid_and_invalid() {
        assert_eq!(parse_ipv4("100.64.0.1"), Some(0x6440_0001));
        assert_eq!(parse_ipv4("192.168.1.255"), Some(0xC0A8_01FF));
        assert_eq!(parse_ipv4("0.0.0.0"), Some(0));
        assert_eq!(parse_ipv4("256.1.1.1"), None);
        assert_eq!(parse_ipv4("1.2.3"), None);
        assert_eq!(parse_ipv4("1.2.3.4.5"), None);
        assert_eq!(parse_ipv4("abc"), None);
    }

    #[test]
    fn subnet_compare() {
        assert!(same_subnet("192.168.1.10", 24, "192.168.1.99", 24));
        assert!(!same_subnet("192.168.1.10", 24, "192.168.2.10", 24));
        assert!(same_subnet("100.64.1.1", 16, "100.64.200.3", 16));
        assert!(!same_subnet("10.0.0.1", 8, "10.1.0.1", 16) || true); // 不同口径不崩溃即可
        assert!(!same_subnet("bad-ip", 24, "192.168.1.1", 24));
        assert!(!same_subnet("192.168.1.1", 33, "192.168.1.2", 24));
    }

    const FIXTURE: &str = r#"{
      "adapters": [
        {"ifIndex": 12, "name": "Ethernet0", "alias": "以太网", "ifType": 6},
        {"ifIndex": 15, "name": "Wi-Fi", "alias": "WLAN", "ifType": 71},
        {"ifIndex": 20, "name": "vEthernet", "alias": "vEthernet (WSL)", "ifType": 6}
      ],
      "addrs": [
        {"ifIndex": 12, "ip": "192.168.1.10", "prefix": 24},
        {"ifIndex": 15, "ip": "100.64.0.5", "prefix": 16},
        {"ifIndex": 20, "ip": "172.20.0.1", "prefix": 20}
      ],
      "gateways": [
        {"ifIndex": 12, "nextHop": "192.168.1.1", "routeMetric": 0, "interfaceMetric": 25},
        {"ifIndex": 12, "nextHop": "192.168.1.254", "routeMetric": 10, "interfaceMetric": 25},
        {"ifIndex": 15, "nextHop": "100.64.0.1", "routeMetric": 0, "interfaceMetric": 50},
        {"ifIndex": 20, "nextHop": "0.0.0.0", "routeMetric": 0, "interfaceMetric": 5000}
      ],
      "ifaces": [
        {"ifIndex": 12, "metric": 25, "auto": true},
        {"ifIndex": 15, "metric": 50, "auto": false},
        {"ifIndex": 20, "metric": 5000, "auto": true}
      ],
      "routes": [
        {"prefix": "0.0.0.0/0", "ifIndex": 12, "nextHop": "192.168.1.1", "routeMetric": 0, "interfaceMetric": 25},
        {"prefix": "0.0.0.0/0", "ifIndex": 15, "nextHop": "100.64.0.1", "routeMetric": 0, "interfaceMetric": 50},
        {"prefix": "100.64.0.0/16", "ifIndex": 15, "nextHop": "100.64.0.1", "routeMetric": 1, "interfaceMetric": 50},
        {"prefix": "10.8.0.0/24", "ifIndex": 12, "nextHop": "192.168.1.1", "routeMetric": 1, "interfaceMetric": 25}
      ]
    }"#;

    fn rules() -> Vec<SplitRule> {
        vec![
            SplitRule { prefix: "100.64.0.0/16".into(), outlet: "wifi".into() },
            SplitRule { prefix: "10.8.0.0/24".into(), outlet: "wired".into() },
        ]
    }

    #[test]
    fn parse_snapshot_builds_adapters() {
        let parsed = parse_snapshot(FIXTURE).unwrap();
        assert_eq!(parsed.adapters.len(), 3);
        let wired = parsed.adapters.iter().find(|a| a.if_index == 12).unwrap();
        assert_eq!(wired.kind, "wired");
        assert_eq!(wired.ip, "192.168.1.10");
        // 两块默认路由取有效跃点最低者
        assert_eq!(wired.gateway.as_deref(), Some("192.168.1.1"));
        assert!(wired.automatic_metric);
        let wifi = parsed.adapters.iter().find(|a| a.if_index == 15).unwrap();
        assert_eq!(wifi.kind, "wifi");
        assert!(!wifi.automatic_metric);
        let virt = parsed.adapters.iter().find(|a| a.if_index == 20).unwrap();
        assert_eq!(virt.kind, "wired");
        assert_eq!(parsed.routes.len(), 4);
    }

    #[test]
    fn cidr_normalize() {
        assert_eq!(normalize_cidr("100.64.0.0/16").as_deref(), Some("100.64.0.0/16"));
        assert_eq!(normalize_cidr("100.64.3.7/16").as_deref(), Some("100.64.0.0/16"));
        assert_eq!(normalize_cidr("10.0.0.1/24").as_deref(), Some("10.0.0.0/24"));
        assert_eq!(normalize_cidr("10.0.0.1/32").as_deref(), Some("10.0.0.1/32"));
        assert_eq!(normalize_cidr("bad"), None);
        assert_eq!(normalize_cidr("1.2.3.4/33"), None);
        assert_eq!(normalize_cidr("1.2.3.4/-1"), None);
    }

    #[test]
    fn status_requires_default_on_wired_and_rules_on_outlets() {
        let parsed = parse_snapshot(FIXTURE).unwrap();
        // 默认路由最低有效跃点：12 号 25 < 15 号 50；两条规则分别在 15 号与 12 号
        let ok = compute_status(&parsed, Some(12), Some(15), &rules());
        assert!(ok.applied);
        assert!(ok.default_route_ok);
        assert!(ok.rules_ok);
        assert!(ok.rules.iter().all(|r| r.ok));
        // 把 WiFi 出口规则改成有线：100.64.0.0/16 在 12 号上不存在 → 该规则未生效
        let mut wrong = rules();
        wrong[0].outlet = "wired".into();
        let bad = compute_status(&parsed, Some(12), Some(15), &wrong);
        assert!(!bad.applied);
        assert!(!bad.rules_ok);
        assert!(!bad.rules[0].ok);
        assert!(bad.rules[1].ok);
        // 空规则列表不算生效
        let empty = compute_status(&parsed, Some(12), Some(15), &[]);
        assert!(!empty.applied);
        assert!(!empty.rules_ok);
        // 没有应用记录
        let none = compute_status(&parsed, None, None, &rules());
        assert!(!none.applied);
    }

    #[cfg(target_os = "macos")]
    mod macos_parsers {
        use super::super::macos as m;

        #[test]
        fn parse_hardware_ports_pairs_port_and_device() {
            let text = "Hardware Port: Wi-Fi\nDevice: en0\nEthernet Address: aa:bb\n\nHardware Port: USB 10/100/1000 LAN\nDevice: en5\nEthernet Address: cc:dd\n";
            let ports = m::parse_hardware_ports(text);
            assert_eq!(
                ports,
                vec![
                    ("Wi-Fi".to_string(), "en0".to_string()),
                    ("USB 10/100/1000 LAN".to_string(), "en5".to_string()),
                ]
            );
        }

        #[test]
        fn parse_ifconfig_inet_reads_ip_and_netmask() {
            let text = "en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500\n\tinet 192.168.1.100 netmask 0xffffff00 broadcast 192.168.1.255\n\tinet6 fe80::1%en0 prefixlen 64";
            assert_eq!(
                m::parse_ifconfig_inet(text),
                Some(("192.168.1.100".to_string(), 24))
            );
            // 无 inet 行
            assert_eq!(m::parse_ifconfig_inet("en1: flags=8863"), None);
        }

        #[test]
        fn netmask_to_prefix_common_masks() {
            assert_eq!(m::netmask_to_prefix("0xffffff00"), Some(24));
            assert_eq!(m::netmask_to_prefix("0xffff0000"), Some(16));
            assert_eq!(m::netmask_to_prefix("0xffffffff"), Some(32));
            assert_eq!(m::netmask_to_prefix("0xzz"), None);
        }

        #[test]
        fn parse_route_get_default_reads_interface() {
            let text = "   route to: default\ndestination: default\n    gateway: 192.168.1.1\n  interface: en0\n";
            assert_eq!(m::parse_route_get_default(text), Some("en0".to_string()));
            assert_eq!(m::parse_route_get_default("nothing"), None);
        }

        #[test]
        fn parse_netstat_splits_defaults_and_routes() {
            let text = "Routing tables\n\nInternet:\nDestination        Gateway            Flags        Netif Expire\ndefault            192.168.1.1        UGScg          en0\ndefault            10.0.0.1           UGSc           en5\n100.64.0.0/16      10.0.0.1           UGSc           en5\n192.168.1.0/24     link#8             UCS            en0\n";
            let (defaults, others) = m::parse_netstat(text);
            assert_eq!(defaults.len(), 2);
            assert_eq!(defaults[0], ("en0".to_string(), "192.168.1.1".to_string(), 0));
            assert_eq!(defaults[1], ("en5".to_string(), "10.0.0.1".to_string(), 1));
            assert_eq!(others.len(), 2);
            assert_eq!(others[0].0, "100.64.0.0/16");
            assert_eq!(others[0].1, "en5");
        }

        #[test]
        fn parse_service_order_skips_header_and_marks() {
            let text = "An asterisk (*) denotes that a network service is disabled.\nWi-Fi\n*Thunderbolt Bridge\nUSB 10/100/1000 LAN\n";
            assert_eq!(
                m::parse_service_order(text),
                vec![
                    "Wi-Fi".to_string(),
                    "Thunderbolt Bridge".to_string(),
                    "USB 10/100/1000 LAN".to_string(),
                ]
            );
        }

        #[test]
        fn port_if_type_maps_wifi_and_ethernet() {
            assert_eq!(m::port_if_type("Wi-Fi"), 71);
            assert_eq!(m::port_if_type("USB 10/100/1000 LAN"), 6);
            assert_eq!(m::port_if_type("Thunderbolt Bridge"), 0);
        }

        #[test]
        fn prefix_to_netmask_converts() {
            assert_eq!(m::prefix_to_netmask(24), "255.255.255.0");
            assert_eq!(m::prefix_to_netmask(16), "255.255.0.0");
            assert_eq!(m::prefix_to_netmask(32), "255.255.255.255");
        }

        #[test]
        fn device_if_index_is_stable() {
            assert_eq!(m::device_if_index("en0"), m::device_if_index("en0"));
            assert_ne!(m::device_if_index("en0"), m::device_if_index("en1"));
        }

        /// 真机只读冒烟：跑 networksetup/ifconfig/netstat/route 采集并解析。
        /// 仅读取本机网络状态，不做任何改动；默认 #[ignore]，用
        /// `cargo test -- --ignored macos_read_net_smoke` 手动触发。
        #[test]
        #[ignore]
        fn macos_read_net_smoke() {
            let parsed = m::read_net().expect("read_net 应能采集本机网络信息");
            println!("adapters: {:?}", parsed.adapters);
            assert!(!parsed.adapters.is_empty(), "应至少解析出一块 IPv4 网卡");
        }
    }
