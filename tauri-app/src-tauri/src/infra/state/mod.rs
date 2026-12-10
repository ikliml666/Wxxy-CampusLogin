pub mod store;
pub mod network;
pub mod exit;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use crate::config::model::Config;
#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
pub(crate) use store::ConfigStore;
#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
use network::NetworkState;
#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
use exit::ExitStateStore;
#[cfg(all(desktop, feature = "desktop-app"))]
use crate::infra::task_manager::BackgroundTaskManager;

pub const AUTO_EXIT_DELAY_MS: u64 = 20000;
pub const CANCEL_EXIT_SHORTCUT: &str = "CommandOrControl+Shift+C";

pub struct TaskLock {
    flag: AtomicBool,
}

pub struct TaskGuard<'a> {
    lock: &'a TaskLock,
}

impl Default for TaskLock {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskLock {
    pub fn new() -> Self {
        Self { flag: AtomicBool::new(false) }
    }

    pub fn try_acquire(&self) -> Option<TaskGuard<'_>> {
        if self.flag.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_ok() {
            Some(TaskGuard { lock: self })
        } else {
            None
        }
    }

    pub fn is_active(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    /// 强制释放锁，仅供测试使用。
    #[cfg(test)]
    pub fn force_release(&self) {
        self.flag.store(false, Ordering::Release);
    }
}

impl Drop for TaskGuard<'_> {
    fn drop(&mut self) {
        self.lock.flag.store(false, Ordering::Release);
    }
}

pub use crate::account::identity::{sanitize_account_id, validate_account_name};

pub struct TaskFlags {
    pub is_checking: TaskLock,
    pub is_logging_in: TaskLock,
    pub is_logging_out: TaskLock,
    pub is_quality_checking: TaskLock,
    pub is_downloading: TaskLock,
}

/// 定时动作（定时登录/定时注销，monitor::scheduled）当日触发标记。
/// 存当日序号（`num_days_from_ce()`），跨天值变化即视为未执行；
/// 初始 `i32::MIN` 表示从未触发。与 auto_auth 的冷却/重连计数互不共享。
pub struct ScheduledFired {
    pub login_day: AtomicI32,
    pub logout_day: AtomicI32,
    /// 定时登录失败补试：补试归属日（num_days_from_ce）与当日已补试次数。
    /// 定时登录失败不立即消耗当日额度（login_day 不置位），按拍间隔有限补试
    /// （见 monitor::scheduled 的 SCHEDULED_LOGIN_MAX_RETRIES），避免登录时段
    /// 刚开的瞬时失败导致当日直接放弃。成功/补试用尽/跨天自动复位。
    pub login_retry_day: AtomicI32,
    pub login_retry_count: AtomicU32,
}

impl Default for ScheduledFired {
    fn default() -> Self {
        Self::new()
    }
}

impl ScheduledFired {
    pub fn new() -> Self {
        Self {
            login_day: AtomicI32::new(i32::MIN),
            logout_day: AtomicI32::new(i32::MIN),
            login_retry_day: AtomicI32::new(i32::MIN),
            login_retry_count: AtomicU32::new(0),
        }
    }

