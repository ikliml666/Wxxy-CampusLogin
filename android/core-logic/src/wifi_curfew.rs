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
}
