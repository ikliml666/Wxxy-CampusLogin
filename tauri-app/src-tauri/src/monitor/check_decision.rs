//! 巡检纯决策（无 I/O、无全局状态、无时钟读取）。
//!
//! 这些判定原本内联在 `background_check::run_background_check_blocking`（530 行）里，
//! 只有真机日志能验证。抽到本模块后每个输入组合都能单测证伪；效果执行（登录/退出/
//! 改 MAC/发事件）仍留在 background_check——本模块只回答"该不该做"。

use super::dynamic_interval::CheckOutcome;

/// 连续多少拍「校园网检测未通过」才启动最小化+退出流程。
///
/// 取 2：退避会让失败后的下一拍拉长到 2 倍基础间隔，阈值再大等于让真的离开校园网的
/// 用户干等数分钟；2 拍足以滤掉单发丢包/TUN 抢占/Portal 瞬时不可达这类单拍误判。
pub(crate) const CAMPUS_FAIL_EXIT_THRESHOLD: u32 = 2;

/// 一次巡检的触发来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckTrigger {
    /// 周期/事件触发的常规巡检：校园网检测静默期整体跳过（既有语义）
    Auto,
    /// 用户手动触发（界面「立即检测」）：静默期照常刷新状态，但不自动登录
    Manual,
    /// 静默期结束后的补检：只刷新校园网状态，不自动登录
    SilentExit,
}

impl CheckTrigger {
    /// 校园网检测静默期是否整体跳过本轮
    pub(crate) fn skips_silent(self) -> bool {
        self == Self::Auto
    }

    /// 本轮是否允许自动登录 / 断连重连 / 认证恢复换 MAC
    pub(crate) fn allows_login(self, silent: bool) -> bool {
        match self {
            // Auto 走到这里时必非静默（静默期已整轮跳过）
            Self::Auto => true,
            // 静默期手动触发只刷新状态，不登录
            Self::Manual => !silent,
            Self::SilentExit => false,
        }
    }
}

/// 静默期门控的输入快照（由 `CheckSession` 读出后传入，决策函数不碰共享状态）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SilentGateFlags {
    /// 夜间出站还原后「静默期内持续放行」标记
    pub restore_silent_pass: bool,
    /// 静默期被跳过、结束后需补一拍只读检测的待办标记
    pub silent_exit_pending: bool,
}

/// 静默期门控的判定结果；`*_pending`/`clear_*` 字段由调用方提交回 `CheckSession`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SilentGateDecision {
    /// 本轮因「还原后放行」照常执行（仅静默期内有效）
    pub forced: bool,
    /// 提交：离开静默期，清除还原放行标记（当拍不再放行）
    pub clear_restore_pass: bool,
    /// 静默期整轮跳过（调用方置位 pending 后提前返回 Skipped）
    pub skip_whole_round: bool,
    /// 提交：记下「静默期结束后补一拍」
    pub arm_silent_exit_pending: bool,
    /// 提交：消费补检待办（一次性）
    pub consume_silent_exit_pending: bool,
    /// 本轮实际生效的触发来源（可能是降级后的 SilentExit）
    pub trigger: CheckTrigger,
    /// 只刷新状态：不自动登录、不断连重连、不做退出决策
    pub status_only: bool,
}

/// 静默期门控：还原放行 → 静默跳过 → 补检降级 → 状态刷新的唯一判定入口。
pub(crate) fn decide_silent_gate(
    campus_silent: bool,
    trigger: CheckTrigger,
    switch_active: bool,
    flags: SilentGateFlags,
) -> SilentGateDecision {
    // 还原放行只在静默期内有效：离开静默期当拍清除标记，且本拍不再按放行处理。
    // 若放行跨过静默期终点，就等于把「还原后临时放行」变成永久放行。
    let forced = flags.restore_silent_pass && campus_silent;
    let clear_restore_pass = flags.restore_silent_pass && !campus_silent;

    // 静默期整轮跳过：只有周期巡检会跳过，手动/补检还要给用户真实判定结果。
    let skip_whole_round = campus_silent && trigger.skips_silent() && !forced;
    if skip_whole_round {
        return SilentGateDecision {
            forced,
            clear_restore_pass,
            skip_whole_round,
            arm_silent_exit_pending: true,
            consume_silent_exit_pending: false,
            trigger,
            // 调用方在本分支直接返回 Skipped，该字段不参与判定
            status_only: false,
        };
    }

    // 补检降级：仅「非静默 + 周期拍 + 有待办」时消费一次，降级为只读补检。
    let consume_silent_exit_pending =
        !campus_silent && trigger == CheckTrigger::Auto && flags.silent_exit_pending;
    let effective_trigger = if consume_silent_exit_pending {
        CheckTrigger::SilentExit
    } else {
        trigger
    };

    SilentGateDecision {
        forced,
        clear_restore_pass,
        skip_whole_round,
        arm_silent_exit_pending: false,
        consume_silent_exit_pending,
        trigger: effective_trigger,
        status_only: !effective_trigger.allows_login(campus_silent) || switch_active,
    }
}

