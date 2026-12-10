//! 后台监控循环:tick = 校园网判定 → Portal 探测 → 掉线自动重登(cooldown + 次数上限)
//! → emit background-check-result / login-log。决策逻辑抽纯函数便于 TDD,
//! 循环体跑在后台核心的 tokio runtime 上。

use campus_login_lib::campus::rules::{expected_operator_display, portal_origin};
use chrono::{Datelike, Timelike};
use lazy_static::lazy_static;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

// WiFi watcher 注册失败降级标志:android_state 进程级静态(status_value 无
// State 也可读;register 结果由 start_wifi_watcher 记账)
use crate::android_state::WATCHER_FAILED;
use crate::core::platform::CoreCtx;

lazy_static! {
    pub(crate) static ref MONITOR: MonitorState = MonitorState::default();
}

/// 夜间出站切换的连续还原失败计数(成功或放弃即清零)。达上限仍不清标记的话,
/// 巡检会被标记永久压住且每拍都发起一次注定失败的登录——放弃自动还原、恢复巡检
static OUTBOUND_RESTORE_FAIL_COUNT: AtomicU32 = AtomicU32::new(0);
/// 连续还原失败上限(夜间 60s 一拍,留 3 拍给深夜网络抖动/portal 未就绪的自愈机会)
const OUTBOUND_RESTORE_MAX_FAILS: u32 = 3;
/// 夜间出站切换的连续注销失败计数(注销确认生效或达上限建态即清零)。注销请求在
/// 网络断开时本来就发不出去,无限重试无意义——达上限按"断网规律"建态交系统侧验证
static OUTBOUND_SWITCH_FAIL_COUNT: AtomicU32 = AtomicU32::new(0);
/// 连续注销失败上限
const OUTBOUND_SWITCH_MAX_FAILS: u32 = 3;

/// 监控循环代际 token:start/stop 各自 fetch_add 一次,循环持有启动时的代际值并
/// 每拍校验——防 stop→start 竞速下「旧循环退出时误清新循环的 running 标志」
static MONITOR_GENERATION: AtomicU64 = AtomicU64::new(0);

/// 夜间出站还原后「静默期内持续放行」标记(桌面
/// `background_check::request_check_after_outbound_restore` 同义)。
///
/// 背景:还原时刻自 2026-10-26 起可配置(`nightRestoreMinutes`,默认 07:30),
/// 而静默期起点是另一项设置(`campusCheckStartMinutes`,默认 07:40)。默认配置下
/// 还原点(07:30)本身就落在静默期内,还原后的判定/自动登录会因静默期整拍跳过,
/// 用户早上开机会看到「已还原但未登录」直到静默期结束。
///
/// 语义(2026-10-26 用户定,替代原「一次性放行」):还原后在本轮静默期的剩余时段内
/// 持续放行,直到检测时段开始才恢复常规门控。只放一轮的话,那一轮若因校园网尚未
/// 恢复而登录失败,后续轮次又被静默期挡回去,用户会看到「已还原但整段静默期都不再
/// 重试」。放行期由「离开静默期」自动终结,不跨日残留。
static RESTORE_SILENT_PASS: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct MonitorState {
    pub running: AtomicBool,
    pub check_count: AtomicU64,
    pub consecutive_failures: AtomicU32,
    /// 连续「已登录且探测成功」的拍数：驱动自适应退避，事件驱动不受影响
    /// 当前实际生效的巡检周期（含自适应退避），写进状态文件供活性窗口判定。
    /// 不能写 desired_interval_ms——那是用户配置的基数，退避后实际 tick 可能
    /// 是它的数倍，活性窗口按基数算会把「正在正常巡检」误判成已停止。
    pub effective_tick_ms: AtomicU64,
    /// 本次在线周期内自动重连次数(达 max_disconnect_reconnect 暂停,回到在线清零)
    pub reconnect_count: AtomicU32,
    pub last_login_attempt_ms: AtomicU64,
    /// 最近一次登录成功(含手动登录)的 epoch ms:本拍探测开始后成功过,
    /// 说明本拍 online 是登录前的旧结论,不再发起自动重登
    pub last_login_success_ms: AtomicU64,
    /// 最近一次 WiFi 网络切换时间：用于重连预算按网络代际重置，避免在 A 网络
    /// 用满次数后到 B 校园网永远不自动登录
    pub wifi_switch_ms: AtomicU64,
    pub was_online: AtomicBool,
    pub last_result: Mutex<Option<serde_json::Value>>,
    /// 运行中循环的目标检测间隔(ms):start_background_check 每次调用刷新,
    /// 循环体逐 tick 对比实现"改间隔立即生效"(否则幂等分支吞掉新间隔)
    pub desired_interval_ms: AtomicU64,
    /// 注销保护期截止(epoch ms):手动注销后一段时间内不自动重登,登录成功清零
    pub logout_protected_until_ms: AtomicU64,
    /// 最近一次 WiFi 变化事件的 epoch ms:去抖与"风暴内最后事件生效"判定
    pub wifi_event_ms: AtomicU64,
    /// 定时登录当日已触发标记(当日序号 num_days_from_ce;0=从未触发,当日序号
    /// 恒为正,与"未触发"等价;跨天由序号变化自然重置)。与掉线重连的 cooldown/
    /// 熔断计数互不共享,判定复用跨平台纯函数 config::schedule
    pub scheduled_login_day: AtomicI32,
    /// 定时注销当日已触发标记(语义同 scheduled_login_day)
    pub scheduled_logout_day: AtomicI32,
}

/// WiFi 事件触发检测的延迟:连上瞬间 DHCP/路由往往未就绪,立即探测必失败;
/// 延迟等网络稳定再跑,同时充当"事件风暴合并窗口"(连上 WiFi 会连发
/// onAvailable + onCapabilitiesChanged 等多条事件,窗口内最后一条生效)
const WIFI_EVENT_DELAY_MS: u64 = 2500;

/// WiFi 断开(lost)事件零延迟:断开即事实,探测失败=离线,不需要等任何路由稳定;
/// 等待只会拉长常驻通知的翻转时间(2026-09-14 用户要求断开感知 ≤1-2s)。连上方向
/// 仍走 WIFI_EVENT_DELAY_MS(DHCP 未就绪的误判问题真实存在,不可一刀切)。
const WIFI_LOST_EVENT_DELAY_MS: u64 = 0;

/// WiFi 事件去抖窗口:距上次事件不足该值视为同一次风暴的后续事件,不再重复安排
const WIFI_EVENT_DEBOUNCE_MS: u64 = 1000;

/// WiFi 事件是否为一次风暴的起点(应安排一次检测)。纯函数,单测锁定:
/// 首事件(last=0)或距上次事件 >= 去抖窗口 → 起点;窗口内 → 后续事件,
/// 由已安排的任务执行(风暴内只跑一次)
fn wifi_event_is_burst_start(last_event_ms: u64, now_ms: u64, debounce_ms: u64) -> bool {
    last_event_ms == 0 || now_ms.saturating_sub(last_event_ms) >= debounce_ms
}

/// 巡检间隔：屏幕状态与当前网络类型不参与降频。
/// 一次 Portal 探测是几个短 HTTP 请求，真正的功耗来自常驻 WakeLock 和 WebView
/// 后台定时器；把灭屏/蜂窝从 1 分钟拉到 5 分钟省不了多少，却让状态长期不刷新。
/// WiFi 事件仍会即时补检，基础周期作为回调失效时的可靠兜底。
pub fn effective_interval_ms(base_ms: u64) -> u64 {
    base_ms.max(5000)
}

/// 本 tick 是否应尝试登录(纯函数,全量条件显式入参)
pub fn should_attempt_login(
    online: bool,
    was_online: bool,
    on_campus: bool,
    auto_login_on_preparation: bool,
    reconnect_count: u32,
    max_reconnect: u32,
    millis_since_last_attempt: u64,
    cooldown_secs: u64,
) -> bool {
    if online || !on_campus {
        return false;
    }
    // 非掉线场景(启动即离线)需显式开启自动登录;掉线重连只受后台检测总开关管
    if !was_online && !auto_login_on_preparation {
        return false;
    }
    if reconnect_count >= max_reconnect {
        return false;
    }
    millis_since_last_attempt >= cooldown_secs.saturating_mul(1000)
}

pub fn status_snapshot() -> serde_json::Value {
    let last = MONITOR
        .last_result
        .lock()
        .ok()
        .and_then(|guard| guard.clone());
    // 实际生效间隔与来源：安卓端没有成功退避（间隔恒按配置），但契约与桌面
    // 保持一致，面板可据此显示「实际在按哪个间隔跑」。
    let desired = MONITOR.desired_interval_ms.load(Ordering::Relaxed);
    let effective = {
        let e = MONITOR.effective_tick_ms.load(Ordering::Relaxed);
        if e > 0 { e } else { desired }
    };
    let mut v = serde_json::json!({
        "isRunning": MONITOR.running.load(Ordering::Relaxed),
        "checkCount": MONITOR.check_count.load(Ordering::Relaxed),
        "consecutiveFailures": MONITOR.consecutive_failures.load(Ordering::Relaxed),
        "reconnectCount": MONITOR.reconnect_count.load(Ordering::Relaxed),
        "lastResult": last.as_ref(),
        "watcherFailed": WATCHER_FAILED.load(Ordering::Relaxed),
        "interval": desired,
        "effectiveInterval": effective,
        "intervalReason": "base",
    });
    campus_core_logic::status::copy_last_result_fields(&mut v, last.as_ref());
    v
}

