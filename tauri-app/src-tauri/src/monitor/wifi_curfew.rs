//! WiFi 就寝守则执行器（桌面）。
//!
//! 窗口判定在 [`crate::config::wifi_curfew`]（双端共用的纯函数）；本模块只做
//! Windows 侧动作：把被阻断 SSID 的 WLAN profile 连接模式改成「手动」，并断开
//! 当前连接；出窗（或功能关闭）时按快照逐条还原成「自动」。
//!
//! 为什么改 profile 而不是每拍 `netsh wlan disconnect` 了事：系统 WLAN AutoConfig
//! 会在断线后立刻自动重连，光断开等于每 30s 踢一次用户、还残留半分钟在线。
//! 把这个 SSID 的连接模式改成手动后系统不再自动连，恢复时段再设回——用户名下
//! 其余 WiFi 的配置一概不碰。
//!
//! 断开的判据与 manual 化一致，都是 `ssid_blocked`（命中断开名单且不在放行
//! 名单）——只看「不在放行名单」就断会误伤一切未入名单的网络（2026-11-19
//! 修复：名单为空时用户连着的热点被每拍踢一次）。窗口内每分钟刷新附近
//! 网络，只对「已保存且当前可见」的放行网络发起连接；失败候选冷却一分钟
//! 后重新进入轮转，不会因一次失败整夜停摆。
//!
//! 位置服务关闭的机器上 `netsh wlan connect` 被位置隐私管控整条拦截（见
//! [connect_profile] 注释），切换改走 Win32 WlanConnect 直调——profile 模式
//! 不扫描、不在管控清单。`show profiles` / `show profile name=` /
//! `disconnect` 实测不受位置管控影响。
//!
//! 快照存在配置里（`wifiCurfewProfileRestore`）：程序退出/重启后仍能还原，
//! 与夜切的跃点快照同一模式（只记本功能亲手改过的 SSID，不按当前状态推断）。

use crate::config::Config;
use chrono::Datelike;
use tauri::{AppHandle, Manager};

/// 本功能亲手改过连接模式的 profile 及改动前的模式。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct ProfileSnapshot {
    ssid: String,
    /// 改动前模式："auto" | "manual"
    mode: String,
}

/// 解析快照。字段来自磁盘配置（用户可手工编辑，属系统边界），解析失败只记
/// 告警并按空处理——损坏的快照最多让 profile 停在手动，不会阻断主流程。
fn parse_snapshot(raw: &str) -> Vec<ProfileSnapshot> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(e) => {
            crate::log_warn!("wifi_curfew", "就寝守则快照解析失败({e})，按空处理: {raw}");
            Vec::new()
        }
    }
}

fn snapshot_json(entries: &[ProfileSnapshot]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    serde_json::to_string(entries).unwrap_or_default()
}

/// 先持久化原连接模式，再改系统 profile。顺序反过来时，进程在两次操作之间
/// 退出会留下没有恢复依据的手动配置。系统修改失败则回滚日志，避免下拍误以为
/// 已经改成手动而跳过。
fn disable_profile_with_journal<P, M>(
    snapshot: &mut Vec<ProfileSnapshot>,
    entry: ProfileSnapshot,
    mut persist: P,
    mutate: M,
) -> Result<(), String>
where
    P: FnMut(&[ProfileSnapshot]) -> Result<(), String>,
    M: FnOnce() -> Result<(), String>,
{
    snapshot.push(entry);
    if let Err(e) = persist(snapshot) {
        snapshot.pop();
        return Err(e);
    }
    if let Err(e) = mutate() {
        snapshot.pop();
        persist(snapshot).map_err(|persist_err| format!("{e}；快照回滚也失败: {persist_err}"))?;
        return Err(e);
    }
    Ok(())
}

/// 解码并合并 netsh 的 stdout/stderr，给失败信息用
fn netsh_detail(output: &std::process::Output) -> String {
    let mut text = crate::platform::console_output::decode_console_bytes(&output.stdout);
    text.push_str(&crate::platform::console_output::decode_console_bytes(
        &output.stderr,
    ));
    text.trim().to_string()
}