/// 巡检结局分类（决定下一拍间隔与是否联动质量检测）。
pub(crate) fn classify_outcome(
    reconnected: bool,
    reachable: bool,
    any_online: bool,
    prev_online: bool,
) -> CheckOutcome {
    if reconnected {
        // 重连成功即在线：此时 Portal 结果还是重连前那一拍的，不能拿来判离线
        CheckOutcome::Online
    } else if reachable {
        if any_online {
            CheckOutcome::Online
        } else {
            CheckOutcome::NotOnline
        }
    } else if prev_online {
        // 此前在线而本轮门户不可达：进 1 分钟快排查，并联动一次质量检测
        CheckOutcome::OnlineButPortalUnreachable
    } else {
        CheckOutcome::NotOnline
    }
}

/// 校园网检测未通过时的处置（优先级：等网络恢复 > 再观察一拍 > 只刷状态 > 启动退出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CampusExitDecision {
    /// 配置的适配器均无 IP（拔线/禁用）：等网络恢复，不退出
    WaitNetworkRecovery,
    /// 未达连续失败阈值：再观察一拍
    ObserveAnotherRound,
    /// 状态刷新模式：不做退出决策
    StatusOnlySkip,
    /// 确认离开校园网：启动最小化+退出流程
    StartExit,
}

