//! 动态检测间隔（2026-12-10 按第一性原理重设计）。
//!
//! 语义只有一条：**用户设置的间隔就是空转时的检测周期**。系统只在一种情况下偏离它——
//! 网络连续多拍健康（成功），把间隔逐步拉长以省电；一旦任何一次检测失败，立即回到
//! 用户设置值。失败意味着刚刚掉线，正是最需要尽快确认恢复的时刻，绝不能在失败时
//! 翻倍（旧实现「未登录从基础间隔起 ×2 退避」正是用户设置 60s、实际却跑 120s 的来源）。
//!
//! 三档行为的来源：
//! - 成功（在线且门户可达）：连续 [SUCCESS_BACKOFF_AFTER] 拍后开始拉长，封顶
//!   [BACKOFF_CAP_MS]；用户设置本身更大时以用户设置为准（不压缩）。
//! - 失败（未在线 / 已登录但门户不可达）：立即回到基础间隔，不累计、不翻倍。
//! - 跳过（静默期、退出中、抢锁失败等未产生有效结论）：沿用上一拍节奏，不计入成功
//!   拍数，也不复位。
//!
//! 轻量化（窗口关闭省电）对基础间隔的抬升由调用方在传入前完成
//! （见 app::lightweight::effective_background_interval_ms），本模块只做纯决策。
//!
//! 另：MAC 重置检测（门户不可达触发）只在每日 [PORTAL_RESET_START_MINUTES]
//! （08:30）之后启用——可登录时段之前门户拒绝属预期，不应累计触发换 MAC。

/// 连续成功多少拍之后才开始拉长间隔（留出抖动余量，避免刚恢复就退避）
pub const SUCCESS_BACKOFF_AFTER: u32 = 3;
/// 成功退避上限：5 分钟
pub const BACKOFF_CAP_MS: u64 = 300_000;
/// MAC 重置检测启用时间：每日 08:30 之后（8*60+30=510 分钟）
pub const PORTAL_RESET_START_MINUTES: u16 = 8 * 60 + 30;

/// 当前时间（当日分钟数）是否已进入 MAC 重置检测启用窗口
pub fn portal_reset_window_open(now_min: u16) -> bool {
    now_min >= PORTAL_RESET_START_MINUTES
}

/// 一轮巡检的结局分类，决定下一拍间隔
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    /// 未在线（含校园网检测未通过、门户可达但未登录等全部失败路径）
    NotOnline,
    /// 在线且门户可达：健康状态
    Online,
    /// 此前在线但本轮门户不可达：疑似「已登录但门户异常」
    OnlineButPortalUnreachable,
    /// 本轮未执行有效检测（退出中/抢锁失败/取适配器失败/出站切换态/静默期等早退）：
    /// 保持上一拍节奏，既不累计成功拍数也不复位
    Skipped,
}

/// 下一拍间隔的来源，供状态展示（面板要能告诉用户「实际在按哪个间隔跑、为什么」）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntervalReason {
    /// 用户设置值（含失败回到基准）
    Base,
    /// 连续成功后的省电拉长
    SuccessBackoff,
    /// 本拍无有效结论，沿用上一拍
    Skipped,
    /// 轻量化（窗口关闭省电）把失败档基础间隔抬到下限
    Lightweight,
}

impl IntervalReason {
    pub fn as_str(self) -> &'static str {
        match self {
            IntervalReason::Base => "base",
            IntervalReason::SuccessBackoff => "successBackoff",
            IntervalReason::Skipped => "skipped",
            IntervalReason::Lightweight => "lightweight",
        }
    }

    /// 紧凑存储码（跨线程状态用，避免 infra 层依赖 monitor 类型）
    pub fn code(self) -> u8 {
        match self {
            IntervalReason::Base => 0,
            IntervalReason::SuccessBackoff => 1,
            IntervalReason::Skipped => 2,
            IntervalReason::Lightweight => 3,
        }
    }

    pub fn from_code(code: u8) -> Self {
        match code {
            1 => IntervalReason::SuccessBackoff,
            2 => IntervalReason::Skipped,
            3 => IntervalReason::Lightweight,
            _ => IntervalReason::Base,
        }
    }
}

/// 检测间隔状态机：只跟踪连续成功拍数
#[derive(Debug, Default)]
pub struct DynamicInterval {
    success_streak: u32,
    /// 上一拍计算出的间隔与来源，Skipped 时沿用
    last: Option<(u64, IntervalReason)>,
    /// 上一拍使用的基准间隔：用户改设置（或轻量化进/出）后基准变化，
    /// 成功拍数必须随之清零，否则把用户调小的间隔又按旧倍数拉长
    last_base: Option<u64>,
}

impl DynamicInterval {
    /// 根据本轮结局与基础间隔，给出下一拍间隔（毫秒）与来源。
    pub fn next(&mut self, outcome: CheckOutcome, base_ms: u64) -> (u64, IntervalReason) {
        // 基准变化（改设置 / 轻量化切换）→ 重新从"刚稳定"开始计拍
        if self.last_base != Some(base_ms) {
            self.success_streak = 0;
            // 旧节奏（含按旧基准算出的间隔）整体作废：否则改设置后的第一拍若是
            // Skipped，会沿用旧基准的退避值（用户设 30s，实际仍按 240s 跑）
            self.last = None;
            self.last_base = Some(base_ms);
        }
        let result = match outcome {
            CheckOutcome::Online => {
                self.success_streak = self.success_streak.saturating_add(1);
                if self.success_streak > SUCCESS_BACKOFF_AFTER {
                    (
                        backoff_ms(base_ms, self.success_streak - SUCCESS_BACKOFF_AFTER),
                        IntervalReason::SuccessBackoff,
                    )
                } else {
                    (base_ms, IntervalReason::Base)
                }
            }
            // 失败立即回基准：不因连续失败而拉长
            CheckOutcome::NotOnline | CheckOutcome::OnlineButPortalUnreachable => {
                self.success_streak = 0;
                (base_ms, IntervalReason::Base)
            }
            CheckOutcome::Skipped => self
                .last
                .unwrap_or((base_ms, IntervalReason::Base)),
        };
        if outcome != CheckOutcome::Skipped {
            self.last = Some(result);
        }
        result
    }

