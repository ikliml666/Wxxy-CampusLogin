use tauri::{AppHandle, Manager};
use std::sync::atomic::Ordering;
use std::time::Duration;
use crate::infra::state::{AppState, CommandResult};
use super::background_check::run_background_check;
use super::dynamic_interval::{CheckOutcome, IntervalReason};

fn interval_base_ms(outcome: CheckOutcome, base_ms: u64, lightweight: bool) -> u64 {
    if outcome == CheckOutcome::NotOnline {
        crate::app::lightweight::effective_background_interval_ms(base_ms, lightweight)
    } else {
        base_ms
    }
}

pub fn start_background_check_inner(app_handle: &AppHandle, state: &AppState) -> Result<CommandResult, String> {
    // 先落盘成功再启动任务：落盘失败时不得返回“已启动”而配置仍是关闭状态。
    if let Err(e) = crate::config::persist::mutate_config_and_save(app_handle, state, |cfg| {
        cfg.enable_background_check = true;
        if cfg.background_check_interval < 10000 {
            cfg.background_check_interval = 15000;
        }
        Ok(())
    }) {
        return Err(format!("保存后台检测配置失败: {e}"));
    }

    let app_h = app_handle.clone();
    state.task_manager.spawn("background_check", move |cancel_token| {
        async move {
            // 首启直接执行首次检测，不再忙等 is_checking 信号量；
            // 若上次检测仍在进行，run_background_check 内部 try_acquire 会安全跳过。
            if cancel_token.is_cancelled() {
                return;
            }

            // 动态检测间隔（dynamic_interval.rs）：用户设置就是基准，失败立即按基准重试
            // （不翻倍）；只有连续成功才逐步拉长省电。配置每轮重读，面板修改即时生效。
            let mut dyn_interval = super::dynamic_interval::DynamicInterval::default();
            let mut last_outcome = run_background_check(&app_h, cancel_token.clone()).await;

            loop {
                let (interval_ms, reason) = {
                    let s = app_h.state::<AppState>();
                    let cfg = s.config.load();
                    let base_ms = cfg.background_check_interval.max(10000);
                    let lightweight = crate::app::lightweight::is_lightweight_active();
                    // 轻量化下限 300s 只作用于失败档基础值：窗口关闭省电时不空转重试，
                    // 但在线健康拍仍按用户设置走（省电不应牺牲掉线发现能力）
                    let base_eff = interval_base_ms(last_outcome, base_ms, lightweight);
                    let lightweight_raised = base_eff != base_ms;
                    let (ms, reason) = dyn_interval.next(last_outcome, base_eff);
                    let reason = if lightweight_raised {
                        IntervalReason::Lightweight
                    } else {
                        reason
                    };
                    (ms, reason)
                };
                // 静默期（暂停时段）内把下一拍提前到静默期结束时刻：静默期内巡检整轮
                // 跳过，退避可能已拉到上限，不裁剪就要多等一个周期才补上状态刷新拍。
                let (interval_ms, reason) = {
                    let s = app_h.state::<AppState>();
                    let cfg = s.config.load();
                    let (now_weekday, now_min) = crate::infra::local_now_weekday_minutes();
                    match super::background_check::silent_remaining_ms(&cfg, now_weekday, now_min) {
                        // 静默期把下一拍提前到时段结束：实际节奏由时段决定，来源如实标注，
                        // 否则面板会出现「已自动延长 · 实际 1 秒」这种自相矛盾的组合
                        Some(remaining) => (
                            interval_ms.min(remaining.max(1_000)).max(1_000),
                            IntervalReason::Skipped,
                        ),
                        None => (interval_ms, reason),
                    }
                };
                // 状态对外如实暴露「实际在按哪个间隔跑、为什么」，面板据此显示，
                // 避免用户设置 60s、实际却被退避成 120s 却无从得知
                app_h.state::<AppState>()
                    .check
                    .set_background_interval(interval_ms, reason.code());
                crate::log_debug!(
                    "background",
                    "下一拍间隔 {}ms（来源 {}）",
                    interval_ms,
                    reason.as_str()
                );
                let mut interval_timer = tokio::time::interval(Duration::from_millis(interval_ms));
                interval_timer.tick().await;
                tokio::select! {
                    _ = interval_timer.tick() => {}
                    _ = cancel_token.cancelled() => {
                        crate::log_debug!("background", "后台检测收到取消信号，退出循环");
                        break;
                    }
                }
                let s = app_h.state::<AppState>();
                if !s.task_manager.is_running("background_check") || s.exit.is_quitting.load(Ordering::Acquire) {
                    break;
                }
                last_outcome = run_background_check(&app_h, cancel_token.clone()).await;
            }
        }
    })?;

    Ok(CommandResult::ok_msg("后台检测已启动"))
}