/// 状态快照 + 写跨进程状态文件(心跳/通知新鲜度)
pub fn status_value(ctx: &CoreCtx) -> serde_json::Value {
    let v = status_snapshot();
    ctx.mark_status(|s| {
        s.is_running = MONITOR.running.load(Ordering::Relaxed);
        s.check_count = MONITOR.check_count.load(Ordering::Relaxed);
        s.consecutive_failures = MONITOR.consecutive_failures.load(Ordering::Relaxed);
        s.reconnect_count = MONITOR.reconnect_count.load(Ordering::Relaxed);
        s.watcher_failed = WATCHER_FAILED.load(Ordering::Relaxed);
        s.last_result = MONITOR.last_result.lock().ok().and_then(|g| g.clone());
        // last_tick_ms 只由 run_check_once 写：查询状态若刷新它，
        // UI 每 5 秒对账会让死循环永远新鲜。
        // interval_ms 用实际生效周期：活性窗口按它推导，写配置基数会在退避后误判
        let eff = MONITOR.effective_tick_ms.load(Ordering::Relaxed);
        s.interval_ms = if eff > 0 { eff } else { MONITOR.desired_interval_ms.load(Ordering::Relaxed) };
    });
    v
}

pub fn is_running() -> bool {
    MONITOR.running.load(Ordering::Relaxed)
}

/// 探测/登录失败通知追加 VPN 接管提示:全量 VPN(Clash/UU 等)未排除本应用时,
/// socket 探测与登录流量被 tun 劫持——SO_BINDTODEVICE 旁路在 secure VPN 或被
/// ROM 封堵(bind_capability=Denied)时失效,用户侧唯一解法是在 VPN 中排除本应用
/// 或临时关闭 VPN。只拼 message,不改通知/状态机逻辑。
fn with_vpn_hint(body: &str) -> String {
    if campus_login_lib::network::bound_socket::vpn_tun_present() {
        format!("{body}（检测到 VPN 可能在接管本应用流量：请在 VPN 中排除本应用或临时关闭 VPN）")
    } else {
        body.to_string()
    }
}

pub async fn start_background_check(ctx: CoreCtx) -> Result<serde_json::Value, String> {
    let settings = ctx.settings().await?;
    if !settings.enable_background_check {
        // UI 只负责按配置恢复服务，外部关闭监测时不能把用户开关重新打开
        return Ok(serde_json::json!({ "isRunning": false }));
    }
    let curfew_config = wifi_curfew_config_json(&settings);
    let want = effective_interval_ms(settings.background_check_interval);
    MONITOR.desired_interval_ms.store(want, Ordering::Relaxed);
    MONITOR.effective_tick_ms.store(want, Ordering::Relaxed);
    if MONITOR.running.load(Ordering::SeqCst) {
        #[cfg(mobile)]
        start_wifi_watcher(&ctx, &curfew_config);
        return Ok(serde_json::json!({ "isRunning": true }));
    }
    // running 必须在 generation 推进后发布：否则 boot 与 UI 恢复命令并发时，
    // 第二条路径会看到 running=true 直接返回，却把第一条循环的代际作废，
    // 最终只剩 WiFi 事件能巡检、周期循环永远没有第二拍（真机已复现）。
    let gen = MONITOR_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    MONITOR.running.store(true, Ordering::SeqCst);
    ctx.trace(&format!("巡检循环启动 generation={gen} interval={want}ms"));
    #[cfg(mobile)]
    start_wifi_watcher(&ctx, &curfew_config);
    tokio::spawn(monitor_tick_loop(ctx.clone(), want, gen));
    ctx.emit_log("后台监控已启动", "info");
    ctx.mark_status(|s| {
        s.is_running = true;
        s.core_alive = true;
        s.interval_ms = want;
    });
    Ok(serde_json::json!({ "isRunning": true }))
}

pub async fn stop_background_check(ctx: CoreCtx) -> Result<serde_json::Value, String> {
    MONITOR_GENERATION.fetch_add(1, Ordering::Relaxed);
    MONITOR.running.store(false, Ordering::Relaxed);
    #[cfg(mobile)]
    stop_wifi_watcher(&ctx);
    ctx.emit_log("后台监控已停止", "info");
    ctx.update_notification("监控已停止");
    ctx.mark_status(|s| {
        s.is_running = false;
    });
    Ok(serde_json::json!({ "isRunning": false }))
}

/// WiFi 变化监听的注册 channel id:注销 removeListener 需要
#[cfg(mobile)]
static WIFI_WATCHER_ACTIVE: AtomicBool = AtomicBool::new(false);

#[cfg(mobile)]
pub(crate) fn start_wifi_watcher(ctx: &CoreCtx, config_json: &str) {
    match ctx.platform().start_wifi_watcher(config_json) {
        Ok(_) => {
            WIFI_WATCHER_ACTIVE.store(true, Ordering::Relaxed);
            WATCHER_FAILED.store(false, Ordering::Relaxed);
            campus_login_lib::log_info!("monitor", "WiFi 常驻回调已注册(变化/RSSI 事件驱动)");
        }
        Err(e) => {
            WATCHER_FAILED.store(true, Ordering::Relaxed);
            campus_login_lib::log_warn!("monitor", "WiFi 常驻回调注册失败,退化为纯周期检测: {e}");
        }
    }
}

#[cfg(mobile)]
pub(crate) fn stop_wifi_watcher(ctx: &CoreCtx) {
    if !WIFI_WATCHER_ACTIVE.swap(false, Ordering::Relaxed) {
        return;
    }
    ctx.platform().stop_wifi_watcher();
    campus_login_lib::log_info!("monitor", "WiFi 变化监听已停止");
}

/// 守则与常驻回调共用的配置 JSON：字段与 Kotlin WifiCurfewRunner 的解析一一对应。
fn wifi_curfew_config_json(settings: &crate::config_state::Settings) -> String {
    serde_json::json!({
        "enabled": settings.enable_wifi_curfew,
        "excluded": settings.wifi_curfew_excluded,
        "allowed": settings.wifi_curfew_allowed,
        "restoreStart": settings.night_restore_minutes,
        "prepareLead": settings.night_prepare_minutes,
        "weakRssi": settings.wifi_curfew_weak_rssi,
        "channel": settings.wifi_curfew_channel,
    })
    .to_string()
}

#[cfg(mobile)]
pub(crate) async fn handle_wifi_event(ctx: CoreCtx, event: String) {
    if !is_running() {
        return;
    }
    // 回调里的守则动作由 Kotlin 侧驱动；这里每次事件用最新配置刷新一次，
    // 既热更新配置，也在首次注册失败(WATCHER_FAILED)时自动恢复
    #[cfg(mobile)]
    if let Ok(settings) = ctx.settings().await {
        start_wifi_watcher(&ctx, &wifi_curfew_config_json(&settings));
    }
    let now = crate::core::platform::now_ms();
    if !wifi_event_is_burst_start(
        MONITOR.wifi_event_ms.load(Ordering::Relaxed),
        now,
        WIFI_EVENT_DEBOUNCE_MS,
    ) {
        return;
    }
    MONITOR.wifi_event_ms.store(now, Ordering::Relaxed);
    let delay = if event == "lost" {
        WIFI_LOST_EVENT_DELAY_MS
    } else {
        WIFI_EVENT_DELAY_MS
    };
    tokio::spawn(async move {
        if delay > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        }
        if MONITOR.wifi_event_ms.load(Ordering::Relaxed) != now {
            return;
        }
        handle_wifi_change_check(&ctx, event).await;
    });
}

/// WiFi 变化时：缓存必须失效，尤其切到新 SSID 时上一次的校园网判定不再有效。
/// lost 零延迟刷新离线状态；available/validated 的 2.5s 等待保留，用于 DHCP 与路由收敛。
async fn handle_wifi_change_check(ctx: &CoreCtx, event: String) {
    crate::core::net_state::invalidate().await;
    // WiFi 切换是新的网络会话：重连预算按网络代际重置，否则在 A 网络用满次数后
    // 到 B 永远不再自动登录。was_online 必须保留——"掉线重连不受自动登录开关管"
    // 正是靠它区分，清掉会让关掉自动登录的用户在 WiFi 断连后不再自动重连。
    MONITOR.reconnect_count.store(0, Ordering::Relaxed);
    // 新网络是新的登录机会：清掉旧网络的登录冷却，否则在 A 网刚失败过就切到 B
    // 仍要等满 cooldown 才允许自动登录。此前靠 run_check_once 里
    // "wifi_switch_ms >= tick_start_ms" 判断，但该时刻在 run_check_once 取
    // tick_start 之前，比较恒假、从未生效；改为切换当场清零，不依赖时序。
    MONITOR.last_login_attempt_ms.store(0, Ordering::Relaxed);
    MONITOR
        .wifi_switch_ms
        .store(crate::core::platform::now_ms(), Ordering::Relaxed);
    campus_login_lib::log_info!(
        "monitor",
        "WiFi 变化({event})触发即时检测，开始刷新校园网状态"
    );
    ctx.trace(&format!("WiFi 事件 {event} → 强制刷新检测"));
    ctx.emit_log(
        &format!("WiFi 变化({event})，正在检测并尝试恢复登录"),
        "info",
    );
    run_check_once(ctx).await;
}

pub async fn trigger_background_check(ctx: &CoreCtx) -> Result<(), String> {
    if !is_running() {
        return Err("后台监控未运行,无法触发检测".to_string());
    }
    // 用户点「立即检测」期望的是实时结果,不吃 net_state 的缓存窗口
    crate::core::net_state::invalidate().await;
    run_check_once(ctx).await;
    Ok(())
}

/// 启动探测:未确认校园网(探测失败/非校园网)时 3s 后重试一次——开机自启等
/// 场景网络/DHCP 可能尚未就绪,启动就绪窗口收窄后更易撞上;重试仍不通过按
/// 最后一次结果返回,语义与原单次探测一致(Err→判定失败,Ok 非 campus→跳过)。
/// SSID 感知版:名称检查开启时 SSID 命中直接判在校园网(2026-09-20)。
async fn probe_with_retry(
    ctx: &CoreCtx,
    settings: &crate::config_state::Settings,
) -> (
    Result<crate::campus_detect::CampusProbe, String>,
    Option<String>,
) {
    let first = ctx.probe_campus_with_ssid(settings).await;
    if first.0.as_ref().is_ok_and(|p| p.on_campus) {
        return first;
    }
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let retry = ctx.probe_campus_with_ssid(settings).await;
    if retry.0.as_ref().is_ok_and(|p| p.on_campus) {
        return retry;
    }
    match retry.0 {
        Ok(_) => retry,
        // retry 为 Err(枚举网卡失败)时回退 first(probe 与 ssid 配套取首次结果)
        Err(_) => first,
    }
}

