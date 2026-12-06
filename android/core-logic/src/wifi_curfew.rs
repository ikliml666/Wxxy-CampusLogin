//! WiFi 管控冷启动对账规则，供 Rust 巡检门控与 host 回归测试共用。

/// 新进程无法知道 SharedPreferences 是否留有禁用网络，因此首拍必须按
/// 「上一拍在窗口内」处理，让 Kotlin 出窗恢复路径至少执行一次。
pub const STARTUP_RECONCILE_REQUIRED: bool = true;

pub const fn should_invoke(active: bool, reconcile_pending: bool, weak_enabled: bool) -> bool {
    active || reconcile_pending || weak_enabled
}

/// 出窗恢复失败时保留对账标记，下一拍继续调用 Kotlin；成功后回到白天静默态。
pub const fn reconcile_pending_after_result(
    active: bool,
    reconcile_pending: bool,
    restore_failed: bool,
) -> bool {
    active || (reconcile_pending && restore_failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_start_outside_window_still_reconciles_persisted_networks() {
        assert!(should_invoke(false, STARTUP_RECONCILE_REQUIRED, false));
    }

    #[test]
    fn steady_daytime_state_avoids_jni_and_shell_work() {
        assert!(!should_invoke(false, false, false));
    }

    #[test]
    fn failed_daytime_restore_is_retried_until_it_succeeds() {
        assert!(reconcile_pending_after_result(false, true, true));
        assert!(should_invoke(false, true, false));
        assert!(!reconcile_pending_after_result(false, true, false));
    }

    #[test]
    fn active_window_and_weak_signal_keep_their_existing_paths() {
        assert!(should_invoke(true, false, false));
        assert!(should_invoke(false, false, true));
    }

    #[test]
    fn prepare_phase_is_structurally_non_destructive() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../plugins/foreground-service/android/src/main/java/com/campuslogin/plugin/monitorservice/WifiCurfewRunner.kt",
        );
        let src = std::fs::read_to_string(path).expect("必须能读取 WifiCurfewRunner.kt");
        // 准备窗口的有连接早退必须出现在断开名单禁用之前，否则准备阶段会提前断网
        let prepare_return = src
            .find("prepareConnectAllowed(current)")
            .expect("准备窗口缺少「有连接不打断」的早退判定");
        let disable_call = src
            .find("disableBlockedNetworks(saved, excluded, allowed)")
            .expect("缺少断开名单禁用调用");
        assert!(
            prepare_return < disable_call,
            "准备窗口的早退必须先于断开名单禁用，否则准备阶段会提前断网"
        );
        // 禁用名单必须由阶段权限门控：准备阶段不得执行
        let gate_start = src[..disable_call]
            .rfind("if (")
            .expect("禁用调用前应有 if 门控");
        let gate = &src[gate_start..disable_call];
        assert!(
            gate.contains("destructiveAllowed"),
            "断开名单禁用必须由 destructiveAllowed(phase) 门控，准备阶段不得执行"
        );
    }

    #[test]
    fn prepare_side_connection_does_not_keep_blocked_networks_disabled() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../plugins/foreground-service/android/src/main/java/com/campuslogin/plugin/monitorservice/WifiCurfewRunner.kt",
        );
        let src = std::fs::read_to_string(path).expect("必须能读取 WifiCurfewRunner.kt");
        // 切换/补位后的恢复调用（在 enableNetwork 循环之后）若硬编码 keepBlocked=true，
        // 准备窗口补位时 enableNetwork(disableOthers=true) 连带禁用的断开名单网络
        // 会被保留到次日——准备阶段从未主动禁用名单，必须立即收回。
        let loop_start = src.find("for (id in entry.netIds)").expect("缺少多 netId 切换循环");
        let after_loop = &src[loop_start..];
        let recover = after_loop
            .find("recoverSwitchDisabled(blockedIds, keepBlocked = ")
            .expect("缺少切换后的连带禁用恢复");
        let call = &after_loop[recover..];
        assert!(
            call.starts_with("recoverSwitchDisabled(blockedIds, keepBlocked = WifiCurfewPolicy.destructiveAllowed(phase)"),
            "切换后恢复的 keepBlocked 必须按 destructiveAllowed(phase) 传：准备阶段不得保留断开名单的连带禁用，实际为: {}",
            &call[..call.find(')').unwrap_or(120).min(call.len())]
        );
    }

    #[test]
    fn switch_target_leaves_wal_only_after_connection_confirmation() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../plugins/foreground-service/android/src/main/java/com/campuslogin/plugin/monitorservice/WifiCurfewRunner.kt",
        );
        let src = std::fs::read_to_string(path).expect("必须能读取 WifiCurfewRunner.kt");
        let start = src.find("for (id in entry.netIds)").expect("缺少多 netId 切换循环");
        let block = &src[start..];
        let end = block.find("recoverSwitchDisabled(").expect("缺少切换后恢复");
        let block = &block[..end];
        let confirmed = block.find("awaitSsid(target)").expect("缺少连接确认");
        let removed = block
            .find("removeSwitchDisabled(id)")
            .expect("缺少确认后的 WAL 收缩");
        assert!(
            confirmed < removed,
            "确认前移除 WAL 会让后续 enableNetwork(true) 永久禁用前一个 netId"
        );
    }
    #[test]
    fn curfew_probe_payload_carries_prepare_lead() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../frontend/src/network/NetworkPanel.tsx");
        let src = std::fs::read_to_string(path).expect("必须能读取 NetworkPanel.tsx");
        // 试运行（更新界面状态行）与立即执行必须发同一份配置。此前 probe 单独构
        // 造 payload 且漏了 prepareLead，Kotlin 收到 0 后准备窗口里也一律判成
        // OUTSIDE，界面永远显示「窗口外，不动作」，把真实阶段完全藏了起来。
        let builder = src
            .find("const buildCurfewPayload = useCallback")
            .expect("试运行与立即执行必须共用 buildCurfewPayload，避免字段各自漂移");
        let block = &src[builder..];
        let end = block
            .find("const runCurfewNow")
            .expect("buildCurfewPayload 应紧邻 runCurfewNow");
        let builder_body = &block[..end];
        assert!(
            builder_body.contains("prepareLead: config.nightPrepareMinutes"),
            "共享 payload 必须带 prepareLead，否则准备阶段在界面上一律显示为窗口外"
        );
        assert!(
            !block[end..].contains("JSON.stringify({\n        enabled:"),
            "runCurfewNow/probe 不得再各自拼 payload，否则新增字段还会漏"
        );
    }
    #[test]
    fn disconnecting_never_deletes_saved_networks_or_passwords() {
        // 断开只允许「标记不自动连接 + 断开当前连接」：disableNetwork 不删配置，
        // 出窗 enableNetwork 就能原样恢复。一旦有人改成 forget/removeNetwork，
        // 用户会被永久丢掉已保存的密码——这条约束必须由测试锁住。
        let banned = [
            "forget-network",
            "forgetNetwork(",
            "removeNetwork(",
            "deleteNetwork(",
        ];
        let sources = [
            "WifiCurfewRunner.kt",
            "WifiServiceOps.kt",
            "CurfewShell.kt",
        ];
        let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../plugins/foreground-service/android/src/main/java/com/campuslogin/plugin/monitorservice");
        for name in sources {
            let src = std::fs::read_to_string(base.join(name))
                .unwrap_or_else(|e| panic!("必须能读取 {name}: {e}"));
            for word in banned {
                assert!(
                    !src.contains(word),
                    "{name} 出现 {word}：断开连接不得删除已保存网络（会丢密码），只允许 disableNetwork/enableNetwork"
                );
            }
        }
    }
}