/// 审计 A9：一次性后台检测的统一发起入口——检测任务经 task_manager 注册运行
/// （"background_check_once"），取消令牌全程可达，退出/关机时可被统一取消。
/// 旧实现在三处调用点直接 `cancel_token("background_check").unwrap_or_else(新令牌)`
/// 再裸 spawn：周期任务未启动时拿到的是从未注册的孤儿令牌，任务不可取消。
///
/// 注册策略：task_manager.spawn 失败（同名一次性检测已在跑）时，复用其令牌
/// 再裸 spawn 一轮——is_checking 信号量由 run_background_check 内部 try_acquire
/// 兜底，并发轮次安全跳过。
pub fn spawn_background_check_once(app_handle: &AppHandle) {
    spawn_background_check_once_with(app_handle, super::background_check::CheckTrigger::Auto);
}

/// 带触发来源的一次性巡检：手动触发用 Manual（静默期照常刷新状态但不登录）。
pub fn spawn_background_check_once_with(
    app_handle: &AppHandle,
    trigger: super::background_check::CheckTrigger,
) {
    let app_h = app_handle.clone();
    let spawned = app_handle.state::<AppState>().task_manager.spawn(
        "background_check_once",
        move |cancel_token| async move {
            super::background_check::run_background_check_with(&app_h, cancel_token.clone(), trigger)
                .await;
        },
    );
    if let Err(e) = spawned {
        // 已有一次性检测在跑：复用其注册令牌补跑一轮（注册态可达，可被统一取消）
        let s = app_handle.state::<AppState>();
        if let Some(token) = s.task_manager.cancel_token("background_check_once") {
            let app_h2 = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                super::background_check::run_background_check_with(&app_h2, token, trigger).await;
            });
        } else {
            crate::log_warn!("background", "一次性后台检测注册失败且令牌缺失: {}", e);
        }
    }
}

/// 夜间出站还原后「立即补检」的等待参数。
///
/// 还原刚把校园网卡从设备级禁用（PnP problem 22）里启用，Windows 还要几秒
/// 到几十秒才拿到 DHCP 地址。此刻立刻巡检必然读到「配置的适配器均无 IP」
/// 而空转，随后又要等一整个巡检周期才重试——轻量化下该周期下限 300s
/// （app/lightweight::effective_background_interval_ms），用户实测表现就是
/// 「到点不自动登录，只能手动点」。
///
/// 2026-10-22 实证：08:11:20 夜间出站还原完成（校园网卡此后才重新启用），
/// 至 08:12:17 用户手动登录之间没有任何 [background]/[auto_login]/[login]
/// 日志；轻量化下限 300s 意味着下一拍巡检最早落在 08:16。还原动作本身不带
/// 「还原后立即评估」的钩子，只能等周期巡检，这是缺口所在。
const POST_RESTORE_IP_WAIT_MAX_MS: u64 = 45_000;
/// IP 就绪轮询粒度：还原启用网卡后 DHCP 就绪时刻在数秒内浮动（2026-11-09 实测
/// 第 3 拍才读到 IP、等待 9000ms）。3s 粒度会让补检在最坏情况下白白晚 2s，
/// 1s 粒度把这段发现延迟压到 1s 内，代价是这段时间多枚举几次适配器。
const POST_RESTORE_IP_POLL_MS: u64 = 1_000;

/// 补检等待是否还应继续（纯函数，便于单测边界）。
///
/// 已等待时长严格小于上限才继续轮询；达到上限即收尾——不再多睡一轮，
/// 避免超时后仍空等一个轮询间隔才发起巡检。
fn post_restore_wait_should_continue(waited_ms: u64, max_ms: u64) -> bool {
    waited_ms < max_ms
}