/// 已保存的 WLAN profile 名列表（用户配置文件，含组策略之外的普通配置）。
pub(crate) fn list_profiles() -> Result<Vec<String>, String> {
    let output = crate::network::discovery::new_command("netsh")
        .args(["wlan", "show", "profiles"])
        .output()
        .map_err(|e| format!("调用 netsh 失败: {e}"))?;
    if !output.status.success() {
        return Err(netsh_detail(&output));
    }
    let text = crate::platform::console_output::decode_console_bytes(&output.stdout);
    let mut names: Vec<String> = Vec::new();
    // 多块无线网卡时 netsh 会按接口分段列出，同一 SSID 可能重复出现；
    // 名单是勾选用的，重复条目只会让人以为有多条配置
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for line in text.lines() {
        let trimmed = line.trim();
        // 中英两版 netsh 输出的行前缀
        let rest = if let Some(r) = trimmed.strip_prefix("所有用户配置文件") {
            r
        } else if let Some(r) = trimmed.strip_prefix("All User Profile") {
            r
        } else {
            continue;
        };
        if let Some(colon) = rest.find(':') {
            let name = rest[colon + 1..].trim();
            if !name.is_empty() && seen.insert(name.to_lowercase()) {
                names.push(name.to_string());
            }
        }
    }
    Ok(names)
}

/// 读取某个 profile 当前的连接模式："auto" | "manual"；读不到返回 None。
fn read_connection_mode(ssid: &str) -> Result<Option<String>, String> {
    let output = crate::network::discovery::new_command("netsh")
        .args(["wlan", "show", "profile", &format!("name={ssid}")])
        .output()
        .map_err(|e| format!("调用 netsh 失败: {e}"))?;
    if !output.status.success() {
        return Err(netsh_detail(&output));
    }
    let text = crate::platform::console_output::decode_console_bytes(&output.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        let rest = if let Some(r) = trimmed.strip_prefix("Connection mode") {
            r
        } else if let Some(r) = trimmed.strip_prefix("连接模式") {
            r
        } else {
            continue;
        };
        let Some(colon) = rest.find(':') else {
            continue;
        };
        let value = rest[colon + 1..].trim().to_lowercase();
        if value.contains("auto") || value.contains("自动") {
            return Ok(Some("auto".to_string()));
        }
        if value.contains("manual") || value.contains("手动") {
            return Ok(Some("manual".to_string()));
        }
    }
    Ok(None)
}