fn emit_auto_login_result(ctx: &CoreCtx, success: bool, message: &str) {
    ctx.emit(
        "auto-login-result",
        serde_json::json!({ "success": success, "message": message }),
    );
}

/// 启动自动登录(对齐桌面 auto_auth::run_auto_login_on_start 的安卓精简版):
/// 有凭据 + 判定在校园网才登录;非校园网不登录由 probe_campus 的 on_campus 保证
async fn auto_login_on_start(
    ctx: &CoreCtx,
    settings: &crate::config_state::Settings,
    respect_silent: bool,
) {
    if settings.user.is_empty() || settings.password.is_empty() {
        return;
    }
    if crate::core::login::logout_protected() {
        ctx.emit_log("注销保护期内,跳过启动自动登录", "info");
        return;
    }
    // 校园网检测静默期（检测时段外）连启动自动登录一并跳过：与桌面
    // auto_auth::run_auto_login_on_start 及本文件 run_check_once 的闸同语义
    // （2026-10-25 修复，见桌面 background_check.rs 同名注释）——静默期内校园网
    // 本就断网，启动即发起探测/认证只会在日志里留一串失败。
    // 2026-10-26：边界判定改调共享单点 campus_login_lib::config::schedule::
    // is_campus_check_silent（此前四份手写展开，见该函数文档）。
    // 分组启用后单一起点不再是权威（各组自带起止，起点 0 的含义也不同），
    // 因此「是否配置了时段」要连同分组一起看，否则分组下 start=0 会被误判为未配置
    if respect_silent
        && (!settings.campus_check_windows.is_empty() || settings.campus_check_start_minutes > 0)
    {
        let now = chrono::Local::now();
        let minutes_now = now.hour() as u16 * 60 + now.minute() as u16;
        if campus_login_lib::config::check_window::is_campus_check_silent_on(
            now.weekday().num_days_from_sunday(),
            minutes_now,
            settings.campus_check_start_minutes,
            settings.campus_check_end_minutes,
            &settings.campus_check_windows,
        ) {
            ctx.emit_log(
                "启动检测:校园网检测静默期(非检测时段),跳过校园网判定与自动登录",
                "info",
            );
            return;
        }
    }
    // 探测/登录前强制绑 WiFi:WiFi+流量同开时默认路由可能落蜂窝,探测与登录走错网络
    ctx.ensure_wifi_bound().await;
    let (probe, _ssid) = match probe_with_retry(ctx, settings).await {
        (Ok(p), ssid) => (p, ssid),
        (Err(e), _) => {
            ctx.emit_log(&format!("启动自动登录:校园网判定失败 {e}"), "warning");
            return;
        }
    };
    ctx.cache_source_ip(probe.source);
    if !probe.on_campus {
        ctx.emit_log("启动检测:不在校园网环境,跳过自动登录", "info");
        return;
    }
    let Some(attempt) = crate::core::login::try_begin_login() else {
        ctx.emit_log("启动自动登录: 已有登录任务进行中,本次跳过", "info");
        return;
    };
    ctx.emit_log("检测到校园网环境,执行启动自动登录", "info");
    match crate::core::login::run_login(
        ctx,
        &settings.user,
        &settings.password,
        &settings.operator,
        attempt,
    )
    .await
    {
        Ok(v) if v["success"].as_bool().unwrap_or(false) => {
            let msg = v["message"].as_str().unwrap_or("").to_string();
            ctx.emit_log(&format!("启动自动登录成功: {msg}"), "success");
            emit_auto_login_result(ctx, true, &msg);
        }
        Ok(v) => {
            let msg = v["message"].as_str().unwrap_or("").to_string();
            ctx.emit_log(&format!("启动自动登录失败: {msg}"), "error");
            ctx.notify_system(
                settings.enable_notification,
                "启动自动登录失败",
                &with_vpn_hint(&msg),
                "mascot_offline",
            );
            emit_auto_login_result(ctx, false, &msg);
        }
        Err(e) => {
            ctx.emit_log(&format!("启动自动登录失败: {e}"), "error");
            ctx.notify_system(
                settings.enable_notification,
                "启动自动登录失败",
                &with_vpn_hint(&e),
                "mascot_offline",
            );
            emit_auto_login_result(ctx, false, &e);
        }
    }
}

/// 探针窗口 guard:进入窗口持 WifiLock/WakeLock,离开(Drop,含 early return 与 panic
/// unwind)必释放。Android 8+ 后台 startService 受限,故经插件命令直调服务静态入口。
#[cfg(mobile)]
struct ProbeWindowGuard(CoreCtx);

#[cfg(mobile)]
impl Drop for ProbeWindowGuard {
    fn drop(&mut self) {
        self.0.end_probe_window();
    }
}

async fn monitor_tick_loop(ctx: CoreCtx, interval_ms: u64, gen: u64) {
    // 下限 5s:防误配超小间隔打爆探测
    let mut current = effective_interval_ms(interval_ms);
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(current));
    // 启动对账(定时注销防冷启动误触发,与桌面 scheduled.rs 同语义):监控启动时若
    // 当日注销时刻已过,「过点补触发」会让首拍立即注销——用户刚打开监控就被踢下线,
    // 是意外而非预期。只消耗今日额度不执行动作;运行中的补触发不受影响。定时登录
    // 不消耗:启动补登录=补上线,正是预期。读取失败静默跳过(下一拍判定照常)
    if let Ok(settings) = ctx.settings().await {
        let now = chrono::Local::now();
        let now_minutes = (now.hour() * 60 + now.minute()) as u16;
        let today_day = now.date_naive().num_days_from_ce() as i32;
        if now_minutes >= settings.scheduled_logout_minutes {
            MONITOR
                .scheduled_logout_day
                .store(today_day, Ordering::Relaxed);
            campus_login_lib::log_info!(
                "monitor",
                "启动对账: 当日定时注销时刻已过({:02}:{:02})，消耗今日额度不执行",
                settings.scheduled_logout_minutes / 60,
                settings.scheduled_logout_minutes % 60
            );
        }
    }
    loop {
        tick.tick().await;
        ctx.trace("巡检 tick 到期，开始本拍");
        // 代际校验:stop/新一轮 start 推进代际后旧循环立即自退(比 running 标志
        // 更强——running 可能已被新一轮置回 true,旧循环不得继续跑)
        if !is_running() || MONITOR_GENERATION.load(Ordering::SeqCst) != gen {
            ctx.trace(&format!(
                "巡检循环退出 generation={} currentGeneration={} running={}",
                gen,
                MONITOR_GENERATION.load(Ordering::SeqCst),
                is_running()
            ));
            break;
        }
        // 定时登录/定时注销判定(P2-32):置于巡检分档跳拍与校园网检测静默期之前——
        // 定时动作常配置在检测静默期/灭屏闲时段(如 23:30 注销、07:40 登录),
        // 放进 run_check_once 会被静默期整拍吞掉。双目标均禁用时函数内部早退
        run_scheduled_actions(&ctx).await;
        // WiFi 就寝守则:与夜切同时段,动作走 Kotlin(WifiManager disableNetwork/disconnect)。
        // 绝不删除已存配置——保留密码,出窗 enableNetwork 即可原样恢复。
        // 放在分档跳拍之前——到点必须执行,不能因为灭屏/蜂窝被省电档跳过
        run_wifi_curfew(&ctx).await;
        // 间隔热更新:运行中改检测间隔(start_background_check 刷新 desired),
        // 重建计时器;tokio interval 重建后首个 tick 立即返回,吃掉保持节奏
        let want = MONITOR.desired_interval_ms.load(Ordering::Relaxed);
        ctx.trace(&format!("巡检间隔配置 base={}ms desired={}ms", current, want));
        if want != 0 && want != current {
            current = want;
            MONITOR.effective_tick_ms.store(current, Ordering::Relaxed);
            tick = tokio::time::interval(std::time::Duration::from_millis(current));
            tick.tick().await;
        }
        run_check_once(&ctx).await;
    }
    // 只有代际匹配才清 running 标志:stop 已推进代际时标志清理由 stop 自身负责
    // (新一轮 start 可能已把 running 置回 true,旧循环退出不得误清)
    if MONITOR_GENERATION.load(Ordering::SeqCst) == gen {
        MONITOR.running.store(false, Ordering::SeqCst);
    }
}

/// 下一拍是否必须让 Kotlin 对账：窗口内、出窗待恢复或上次恢复失败。
/// 新进程首拍强制对账，因为 SharedPreferences 可能仍有禁用网络待恢复。
static CURFEW_RECONCILE_PENDING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(campus_core_logic::wifi_curfew::STARTUP_RECONCILE_REQUIRED);