    /// 记录一次当日定时登录补试并返回当日累计次数（跨天自动归零后计数）
    pub fn bump_login_retry(&self, day: i32) -> u32 {
        if self.login_retry_day.load(Ordering::Acquire) != day {
            self.login_retry_day.store(day, Ordering::Release);
            self.login_retry_count.store(0, Ordering::Release);
        }
        self.login_retry_count.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// 清零补试计数（定时登录最终成功/放弃时调用）
    pub fn reset_login_retry(&self) {
        self.login_retry_count.store(0, Ordering::Release);
    }
}

/// 巡检会话状态（原 `monitor/background_check.rs` 的三个模块级静态）。
///
/// 迁入 AppState 的原因：三者此前是模块静态——测试之间会残留、无法整份构造，且
/// `restore_silent_pass` 由 `monitor/outbound_night` 跨模块写、没有单一所有者。
/// 迁入后每个 `AppState::new()` 自带一份，测试直接构造实例即可隔离，不需要全局
/// reset 或串行锁；跨模块只能经语义方法写入，不暴露可直写的原子量。
/// 打包布局：低 48 位存毫秒（上限约 8925 年，远超 1 小时配置上限），高 16 位存来源码
const BACKGROUND_INTERVAL_MS_MASK: u64 = (1 << 48) - 1;
const BACKGROUND_INTERVAL_REASON_SHIFT: u32 = 48;

pub struct CheckSession {
    /// 夜间出站还原后「静默期内持续放行」标记（还原成功时 arm，离开静默期清除）
    restore_silent_pass: AtomicBool,
    /// 静默期被跳过、结束后需补一拍只读检测（置位与消费都在巡检内，一次性）
    silent_exit_pending: AtomicBool,
    /// IP 冲突自动修复的当日闸：存 `num_days_from_ce`，`i32::MIN` = 从未修过
    conflict_fix_day: AtomicI32,
    /// 巡检下一拍实际生效间隔 + 来源码打包（低 48 位毫秒、高 16 位来源）。
    /// 打成一个原子量，避免读数时撞上「新毫秒 + 旧来源」的撕裂窗口。
    background_interval_packed: AtomicU64,
}

impl Default for CheckSession {
    fn default() -> Self {
        Self::new()
    }
}

impl CheckSession {
    pub fn new() -> Self {
        Self {
            restore_silent_pass: AtomicBool::new(false),
            silent_exit_pending: AtomicBool::new(false),
            conflict_fix_day: AtomicI32::new(i32::MIN),
            background_interval_packed: AtomicU64::new(0),
        }
    }

    /// 记录巡检下一拍实际生效间隔与来源码。
    ///
    /// 面板必须能看到「实际在按哪个间隔跑」——用户设置值只代表基准，成功退避与
    /// 轻量化都会改变真实节奏，只显示设置值会让差异无法解释。
    pub fn set_background_interval(&self, ms: u64, reason_code: u8) {
        let packed = (ms & BACKGROUND_INTERVAL_MS_MASK)
            | ((reason_code as u64 & 0xFF) << BACKGROUND_INTERVAL_REASON_SHIFT);
        self.background_interval_packed.store(packed, Ordering::Release);
    }

    /// 读取巡检实际生效间隔（毫秒）与来源码；未计算过时 ms 为 0
    pub fn background_interval(&self) -> (u64, u8) {
        let packed = self.background_interval_packed.load(Ordering::Acquire);
        (
            packed & BACKGROUND_INTERVAL_MS_MASK,
            ((packed >> BACKGROUND_INTERVAL_REASON_SHIFT) & 0xFF) as u8,
        )
    }

    pub fn restore_silent_pass(&self) -> bool {
        self.restore_silent_pass.load(Ordering::Acquire)
    }

    /// 夜间出站还原成功后置位：本轮静默期的剩余时段全部放行，直到离开静默期
    pub fn arm_restore_silent_pass(&self) {
        self.restore_silent_pass.store(true, Ordering::Release);
    }

    pub fn clear_restore_silent_pass(&self) {
        self.restore_silent_pass.store(false, Ordering::Release);
    }

    pub fn silent_exit_pending(&self) -> bool {
        self.silent_exit_pending.load(Ordering::Acquire)
    }

    /// 静默期整轮跳过时置位：离开静默期后补一拍只读检测
    pub fn arm_silent_exit_pending(&self) {
        self.silent_exit_pending.store(true, Ordering::Release);
    }

    /// 取出补检待办并清除（一次性消费：第二个调用者拿到 false）
    pub fn take_silent_exit_pending(&self) -> bool {
        self.silent_exit_pending.swap(false, Ordering::AcqRel)
    }

