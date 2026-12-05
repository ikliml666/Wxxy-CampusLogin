//! 适配器选择工具
//!
//! 本模块保留 adapter.rs 的历史职责（适配器选择、登录前以太网 IP 检查），
//! 适配器发现已迁移到 `network::discovery`，缓存访问已迁移到 `network::adapter_cache`，
//! DHCP/MAC 重置已迁移到 `network::dhcp`，子网/SSID/网关已迁移到 `network::subnet`。

#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
use std::sync::atomic::AtomicBool;
#[cfg(all(desktop, feature = "desktop-app"))]
use tauri::AppHandle;
use crate::config::model::Config;
#[cfg(all(desktop, feature = "desktop-app"))]
use crate::infra::events::EventBus;
// ensure_ethernet_ip_for_login 内部裸调用所需（原为 pub use 兼容层，现已扁平化到源模块）
#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
use crate::network::discovery::{Adapter, DisabledAdapter, new_command};
#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
use crate::network::adapter_cache::{get_adapters_force, poll_adapter_ip_quick};

/// 按名称查找适配器
pub fn find_by_name<'a>(adapters: &'a [Adapter], name: &str) -> Option<&'a Adapter> {
    adapters.iter().find(|a| a.name == name)
}

/// 按名称查找具有有效 IP 的适配器
pub fn find_with_valid_ip<'a>(adapters: &'a [Adapter], name: &str) -> Option<&'a Adapter> {
    adapters.iter().find(|a| a.name == name && !a.ip.is_empty())
}

/// 查找双适配器（a1, a2），a2 仅在 dual_adapter 且名称非空且与 a1 不同时查找
pub fn find_dual_adapters<'a>(
    adapters: &'a [Adapter],
    config: &crate::config::Config,
    adapter1_name: &str,
    adapter2_name: &str,
) -> (Option<&'a Adapter>, Option<&'a Adapter>) {
    let a1 = find_with_valid_ip(adapters, adapter1_name);
    let a2 = if config.dual_adapter && !adapter2_name.is_empty() && adapter2_name != adapter1_name {
        find_with_valid_ip(adapters, adapter2_name)
    } else {
        None
    };
    (a1, a2)
}

/// 副适配器是否启用：dual_adapter 开关为 true 且 adapter2 名称非空。
/// 注意：仅判断"启用"语义，不判断 adapter2 是否与 adapter1 不同、是否为 AUTO_DETECT。
/// 调用方如需额外条件（如 != adapter1_name、!= AUTO_DETECT_ADAPTER），请在返回值上附加。
pub fn is_secondary_adapter_enabled(config: &crate::config::Config, adapter2_name: &str) -> bool {
    config.dual_adapter && !adapter2_name.is_empty()
}

/// 用户手选(非空且非哨兵)且当前处于禁用列表的适配器。
///
/// "手选"判定：非空串 且 != AUTO_DETECT_ADAPTER（"自动检测"模式不参与自动启用）。
/// adapter1 手选即纳入；adapter2 需 dual_adapter 开启且手选才纳入。
/// 纯函数，供 adapter_watch 监控循环与单测使用。
pub fn configured_disabled_adapters<'a>(
    config: &Config,
    disabled: &'a [DisabledAdapter],
) -> Vec<&'a DisabledAdapter> {
    let manual1 = !config.adapter1.is_empty()
        && config.adapter1 != crate::config::model::AUTO_DETECT_ADAPTER;
    let manual2 = is_secondary_adapter_enabled(config, &config.adapter2)
        && config.adapter2 != crate::config::model::AUTO_DETECT_ADAPTER;
    disabled.iter()
        .filter(|d| (manual1 && d.name == config.adapter1) || (manual2 && d.name == config.adapter2))
        .collect()
}