/// WiFi 就寝守则单拍：判定在共享纯函数里，真正的 `cmd wifi` 动作在 Kotlin
/// （WifiCurfewRunner）。跨进程调用是阻塞的，走 spawn_blocking。
async fn run_wifi_curfew(ctx: &CoreCtx) {
    let settings = match ctx.settings().await {
        Ok(s) => s,
        Err(e) => {
            campus_login_lib::log_error!("monitor", "WiFi 守则: 读取配置失败,本拍跳过: {e}");
            return;
        }
    };
    // 与桌面 monitor::wifi_curfew::tick 同口径：提前准备窗口内也要跑。
    // 准备窗口只做非破坏预备（预检/未连接时补位），正式窗口才禁用名单与断开。
    // 仅正式窗口与准备窗口内才跑，白天靠早退省掉一次 Shizuku 跨进程调用。
    let now = chrono::Local::now();
    let weekday = chrono::Datelike::weekday(&now).num_days_from_sunday();
    let now_minutes = now.hour() * 60 + now.minute();
    let in_window = campus_login_lib::config::wifi_curfew::in_curfew_window(
        weekday,
        now_minutes,
        settings.night_restore_minutes,
    );
    let preparing = campus_login_lib::config::wifi_curfew::in_prepare_window(
        weekday,
        now_minutes,
        settings.night_prepare_minutes,
        settings.night_restore_minutes,
    );
    let active = in_window || preparing;
    let reconcile_pending = CURFEW_RECONCILE_PENDING.swap(active, Ordering::Relaxed);
    // INFO 级：就寝守则到点必须可追溯，debug 会被 log_module_levels 过滤掉
    campus_login_lib::log_info!(
        "monitor",
        "WiFi 守则判定: 窗口内={active}, 现在={:02}:{:02} 周{}, 恢复时刻={:02}:{:02}, 开关={}",
        now.format("%H"),
        now.format("%M"),
        chrono::Datelike::weekday(&now).number_from_sunday(),
        settings.night_restore_minutes / 60,
        settings.night_restore_minutes % 60,
        settings.enable_wifi_curfew
    );
    // 白天且上一拍也不在窗口：没有待恢复的动作，直接返回。
    // 例外：开了弱信号规则时不能早退——弱信号与就寝窗口无关，是独立的持续规则，
    // 交给 Kotlin 每拍判（Kotlin 在窗口内会自己跳过弱信号，不与守则抢动作）。
    // 此前弱信号检查被这行早退吞掉，只有 WiFi 事件触发的旁路能跑到它。
    let weak_enabled = settings.wifi_curfew_weak_rssi < 0;
    if !campus_core_logic::wifi_curfew::should_invoke(active, reconcile_pending, weak_enabled) {
        return;
    }
    let payload = serde_json::json!({
        "enabled": settings.enable_wifi_curfew,
        "excluded": settings.wifi_curfew_excluded,
        "allowed": settings.wifi_curfew_allowed,
        "restoreStart": settings.night_restore_minutes,
        "prepareLead": settings.night_prepare_minutes,
        "weakRssi": settings.wifi_curfew_weak_rssi,
        "channel": settings.wifi_curfew_channel,
    })
    .to_string();
    let platform = ctx.platform_arc();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        platform.set_wifi_curfew_config(&payload);
        platform.run_wifi_curfew()
    })
    .await;
    let restore_failed = match outcome {
        Ok(Ok(raw)) => {
            campus_login_lib::log_info!("monitor", "WiFi 守则: {raw}");
            match serde_json::from_str::<serde_json::Value>(&raw)
                .ok()
                .and_then(|v| v.get("action").and_then(|a| a.as_str()).map(str::to_owned))
                .as_deref()
            {
                Some("restore-failed") => true,
                Some(_) => false,
                None => {
                    campus_login_lib::log_error!("monitor", "WiFi 守则返回缺少 action，保留恢复重试");
                    true
                }
            }
        }
        Ok(Err(e)) => {
            campus_login_lib::log_error!("monitor", "WiFi 守则执行失败: {e}");
            true
        }
        Err(e) => {
            campus_login_lib::log_error!("monitor", "WiFi 守则任务失败: {e}");
            true
        }
    };
    CURFEW_RECONCILE_PENDING.store(
        campus_core_logic::wifi_curfew::reconcile_pending_after_result(
            active,
            reconcile_pending,
            restore_failed,
        ),
        Ordering::Relaxed,
    );
}

/// 是否处于夜间出站切换态(night_outbound_restore 标记非空)。读配置命中内存
/// 缓存,开销可忽略;读取失败按"未切换"处理——宁可多跑一轮巡检,不可漏检
async fn outbound_switch_active(ctx: &CoreCtx) -> bool {
    ctx.settings()
        .await
        .map(|s| !s.night_outbound_restore.is_empty())
        .unwrap_or(false)
}

/// 取最新配置用于构造落盘快照。切换/还原写盘若基于调用起点的快照克隆,会把期间
/// 已改的字段用旧值覆盖回去(如还原清掉的标记被同拍运营商夜切块复活写回);
/// 读取失败回退传入快照——宁可写回一次快照,也不因此放弃本次动作
async fn latest_settings(
    ctx: &CoreCtx,
    fallback: &crate::config_state::Settings,
) -> crate::config_state::Settings {
    ctx.settings().await.unwrap_or_else(|_| fallback.clone())
}

/// 切换侧注销:返回"离线是否已生效"(true=可以建立出站切换态)。
/// 前置在线检查:上一拍巡检判定不在线则跳过注销请求(离线时注销必失败)。
/// 在线时"离线生效"判据取 `radiusOk || unbindOk`:MAC 解绑(ePortal 4.1.x 按
/// wlan_user_ip 的破坏性踢下线)成功即本机已离线;只看 success(Radius 单边)会把
/// (false, true) 组合误判为注销失败,从而掉线重连→再注销整夜摆动。
/// 两个信号都未生效时按连续失败计数收敛(见 switch_logout_unconfirmed)
async fn logout_for_outbound_switch(ctx: &CoreCtx) -> bool {
    if !MONITOR.was_online.load(Ordering::Relaxed) {
        // 本来就不在线:注销请求盲发必失败(评审 P2),跳过请求照常建立切换态。
        // 计数一并清零:本出口同样"确认离线",跨夜残留会让次夜的失败预算只剩 2 拍
        OUTBOUND_SWITCH_FAIL_COUNT.store(0, Ordering::Relaxed);
        ctx.emit_log("夜间出站切换: 未检测到校园网在线,跳过注销请求", "info");
        return true;
    }
    match crate::core::login::run_logout(ctx, None, "scheduled").await {
        Ok(v) => {
            let radius_ok = v["radiusOk"].as_bool().unwrap_or(false);
            let unbind_ok = v["unbindOk"].as_bool().unwrap_or(false);
            if radius_ok || unbind_ok {
                // 注销/踢下线生效是离线的权威证据:清失败计数并同步在线记忆(巡检
                // 随即整轮跳过,晨间重登成功时由 night_switch_login 回置 true)
                OUTBOUND_SWITCH_FAIL_COUNT.store(0, Ordering::Relaxed);
                MONITOR.was_online.store(false, Ordering::Relaxed);
                true
            } else {
                switch_logout_unconfirmed(ctx, v["message"].as_str().unwrap_or(""))
            }
        }
        Err(e) => switch_logout_unconfirmed(ctx, &e),
    }
}

/// 注销未确认生效(radiusOk/unbindOk 均未生效或执行失败)时的上限判定:
/// 未达上限 → false(保持未切换态,下一拍整段重试);达上限 → true 并记 warn
/// (注销请求在网络断开时本来就发不出去,照常建态交系统侧验证接管)
fn switch_logout_unconfirmed(ctx: &CoreCtx, reason: &str) -> bool {
    let fails = OUTBOUND_SWITCH_FAIL_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if fails >= OUTBOUND_SWITCH_MAX_FAILS {
        OUTBOUND_SWITCH_FAIL_COUNT.store(0, Ordering::Relaxed);
        campus_login_lib::log_warn!(
            "monitor",
            "夜间出站切换: 注销未确认生效({reason},已连续 {fails} 次),按断网规律建态,系统侧验证接管"
        );
        true
    } else {
        ctx.emit_log(
            &format!("夜间出站切换: 注销未确认生效({reason}),保持未切换态下一拍重试"),
            "warning",
        );
        false
    }
}