    pub fn conflict_fix_day(&self) -> i32 {
        self.conflict_fix_day.load(Ordering::Acquire)
    }

    /// 尝试占用当日 IP 冲突修复额度：同一本地日只放行一次，跨天/时钟回拨放行一次。
    /// 判定与写入是同一个原子操作，避免并发巡检各自认为"今天还没修过"。
    pub fn try_claim_conflict_fix(&self, today: i32) -> bool {
        self.conflict_fix_day.swap(today, Ordering::AcqRel) != today
    }
}

/// 更新与通知相关统计字段
///
/// 将原 AppState 顶层的 4 个原子标志合并为语义内聚的子结构体。
/// 所有字段保持原有原子语义（Acquire/Release/Relaxed ordering）。
pub struct UpdateStats {
    pub update_notified: AtomicBool,
    pub last_disabled_notification_ms: AtomicU64,
    pub last_network_change_notification_ms: AtomicU64,
    pub last_render_heartbeat_ms: AtomicU64,
    /// WebView 恢复动作（reload）滑动窗口起点 epoch ms（app/webview_recovery.rs），
    /// 0 表示尚未触发过恢复
    pub webview_recovery_window_start_ms: AtomicU64,
    /// 当前恢复窗口内已执行的 reload 次数
    pub webview_recovery_count: AtomicU32,
    /// 自动启用被禁适配器：上次尝试时间 epoch ms（adapter_watch），0 表示从未尝试
    pub auto_enable_last_attempt_ms: AtomicU64,
    /// 自动启用连续失败次数（退避输入；成功或手选适配器全部恢复时清零）
    pub auto_enable_failure_count: AtomicU32,
}

impl Default for UpdateStats {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateStats {
    pub fn new() -> Self {
        Self {
            update_notified: AtomicBool::new(false),
            last_disabled_notification_ms: AtomicU64::new(0),
            last_network_change_notification_ms: AtomicU64::new(0),
            last_render_heartbeat_ms: AtomicU64::new(0),
            webview_recovery_window_start_ms: AtomicU64::new(0),
            webview_recovery_count: AtomicU32::new(0),
            auto_enable_last_attempt_ms: AtomicU64::new(0),
            auto_enable_failure_count: AtomicU32::new(0),
        }
    }
}

#[cfg(all(desktop, feature = "desktop-app"))]
pub struct AppState {
    pub config: ConfigStore,
    pub tasks: TaskFlags,
    pub task_manager: BackgroundTaskManager,
    pub network: NetworkState,
    pub exit: ExitStateStore,
    pub update_stats: UpdateStats,
    pub scheduled: ScheduledFired,
    pub check: CheckSession,
}

#[cfg(all(desktop, feature = "desktop-app"))]
impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(all(desktop, feature = "desktop-app"))]
impl AppState {
    pub fn new() -> Self {
        Self {
            config: ConfigStore::new(Config::default()),
            tasks: TaskFlags {
                is_checking: TaskLock::new(),
                is_logging_in: TaskLock::new(),
                is_logging_out: TaskLock::new(),
                is_quality_checking: TaskLock::new(),
                is_downloading: TaskLock::new(),
            },
            task_manager: BackgroundTaskManager::new(),
            network: NetworkState::new(),
            exit: ExitStateStore::new(),
            update_stats: UpdateStats::new(),
            scheduled: ScheduledFired::new(),
            check: CheckSession::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_lock_acquire_and_release() {
        let lock = TaskLock::new();
        assert!(!lock.is_active());
        let guard = lock.try_acquire().unwrap();
        assert!(lock.is_active());
        drop(guard);
        assert!(!lock.is_active());
    }

    #[test]
    fn task_lock_rejects_second_acquire() {
        let lock = TaskLock::new();
        let _guard = lock.try_acquire().unwrap();
        assert!(lock.try_acquire().is_none());
    }

    #[test]
    fn task_lock_force_release_allows_reacquire() {
        let lock = TaskLock::new();
        let _guard = lock.try_acquire().unwrap();
        lock.force_release();
        assert!(!lock.is_active());
        assert!(lock.try_acquire().is_some());
    }

    #[test]
    fn task_lock_guard_releases_on_drop() {
        let lock = TaskLock::new();
        {
            let _guard = lock.try_acquire();
            assert!(lock.is_active());
        }
        assert!(!lock.is_active());
    }

    /// M6：IP 冲突当日闸——同日只放行一次，跨天/时钟回拨各放行一次。
    /// 通过注入 today 值判定，不读时钟、不 sleep。
    #[test]
    fn check_session_conflict_fix_daily_gate() {
        let s = CheckSession::new();
        assert_eq!(s.conflict_fix_day(), i32::MIN, "初始为从未修过");
        assert!(s.try_claim_conflict_fix(20_000), "从未修过 → 允许");
        assert_eq!(s.conflict_fix_day(), 20_000);
        assert!(!s.try_claim_conflict_fix(20_000), "同一本地日第二次必须拒绝");
        assert!(s.try_claim_conflict_fix(20_001), "跨天允许");
        assert!(s.try_claim_conflict_fix(20_000), "时钟回拨也放行一次（保守）");
    }

    /// 会话状态按实例隔离：两个 CheckSession 互不影响，测试不需要全局 reset/串行锁
    #[test]
    fn check_session_instances_are_isolated() {
        let a = CheckSession::new();
        let b = CheckSession::new();
        a.arm_restore_silent_pass();
        a.arm_silent_exit_pending();
        assert!(a.restore_silent_pass());
        assert!(!b.restore_silent_pass(), "另一实例不得被污染");
        assert!(!b.silent_exit_pending());
        assert!(a.take_silent_exit_pending(), "首次取出为 true");
        assert!(!a.take_silent_exit_pending(), "待办只消费一次");
        a.clear_restore_silent_pass();
        assert!(!a.restore_silent_pass());
    }

    #[test]
    fn validate_account_name_accepts_valid() {
        assert!(validate_account_name("user_123").is_ok());
        assert!(validate_account_name("用户名").is_ok());
    }

    #[test]
    fn validate_account_name_rejects_invalid() {
        assert!(validate_account_name("").is_err());
        assert!(validate_account_name("user@name").is_err());
    }

    /// 账号 id sanitize 规则锁（R2）：合法字符保留、其余替换 '_'、按字符截断 32
    #[test]
    fn sanitize_account_id_rules() {
        // 合法学号原样保留
        assert_eq!(sanitize_account_id("2023123456"), "2023123456");
        // 合法字符类：字母数字下划线中文连字符
        assert_eq!(sanitize_account_id("user_01-甲"), "user_01-甲");
        // @ 与 . 等非法字符替换为 _
        assert_eq!(sanitize_account_id("a@b.c"), "a_b_c");
        // 按字符截断 32（中文按 1 字符计）
        let long_cn: String = "甲".repeat(40);
        assert_eq!(sanitize_account_id(&long_cn).chars().count(), 32);
        // 全非法字符 → 全下划线（有效输出，调用方据此建号）
        assert_eq!(sanitize_account_id("@@#"), "___");
        // 空输入 → 空输出（调用方跳过建号）
        assert_eq!(sanitize_account_id(""), "");
    }

    /// 新建档案成功的返回体锁：只表示"档案已创建"，不得携带 config/activeAccount。
    /// 历史缺陷（2026-12）：create_account 返回 Config::default() + 新建档案名，
    /// 桌面端据此 updateConfig 并在 500ms 后落盘，把用户当前配置清空。
    #[test]
    fn account_result_create_success_carries_no_config() {
        let v = serde_json::to_value(AccountResult::create_success()).unwrap();
        assert_eq!(v["success"], serde_json::json!(true));
        assert!(v.get("config").is_none(), "create 成功不得返回 config: {v}");
        assert!(v.get("activeAccount").is_none(), "create 成功不得返回 activeAccount: {v}");
        assert!(v.get("displayName").is_none());
        assert!(v.get("message").is_none());
    }

    /// 语义对照锁：其余成功构造器仍必须带 config，防止"删干净"误伤快照回写路径。
    #[test]
    fn account_result_ok_still_carries_config() {
        let v = serde_json::to_value(AccountResult::ok(Config::default())).unwrap();
        assert_eq!(v["success"], serde_json::json!(true));
        assert!(v.get("config").is_some());
    }

    /// 结构化 CommandError 必须以 {code,message} 出站，绝不包装成成功信封。
    #[test]
    fn command_error_serializes_code_and_message() {
        let e = CommandError::invalid_config("bad");
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["code"], serde_json::json!("invalid_config"));
        assert_eq!(v["message"], serde_json::json!("bad"));
        assert!(v.get("success").is_none(), "错误不是 CommandResult 成功信封");
        assert_eq!(CommandError::config_save_failed("io").code, "config_save_failed");
        assert_eq!(CommandError::internal("x").code, "internal");
    }
}

/// 结构化命令错误：稳定 snake_case 机器码 + 面向用户的 message。
/// 作为 IPC Err 出站（不是成功信封里的 success:false），前端 API 边界据此分支。
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into() }
    }
    pub fn invalid_config(message: impl Into<String>) -> Self {
        Self::new("invalid_config", message)
    }
    pub fn config_save_failed(message: impl Into<String>) -> Self {
        Self::new("config_save_failed", message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("internal", message)
    }
}