/// 主/副适配器是否至少有一张已拿到 IP（还原是否已「网络就绪」）。
///
/// 用 force 版本枚举：cached 带 TTL 缓存，网卡刚启用时会返回启用前的旧快照
/// （无 IP），轮询因此永远等不到就绪。
fn post_restore_adapters_have_ip(app_handle: &AppHandle) -> bool {
    let s = app_handle.state::<AppState>();
    let config = s.config.load_full();
    let adapters = match crate::network::get_adapters_force() {
        Ok(a) if !a.is_empty() => a,
        _ => return false,
    };
    let (adapter1_name, adapter2_name) = crate::network::resolve_adapter_names(&adapters, &config);
    let (a1, a2) = crate::network::find_dual_adapters(&adapters, &config, &adapter1_name, &adapter2_name);
    a1.is_some() || a2.is_some()
}

/// 夜间出站还原成功后的补检入口：等适配器 IP 就绪（最长
/// POST_RESTORE_IP_WAIT_MAX_MS）后发起一次一次性后台巡检，让自动登录
/// 在还原后第一时间评估，而不是被巡检周期拖到几分钟后。
///
/// 阻塞枚举送阻塞线程池（get_adapters_force 是同步网络枚举）；巡检本身走
/// spawn_background_check_once（task_manager 注册、可被统一取消），
/// 与周期巡检的并发由 run_background_check 内部的 is_checking 信号量兜住。
///
/// 未读到 IP 也照发巡检：让巡检自己给出「配置的适配器均无 IP」的结论并走
/// 周期重试，比静默不发更好排障（本次故障就缺这条线索）。
pub fn spawn_background_check_after_outbound_restore(app_handle: &AppHandle) {
    let app_h = app_handle.clone();
    let probe_h = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        let waited = tauri::async_runtime::spawn_blocking(move || {
            let mut waited_ms: u64 = 0;
            while post_restore_wait_should_continue(waited_ms, POST_RESTORE_IP_WAIT_MAX_MS)
                && !post_restore_adapters_have_ip(&probe_h)
            {
                std::thread::sleep(Duration::from_millis(POST_RESTORE_IP_POLL_MS));
                waited_ms = waited_ms.saturating_add(POST_RESTORE_IP_POLL_MS);
            }
            waited_ms
        })
        .await
        // join 失败（阻塞线程池异常）按「等满上限」处理：宁可记一条 warn 让排障
        // 有据可查，也不要谎报「IP 已就绪（等待 0ms）」掩盖探测根本没跑过。
        .unwrap_or(POST_RESTORE_IP_WAIT_MAX_MS);

        if waited >= POST_RESTORE_IP_WAIT_MAX_MS {
            crate::log_debug!(
                "background",
                "夜间出站还原后补检: 等待 {}ms 仍未读到适配器 IP，仍发起巡检（下一巡检周期会继续重试）",
                waited
            );
        } else {
            crate::log_info!(
                "background",
                "夜间出站还原后补检: 适配器 IP 已就绪（等待 {}ms），发起巡检",
                waited
            );
        }
        spawn_background_check_once(&app_h);
    });
}

#[cfg(test)]
mod tests {
    use super::{interval_base_ms, post_restore_wait_should_continue, CheckOutcome};

    #[test]
    fn 轻量化只抬未在线的基准_在线与门户不可达仍按用户设置() {
        assert_eq!(interval_base_ms(CheckOutcome::NotOnline, 60_000, true), 300_000);
        assert_eq!(interval_base_ms(CheckOutcome::Online, 60_000, true), 60_000);
        assert_eq!(interval_base_ms(CheckOutcome::OnlineButPortalUnreachable, 60_000, true), 60_000);
        assert_eq!(interval_base_ms(CheckOutcome::Skipped, 60_000, true), 60_000);
    }

    /// 等待上限语义：达到上限即收尾，不多睡一轮空等
    #[test]
    fn post_restore_wait_stops_at_cap() {
        assert!(post_restore_wait_should_continue(0, 45_000));
        assert!(post_restore_wait_should_continue(42_000, 45_000));
        assert!(!post_restore_wait_should_continue(45_000, 45_000));
        assert!(!post_restore_wait_should_continue(90_000, 45_000));
    }

    /// 上限为 0 表示不等待：首轮就不进循环，直接发起巡检
    #[test]
    fn post_restore_wait_zero_budget_never_waits() {
        assert!(!post_restore_wait_should_continue(0, 0));
    }
}