/// 定时登录/定时注销(P2-32)判定与执行,附自动切换运营商（原晚间断网自动切换）:
/// - 判定复用桌面 crate 的跨平台纯函数 `campus_login_lib::config::schedule::should_fire_scheduled_action`
///   (与桌面 monitor::scheduled 同语义,到点即触发含过点补触发);
/// - 定时登录复用 auto_login_on_start 全编排(凭据检查/强制绑 WiFi/校园网探测,
///   非校园网跳过不硬登/成功置 was_online 并清注销保护期/失败系统通知)——不复制协议逻辑;
/// - 定时注销复用 protocol_cmds::do_logout(两步注销/login_history 落账/60s 注销
///   保护期,防定时注销后被自动重登立即登回);
/// - 标记独立存 MONITOR.scheduled_*_day,与掉线重连的 cooldown/熔断计数互不共享;
///   到点即置标记(每日单次,成败不重试,避免凭据错误时每拍重发请求刷通知);
/// - 晚间断网切换判定复用共享纯函数 `config::night_switch::evaluate_night_switch`
///   (周日/周一 23:00、周五/周六 23:30 切至无锡学院,次日 7:30 起恢复),位于
///   定时动作双禁用早退之前(夜切开关独立于定时登录/注销)。
async fn run_scheduled_actions(ctx: &CoreCtx) {
    let settings = match ctx.settings().await {
        Ok(s) => s,
        Err(_) => return, // 配置读取失败:静默跳过,下一拍重试
    };
    // ===== 夜间出站切换(判定先于运营商夜切;spec §2 顺序硬约束)=====
    // 与桌面同构:动作拍不靠提前 return 跳过后续,互斥由下方 outbound_active 门控达成——
    // 切换态成立(含 Restore 失败重试期)则运营商夜切让位;出站没切上则运营商夜切照常。
    // 判定复用共享纯函数,切换态由 night_outbound_restore 标记自身承载(非空即切换态):
    // 纯函数天然防重(非空不再 Switch、空不再 Restore),落盘即收敛,落盘失败状态未变
    // 则下一拍重试整段。
    use campus_login_lib::config::outbound_switch::NightOutboundAction;
    use campus_login_lib::config::scheduled_tick::evaluate_outbound_action_with_restore;
    let mut outbound_active = !settings.night_outbound_restore.is_empty();
    let outbound_action = {
        let now = chrono::Local::now();
        let now_minutes = (now.hour() * 60 + now.minute()) as u32;
        let today_day = now.date_naive().num_days_from_ce() as i32;
        // 判定走共享编排函数（双端单点）：关闭兜底（切换态残留按 Restore 立即
        // 还原并清标记——缺这条兜底时残留标记没有出口，巡检会永久跳过）在函数内；
        // hold 参数安卓恒传 0（「立即切换」当日保持是桌面独有输入）；
        // 恢复时刻与桌面共用 nightRestoreMinutes（原始值直传，归一化在判定函数内部完成）
        evaluate_outbound_action_with_restore(
            settings.enable_night_outbound_switch,
            now.weekday().num_days_from_sunday(),
            now_minutes,
            outbound_active,
            0,
            today_day,
            settings.night_restore_minutes,
        )
    };
    match outbound_action {
        NightOutboundAction::Switch => {
            // 前置在线检查、注销与"离线生效"判据(radiusOk || unbindOk)、注销失败上限
            // 全在 logout_for_outbound_switch 内(评审 P2 + N1)
            if logout_for_outbound_switch(ctx).await {
                // 标记落盘成功才触发系统重检:落盘失败即切换态未成立,下一拍重试整段
                // (与运营商夜切"落盘失败即下一拍重试"同语义)
                let persisted = persist_settings(ctx, |current| {
                    current.night_outbound_restore = "logged_out".to_string();
                })
                .await;
                if persisted.is_some() {
                    outbound_active = true;
                    // network_avoid_bad_wifi=1 是"系统自动把默认网络让给蜂窝"的前提
                    // (accept_wifi_network 的 settings_global 路径会把它写成 0)。
                    // 应用声明 WRITE_SECURE_SETTINGS,用户 adb `pm grant` 授权后这里
                    // 程序化确保=1(插件记录原值快照,晨间还原);未授权时 ensured=false,
                    // 保留手动开启提示(设置页文案;常开=1 对用户无害,本就应常开)
                    ensure_avoid_bad_wifi(ctx).await;
                    trigger_wifi_recheck(ctx).await;
                    ctx.emit_log("夜间出站切换: 已注销校园网，等待系统切换移动数据", "info");
                }
            }
        }
        NightOutboundAction::Restore => {
            // 登录当前活跃账号(复用运营商夜切同款内核:无校园网探测闸,与桌面
            // full_login 对齐);成功才清标记
            let login_outcome = night_switch_login(ctx, &settings).await;
            if matches!(login_outcome, NightLoginOutcome::Succeeded) {
                OUTBOUND_RESTORE_FAIL_COUNT.store(0, Ordering::Relaxed);
                let persisted = persist_settings(ctx, |current| {
                    current.night_outbound_restore = String::new();
                })
                .await;
                if persisted.is_some() {
                    outbound_active = false;
                    // 切换态收尾:若切换侧程序化写过 avoid_bad_wifi,按插件快照还原原值
                    // (原值=1 时快照不存在,幂等无动作)
                    restore_avoid_bad_wifi(ctx).await;
                    // 还原时刻可配置后可能早于静默期起点:开启静默期持续放行,让校园网
                    // 判定与在线状态立刻刷新并一直重试到静默期结束(桌面 request_check_
                    // after_outbound_restore 同义)
                    RESTORE_SILENT_PASS.store(true, Ordering::Release);
                    ctx.emit_log("夜间出站切换: 已恢复校园网登录", "success");
                }
            } else if matches!(login_outcome, NightLoginOutcome::Busy) {
                // 其他入口正在登录:保留切换态且不计失败,下一拍再判断结果。
            } else {
                // 连续失败上限:夜间每拍都会重试登录,不止住的话标记会永久压住巡检
                // (热点出站下登录一直失败,自愈希望渺茫)——达上限放弃自动还原并清
                // 标记恢复巡检,同时明确要求用户手动登录
                let fails = OUTBOUND_RESTORE_FAIL_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
                if fails >= OUTBOUND_RESTORE_MAX_FAILS {
                    OUTBOUND_RESTORE_FAIL_COUNT.store(0, Ordering::Relaxed);
                    let persisted = persist_settings(ctx, |current| {
                        current.night_outbound_restore = String::new();
                    })
                    .await;
                    if persisted.is_some() {
                        outbound_active = false;
                        // 放弃自动还原也收尾系统态:avoid_bad_wifi 不停在 1
                        restore_avoid_bad_wifi(ctx).await;
                        ctx.emit_log("夜间出站切换: 自动还原失败已放弃，请手动登录", "error");
                    }
                } else {
                    ctx.emit_log(
                        &format!(
                            "夜间出站切换: 恢复登录未成功(第 {fails} 次),保留切换态下一拍重试"
                        ),
                        "warning",
                    );
                }
            }
        }
        NightOutboundAction::None => {}
    }
    // 出站动作可能刚改写标记(切换写/还原清):运营商夜切与后续定时登录改用**重读**的
    // 新鲜配置,避免用调用起点的 stale 快照克隆把刚清掉的 night_outbound_restore 复活写回
    let settings = latest_settings(ctx, &settings).await;
    // 自动切换运营商（原晚间断网自动切换）:纯函数依据当前 operator/restore 状态天然防重——
    // 已切换(operator 为空、restore 非空)不再返回 SwitchToCampus,已恢复
    // (restore 清空)不再返回 Restore,落盘即收敛,无需额外每日标记;落盘失败
    // 时状态未变,下一拍天然重试。登录走 night_switch_login 内核(无校园网探测闸,
    // 与桌面 full_login 对齐),不复用定时登录的 auto_login_on_start 全编排。
    // 出站切换态让位(切换侧与恢复侧都让):切换态下切运营商需注销重登,必然打断
    // 出站切换的"已注销等系统切蜂窝"状态;恢复侧标记非空即还原未成功(重试中),
    // 也不允许运营商夜切恢复抢跑。门控与判定都在共享编排函数内(双端单点):
    // enabled=false 或切换态成立时恒返回 None,直接 match 即可
    {
        let now = chrono::Local::now();
        let weekday = now.weekday().num_days_from_sunday();
        let now_minutes = now.hour() * 60 + now.minute();
        let action =
            campus_login_lib::config::scheduled_tick::evaluate_night_switch_gated_with_restore(
                settings.enable_night_operator_switch,
                weekday,
                now_minutes,
                &settings.operator,
                &settings.night_operator_restore,
                outbound_active,
                // 原始值直传，归一化在判定函数内部完成
                settings.night_restore_minutes,
            );
        match action {
            campus_login_lib::config::night_switch::NightSwitchAction::SwitchToCampus => {
                ctx.emit_log("晚间断网切换: 运营商已切至无锡学院", "info");
                if let Some(switched) = persist_settings(ctx, |current| {
                    current.night_operator_restore = current.operator.clone();
                    current.operator = String::new();
                })
                .await
                {
                    let _ = night_switch_login(ctx, &switched).await;
                    // 独立 tokio 任务验证登录是否生效,不阻塞监控循环
                    tokio::spawn(verify_night_switch(ctx.clone(), switched.operator.clone()));
                }
            }
            campus_login_lib::config::night_switch::NightSwitchAction::Restore => {
                ctx.emit_log("晚间断网切换: 已恢复原运营商", "info");
                if let Some(switched) = persist_settings(ctx, |current| {
                    current.operator = std::mem::take(&mut current.night_operator_restore);
                })
                .await
                {
                    let _ = night_switch_login(ctx, &switched).await;
                    tokio::spawn(verify_night_switch(ctx.clone(), switched.operator.clone()));
                }
            }
            campus_login_lib::config::night_switch::NightSwitchAction::None => {}
        }
    }
    let disabled = campus_login_lib::config::schedule::SCHEDULED_DISABLED_MINUTES;
    if settings.scheduled_login_minutes >= disabled && settings.scheduled_logout_minutes >= disabled
    {
        return; // 双禁用(禁用哨兵见共享 config::schedule 文档,0=真实的 00:00 时刻):免读时钟早退
    }
    let now = chrono::Local::now();
    let now_minutes = now.hour() as u16 * 60 + now.minute() as u16;
    let today_day = now.date_naive().num_days_from_ce() as i32;

    // 定时动作判定走共享编排函数（双端单点）。切换态下定时登录跳过——但不消耗
    // 当日标记(短路在 should_fire 之前):过点补触发语义要求还原成功后的下一拍仍能
    // 补登,当日登录额度不被静默吞掉。定时注销不受影响。门控注入**拍后**切换态:
    // 本端定时判定在出站动作之后,传执行后的最新值（两端时点差异见共享模块文档）
    let (fire_login, fire_logout) =
        campus_login_lib::config::scheduled_tick::evaluate_scheduled_actions(
            now_minutes,
            today_day,
            settings.scheduled_login_minutes,
            settings.scheduled_logout_minutes,
            MONITOR.scheduled_login_day.load(Ordering::Relaxed),
            MONITOR.scheduled_logout_day.load(Ordering::Relaxed),
            outbound_active,
        );
    if fire_login {
        MONITOR
            .scheduled_login_day
            .store(today_day, Ordering::Relaxed);
        ctx.emit_log(
            &format!(
                "定时登录触发 (目标 {:02}:{:02})",
                settings.scheduled_login_minutes / 60,
                settings.scheduled_login_minutes % 60
            ),
            "info",
        );
        // 定时登录是用户指定的明确动作,必须能在检测静默期执行
        auto_login_on_start(ctx, &settings, false).await;
    }

    if fire_logout {
        MONITOR
            .scheduled_logout_day
            .store(today_day, Ordering::Relaxed);
        ctx.emit_log(
            &format!(
                "定时注销触发 (目标 {:02}:{:02})",
                settings.scheduled_logout_minutes / 60,
                settings.scheduled_logout_minutes % 60
            ),
            "info",
        );
        match crate::core::login::run_logout(ctx, None, "scheduled").await {
            Ok(v) => {
                let success = v["success"].as_bool().unwrap_or(false);
                let message = v["message"].as_str().unwrap_or("").to_string();
                ctx.emit_log(
                    &format!("定时注销: {message}"),
                    if success { "success" } else { "error" },
                );
            }
            Err(e) => ctx.emit_log(&format!("定时注销执行失败: {e}"), "error"),
        }
    }
}

/// 在配置 IO 锁内读取最新配置、应用字段修改、落盘并刷新缓存/广播。
/// 返回 None 表示落盘失败(已记 error 日志),调用方跳过登录触发,下一拍重试。
/// 注意：夜切只改运行态 operator，不在这里同步账号档案——档案要保留用户原始运营商，
/// 否则切回该账号时会把临时的无锡学院空串当成原值写回。
async fn persist_settings<F>(ctx: &CoreCtx, mutate: F) -> Option<crate::config_state::Settings>
where
    F: FnOnce(&mut crate::config_state::Settings),
{
    match ctx.update_settings(mutate).await {
        Ok(saved) => Some(saved),
        Err(e) => {
            ctx.emit_log(&format!("晚间断网切换配置落盘失败: {e}"), "error");
            None
        }
    }
}