fn set_connection_mode(ssid: &str, mode: &str) -> Result<(), String> {
    let output = crate::network::discovery::new_command("netsh")
        .args([
            "wlan",
            "set",
            "profileparameter",
            &format!("name={ssid}"),
            &format!("connectionmode={mode}"),
        ])
        .output()
        .map_err(|e| format!("调用 netsh 失败: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(netsh_detail(&output))
    }
}

/// 连到指定 profile（name 即 SSID；profile 必须已保存）。
///
/// 优先 Win32 WlanConnect 直调：netsh wlan connect 内部先调
/// WlanGetAvailableNetworkList 找目标，位置服务关闭时该 API 被位置隐私管控
/// 拦截（微软 wi-fi-access-location-changes 文档：无位置授权返回
/// ERROR_ACCESS_DENIED，管理员不豁免；2026-11-19 本机实测 netsh connect 直接
/// 失败），而 WlanConnect 不在管控清单——profile 模式不需要扫描列表。
/// FFI 层打不开句柄等失败回落 netsh（位置服务开启的机器上两路等价）。
fn connect_profile(ssid: &str) -> Result<(), String> {
    match connect_profile_via_api(ssid) {
        Ok(()) => Ok(()),
        Err(api_err) => {
            crate::log_debug!("wifi_curfew", "WlanConnect 直调未成({api_err})，回落 netsh");
            connect_profile_via_netsh(ssid)
        }
    }
}

fn connect_profile_via_netsh(ssid: &str) -> Result<(), String> {
    let output = crate::network::discovery::new_command("netsh")
        .args(["wlan", "connect", &format!("name={ssid}")])
        .output()
        .map_err(|e| format!("调用 netsh 失败: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(netsh_detail(&output))
    }
}

/// Win32 WlanConnect（profile 模式）直连已保存的无线网络。
///
/// 连接请求是异步受理的：返回成功只代表系统接受了请求，目标不可达时同样
/// 受理成功、随后连接失败——与 netsh 语义一致，由 tick 的 PENDING/FAILED
/// 状态机在下一拍判定真实结果。本函数不做扫描（这正是它不受位置管控的原因）。
fn connect_profile_via_api(ssid: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::NetworkManagement::WiFi::{
        dot11_BSS_type_any, wlan_connection_mode_profile, WlanCloseHandle, WlanConnect,
        WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WLAN_CONNECTION_PARAMETERS,
        WLAN_INTERFACE_INFO_LIST,
    };

    unsafe {
        let mut negotiated: u32 = 0;
        let mut handle = windows::Win32::Foundation::HANDLE::default();
        let rc = WlanOpenHandle(2, None, &mut negotiated, &mut handle);
        if rc != 0 {
            return Err(format!("WlanOpenHandle: {rc}"));
        }
        let mut if_list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        // 拿到接口后逐分支算完再统一释放，保证 close/free 一定执行
        let outcome: Result<(), String> = {
            let rc = WlanEnumInterfaces(handle, None, &mut if_list);
            if rc != 0 {
                Err(format!("WlanEnumInterfaces: {rc}"))
            } else if (*if_list).dwNumberOfItems == 0 {
                Err("没有无线接口".to_string())
            } else {
                let guid = (*if_list).InterfaceInfo[0].InterfaceGuid;
                let profile: Vec<u16> = ssid.encode_utf16().chain(std::iter::once(0)).collect();
                let params = WLAN_CONNECTION_PARAMETERS {
                    wlanConnectionMode: wlan_connection_mode_profile,
                    strProfile: PCWSTR(profile.as_ptr()),
                    pDot11Ssid: std::ptr::null_mut(),
                    pDesiredBssidList: std::ptr::null_mut(),
                    dot11BssType: dot11_BSS_type_any,
                    dwFlags: 0,
                };
                let rc = WlanConnect(handle, &guid, &params, None);
                if rc == 0 {
                    Ok(())
                } else {
                    Err(format!("WlanConnect: {rc}"))
                }
            }
        };
        if !if_list.is_null() {
            WlanFreeMemory(if_list.cast());
        }
        WlanCloseHandle(handle, None);
        outcome
    }
}

/// 主动刷新并读取当前可见的 SSID。WlanScan 是异步的，给驱动一个短暂窗口
/// 后再取列表；本函数只运行在线程池里，不阻塞 UI。
fn scan_available_ssids() -> Result<Vec<String>, String> {
    use windows::Win32::NetworkManagement::WiFi::{
        WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
        WlanOpenHandle, WlanScan, WLAN_AVAILABLE_NETWORK_LIST, WLAN_INTERFACE_INFO_LIST,
    };

    unsafe {
        let mut negotiated: u32 = 0;
        let mut handle = windows::Win32::Foundation::HANDLE::default();
        let rc = WlanOpenHandle(2, None, &mut negotiated, &mut handle);
        if rc != 0 {
            return Err(format!("WlanOpenHandle: {rc}"));
        }
        let mut interfaces: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let mut available: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        let outcome = (|| {
            let rc = WlanEnumInterfaces(handle, None, &mut interfaces);
            if rc != 0 {
                return Err(format!("WlanEnumInterfaces: {rc}"));
            }
            if (*interfaces).dwNumberOfItems == 0 {
                return Err("没有无线接口".to_string());
            }
            let guid = (*interfaces).InterfaceInfo[0].InterfaceGuid;
            let scan_rc = WlanScan(handle, &guid, None, None, None);
            if scan_rc != 0 {
                return Err(format!("WlanScan: {scan_rc}"));
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
            let list_rc = WlanGetAvailableNetworkList(handle, &guid, 0, None, &mut available);
            if list_rc != 0 {
                return Err(format!("WlanGetAvailableNetworkList: {list_rc}"));
            }
            let count = (*available).dwNumberOfItems as usize;
            let networks = std::slice::from_raw_parts((*available).Network.as_ptr(), count);
            let mut seen = std::collections::HashSet::new();
            let mut ssids = Vec::new();
            for network in networks {
                let len =
                    (network.dot11Ssid.uSSIDLength as usize).min(network.dot11Ssid.ucSSID.len());
                if len == 0 {
                    continue;
                }
                let ssid = String::from_utf8_lossy(&network.dot11Ssid.ucSSID[..len]).into_owned();
                if seen.insert(ssid.to_lowercase()) {
                    ssids.push(ssid);
                }
            }
            Ok(ssids)
        })();
        if !available.is_null() {
            WlanFreeMemory(available.cast());
        }
        if !interfaces.is_null() {
            WlanFreeMemory(interfaces.cast());
        }
        WlanCloseHandle(handle, None);
        outcome
    }
}

/// 就寝守则的用户可见告警去重标记（num_days_from_ce；i32::MIN = 从未提醒）：
/// 全候选失败静默期每日一次提醒。此前静默期只有 debug 日志，放行网络连不上
/// （热点改名/不在范围/profile 失效）整夜无感，用户次日只看到"夜间没切过去"
/// 却无从归因（2026-11-18 实测：67 条失败日志全部静默于日志文件，无任何通知）。
static CURFEW_ALL_FAILED_WARN_DAY: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new(i32::MIN);

/// 每天至多一次的就寝守则提醒（swap 当日去重，跨天自动重置）。
fn notify_curfew_issue_once_per_day(app_handle: &AppHandle, title: &str, body: &str) {
    let today = chrono::Local::now().num_days_from_ce();
    if CURFEW_ALL_FAILED_WARN_DAY.swap(today, std::sync::atomic::Ordering::AcqRel) == today {
        return;
    }
    crate::infra::notification::emit_notification(app_handle, title, body, "mascot-alert");
}

const CONNECT_RETRY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);
type FailedAttempt = (String, std::time::Instant);

/// 放行目标按名单顺序轮转；每次请求只冷却一分钟，不再整窗永久失败。
static CONNECT_CURSOR: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static CONNECT_FAILED: std::sync::Mutex<Vec<FailedAttempt>> = std::sync::Mutex::new(Vec::new());
static CONNECT_PENDING: std::sync::Mutex<Option<FailedAttempt>> = std::sync::Mutex::new(None);
static NEXT_REFRESH: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// 只抑制最近一分钟内失败的目标；到期后重新可见、可连接。
fn filter_failed_at(
    candidates: Vec<String>,
    failed: &[FailedAttempt],
    now: std::time::Instant,
) -> Vec<String> {
    candidates
        .into_iter()
        .filter(|candidate| {
            let lower = candidate.to_lowercase();
            !failed.iter().any(|(ssid, attempted_at)| {
                ssid == &lower
                    && now
                        .checked_duration_since(*attempted_at)
                        .is_some_and(|age| age < CONNECT_RETRY_INTERVAL)
            })
        })
        .collect()
}

fn connect_failed_snapshot() -> Vec<FailedAttempt> {
    CONNECT_FAILED
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

fn push_failed_at(ssid: &str, attempted_at: std::time::Instant) {
    let lower = ssid.to_lowercase();
    let mut failed = CONNECT_FAILED.lock().unwrap_or_else(|e| e.into_inner());
    failed.retain(|(failed_ssid, _)| failed_ssid != &lower);
    failed.push((lower, attempted_at));
}

fn set_pending(ssid: &str, attempted_at: std::time::Instant) {
    *CONNECT_PENDING.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((ssid.to_string(), attempted_at));
}

fn mark_failed(ssid: &str, attempted_at: std::time::Instant) {
    push_failed_at(ssid, attempted_at);
    let mut pending = CONNECT_PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if pending
        .as_ref()
        .is_some_and(|(pending_ssid, _)| pending_ssid == ssid)
    {
        *pending = None;
    }
}

fn take_pending_and_mark_failed() {
    let pending = CONNECT_PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some((ssid, attempted_at)) = pending {
        push_failed_at(&ssid, attempted_at);
    }
}

/// 30 秒的调度拍只在到期那一拍扫描和发起连接，确保每分钟最多一次。
fn refresh_due(now: std::time::Instant) -> bool {
    let mut next = NEXT_REFRESH.lock().unwrap_or_else(|e| e.into_inner());
    if next.is_some_and(|deadline| now < deadline) {
        return false;
    }
    *next = Some(now + CONNECT_RETRY_INTERVAL);
    true
}

fn reset_connect_state() {
    *CONNECT_CURSOR.lock().unwrap_or_else(|e| e.into_inner()) = 0;
    CONNECT_FAILED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    *CONNECT_PENDING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *NEXT_REFRESH.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// 放行名单里那些「系统已保存、可以直接连」的候选，保持名单顺序。
fn connect_candidates(saved: &[String], allowed: &[String]) -> Vec<String> {
    allowed
        .iter()
        .filter(|a| a.as_str() != "*")
        .filter(|a| saved.iter().any(|s| s.eq_ignore_ascii_case(a)))
        .cloned()
        .collect()
}

/// 已保存不代表热点此刻在附近；只对本轮扫描实际可见的候选调用 WlanConnect。
fn visible_connect_candidates(
    saved: &[String],
    allowed: &[String],
    visible: &[String],
) -> Vec<String> {
    connect_candidates(saved, allowed)
        .into_iter()
        .filter(|candidate| {
            visible
                .iter()
                .any(|ssid| ssid.eq_ignore_ascii_case(candidate))
        })
        .collect()
}

fn disconnect_current() -> Result<(), String> {
    let output = crate::network::discovery::new_command("netsh")
        .args(["wlan", "disconnect"])
        .output()
        .map_err(|e| format!("调用 netsh 失败: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(netsh_detail(&output))
    }
}

/// 单拍执行。`now_minutes`/`weekday` 由调用方按本地时间给出（与夜切同一份换算）。
///
/// 阻塞调用（netsh 子进程与 WLAN 扫描），调用方须走阻塞线程池。
pub fn tick(app_handle: &AppHandle, config: &Config, weekday: u32, now_minutes: u32) {
    let in_window = crate::config::wifi_curfew::in_curfew_window(
        weekday,
        now_minutes,
        config.night_restore_minutes,
    );
    // 提前准备：切换时刻前 night_prepare_minutes 分钟内进入准备窗口。
    // 准备与执行共用时段判定，但动作权限按阶段分开（见 config::wifi_curfew::CurfewPhase）。
    // 出站切换本身仍按原时刻执行（见 monitor::scheduled）
    let preparing = crate::config::wifi_curfew::in_prepare_window(
        weekday,
        now_minutes,
        config.night_prepare_minutes,
        config.night_restore_minutes,
    );
    let phase = crate::config::wifi_curfew::curfew_phase(in_window, preparing);
    let active =
        config.enable_wifi_curfew && phase != crate::config::wifi_curfew::CurfewPhase::Outside;
    if phase == crate::config::wifi_curfew::CurfewPhase::Prepare {
        crate::log_info!(
            "wifi_curfew",
            "就寝守则: 进入提前准备窗口（切换前 {} 分钟）：预检放行网络，未连接时提前补位，不打断当前连接",
            crate::config::wifi_curfew::prepare_lead_minutes(config.night_prepare_minutes)
        );
    }
    let mut snapshot = parse_snapshot(&config.wifi_curfew_profile_restore);

    if !active {
        // 出窗：切换轮转与失败记录归零，下一晚从名单第一个重新试
        reset_connect_state();
        if snapshot.is_empty() {
            return;
        }
        restore_all(app_handle, &snapshot);
        return;
    }

    // 窗口内：先确保排除列表里「已保存」的 profile 全部改成手动（覆盖跨设备
    // 切换、用户手动连回的场景），再断开当前连接
    let profiles = match list_profiles() {
        Ok(v) => v,
        Err(e) => {
            crate::log_warn!("wifi_curfew", "读取 WLAN 配置列表失败，本拍跳过: {e}");
            return;
        }
    };
    // 禁用断开名单（改手动连接）只在正式窗口执行；准备窗口绝不动用户正在用的网络。
    // 阶段门控用空切片表达：准备窗口不进入任何 manual 化迭代
    let profiles_to_block: &[String] = if crate::config::wifi_curfew::destructive_allowed(phase) {
        &profiles
    } else {
        &[]
    };
    for ssid in profiles_to_block {
        if !crate::config::wifi_curfew::ssid_blocked(
            &config.wifi_curfew_excluded,
            &config.wifi_curfew_allowed,
            ssid,
        ) {
            continue;
        }
        if snapshot.iter().any(|entry| &entry.ssid == ssid) {
            // 已有日志不等于系统仍是手动：上次可能在「写日志 → 改 profile」之间
            // 崩溃，用户也可能在窗口内改回自动。已有日志时只需幂等校正，不改原模式。
            match read_connection_mode(ssid) {
                Ok(Some(mode)) if mode == "manual" => {}
                Ok(Some(_)) => {
                    if let Err(e) = set_connection_mode(ssid, "manual") {
                        crate::log_warn!("wifi_curfew", "校正 {ssid} 为手动连接失败: {e}");
                    }
                }
                Ok(None) => crate::log_warn!("wifi_curfew", "读不到 {ssid} 的连接模式，无法校正"),
                Err(e) => crate::log_warn!("wifi_curfew", "读取 {ssid} 配置失败: {e}"),
            }
            continue;
        }
        match read_connection_mode(ssid) {
            Ok(Some(mode)) if mode == "manual" => {
                // 用户本来就设了手动：不改，也不替用户决定出窗后改成自动。
                continue;
            }
            Ok(Some(mode)) => {
                let entry = ProfileSnapshot {
                    ssid: ssid.clone(),
                    mode: mode.clone(),
                };
                let result = disable_profile_with_journal(
                    &mut snapshot,
                    entry,
                    |entries| persist_snapshot(app_handle, entries),
                    || set_connection_mode(ssid, "manual"),
                );
                match result {
                    Ok(()) => crate::log_info!(
                        "wifi_curfew",
                        "就寝守则: {ssid} 改为手动连接（原 {mode}，恢复快照已先落盘）"
                    ),
                    Err(e) => crate::log_warn!("wifi_curfew", "把 {ssid} 设为手动连接失败: {e}"),
                }
            }
            Ok(None) => crate::log_warn!("wifi_curfew", "读不到 {ssid} 的连接模式，跳过"),
            Err(e) => crate::log_warn!("wifi_curfew", "读取 {ssid} 配置失败: {e}"),
        }
    }
    // 断开的判据与上面 manual 化循环一致（ssid_blocked：命中断开名单且不在
    // 放行名单）。此前这里只看「不在放行名单」就断——名单都空或只配放行时，
    // 用户连着的热点每拍被踢一次、再被系统按 auto 配置重连，表现为「开启管控
    // 后连着的热点自己断开」（2026-11-19 修复）。
    let current = match crate::network::subnet::get_wireless_ssid() {
        Ok(v) => v,
        Err(e) => {
            // 读不到就不知道要切谁，本拍不动——乱切可能把正在用的放行网络踢掉
            crate::log_warn!("wifi_curfew", "查询当前 WiFi 失败，本拍不切换: {e}");
            return;
        }
    };
    let already_allowed = current
        .as_deref()
        .is_some_and(|s| crate::config::wifi_curfew::ssid_allowed(&config.wifi_curfew_allowed, s));
    if already_allowed {
        // 已连放行网络：窗口目标达成，切换轮转与失败记录归零——之后网络掉线
        // 再进来，每个候选都还有完整的尝试机会
        reset_connect_state();
        return;
    }
    // 准备窗口：有连接（含断开名单，用户仍在合法用网）时不打断，仅预检待命；
    // 完全未连接时才落入下方补位连接，让到点切换零成本。
    if phase == crate::config::wifi_curfew::CurfewPhase::Prepare
        && !crate::config::wifi_curfew::prepare_connect_allowed(current.as_deref())
    {
        crate::log_debug!(
            "wifi_curfew",
            "准备窗口: 当前仍有连接，仅预检待命，到点才断开"
        );
        return;
    }
    // 上一拍发过连接请求却仍没连上放行网络：短暂冷却，下一分钟重试
    take_pending_and_mark_failed();

    let blocked = current.as_deref().is_some_and(|s| {
        crate::config::wifi_curfew::ssid_blocked(
            &config.wifi_curfew_excluded,
            &config.wifi_curfew_allowed,
            s,
        )
    });
    if let Some(ssid) = current.as_deref().filter(|_| blocked) {
        match disconnect_current() {
            Ok(()) => crate::log_info!("wifi_curfew", "就寝守则: 已断开 {ssid}"),
            Err(e) => crate::log_warn!("wifi_curfew", "断开 {ssid} 失败: {e}"),
        }
    }

    // 放行网络只在每分钟刷新拍尝试；中间 30 秒拍仍执行上面的手动化与断开，
    // 但不会重复打断连接握手。
    let now = std::time::Instant::now();
    if !refresh_due(now) {
        return;
    }
    let saved_candidates = connect_candidates(&profiles, &config.wifi_curfew_allowed);
    if saved_candidates.is_empty() {
        if !config.wifi_curfew_allowed.is_empty() {
            crate::log_warn!(
                "wifi_curfew",
                "放行名单里的网络在本机都没有保存过，无法自动连接: {:?}",
                config.wifi_curfew_allowed
            );
            notify_curfew_issue_once_per_day(
                app_handle,
                "WiFi 就寝守则未生效",
                &format!(
                    "放行名单 {:?} 里的网络在本机都没有保存过（未连过一次），无法自动连接；请先在系统 WLAN 设置里连接一次",
                    config.wifi_curfew_allowed
                ),
            );
        }
        return;
    }
    let (visible_candidates, scan_refreshed) = match scan_available_ssids() {
        Ok(ssids) => {
            crate::log_debug!(
                "wifi_curfew",
                "已刷新附近 WLAN 列表，共 {} 个 SSID",
                ssids.len()
            );
            (
                visible_connect_candidates(&profiles, &config.wifi_curfew_allowed, &ssids),
                true,
            )
        }
        Err(e) => {
            crate::log_warn!("wifi_curfew", "刷新附近 WLAN 列表失败，下一分钟重试: {e}");
            notify_curfew_issue_once_per_day(
                app_handle,
                "WiFi 列表刷新失败",
                "Windows 拒绝了 WLAN 扫描，将每分钟重试。请开启定位服务及本应用位置权限；期间会按已保存的放行 profile 尝试直连",
            );
            // WlanConnect(profile) 不受位置管控。扫描不可用时仍按分钟尝试
            // 已保存的放行网络；当前连着中立网络也不能绕过放行目标。
            crate::log_debug!(
                "wifi_curfew",
                "使用已保存放行 profile 降级直连，等待系统确认目标是否可用"
            );
            (saved_candidates, false)
        }
    };
    if visible_candidates.is_empty() {
        crate::log_debug!(
            "wifi_curfew",
            "本轮未发现可连接的放行网络，下一分钟继续刷新"
        );
        return;
    }
    let candidates = filter_failed_at(visible_candidates, &connect_failed_snapshot(), now);
    if candidates.is_empty() {
        crate::log_debug!("wifi_curfew", "可见放行网络仍在短暂冷却中，下一分钟重试");
        return;
    }
    let index = {
        let mut cursor = CONNECT_CURSOR.lock().unwrap_or_else(|e| e.into_inner());
        let index = *cursor % candidates.len();
        *cursor = cursor.wrapping_add(1);
        index
    };
    let target = &candidates[index];
    match connect_profile(target) {
        Ok(()) => {
            set_pending(target, now);
            let source = if scan_refreshed {
                "当前扫描可见"
            } else {
                "已保存 profile 降级"
            };
            crate::log_info!("wifi_curfew", "就寝守则: 已请求连接{source}的放行网络 {target}");
        }
        Err(e) => {
            mark_failed(target, now);
            crate::log_warn!(
                "wifi_curfew",
                "连接放行网络 {target} 失败，下一分钟重试: {e}"
            );
        }
    }
}

/// 按快照逐条还原连接模式。每成功一条就立即收缩磁盘快照；失败项保留到
/// 下一拍或下次启动继续重试。
fn restore_all(app_handle: &AppHandle, snapshot: &[ProfileSnapshot]) {
    let mut remaining = snapshot.to_vec();
    for entry in snapshot {
        match set_connection_mode(&entry.ssid, &entry.mode) {
            Ok(()) => {
                crate::log_info!(
                    "wifi_curfew",
                    "就寝守则: {} 还原为 {}",
                    entry.ssid,
                    entry.mode
                );
                if let Some(index) = remaining.iter().position(|item| item == entry) {
                    remaining.remove(index);
                }
                if let Err(e) = persist_snapshot(app_handle, &remaining) {
                    crate::log_warn!("wifi_curfew", "恢复快照落盘失败，下拍重试: {e}");
                    break;
                }
            }
            Err(e) => crate::log_warn!("wifi_curfew", "还原 {} 连接模式失败: {e}", entry.ssid),
        }
    }
}

/// 快照必须先成功落盘，调用方才允许改系统 profile。
fn persist_snapshot(app_handle: &AppHandle, entries: &[ProfileSnapshot]) -> Result<(), String> {
    let json = snapshot_json(entries);
    let state = app_handle.state::<crate::infra::state::AppState>();
    crate::config::persist::mutate_config_and_save(app_handle, &state, |config| {
        config.wifi_curfew_profile_restore = json;
        Ok(())
    })
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_keep_order_and_drop_unknown() {
        let saved = vec!["Dorm-5G".to_string(), "campus".to_string()];
        let allowed = vec![
            "not-saved".to_string(),
            "dorm-5g".to_string(),
            "*".to_string(),
            "campus".to_string(),
        ];
        // 没保存过的连不上、`*` 不是网络名：都跳过，顺序按放行名单
        assert_eq!(
            connect_candidates(&saved, &allowed),
            vec!["dorm-5g".to_string(), "campus".to_string()]
        );
        assert!(connect_candidates(&saved, &[]).is_empty());
    }

    #[test]
    fn filter_failed_drops_failed_candidates_case_insensitively() {
        let candidates = vec!["Dorm-5G".to_string(), "campus".to_string()];
        let now = std::time::Instant::now();
        let failed = vec![("dorm-5g".to_string(), now)];
        assert_eq!(
            filter_failed_at(candidates, &failed, now),
            vec!["campus".to_string()]
        );
        assert_eq!(
            filter_failed_at(vec!["campus".to_string()], &failed, now).len(),
            1
        );
    }

    #[test]
    fn filter_failed_matches_non_ascii_ssids() {
        let now = std::time::Instant::now();
        let failed = vec![("网络ａ".to_string(), now)];
        assert!(filter_failed_at(vec!["网络Ａ".to_string()], &failed, now).is_empty());
        assert_eq!(
            filter_failed_at(vec!["网络Ｂ".to_string()], &failed, now),
            vec!["网络Ｂ".to_string()]
        );
    }

    #[test]
    #[ignore = "需 Windows 无线环境：验证位置服务关闭时 WlanConnect 直调不被位置管控拦截"]
    fn wlan_connect_api_works_without_location() {
        // 对已保存 profile 发起 profile 模式连接是幂等无害的：已连着时等于重连，
        // 不可达时只是受理后失败，不动其它网络
        let profiles = list_profiles().expect("netsh show profiles 应可用（不受位置管控）");
        let target = profiles
            .first()
            .cloned()
            .expect("本机应有已保存的无线 profile");
        connect_profile_via_api(&target)
            .unwrap_or_else(|e| panic!("WlanConnect 直调失败（位置管控或驱动问题）: {e}"));
    }

    #[test]
    #[ignore = "需 Windows 无线环境：主动扫描附近 WLAN，不修改连接状态"]
    fn wlan_scan_lists_available_networks() {
        let ssids = scan_available_ssids().unwrap_or_else(|e| panic!("WLAN 主动扫描失败: {e}"));
        println!("扫描到 {} 个附近 SSID", ssids.len());
    }

    #[test]
    fn snapshot_roundtrip() {
        let entries = vec![
            ProfileSnapshot {
                ssid: "i-wxxy".to_string(),
                mode: "auto".to_string(),
            },
            ProfileSnapshot {
                ssid: "iwxxy-2".to_string(),
                mode: "manual".to_string(),
            },
        ];
        let json = snapshot_json(&entries);
        assert_eq!(parse_snapshot(&json), entries);
    }

    #[test]
    fn empty_snapshot_serializes_to_empty_string() {
        assert_eq!(snapshot_json(&[]), "");
        assert!(parse_snapshot("").is_empty());
    }

    #[test]
    fn corrupt_snapshot_is_ignored() {
        assert!(parse_snapshot("not json").is_empty());
    }

    #[test]
    fn visible_candidates_require_saved_and_currently_visible() {
        let saved = vec!["Dorm-5G".to_string(), "Offline".to_string()];
        let allowed = vec![
            "Dorm-5G".to_string(),
            "Offline".to_string(),
            "Unsaved".to_string(),
        ];
        let visible = vec!["dorm-5g".to_string(), "Unsaved".to_string()];
        assert_eq!(
            visible_connect_candidates(&saved, &allowed, &visible),
            vec!["Dorm-5G".to_string()]
        );
    }

    #[test]
    fn failed_candidate_rejoins_after_one_minute() {
        let attempted_at = std::time::Instant::now();
        let failed = vec![("dorm-5g".to_string(), attempted_at)];
        let candidates = vec!["Dorm-5G".to_string()];
        assert!(filter_failed_at(
            candidates.clone(),
            &failed,
            attempted_at + std::time::Duration::from_secs(30)
        )
        .is_empty());
        assert_eq!(
            filter_failed_at(
                candidates,
                &failed,
                attempted_at + std::time::Duration::from_secs(60)
            ),
            vec!["Dorm-5G".to_string()]
        );
    }

    #[test]
    fn profile_journal_is_durable_before_system_mutation() {
        let events = std::cell::RefCell::new(Vec::new());
        let mut snapshot = Vec::new();
        let entry = ProfileSnapshot {
            ssid: "campus".to_string(),
            mode: "auto".to_string(),
        };
        disable_profile_with_journal(
            &mut snapshot,
            entry,
            |entries| {
                events
                    .borrow_mut()
                    .push(format!("persist:{}", entries.len()));
                Ok(())
            },
            || {
                events.borrow_mut().push("mutate".to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(events.into_inner(), vec!["persist:1", "mutate"]);
    }

    #[test]
    fn profile_is_not_mutated_when_journal_save_fails() {
        let mut snapshot = Vec::new();
        let entry = ProfileSnapshot {
            ssid: "campus".to_string(),
            mode: "auto".to_string(),
        };
        let mut mutated = false;
        let result = disable_profile_with_journal(
            &mut snapshot,
            entry,
            |_| Err("disk full".to_string()),
            || {
                mutated = true;
                Ok(())
            },
        );
        assert_eq!(result, Err("disk full".to_string()));
        assert!(!mutated);
        assert!(snapshot.is_empty());
    }

    #[test]
    fn disconnecting_never_deletes_wlan_profiles_or_passwords() {
        // 断开只允许把 profile 的连接模式改成 manual（出窗还原回原模式），
        // 绝不删除 profile——删了用户就得重输 WiFi 密码。
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/monitor/wifi_curfew.rs"
        ))
        .expect("必须能读取 wifi_curfew.rs");
        // 只扫生产代码：本测试自身的被禁字样也在同一文件里，扫全文会自指恒红
        let prod = match src.find("
mod tests {") {
            Some(end) => &src[..end],
            None => src.as_str(),
        };
        for banned in [
            "WlanDeleteProfile",
            "DeleteProfile",
            "delete_profile",
            "remove_profile",
        ] {
            assert!(
                !prod.contains(banned),
                "出现 {banned}：就寝守则不得删除 WLAN profile（会丢密码），只允许改连接模式"
            );
        }
    }
}