pub fn resolve_adapter_names(adapters: &[Adapter], config: &crate::config::Config) -> (String, String) {
    // 自动检测：优先选有线网卡，其次任意有 IP 的网卡，最后任意第一个
    let auto_detect_a1 = || -> String {
        adapters.iter()
            .find(|a| !a.wireless && !a.ip.is_empty())
            .or_else(|| adapters.iter().find(|a| !a.ip.is_empty()))
            .or_else(|| adapters.first())
            .map(|a| a.name.clone())
            .unwrap_or_default()
    };

    let adapter1 = if config.adapter1.is_empty() || config.adapter1 == crate::config::model::AUTO_DETECT_ADAPTER {
        auto_detect_a1()
    } else if adapters.iter().any(|a| a.name == config.adapter1) {
        config.adapter1.clone()
    } else {
        crate::log_info!(
            "network",
            "配置中的 adapter1 '{}' 不在当前可见适配器列表中，降级到自动检测",
            config.adapter1
        );
        auto_detect_a1()
    };

    let adapter2 = if config.dual_adapter {
        if config.adapter2.is_empty() || config.adapter2 == crate::config::model::AUTO_DETECT_ADAPTER {
            adapters.iter()
                .find(|a| a.name != adapter1 && !a.wireless && !a.ip.is_empty())
                .or_else(|| adapters.iter().find(|a| a.name != adapter1 && !a.ip.is_empty()))
                .or_else(|| adapters.iter().find(|a| a.name != adapter1))
                .map(|a| a.name.clone())
                .unwrap_or_default()
        } else if adapters.iter().any(|a| a.name == config.adapter2) {
            config.adapter2.clone()
        } else {
            crate::log_info!(
                "network",
                "配置中的 adapter2 '{}' 不在当前可见适配器列表中，降级到自动检测",
                config.adapter2
            );
            adapters.iter()
                .find(|a| a.name != adapter1 && !a.wireless && !a.ip.is_empty())
                .or_else(|| adapters.iter().find(|a| a.name != adapter1 && !a.ip.is_empty()))
                .or_else(|| adapters.iter().find(|a| a.name != adapter1))
                .map(|a| a.name.clone())
                .unwrap_or_default()
        }
    } else {
        String::new()
    };

    (adapter1, adapter2)
}

/// 过滤出解析后的主/副适配器：检测、优化等操作只作用于 resolve_adapter_names
/// 解析出的 adapter1/adapter2（"自动检测"由 resolve 落到具体适配器），
/// 其余适配器不参与操作（UI 展示仍用全量列表）
pub fn filter_operation_adapters(adapters: &[Adapter], adapter1_name: &str, adapter2_name: &str) -> Vec<Adapter> {
    adapters.iter()
        .filter(|a| a.name == adapter1_name || (!adapter2_name.is_empty() && a.name == adapter2_name))
        .cloned()
        .collect()
}

pub fn select_adapter(adapters: &[Adapter], config: &crate::config::Config) -> (String, String) {
    if adapters.is_empty() { return (String::new(), String::new()); }

    // 统一经 resolve_adapter_names 解析（含"自动检测"与配置名失效降级），
    // 只在解析出的主适配器上取 IP，不回退到配置范围外的适配器——
    // 与登录/注销的作用范围保持一致（原实现配置名无 IP 时会静默选中任意有 IP 的外部适配器）
    let (a1_name, _a2_name) = resolve_adapter_names(adapters, config);
    if let Some(a) = find_with_valid_ip(adapters, &a1_name) {
        return (a.ip.clone(), a.name.clone());
    }

    (String::new(), String::new())
}

/// 质量检测专用选择：主适配器无 IP 时回退到任意有 IP 的非黑名单适配器。
/// 与 select_adapter（登录出口语义，不回退）不同，质量检测只关心"当前真实
/// 出口"——配置适配器全部离线时（如拔线后只剩 WLAN），仍能对活动网络测速，
/// 而不是静默返回 unknown。黑名单（BL_REGEX）过滤 VMware/蓝牙/TUN 等虚拟
/// 或非出口网卡，避免选中 VMnet1 这类恒有 IP 的 NAT 内网口产出垃圾数据。
/// 注意：回退网卡可能不在登录作用范围内，测得的不是登录网卡的线路质量。
pub fn select_adapter_for_quality(adapters: &[Adapter], config: &crate::config::Config) -> (String, String) {
    let (ip, name) = select_adapter(adapters, config);
    if !ip.is_empty() {
        return (ip, name);
    }
    match adapters.iter().find(|a| !a.ip.is_empty() && !crate::network::discovery::is_blacklisted(&a.name)) {
        Some(a) => (a.ip.clone(), a.name.clone()),
        None => (String::new(), String::new()),
    }
}

fn dhcp_renew_candidates(adapters: &[Adapter], config: &Config) -> Vec<String> {
    let (a1_name, a2_name) = resolve_adapter_names(adapters, config);
    [&a1_name, &a2_name]
        .iter()
        .filter_map(|name| {
            if name.is_empty() {
                return None;
            }
            let adapter = find_by_name(adapters, name)?;
            if !adapter.wireless && adapter.ip.is_empty() {
                Some(name.to_string())
            } else {
                None
            }
        })
        .collect()
}