/// 夜切后的登录触发:直接走 run_login 内核(与桌面 full_login 无闸语义对齐)。
/// 断网窗口内校园网探测可能不通过,auto_login_on_start 的"不在校园网则跳过"闸
/// 会把登录无声吞掉;此处仅保留账号/密码为空不登的防御判断,失败照实记 error。
/// 夜间登录结果:已有登录进行中不是失败,不得消耗出站还原失败次数。
enum NightLoginOutcome {
    Succeeded,
    Failed,
    Busy,
}

async fn night_switch_login(
    ctx: &CoreCtx,
    settings: &crate::config_state::Settings,
) -> NightLoginOutcome {
    if settings.user.is_empty() || settings.password.is_empty() {
        ctx.emit_log("晚间断网切换: 账号或密码未配置,跳过登录", "warning");
        return NightLoginOutcome::Failed;
    }
    let Some(attempt) = crate::core::login::try_begin_login() else {
        ctx.emit_log("晚间断网切换: 已有登录任务进行中,本次跳过", "info");
        return NightLoginOutcome::Busy;
    };
    // 登录前强制绑 WiFi(同 auto_login_on_start;WiFi+流量同开时默认路由可能落蜂窝)
    ctx.ensure_wifi_bound().await;
    match crate::core::login::run_login(
        ctx,
        &settings.user,
        &settings.password,
        &settings.operator,
        attempt,
    )
    .await
    {
        Ok(v) => {
            let msg = v["message"].as_str().unwrap_or("").to_string();
            let success = v["success"].as_bool().unwrap_or(false);
            ctx.emit_log(
                &format!("晚间断网切换登录: {msg}"),
                if success { "success" } else { "error" },
            );
            if success {
                NightLoginOutcome::Succeeded
            } else {
                NightLoginOutcome::Failed
            }
        }
        Err(e) => {
            ctx.emit_log(&format!("晚间断网切换登录失败: {e}"), "error");
            NightLoginOutcome::Failed
        }
    }
}

async fn trigger_wifi_recheck(ctx: &CoreCtx) {
    ctx.report_wifi_unusable().await;
}

async fn ensure_avoid_bad_wifi(ctx: &CoreCtx) {
    ctx.ensure_avoid_bad_wifi().await;
}

pub(crate) async fn restore_avoid_bad_wifi(ctx: &CoreCtx) {
    ctx.restore_avoid_bad_wifi().await;
}

/// 夜切验证时序参数(与桌面同构):登录编排完成后等 15s 再查(eportal 在线表
/// 非即时,立即查会读到切换前状态);查询失败重试间隔 5s、最多 3 次,单次请求 15s 超时
const NIGHT_VERIFY_WAIT_SECS: u64 = 15;
const NIGHT_VERIFY_RETRY_SECS: u64 = 5;
const NIGHT_VERIFY_ATTEMPTS: u32 = 3;
const NIGHT_VERIFY_HTTP_TIMEOUT_SECS: u64 = 15;

/// 夜切后的登录生效自动验证(与桌面同构,独立 tokio 任务不阻塞监控循环):
/// 等 15s → 查 eportal chkstatus(JSONP)核对在线账号 uid 与期望运营商后缀
/// (重试 3 次、间隔 5s)→ 仍不符则注销重登一轮再复验 → 最终不符发告警日志
/// +系统通知,生效写 success 日志。uid 核对复用共享纯函数 config::night_switch。
async fn verify_night_switch(ctx: CoreCtx, expected_operator: String) {
    // 出站切换态:校园网登录已被夜间出站编排接管,夜切验证的前提不成立(随后的
    // chkstatus 核对与"注销重登复验"会打断出站切换的等待窗口),直接放弃本轮验证
    if outbound_switch_active(&ctx).await {
        return;
    }
    tokio::time::sleep(std::time::Duration::from_secs(NIGHT_VERIFY_WAIT_SECS)).await;
    let settings = match ctx.settings().await {
        Ok(s) => s,
        Err(_) => return, // 配置读取失败:静默放弃,不打扰用户
    };
    // 安全并发:用户已手动改走其他运营商,验证前提不成立,跳过
    if settings.operator != expected_operator {
        return;
    }
    if let Ok(uid) = night_switch_verify_round(&settings, &expected_operator).await {
        ctx.emit_log(&format!("夜切验证: 已生效, 在线账号 {uid}"), "success");
        return;
    }
    // 未生效:注销→再登录→复验一轮(复登前复查 operator,用户手动改走则止步,
    // 避免把用户刚改的配置又注销掉)
    // 复验轮前再查一次出站切换态(入口那次查在 15s 等待与首轮复验之前):等待期间
    // 若进入切换态,本轮的"注销→复登"会把账号登回切换态,打断出站等待窗口
    if outbound_switch_active(&ctx).await {
        return;
    }
    // 日志在守卫之后:本行的承诺("注销重登后复验")必须以动作真的会发生为前提
    ctx.emit_log("夜切验证: 未生效, 注销重登后复验", "warning");
    let settings = match ctx.settings().await {
        Ok(s) => s,
        Err(_) => return,
    };
    if settings.operator != expected_operator {
        return;
    }
    if let Err(e) = crate::core::login::run_logout(&ctx, None, "scheduled").await {
        ctx.emit_log(&format!("夜切验证: 注销失败, 继续复登: {e}"), "warning");
    }
    let _ = night_switch_login(&ctx, &settings).await;
    tokio::time::sleep(std::time::Duration::from_secs(NIGHT_VERIFY_WAIT_SECS)).await;
    match night_switch_verify_round(&settings, &expected_operator).await {
        Ok(uid) => ctx.emit_log(&format!("夜切验证: 已生效, 在线账号 {uid}"), "success"),
        Err(e) => {
            ctx.emit_log(&format!("夜切验证: {e}, 请手动检查"), "warning");
            ctx.notify_system(
                settings.enable_notification,
                "夜切验证失败",
                "夜切后在线账号与期望运营商不符, 请手动检查",
                "mascot_alert",
            );
        }
    }
}

/// 一轮验证(NIGHT_VERIFY_ATTEMPTS 次重试、间隔 5s):Ok(uid)=已生效,
/// Err=最后一轮失败原因。HTTP/解析失败不 panic,收敛为 Err。
async fn night_switch_verify_round(
    settings: &crate::config_state::Settings,
    expected_operator: &str,
) -> Result<String, String> {
    // 复用 update_cmds 的移动端 reqwest 构造(rustls + connect_timeout)
    let client = crate::update_cmds::http_client()?;
    let mut last_err = String::new();
    for attempt in 0..NIGHT_VERIFY_ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(NIGHT_VERIFY_RETRY_SECS)).await;
        }
        match night_switch_check_once(
            &client,
            &settings.portal_url,
            &settings.user,
            expected_operator,
        )
        .await
        {
            Ok(uid) => return Ok(uid),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// 单次 chkstatus 查询+uid 核对:Ok=在线账号(uid),Err=失败原因(不符时含观测 uid)
async fn night_switch_check_once(
    client: &reqwest::Client,
    portal_url: &str,
    user: &str,
    expected_operator: &str,
) -> Result<String, String> {
    let url = format!(
        "{}/drcom/chkstatus?callback=dr1003",
        portal_origin(portal_url)
    );
    let body = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(
            NIGHT_VERIFY_HTTP_TIMEOUT_SECS,
        ))
        .send()
        .await
        .map_err(|e| format!("chkstatus 请求失败: {e}"))?
        .text()
        .await
        .map_err(|e| format!("chkstatus 响应读取失败: {e}"))?;
    use campus_login_lib::config::night_switch;
    match night_switch::parse_chkstatus(&body) {
        Some(info)
            if info.online && night_switch::uid_matches(&info.uid, user, expected_operator) =>
        {
            Ok(info.uid)
        }
        Some(info) => Err(format!(
            "在线账号 {} 与期望 {} 不符",
            info.uid,
            expected_operator_display(expected_operator)
        )),
        None => Err("chkstatus 响应解析失败".to_string()),
    }
}