/// 退出决策的唯一判定入口（纯函数，优先级由分支顺序固定）。
pub(crate) fn campus_exit_decision(
    no_configured_ip: bool,
    fail_streak: u32,
    status_only: bool,
) -> CampusExitDecision {
    if no_configured_ip {
        // 全都没 IP（拔线/网卡禁用）属「等网络恢复」，退出只会让用户回来后再手动开应用
        CampusExitDecision::WaitNetworkRecovery
    } else if fail_streak < CAMPUS_FAIL_EXIT_THRESHOLD {
        CampusExitDecision::ObserveAnotherRound
    } else if status_only {
        CampusExitDecision::StatusOnlySkip
    } else {
        CampusExitDecision::StartExit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(restore: bool, pending: bool) -> SilentGateFlags {
        SilentGateFlags {
            restore_silent_pass: restore,
            silent_exit_pending: pending,
        }
    }

    // === M1：静默期 × 触发来源 × 还原放行 ===

    /// 静默期 + Auto 且未放行：整轮跳过，并置补检待办
    #[test]
    fn m1_静默期周期巡检整轮跳过并挂补检() {
        let d = decide_silent_gate(true, CheckTrigger::Auto, false, flags(false, false));
        assert!(d.skip_whole_round);
        assert!(d.arm_silent_exit_pending);
        assert!(!d.forced);
        assert!(!d.clear_restore_pass);
        // skip_whole_round 时调用方直接返回，status_only 不参与任何判定
    }

    /// 静默期 + Auto + 还原放行：照常执行，且**允许自动登录**——放行的目的就是让
    /// 还原后第一时间恢复登录；与「静默期只刷状态」是两条不同路径（原 :173 语义）。
    #[test]
    fn m1_还原放行时静默期照常执行且允许登录() {
        let d = decide_silent_gate(true, CheckTrigger::Auto, false, flags(true, false));
        assert!(!d.skip_whole_round, "还原放行期间必须执行本轮");
        assert!(d.forced);
        assert!(!d.status_only, "放行拍必须允许自动登录");
        assert!(!d.arm_silent_exit_pending);
        assert_eq!(d.trigger, CheckTrigger::Auto);
    }

    /// 静默期 + Manual：不跳过（用户点了要看真实结果），但只刷状态
    #[test]
    fn m1_静默期手动触发不跳过只刷状态() {
        let d = decide_silent_gate(true, CheckTrigger::Manual, false, flags(false, false));
        assert!(!d.skip_whole_round);
        assert!(d.status_only);
        assert!(!d.arm_silent_exit_pending);
    }

    /// 静默期 + SilentExit（补检本身）：不跳过、不登录
    #[test]
    fn m1_补检触发不跳过且不登录() {
        let d = decide_silent_gate(true, CheckTrigger::SilentExit, false, flags(false, false));
        assert!(!d.skip_whole_round);
        assert!(d.status_only);
    }

    /// 非静默 + Auto：常规巡检，允许登录
    #[test]
    fn m1_非静默常规巡检允许登录() {
        let d = decide_silent_gate(false, CheckTrigger::Auto, false, flags(false, false));
        assert!(!d.skip_whole_round);
        assert!(!d.forced);
        assert!(!d.status_only);
        assert_eq!(d.trigger, CheckTrigger::Auto);
    }

    /// 出站切换态 + 非手动：外层已早退，但手动时 status_only 必须为真
    #[test]
    fn m1_出站切换态手动触发只刷状态() {
        let d = decide_silent_gate(false, CheckTrigger::Manual, true, flags(false, false));
        assert!(!d.skip_whole_round);
        assert!(d.status_only, "切换态不登录不换 MAC");
    }

    // === M2：补检待办只消费一次并降级 ===

    /// 首次非静默 Auto 拍：消费待办并降级为 SilentExit
    #[test]
    fn m2_首次非静默auto拍消费待办并降级() {
        let d = decide_silent_gate(false, CheckTrigger::Auto, false, flags(false, true));
        assert!(d.consume_silent_exit_pending);
        assert_eq!(d.trigger, CheckTrigger::SilentExit);
        assert!(d.status_only);
        assert!(!d.skip_whole_round);
    }

    /// 待办已消费（第二次输入 false）：不再降级，恢复常规巡检
    #[test]
    fn m2_待办消费后下一拍恢复常规() {
        let d = decide_silent_gate(false, CheckTrigger::Auto, false, flags(false, false));
        assert!(!d.consume_silent_exit_pending);
        assert_eq!(d.trigger, CheckTrigger::Auto);
        assert!(!d.status_only);
    }

    /// 静默期内不消费待办：留到离开静默期的那一拍
    #[test]
    fn m2_静默期内不消费待办() {
        let d = decide_silent_gate(true, CheckTrigger::Auto, false, flags(false, true));
        assert!(d.skip_whole_round);
        assert!(!d.consume_silent_exit_pending);
    }

    /// 手动触发不消费待办：降级只发生在 Auto 拍
    #[test]
    fn m2_手动触发不消费待办() {
        let d = decide_silent_gate(false, CheckTrigger::Manual, false, flags(false, true));
        assert!(!d.consume_silent_exit_pending);
        assert_eq!(d.trigger, CheckTrigger::Manual);
        assert!(!d.status_only);
    }

    // === M4：结局分类 ===

    #[test]
    fn m4_重连成功优先判在线() {
        assert_eq!(classify_outcome(true, false, false, false), CheckOutcome::Online);
        assert_eq!(classify_outcome(true, true, false, true), CheckOutcome::Online);
    }

    #[test]
    fn m4_可达且在线判在线() {
        assert_eq!(classify_outcome(false, true, true, false), CheckOutcome::Online);
    }

    #[test]
    fn m4_可达但都不在线判离线() {
        assert_eq!(classify_outcome(false, true, false, true), CheckOutcome::NotOnline);
    }

    #[test]
    fn m4_不可达但此前在线判快排查() {
        assert_eq!(
            classify_outcome(false, false, true, true),
            CheckOutcome::OnlineButPortalUnreachable
        );
    }

    #[test]
    fn m4_不可达且此前离线判离线() {
        assert_eq!(classify_outcome(false, false, false, false), CheckOutcome::NotOnline);
        assert_eq!(classify_outcome(false, false, true, false), CheckOutcome::NotOnline);
    }

    // === M5：还原放行标记离开静默期当拍消费 ===

    #[test]
    fn m5_离开静默期当拍清除放行标记且不再放行() {
        let d = decide_silent_gate(false, CheckTrigger::Auto, false, flags(true, false));
        assert!(d.clear_restore_pass, "离开静默期必须清标记");
        assert!(!d.forced, "清除当拍不得再按放行处理");
    }

    /// 静默期内保留标记：放行持续到本轮静默期结束
    #[test]
    fn m5_静默期内保留放行标记() {
        let d = decide_silent_gate(true, CheckTrigger::Auto, false, flags(true, false));
        assert!(!d.clear_restore_pass);
        assert!(d.forced);
    }

    // === M3：退出优先级 ===

    #[test]
    fn m3_无ip优先于一切_等待网络恢复() {
        assert_eq!(
            campus_exit_decision(true, 99, true),
            CampusExitDecision::WaitNetworkRecovery
        );
        assert_eq!(
            campus_exit_decision(true, 99, false),
            CampusExitDecision::WaitNetworkRecovery
        );
    }

    #[test]
    fn m3_未达阈值先观察一拍() {
        assert_eq!(
            campus_exit_decision(false, CAMPUS_FAIL_EXIT_THRESHOLD - 1, false),
            CampusExitDecision::ObserveAnotherRound
        );
        assert_eq!(
            campus_exit_decision(false, 0, true),
            CampusExitDecision::ObserveAnotherRound,
            "不到阈值时不因 status_only 改变结论"
        );
    }

    #[test]
    fn m3_达阈值后status_only压过退出() {
        assert_eq!(
            campus_exit_decision(false, CAMPUS_FAIL_EXIT_THRESHOLD, true),
            CampusExitDecision::StatusOnlySkip
        );
    }

    #[test]
    fn m3_达阈值且非状态刷新才启动退出() {
        assert_eq!(
            campus_exit_decision(false, CAMPUS_FAIL_EXIT_THRESHOLD, false),
            CampusExitDecision::StartExit
        );
        assert_eq!(
            campus_exit_decision(false, CAMPUS_FAIL_EXIT_THRESHOLD + 3, false),
            CampusExitDecision::StartExit
        );
    }
}