pub fn should_refresh_adapter_snapshot(adapters: &[Adapter], config: &Config, renewed: bool) -> bool {
    renewed || find_with_valid_ip(adapters, &resolve_adapter_names(adapters, config).0).is_none()
}

/// 尝试为登录作用域内无 IP 的有线卡续租；返回是否实际发起过续租，供调用方决定是否需要重查适配器。
#[cfg(all(desktop, feature = "desktop-app"))]
pub fn ensure_ethernet_ip_for_login(
    app_handle: &AppHandle,
    adapters: &[Adapter],
    config: &Config,
    is_quitting: &AtomicBool,
) -> bool {
    let candidates = dhcp_renew_candidates(adapters, config);

    if candidates.is_empty() {
        return false;
    }

    let mut attempted = false;
    for name in &candidates {
        if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
            return attempted;
        }
        attempted = true;

        let event_bus = EventBus::new(app_handle);
        let _ = event_bus.emit_login_log(
            &format!("检测到以太网 {name} 已连接但未获取IP，正在尝试DHCP续租..."),
            "info",
        );

        let child = match new_command("ipconfig")
            .args(["/renew", name])
            .spawn()
        {
            Ok(c) => Some(c),
            Err(e) => {
                // 历史缺陷：spawn 失败被 if let Ok 静默吞掉，仍走 poll 并误报"续租超时"。
                crate::log_warn!("network", "DHCP续租启动失败(ipconfig spawn): {}", e);
                None
            }
        };

        let got_ip = poll_adapter_ip_quick(name, 5000, is_quitting);

        if let Some(mut c) = child {
            // poll 结束后 kill 仍在运行的 ipconfig：避免子进程残留。
            // 历史缺陷：轮询结束即 kill 可能中断半途 DHCP 事务，但保留 kill 防止
            // ipconfig 悬挂；此处 kill 失败仅记录不致命。
            let _ = c.kill();
            let _ = c.wait();
        }

        if got_ip {
            let ip = get_adapters_force()
                .ok()
                .and_then(|list| list.iter().find(|a| a.name == *name).map(|a| a.ip.clone()))
                .unwrap_or_default();
            let event_bus = EventBus::new(app_handle);
            let _ = event_bus.emit_login_log(
                &format!("以太网 {name} DHCP续租成功，IP: {ip}"),
                "success",
            );
        } else {
            let event_bus = EventBus::new(app_handle);
            let _ = event_bus.emit_login_log(
                &format!("以太网 {name} DHCP续租超时仍未获得IP，跳过该网卡"),
                "warning",
            );
        }
    }
    attempted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::discovery::AdapterStatus;

    fn make_test_config(adapter1: &str, dual: bool, adapter2: &str) -> crate::config::Config {
        crate::config::Config {
            user: String::new(),
            password: String::new(),
            self_hello_enabled: true,
            self_reverify_each_action: false,
            self_hello_ttl_minutes: 10,
            operator: String::new(),
            adapter1: adapter1.to_string(),
            adapter2: adapter2.to_string(),
            adapter1_account: String::new(),
            adapter2_account: String::new(),
            display_name: String::new(),
            device_aliases: std::collections::HashMap::new(),
            dual_adapter: dual,
            auto_login_on_start: false,
            auto_exit_after_login: false,
            minimize_to_tray: false,
            lightweight_mode: false,
            hidden_start: false,
            auto_launch: false,
            enable_background_check: false,
            background_check_interval: 60,
            auto_login_on_preparation: false,
            enable_night_operator_switch: false,
            night_operator_restore: String::new(),
            enable_night_outbound_switch: false,
            night_restore_minutes: 0,
            night_prepare_minutes: 0,
            enable_wifi_curfew: false,
            wifi_curfew_excluded: Vec::new(),
            wifi_curfew_allowed: Vec::new(),
            wifi_curfew_weak_rssi: 0,
            wifi_curfew_channel: "auto".to_string(),
            wifi_curfew_profile_restore: String::new(),
            outbound_failure_rounds: 2,
            outbound_healthy_rounds: 2,
            outbound_probe_timeout_ms: 1000,
            outbound_backoff_start_secs: 60,
            outbound_backoff_max_secs: 300,
            outbound_night_target: "WLAN".to_string(),
            outbound_metric_restore: String::new(),
            outbound_disabled_adapters: String::new(),
            outbound_standby_route: String::new(),
            outbound_portal_route: String::new(),
            outbound_manual_hold_day: 0,
            night_outbound_restore: String::new(),
            dns_optimize_adapters: Vec::new(),
            internet_probe_hosts: Vec::new(),
            auto_exit_on_online: false,
            theme_mode: "light".to_string(),
            enable_notification: false,
            active_account: String::new(),
            enable_latency_test: false,
            latency_test_interval: 300,
            custom_theme_color: String::new(),
            default_panel: "login".to_string(),
            enable_network_quality: false,
            skip_ttfb_in_latency: true,
            skip_content_in_latency: true,
            portal_url: String::new(),
            fixed_gateway: String::new(),
            required_network_name: String::new(),
            enable_network_name_check: false,
            campus_gateway: String::new(),
            campus_exit_on_fail: true,
            campus_exit_start_minutes: 480,
            campus_exit_end_minutes: 1380,
            campus_check_start_minutes: 480,
            campus_check_end_minutes: 0,
            campus_check_windows: Vec::new(),
            scheduled_login_minutes: 0,
            scheduled_logout_minutes: 0,
            log_retention_days: 7,
            log_level: "warning".to_string(),
            log_module_levels: String::new(),
            max_disconnect_reconnect: 3,
            auto_login_cooldown_secs: 60,
            enable_mac_renew_on_auth_error: true,
            mac_renew_cooldown_secs: 900,
            mac_renew_daily_limit: 3,
            skip_sha256_when_missing: false,
            update_source: "mirror".to_string(),
            vpn_account: String::new(),
            vpn_password_enc: String::new(),
            self_service_via_vpn: true,
            config_version: 2,
        }
    }

    fn make_test_adapter(name: &str, wireless: bool, ip: &str) -> Adapter {
        let status = if ip.is_empty() {
            AdapterStatus::EnabledNoIp
        } else {
            AdapterStatus::Connected
        };
        Adapter {
            name: name.to_string(),
            ip: ip.to_string(),
            wireless,
            guid: format!("{{{name}}}"),
            mac: String::new(),
            if_index: 1,
            status,
            link_speed: 0,
        }
    }

    #[test]
    fn resolve_adapter_names_falls_back_when_config_name_missing() {
        let adapters = vec![
            make_test_adapter("以太网", false, "10.2.0.1"),
            make_test_adapter("WLAN", true, ""),
        ];
        let config = make_test_config("本地连接", false, "");
        let (a1, a2) = resolve_adapter_names(&adapters, &config);
        assert_eq!(a1, "以太网");
        assert_eq!(a2, "");
    }

    #[test]
    fn resolve_adapter_names_uses_config_when_present() {
        let adapters = vec![
            make_test_adapter("以太网", false, "10.2.0.1"),
            make_test_adapter("WLAN", true, "10.2.0.2"),
        ];
        let config = make_test_config("WLAN", true, "以太网");
        let (a1, a2) = resolve_adapter_names(&adapters, &config);
        assert_eq!(a1, "WLAN");
        assert_eq!(a2, "以太网");
    }

    #[test]
    fn resolve_adapter_names_auto_detect_prefers_wired_with_ip() {
        let adapters = vec![
            make_test_adapter("WLAN", true, "10.2.0.2"),
            make_test_adapter("以太网", false, "10.2.0.1"),
        ];
        let config = make_test_config("自动检测", false, "");
        let (a1, _) = resolve_adapter_names(&adapters, &config);
        assert_eq!(a1, "以太网");
    }

    fn make_disabled(name: &str) -> DisabledAdapter {
        DisabledAdapter {
            name: name.to_string(),
            status: AdapterStatus::Disabled,
            description: String::new(),
        }
    }

    #[test]
    fn configured_disabled_adapters_manual_only() {
        let sentinel = crate::config::model::AUTO_DETECT_ADAPTER;
        let disabled = vec![make_disabled("以太网"), make_disabled("WLAN")];

        // adapter1 空串（自动检测语义）：不纳入
        let c = make_test_config("", false, "");
        assert!(configured_disabled_adapters(&c, &disabled).is_empty());

        // adapter1 为哨兵"自动检测"：不纳入
        let c = make_test_config(sentinel, false, "");
        assert!(configured_disabled_adapters(&c, &disabled).is_empty());

        // adapter1 手选 + dual 关（adapter2 即使填了也不生效）：仅 adapter1
        let c = make_test_config("以太网", false, "WLAN");
        let got = configured_disabled_adapters(&c, &disabled);
        assert_eq!(got.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), vec!["以太网"]);

        // adapter1 手选 + dual 开 + adapter2 空串：仅 adapter1
        let c = make_test_config("以太网", true, "");
        let got = configured_disabled_adapters(&c, &disabled);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "以太网");

        // adapter1 哨兵 + dual 开 + adapter2 手选：仅 adapter2
        let c = make_test_config(sentinel, true, "WLAN");
        let got = configured_disabled_adapters(&c, &disabled);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "WLAN");

        // adapter2 为哨兵 + dual 开：不纳入 adapter2
        let c = make_test_config("以太网", true, sentinel);
        let got = configured_disabled_adapters(&c, &disabled);
        assert_eq!(got.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), vec!["以太网"]);

        // 双双手选 + dual 开：两个都纳入
        let c = make_test_config("以太网", true, "WLAN");
        assert_eq!(configured_disabled_adapters(&c, &disabled).len(), 2);

        // 手选适配器不在禁用列表：不纳入
        let c = make_test_config("蓝牙", true, "WLAN2");
        assert!(configured_disabled_adapters(&c, &disabled).is_empty());
    }

    #[test]
    fn dhcp_renew_candidates_only_include_ipless_wired_adapters() {
        let adapters = vec![
            make_test_adapter("以太网", false, ""),
            make_test_adapter("WLAN", true, ""),
        ];
        let config = make_test_config("以太网", true, "WLAN");
        assert_eq!(dhcp_renew_candidates(&adapters, &config), vec!["以太网"]);

        let wired_online = vec![make_test_adapter("以太网", false, "10.2.0.1")];
        let config = make_test_config("以太网", false, "");
        assert!(dhcp_renew_candidates(&wired_online, &config).is_empty());

        let wireless_only = vec![make_test_adapter("WLAN", true, "")];
        let config = make_test_config("WLAN", false, "");
        assert!(dhcp_renew_candidates(&wireless_only, &config).is_empty());
    }

    #[test]
    fn adapter_snapshot_refresh_covers_renewal_and_missing_primary_ip() {
        let wireless_online = vec![make_test_adapter("WLAN", true, "10.2.0.2")];
        let config = make_test_config("WLAN", false, "");
        assert!(!should_refresh_adapter_snapshot(&wireless_online, &config, false));
        assert!(should_refresh_adapter_snapshot(&wireless_online, &config, true));

        let wireless_ipless = vec![make_test_adapter("WLAN", true, "")];
        assert!(should_refresh_adapter_snapshot(&wireless_ipless, &config, false));
    }

    #[test]
    fn quality_select_uses_primary_when_ip_present() {
        let adapters = vec![
            make_test_adapter("以太网", false, "10.2.0.1"),
            make_test_adapter("WLAN", true, "10.196.145.246"),
        ];
        let config = make_test_config("以太网", false, "");
        let (ip, name) = select_adapter_for_quality(&adapters, &config);
        assert_eq!((ip.as_str(), name.as_str()), ("10.2.0.1", "以太网"));
    }

    #[test]
    fn quality_select_falls_back_to_active_when_primary_offline() {
        // 复刻 2026-10-11 场景：配置的以太网断开，只有 WLAN 活着
        let adapters = vec![
            make_test_adapter("以太网", false, ""),
            make_test_adapter("WLAN", true, "10.196.145.246"),
        ];
        let config = make_test_config("以太网", false, "");
        let (ip, name) = select_adapter_for_quality(&adapters, &config);
        assert_eq!((ip.as_str(), name.as_str()), ("10.196.145.246", "WLAN"));
    }

    #[test]
    fn quality_select_fallback_skips_virtual_adapters() {
        // VMware VMnet 恒有 IP，裸回退会选中它测 NAT 内网——黑名单必须拦截
        let adapters = vec![
            make_test_adapter("以太网", false, ""),
            make_test_adapter("VMware Network Adapter VMnet1", false, "192.168.83.1"),
            make_test_adapter("WLAN", true, "10.196.145.246"),
        ];
        let config = make_test_config("以太网", false, "");
        let (ip, name) = select_adapter_for_quality(&adapters, &config);
        assert_eq!((ip.as_str(), name.as_str()), ("10.196.145.246", "WLAN"));
    }

    #[test]
    fn quality_select_returns_empty_when_nothing_active() {
        let adapters = vec![
            make_test_adapter("以太网", false, ""),
            make_test_adapter("VMware Network Adapter VMnet1", false, "192.168.83.1"),
        ];
        let config = make_test_config("以太网", false, "");
        let (ip, name) = select_adapter_for_quality(&adapters, &config);
        assert!(ip.is_empty() && name.is_empty());
    }
}