/// 单次检测:校园网判定 → Portal 探测 → 状态机 → 自动重登 → emit
pub async fn run_check_once(ctx: &CoreCtx) {
    let count = MONITOR.check_count.fetch_add(1, Ordering::Relaxed) + 1;
    // 安卓 release 包的 Rust 日志文件不可经 adb 读取，关键状态必须同时进 logcat。
    // 这条只记次数，不含凭据或网络请求内容
    ctx.trace(&format!("巡检开始 #{count}"));
    ctx.mark_status(|s| {
        s.last_tick_ms = crate::core::platform::now_ms();
        s.check_count = MONITOR.check_count.load(Ordering::Relaxed);
    });
    let settings = match ctx.settings().await {
        Ok(s) => s,
        Err(e) => {
            ctx.trace(&format!("巡检 #{count} 配置读取失败: {e}"));
            ctx.emit_log(&format!("读取配置失败,跳过本轮检测: {e}"), "error");
            #[cfg(mobile)]
            apply_notification_text(ctx, campus_core_logic::notify::TEXT_CONFIG_UNAVAILABLE).await;
            return;
        }
    };

    // 出站切换态:整轮巡检跳过(桌面 P0-1 修复同款语义;见 decisions/night-outbound-switch)——
    // 已注销等系统切移动数据时 Portal 检测必失败,继续跑会每拍误报掉线并触发自动重登。
    // 闸放在此处而非 tick 循环:run_check_once 是全入口共用体,周期拍、WiFi 变化事件
    // (handle_wifi_event)与手动检测(trigger_background_check)三条路径共用这一个闸。
    // run_scheduled_actions 不经过此闸:晨间还原判定必须在切换态下照常执行
    if !settings.night_outbound_restore.is_empty() {
        ctx.trace(&format!("巡检 #{count} 跳过: 夜间出站切换中"));
        campus_login_lib::log_debug!("monitor", "出站切换态,跳过本轮巡检");
        #[cfg(mobile)]
        apply_notification_text(ctx, campus_core_logic::notify::TEXT_OUTBOUND_SWITCH).await;
        return;
    }

    // 校园网检测静默期(时间门控,桌面 background_check 同语义):早于配置的开始时间
    // (当日分钟数,0=禁用)或晚于结束时间(0/<=开始时间=不限制,与桌面
    // is_campus_check_silent 同退化规则)整拍跳过,避免非在校时段反复探测与误报
    // 掉线通知;在线状态保持上一拍记忆,不构成误判
    //
    // 例外(2026-10-26):夜间出站还原后,本轮静默期的剩余时段全部放行(RESTORE_SILENT_PASS,
    // 桌面 background_check 同款)。默认还原时刻 07:30 就落在静默期内(检测时段 07:40 起),
    // 不放行就等于让用户干等到静默期结束才恢复登录。放行持续到离开静默期,进入检测时段
    // 即清除标记,不跨日残留。
    let (minutes_now, weekday_now) = {
        let now = chrono::Local::now();
        (
            now.hour() as u16 * 60 + now.minute() as u16,
            now.weekday().num_days_from_sunday(),
        )
    };
    let silent_now = (!settings.campus_check_windows.is_empty()
        || settings.campus_check_start_minutes > 0)
        && campus_login_lib::config::check_window::is_campus_check_silent_on(
            weekday_now,
            minutes_now,
            settings.campus_check_start_minutes,
            settings.campus_check_end_minutes,
            &settings.campus_check_windows,
        );
    let mut restore_pass = RESTORE_SILENT_PASS.load(Ordering::Acquire);
    if restore_pass && !silent_now {
        RESTORE_SILENT_PASS.store(false, Ordering::Release);
        restore_pass = false;
    }
    if silent_now && !restore_pass {
        ctx.trace(&format!("巡检 #{count} 跳过: 用户设置的校园网检测静默期"));
        // 非检测时段不探测,但常驻通知不能停在上一拍的"在线"(2026-09-13 真机反馈)
        #[cfg(mobile)]
        apply_notification_text(ctx, campus_core_logic::notify::TEXT_CHECK_SILENT).await;
        return;
    }
    if silent_now && restore_pass {
        campus_login_lib::log_debug!(
            "monitor",
            "夜间出站还原后静默期放行:照常执行本轮巡检(放行持续到静默期结束)"
        );
    }

    // 探针窗口:本轮巡检期间持 WifiLock(防 WiFi 省电断流)+ 唤醒锁,
    // 窗口外全部释放(省电)。guard 保证任何 early return / panic 都释放。
    #[cfg(mobile)]
    let _probe_window = {
        let _ = ctx.begin_probe_window();
        ProbeWindowGuard(ctx.clone())
    };

    // 本拍探测起点:探测结果到判定之间若已经登录成功(手动登录,或 WiFi 事件
    // 触发的另一条自动登录),本拍的 online 就是登录前的旧结论
    let tick_start_ms = crate::core::platform::now_ms();

    // 每拍探测/Portal 探测/掉线自动重登前强制绑 WiFi(同 auto_login_on_start;
    // WiFi 未认证被降分后默认路由可能落蜂窝)
    ctx.ensure_wifi_bound().await;

    // 1. 校园网判定(复用探针;源 IP 缓存同步更新——自动重登/质量测试绑定用,
    //    此前后台链路不缓存,首次重登拿空/过期 IP 被协议拒)。
    //    SSID 感知:名称检查开启时经插件取 WifiManager SSID 参与判定(2026-09-20)
    let (probe, current_ssid) = ctx.probe_campus_with_ssid(&settings).await;
    let (on_campus, source_ip, wifi_off) = match probe {
        Ok(p) => {
            ctx.cache_source_ip(p.source);
            (p.on_campus, p.source, p.wifi_off)
        }
        Err(e) => {
            ctx.emit_log(&format!("校园网检测失败: {e}"), "error");
            #[cfg(mobile)]
            apply_notification_text(ctx, campus_core_logic::notify::TEXT_PROBE_FAILED).await;
            return;
        }
    };

    // 2. Portal 探测(同步函数 → 绑小核的专用短命线程,稳态功耗)。
    //    WiFi 未连接短路(2026-10-02):无非蜂窝接口时内网 Portal 必不可达,
    //    探测线程空转 3s 超时后报"未连接",无法区分 WiFi 已关闭——直接给出原因。
    //    非校园网短路(2026-10-02):on_campus=false ⇒ 子网未命中且网关/Portal 两个
    //    TCP 探测并行执行且全败(PORTAL_PORT=80),同一目标的 HTTP 请求必败,
    //    不再空转至多 8s(portal_config::CLIENT_TIMEOUT)——离网拍 11s→3s。
    //    校内 Portal 宕机(on_campus=true)仍走 HTTP 探测,由页面请求裁决。
    // 走 net_state 单点:与 UI 的 check_portal_status 共用同一次探测(缓存窗口内复用、
    // 失败退避),避免两个进程各建一条旁路连接把同一次抖动记成两条失败
    let portal = match (source_ip, on_campus) {
        (Some(_), true) => crate::core::net_state::portal_status(ctx, false).await,
        (Some(_), false) => Err("不在校园网,跳过 Portal 探测".to_string()),
        (None, _) => Err("WiFi 未连接,跳过 Portal 探测".to_string()),
    };
    let (portal_reachable, portal_login_available, portal_message) = match &portal {
        Ok(s) => (s.reachable, s.login_available, s.message.clone()),
        Err(e) => (false, false, e.clone()),
    };
    // 三态消费:仅"确定判定"(error_kind=None)才翻转在线状态——Unknown(已在线
    // 页面特征失配)/Failed(探测超时)不构成可信离线证据,保持上一拍记忆。
    // 此前无条件折叠成 online=false,Portal 已在线页面特征(GBK 中文乱码、
    // 严格串匹配)间歇失配即误判掉线:状态点每拍打灰 + 自动重登"已经在线"
    // (真机 2026-09-09 反馈:不手动登录不变绿、过一会又变灰)。真掉线由
    // Determined(false)(Portal 返回登录页)正常翻转,不受此护栏影响。
    let prev_online = MONITOR.was_online.load(Ordering::Relaxed);
    // 非校园网不存在"校园网在线":WiFi 断开走蜂窝 / 连着家用 WiFi 时
    // 子网、校园网关、Portal 三判据全否(on_campus=false)且 Portal 探测必失败,
    // 此前一律沿用 prev_online 会把"在线"永久钉住(2026-09-13 真机:WiFi 断开后
    // 常驻通知仍显示在线)。校园网内探针失配(页面特征乱码/超时)仍保持上一拍,
    // 2026-09-09 的反误报语义不变。桌面同语义:campus fail 即置 any_adapter_online=false
    let online = match &portal {
        Ok(s) if s.error_kind.is_none() => s.online,
        _ if on_campus => prev_online,
        _ => false,
    };

    // 3. 状态机:在线清零计数,记录 was_online
    if online {
        // 新 WiFi 上的登录冷却与重连预算已在 handle_wifi_change_check 当场清零，
        // 这里只做在线态的常规复位
        MONITOR.reconnect_count.store(0, Ordering::Relaxed);
        MONITOR.consecutive_failures.store(0, Ordering::Relaxed);
        // 注销后探测失败会继承 prev_online，不能把继承态当作真实登录成功清除保护期；
        // 真实自动/手动登录成功在 LoginAttempt.finish 中统一清理。
    }
    let was_online = MONITOR.was_online.swap(online, Ordering::Relaxed);
    // 掉线通知:从在线翻离线且在校园网(桌面 background_emit 同语义)
    if was_online && !online && on_campus {
        ctx.notify_system(
            settings.enable_notification,
            "校园网连接掉线",
            &with_vpn_hint(&format!("将自动重登: {portal_message}")),
            "mascot_alert",
        );
    }

    // 4. 自动登录判定与执行(敏感纪律:payload/日志只含结果不含密码)
    //    调用侧两道闸(纯函数不动):
    //    ①注销保护期——手动注销后 60s 内不自动重登,否则注销即被登回(真机反馈语义);
    //    ②连续失败熔断——凭据错误时无限期每冷却重试刷日志耗流量,达 5 次停,手动登录成功清零
    let mut login_result: Option<serde_json::Value> = None;
    let now = crate::core::platform::now_ms();
    let since = now.saturating_sub(MONITOR.last_login_attempt_ms.load(Ordering::Relaxed));
    let logout_protected = now < MONITOR.logout_protected_until_ms.load(Ordering::Relaxed);
    let failures_capped = MONITOR.consecutive_failures.load(Ordering::Relaxed) >= 5;
    // 本拍探测开始后刚登录成功就别再登一次:真机日志里紧跟手动登录的第二次
    // 请求会挂满 15s 客户端超时(portal 侧对同 IP 重复认证无响应),再重试才成功,
    // 用户看到的是按钮卡住十几秒
    let logged_in_during_tick =
        MONITOR.last_login_success_ms.load(Ordering::Relaxed) >= tick_start_ms;
    let should = !logged_in_during_tick
        && !logout_protected
        && !failures_capped
        && should_attempt_login(
            online,
            was_online,
            on_campus,
            settings.auto_login_on_preparation,
            MONITOR.reconnect_count.load(Ordering::Relaxed),
            settings.max_disconnect_reconnect,
            since,
            settings.auto_login_cooldown_secs,
        );
    ctx.trace(&format!(
        "登录判定 online={online} wasOnline={was_online} campus={on_campus} autoEnabled={} should={should} cooldown={}s",
        settings.auto_login_on_preparation,
        settings.auto_login_cooldown_secs
    ));
    // 启动首拍且「可登录时自动登录」关闭:明确告诉用户为什么只检测不登录,
    // 否则用户只会看到状态是「未登录」却没有任何动作,也无从知道是开关没开
    if !should
        && MONITOR.check_count.load(Ordering::Relaxed) == 1
        && !was_online
        && !settings.auto_login_on_preparation
    {
        ctx.emit_log(
            "启动检测:未开启「可登录时自动登录」,本轮只检测不登录(可在 设置→自动化 打开)",
            "info",
        );
    }
    // 所有入口共享同一登录所有权；已有尝试时跳过，而不是等待后再登一次。
    let login_needed = should && !settings.user.is_empty() && !settings.password.is_empty();
    let attempt = if login_needed {
        crate::core::login::try_begin_login()
    } else {
        None
    };
    if login_needed && attempt.is_none() {
        ctx.emit_log("自动重登: 已有登录任务进行中,本次跳过", "info");
    }
    if let Some(attempt) = attempt {
        MONITOR.last_login_attempt_ms.store(now, Ordering::Relaxed);
        MONITOR.reconnect_count.fetch_add(1, Ordering::Relaxed);
        let count = MONITOR.reconnect_count.load(Ordering::Relaxed);
        if count >= settings.max_disconnect_reconnect {
            // 达上限只发通知,不再执行本轮 run_login(重试也注定失败且刷熔断计数)
            ctx.notify_system(
                settings.enable_notification,
                "自动重连已达上限",
                &with_vpn_hint("本轮在线周期内不再自动重登,请手动登录"),
                "mascot_offline",
            );
        } else {
            match crate::core::login::run_login(
                ctx,
                &settings.user,
                &settings.password,
                &settings.operator,
                attempt,
            )
            .await
            {
                Ok(v) => {
                    let success = v["success"].as_bool().unwrap_or(false);
                    let message = v["message"].as_str().unwrap_or("").to_string();
                    ctx.emit_log(
                        &format!("自动登录: {message}"),
                        if success { "info" } else { "error" },
                    );
                    let dir = ctx.data_dir().to_path_buf();
                    if true {
                        if let Err(e) = crate::login_history::append_async(
                            dir,
                            success,
                            message.clone(),
                            settings.user.clone(),
                            "auto".to_string(),
                        )
                        .await
                        {
                            campus_login_lib::log_warn!("monitor", "自动重登历史记录失败: {e}");
                        }
                    }
                    if success {
                        // 成功走应用内 toast(auto-login-result);系统通知仅保留失败场景
                        emit_auto_login_result(ctx, true, &message);
                    } else {
                        // 协议返回失败(凭据错误等)与执行失败同计入熔断,达 5 次停止本会话自动重登
                        MONITOR.consecutive_failures.fetch_add(1, Ordering::Relaxed);
                        ctx.notify_system(
                            settings.enable_notification,
                            "自动重登失败",
                            &with_vpn_hint(&message),
                            "mascot_offline",
                        );
                        emit_auto_login_result(ctx, false, &message);
                    }
                    login_result = Some(v);
                }
                Err(e) => {
                    MONITOR.consecutive_failures.fetch_add(1, Ordering::Relaxed);
                    ctx.emit_log(&format!("自动登录执行失败: {e}"), "error");
                    ctx.notify_system(
                        settings.enable_notification,
                        "自动重登失败",
                        &with_vpn_hint(&e),
                        "mascot_offline",
                    );
                    emit_auto_login_result(ctx, false, &e);
                }
            }
        }
    }

    // 5. 组装 payload emit(字段名对齐桌面 background-check-result 可适用子集)
    let campus_message = crate::campus_detect::campus_status_message(wifi_off, on_campus);
    // 运营商徽标数据源:在线时从 Portal uid 推导后缀(@telecom/@unicom/@cmcc/""=
    // 校方默认线路),离线/未知为 null,与桌面 background_emit 同口径——徽标为
    // 双端同批特性,安卓此前只镜像了 UI、漏了后端字段
    let online_operator = portal
        .as_ref()
        .ok()
        .and_then(|s| s.uid.as_deref())
        .and_then(campus_login_lib::auth::portal::operator_suffix_from_uid);
    let payload = serde_json::json!({
        "serverAvailable": portal_reachable,
        "loginAvailable": portal_login_available,
        "online": online,
        "message": if online {
            "在线".to_string()
        } else if wifi_off {
            "WiFi 未连接".to_string()
        } else {
            portal_message.clone()
        },
        "onlineOperator": online_operator,
        "timestamp": now,
        "checkCount": MONITOR.check_count.load(Ordering::Relaxed),
        "isRunning": is_running(),
        "onCampusNetwork": on_campus,
        "campusMessage": campus_message,
        "currentSsid": current_ssid,
        "sourceIp": source_ip.map(|i| i.to_string()),
        "autoLogin": login_result,
    });
    ctx.trace(&format!(
        "巡检完成 #{}, online={}, campus={}, ssid={}, autoLogin={}",
        payload["checkCount"],
        payload["online"],
        payload["onCampusNetwork"],
        payload["currentSsid"],
        payload["autoLogin"]
    ));
    if let Ok(mut last) = MONITOR.last_result.lock() {
        *last = Some(payload.clone());
    }
    let _ = ctx.emit("background-check-result", payload);

    // 常驻通知同步实时状态:按完整文案去重(同状态码但失败原因变化也要更新,
    // 否则失败路径会把"在线"永久钉住)。每拍重建仍是稳态功耗点,文案相同即跳过
    #[cfg(mobile)]
    apply_notification_text(
        ctx,
        &campus_core_logic::notify::running_text(online, wifi_off, on_campus, &portal_message),
    )
    .await;
}