    /// 连续成功拍数（供测试与排障）
    pub fn success_streak(&self) -> u32 {
        self.success_streak
    }
}

/// 成功退避：base × 2^steps，封顶 max(base, BACKOFF_CAP_MS)。
///
/// 用户设置的基础间隔本身大于封顶时以用户设置为准（不因「封顶」反而缩短）。
pub fn backoff_ms(base_ms: u64, steps: u32) -> u64 {
    let base = base_ms.max(10_000);
    let cap = BACKOFF_CAP_MS.max(base);
    let mut ms = base;
    for _ in 0..steps {
        if ms >= cap {
            break;
        }
        ms = ms.saturating_mul(2);
    }
    ms.min(cap).max(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 失败不翻倍_设置60s就按60s跑() {
        let mut d = DynamicInterval::default();
        for _ in 0..10 {
            assert_eq!(
                d.next(CheckOutcome::NotOnline, 60_000),
                (60_000, IntervalReason::Base),
                "连续失败必须保持用户设置值"
            );
        }
    }

    #[test]
    fn 成功三拍后才开始拉长且封顶5分钟() {
        let mut d = DynamicInterval::default();
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (120_000, IntervalReason::SuccessBackoff));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (240_000, IntervalReason::SuccessBackoff));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (300_000, IntervalReason::SuccessBackoff));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (300_000, IntervalReason::SuccessBackoff));
    }

    #[test]
    fn 一次失败立即回到用户设置值() {
        let mut d = DynamicInterval::default();
        for _ in 0..6 {
            d.next(CheckOutcome::Online, 60_000);
        }
        assert_eq!(d.success_streak(), 6);
        assert_eq!(d.next(CheckOutcome::NotOnline, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.success_streak(), 0, "失败必须清空成功拍数");
        // 恢复后重新从基础间隔爬坡
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
    }

    #[test]
    fn 门户不可达与未在线同属失败不拉长() {
        let mut d = DynamicInterval::default();
        for _ in 0..5 {
            d.next(CheckOutcome::Online, 60_000);
        }
        assert_eq!(
            d.next(CheckOutcome::OnlineButPortalUnreachable, 60_000),
            (60_000, IntervalReason::Base)
        );
    }

    #[test]
    fn 跳过沿用上一拍且不计入成功拍数() {
        let mut d = DynamicInterval::default();
        // 无历史时跳过按基准
        assert_eq!(d.next(CheckOutcome::Skipped, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
        // 跳过时原样沿用上一拍，且成功拍数既不计入也不清零
        assert_eq!(d.next(CheckOutcome::Skipped, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.success_streak(), 1);
        assert_eq!(d.next(CheckOutcome::Skipped, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.success_streak(), 1);
    }

    #[test]
    fn 用户改小间隔后不会按旧倍数继续拉长() {
        let mut d = DynamicInterval::default();
        // 以 300s 稳定 6 拍（已封顶 300s）
        for _ in 0..6 {
            let _ = d.next(CheckOutcome::Online, 300_000);
        }
        assert_eq!(d.success_streak(), 6);
        // 用户把设置改到 60s：必须立刻回到 60s，而不是按旧成功拍数×4
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
        assert_eq!(d.next(CheckOutcome::Online, 60_000), (60_000, IntervalReason::Base));
    }

    #[test]
    fn 退避中改基准后跳过不沿用旧间隔() {
        let mut d = DynamicInterval::default();
        for _ in 0..5 {
            let _ = d.next(CheckOutcome::Online, 60_000);
        }
        // 改基准后的第一拍是 Skipped（抢锁失败/取适配器失败等）：必须回落到新基准，
        // 不能沿用旧基准算出的 240s
        assert_eq!(
            d.next(CheckOutcome::Skipped, 30_000),
            (30_000, IntervalReason::Base)
        );
    }

    #[test]
    fn 用户基础间隔大于封顶时不被压缩() {
        assert_eq!(backoff_ms(600_000, 0), 600_000);
        assert_eq!(backoff_ms(600_000, 5), 600_000);
    }

    #[test]
    fn 退避下限10秒防误配() {
        assert_eq!(backoff_ms(1_000, 0), 10_000);
        assert_eq!(backoff_ms(0, 3), 80_000);
    }

    #[test]
    fn 来源码可往返() {
        for r in [
            IntervalReason::Base,
            IntervalReason::SuccessBackoff,
            IntervalReason::Skipped,
            IntervalReason::Lightweight,
        ] {
            assert_eq!(IntervalReason::from_code(r.code()), r);
        }
    }

    #[test]
    fn mac重置检测窗口8点30分整点开启() {
        assert!(!portal_reset_window_open(509)); // 08:29
        assert!(portal_reset_window_open(510)); // 08:30
        assert!(portal_reset_window_open(23 * 60 + 59));
        assert!(!portal_reset_window_open(0)); // 凌晨
    }
}