/// 命令错误码常量（与前端 shared/frontend/lib/commandResult.ts 对齐）。
pub mod command_error_codes {
    pub const INVALID_CONFIG: &str = "invalid_config";
    pub const CONFIG_SAVE_FAILED: &str = "config_save_failed";
    pub const INTERNAL: &str = "internal";
}

#[derive(Serialize)]
pub struct CommandResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl CommandResult {
    pub fn ok() -> Self {
        Self { success: true, message: None, data: None }
    }
    pub fn ok_msg(msg: &str) -> Self {
        Self { success: true, message: Some(msg.to_string()), data: None }
    }
    pub fn err(msg: &str) -> Self {
        Self { success: false, message: Some(msg.to_string()), data: None }
    }
}

/// 账号列表条目（R3）：id 为账号文件名 stem（稳定不变），display_name 为可读显示名
///（持久层空值已在 list_account_items 兜底为 id，出站一律非空）
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AccountItem {
    pub id: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    /// 账号档案脱敏展示字段（账号页卡片信息行）：学号 / 运营商 / 密码是否已保存。
    /// 密码只出布尔，明文/掩码均不出站。
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub operator: String,
    #[serde(rename = "passwordSaved", default)]
    pub password_saved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_account: Option<String>,
    #[serde(rename = "displayName", skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<Config>,
}

impl AccountResult {
    pub fn ok(config: Config) -> Self {
        Self { success: true, message: None, active_account: None, display_name: None, config: Some(config) }
    }
    pub fn ok_with_account(account: String, config: Config) -> Self {
        Self { success: true, message: None, active_account: Some(account), display_name: None, config: Some(config) }
    }
    pub fn err(msg: &str) -> Self {
        Self { success: false, message: Some(msg.to_string()), active_account: None, display_name: None, config: None }
    }
    /// 新建账号档案成功：只表示"档案已创建"，主配置与激活账号均未改变。
    /// 不得携带 config / active_account —— 后端没有可回传的"当前快照"以外的语义，
    /// 而 create 不改主配置；携带默认 Config 会让前端把默认值当成当前配置落地。
    pub fn create_success() -> Self {
        Self { success: true, message: None, active_account: None, display_name: None, config: None }
    }
}