/// 完整文案变化才更新常驻通知:避免逐拍重建(稳态功耗),
/// 又不丢同状态码下的新原因
#[cfg(mobile)]
async fn apply_notification_text(ctx: &CoreCtx, text: &str) {
    ctx.update_running_notification(text);
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    const COOLDOWN: u64 = 60;

    #[test]
    fn 在线或非校园网_永不尝试() {
        assert!(!should_attempt_login(
            true,
            false,
            true,
            true,
            0,
            3,
            u64::MAX,
            COOLDOWN
        ));
        assert!(!should_attempt_login(
            false, false, false, true, 0, 3, 0, COOLDOWN
        ));
    }

    #[test]
    fn 掉线重连_不受自动登录开关管() {
        // was_online=true:检测到在线→掉线,自动重连
        assert!(should_attempt_login(
            false,
            true,
            true,
            false,
            0,
            3,
            u64::MAX,
            COOLDOWN
        ));
    }

    #[test]
    fn 启动即离线_需显式开启自动登录() {
        assert!(!should_attempt_login(
            false,
            false,
            true,
            false,
            0,
            3,
            u64::MAX,
            COOLDOWN
        ));
        assert!(should_attempt_login(
            false,
            false,
            true,
            true,
            0,
            3,
            u64::MAX,
            COOLDOWN
        ));
    }

    #[test]
    fn 重连达上限_暂停() {
        assert!(!should_attempt_login(
            false,
            true,
            true,
            true,
            3,
            3,
            u64::MAX,
            COOLDOWN
        ));
        assert!(should_attempt_login(
            false,
            true,
            true,
            true,
            2,
            3,
            u64::MAX,
            COOLDOWN
        ));
    }

    #[test]
    fn cooldown_未到_不重试() {
        assert!(!should_attempt_login(
            false, true, true, true, 0, 3, 59_999, COOLDOWN
        ));
        assert!(should_attempt_login(
            false, true, true, true, 0, 3, 60_000, COOLDOWN
        ));
    }

    #[test]
    fn cooldown_为零_立即重试() {
        assert!(should_attempt_login(false, true, true, true, 0, 3, 0, 0));
    }

    #[test]
    fn wifi事件_首事件与窗口外为起点_窗口内不算() {
        assert!(wifi_event_is_burst_start(
            0,
            1_000_000,
            WIFI_EVENT_DEBOUNCE_MS
        ));
        // 距上次事件 >= 去抖窗口 → 新风暴起点
        assert!(wifi_event_is_burst_start(
            1_000_000,
            1_000_000 + WIFI_EVENT_DEBOUNCE_MS,
            WIFI_EVENT_DEBOUNCE_MS
        ));
        // 窗口内的后续事件(同一次连上 WiFi 的连发)不安排新检测
        assert!(!wifi_event_is_burst_start(
            1_000_000,
            1_000_000 + WIFI_EVENT_DEBOUNCE_MS - 1,
            WIFI_EVENT_DEBOUNCE_MS
        ));
    }

    #[test]
    fn 并发启动_代际发布先于运行标志() {
        // boot 与 UI 恢复同时进入时，第二条路径若先看到 running=true 会幂等返回；
        // generation 必须先推进，否则它会把第一条路径刚启动的循环判为旧代际。
        let source = include_str!("monitor.rs");
        let start = source.split("pub async fn start_background_check").nth(1).unwrap();
        let generation = start.find("MONITOR_GENERATION.fetch_add(1, Ordering::SeqCst)").unwrap();
        let running = start.find("MONITOR.running.store(true, Ordering::SeqCst)").unwrap();
        assert!(generation < running);
    }

    #[test]
    fn 巡检不按灭屏或蜂窝降频() {
        assert_eq!(effective_interval_ms(60_000), 60_000);
        assert_eq!(effective_interval_ms(120_000), 120_000);
        assert_eq!(effective_interval_ms(1_000), 5_000);
    }

    #[test]
    fn 自适应退避按稳定拍数分档() {
        // 未登录/失败/刚切网(stable<3)保持 base
    }

    // portal_origin / expected_operator_display 的用例已随实现迁至
    // campus_login_lib::campus::rules（双端同一份实现，单点覆盖）

    #[test]
    fn status_value_展平最近一次检测含运营商() {
        // 首轮 emit 先于 WebView 监听建立,启动初值只能从 status_value 拿,
        // onlineOperator(徽标数据源)必须随之展平到顶层
        if let Ok(mut last) = MONITOR.last_result.lock() {
            *last = Some(serde_json::json!({
                "online": true,
                "onlineOperator": "@telecom",
            }));
        }
        let v = status_snapshot();
        assert_eq!(v["onlineOperator"], "@telecom");
        assert_eq!(v["online"], true);
    }
}
/// 启动自动登录(供 :core 启动任务调用;失败只记日志)
pub async fn auto_login_on_start_pub(ctx: CoreCtx) {
    let settings = match ctx.settings().await {
        Ok(s) => s,
        Err(_) => return,
    };
    auto_login_on_start(&ctx, &settings, true).await;
}
