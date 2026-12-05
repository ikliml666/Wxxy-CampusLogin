//! 安卓端全量配置:结构对齐桌面 config::Config 可适用子集(camelCase IPC 契约)。
//! password 落盘前经 AndroidKeyStore AES-GCM 加密(替代桌面 DPAPI),
//! 出站一律掩码;空/MASK 占位符回退已存值语义与桌面 save_config 同构。

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Manager;

pub const PASSWORD_MASK: &str = "***";
const CONFIG_FILE: &str = "config.json";

// 配置 IO 串行锁(自 account_cmds.rs 迁入):防 save_config / switch / delete
// 并发读改写竞态(tokio 异步锁:guard 需跨 await 持有,覆盖 load→merge→save 全序列)。
// 定义在 config_state 是因为 save_config 自身也要持锁——锁在锁的使用者模块里
// 会造成单向依赖扭曲
lazy_static::lazy_static! {
    static ref CONFIG_IO_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::new(());
}

/// 主配置/账号文件读改写互斥(跨命令共用;account_cmds::config_io_lock 转发至此)
pub async fn config_io_lock() -> tokio::sync::MutexGuard<'static, ()> {
    CONFIG_IO_LOCK.lock().await
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    // 账号与凭据(密码字段落盘必经加密)
    pub user: String,
    pub password: String,
    pub self_hello_enabled: bool,
    /// 自助服务面板每次操作都二次验证(默认 false:切入面板验证一次后共用);
    /// 与 self_hello_ttl_minutes 叠加,时效只作用于绑定门与查看明文等其他门
    pub self_reverify_each_action: bool,
    /// 身份验证时效(分钟,默认 10;0 = 每次操作都验证),与桌面 selfHelloTtlMinutes 同口径
    pub self_hello_ttl_minutes: u64,
    /// 2D 人脸验证开关(默认关):系统生物识别不可用且已录入人脸时,验证门回退到
    /// 应用内 2D 人脸比对(低安全,照片可欺骗,开启时前端有风险告知)
    pub allow_2d_face_verify: bool,
    pub operator: String,
    /// 自动切换运营商（原晚间断网自动切换）开关:周日/周一 23:00、周五/周六 23:30 电信/移动/联通服务
    /// 下线,到点自动把 operator 切至无锡学院(空串),次日 7:30 后恢复。判定复用
    /// 共享 crate 纯函数 config::night_switch(与桌面同契约,单点实现)。
    pub enable_night_operator_switch: bool,
    /// 夜间切换前的原运营商:切至无锡学院时暂存,次日恢复窗口取回后清空
    pub night_operator_restore: String,
    /// 夜间出站自动切换总开关(默认关——修改系统路由属侵入性动作);字段随桌面
    /// Config 同口径。安卓端由 monitor_loop 消费判定逻辑:到点注销校园网并触发
    /// 系统 WiFi 重检(等系统把默认网络切蜂窝),晨间登录当前账号后清标记还原
    pub enable_night_outbound_switch: bool,
    /// 夜间切换的恢复时刻(当日分钟数,如 450 = 07:30):恢复窗自此刻开启,把夜间
    /// 切出的出站/运营商还原。0 或越界(≥ 1380 即 23:00 切点)回落默认 07:30,
    /// 见共享 crate 的 config::night_switch::restore_start_minutes。与桌面同字段
    pub night_restore_minutes: u32,
    /// 夜间切换的提前准备分钟数(0 = 关到点才开始,上限 180):切换时刻前这么久
    /// 就先探测并把 WiFi 切到放行名单里的网络。与桌面同字段,窗口判定复用共享
    /// crate 的 config::wifi_curfew::in_prepare_window
    pub night_prepare_minutes: u32,
    /// WiFi 就寝守则开关(默认关):窗口内把排除名单里的 WiFi 连接切到允许名单或直接关
    /// WiFi,次日 night_restore_minutes 后恢复。实际动作在 Kotlin 侧经 Shizuku/root 执行
    /// (第三方应用拿不到 wifi 权限),窗口判定复用共享 crate 的 config::wifi_curfew
    pub enable_wifi_curfew: bool,
    /// 就寝守则排除的 WiFi(默认校园网三个 SSID;"*" = 除允许名单外全部断开)
    pub wifi_curfew_excluded: Vec<String>,
    /// 窗口内允许连接的 WiFi(空 = 不切网络,直接关 WiFi 走流量)
    pub wifi_curfew_allowed: Vec<String>,
    /// 弱信号断开阈值(dBm,0 = 关闭):连着的 WiFi 信号低于它时关掉 WiFi 走流量,
    /// 之后每分钟开一次 WiFi 复探,信号恢复即保持开启。安卓端执行,桌面端不消费
    pub wifi_curfew_weak_rssi: i32,
    /// 执行通道:"auto"(Shizuku 优先,回落 root)/"adb"(只走 Shizuku)/"root"(只走 su)。
    /// 用户显式选定时不再自动回落,便于在两条通道都可用时指定其中一条
    pub wifi_curfew_channel: String,
    /// 出站网卡优先级(友好名有序列表,首项=夜间出站目标);空=未排序,列表外网卡
    /// 不参与夜间切换。安卓端不消费此字段
    /// 桌面出站切换态快照(仅目标卡 IPv4/IPv6 两族的 metric JSON);非空=桌面处于
    /// 切换态。安卓端不消费此字段
    pub outbound_metric_restore: String,
    /// 桌面夜间切换时亲手禁用的校园网卡名单(DisabledRow JSON,只记 GUID+名,USB 永不
    /// 入名单);非空=桌面存在待还原的禁用网卡。安卓端无禁用动作,不消费此字段
    pub outbound_disabled_adapters: String,
    /// 桌面夜间切换加的兜底默认路由(StandbyRoute JSON,runtime 路由重启即清);
    /// 非空=桌面存在待删除的兜底路由。安卓端不消费此字段
    pub outbound_standby_route: String,
    /// 桌面出站切换后加的 Portal 旁路主机路由(JSON,让登录请求仍走原网卡);
    /// 非空=桌面存在待删除的旁路路由。安卓端不消费此字段
    pub outbound_portal_route: String,
    /// 安卓出站切换态标记(值恒 "logged_out",纯标记不暂存账号名):非空=处于出站
    /// 切换态(已注销等待晨间重登)。标记生效期间巡检整轮跳过、运营商夜切让位、
    /// 定时登录跳过(见 core::monitor::run_scheduled_actions);切账号、删除当前账号、
    /// 关闭本功能或还原失败达上限时清空
    pub night_outbound_restore: String,
    /// 桌面 DNS 优化目标适配器名单(网卡名,可多选)。DNS 优化为桌面专属功能,
    /// 安卓端不消费此字段,仅镜像配置结构
    pub dns_optimize_adapters: Vec<String>,
    /// 在线设备自定义名字(键 = 12 位 hex MAC,值 = 显示别名;自助服务面板设备卡
    /// 卡头展示)。与桌面 Config.deviceAliases 同构同契约;serde(default) 容器级
    /// 兜底保证旧配置文件缺字段向后兼容,无需 schema 版本迁移
    #[serde(default)]
    pub device_aliases: std::collections::HashMap<String, String>,
    // 行为
    pub auto_login_on_start: bool,
    pub enable_background_check: bool,
    pub background_check_interval: u64,
    /// 闲时巡检间隔(ms):蜂窝网络或屏幕熄灭时的巡检周期(默认 5min)。
    /// 2026-09-13 起:亮屏 + WiFi 走 background_check_interval(60s),其余场景拉长到本值——
    /// 省电(非 WiFi 环境探针必失败、灭屏时用户不在看状态),且不改变在线状态
    /// (无明确离线证据时保持上一拍记忆)。
    /// 已废弃：灭屏/蜂窝降频已移除，巡检恒定按 background_check_interval 执行。
    /// 保留字段只为兼容既有配置文件，不再有任何消费点。
    pub background_check_idle_interval: u64,
    pub auto_login_on_preparation: bool,
    pub max_disconnect_reconnect: u32,
    pub auto_login_cooldown_secs: u64,
    /// 桌面校园网认证异常时自动换 MAC 取新 IP 的开关与节流参数；安卓无 MAC 伪装
    /// 能力，仅保持配置结构一致
    pub enable_mac_renew_on_auth_error: bool,
    pub mac_renew_cooldown_secs: u64,
    pub mac_renew_daily_limit: u32,
    // 界面与通知
    pub theme_mode: String,
    pub enable_notification: bool,
    pub custom_theme_color: String,
    pub default_panel: String,
    /// 本文件所属账号的显示名(R3,与桌面 Config.displayName 同契约):空 → 读取
    /// 阶段兜底为账号 id;仅是显示用途,可含空格/emoji 等任意可见字符。容器级
    /// serde(default) 保证旧配置文件缺字段向后兼容,无需 schema 版本升级。
    pub display_name: String,
    pub active_account: String,
    pub enable_boot_autostart: bool,
    // 定时质量测试
    pub enable_latency_test: bool,
    pub latency_test_interval: u64,
    pub enable_network_quality: bool,
    pub skip_ttfb_in_latency: bool,
    pub skip_content_in_latency: bool,
    // 网络
    pub portal_url: String,
    pub fixed_gateway: String,
    pub required_network_name: String,
    pub enable_network_name_check: bool,
    pub campus_gateway: String,
    /// 校园网检测开始时间(当日分钟数,0=禁用):早于此时间周期检测整拍跳过,与桌面 campusCheckStartMinutes 同语义
    pub campus_check_start_minutes: u16,
    /// 校园网检测时段终点(当日分钟数,默认 1380=23:00;<= 开始时间时退化为仅开始时间限制),与桌面 campusCheckEndMinutes 同语义
    pub campus_check_end_minutes: u16,
    /// 按星期分组的检测时段(空=沿用上面单一组起止),未被任何组覆盖的星期整天不检测;
    /// 判定走共享 crate config::check_window,与桌面单点同一份实现
    pub campus_check_windows: Vec<campus_login_lib::config::check_window::CheckWindowGroup>,
    /// 每日定时登录时刻(当日分钟数,1440=禁用哨兵、0=真实的 00:00;到点即触发含过点补触发),与桌面 scheduledLoginMinutes 同语义
    pub scheduled_login_minutes: u16,
    /// 每日定时注销时刻(当日分钟数,1440=禁用哨兵;语义同 scheduled_login_minutes),与桌面 scheduledLogoutMinutes 同语义
    pub scheduled_logout_minutes: u16,
    // 更新
    /// 检查/下载更新渠道优先级:"mirror"(镜像加速优先,默认,国内主场景)|"github"(官方优先)
    pub update_source: String,
    // 日志
    pub log_retention_days: u32,
    /// 日志等级(debug/info/warning/error/silent,默认 warning),与桌面 Config.logLevel 同口径
    pub log_level: String,
    /// 模块级日志过滤(如 login=debug,monitor=info),空=只按全局等级;与桌面同口径
    #[serde(default)]
    pub log_module_levels: String,
    // WebVPN 校外访问(与桌面 Config 同契约):vpn_password_enc 内存态与落盘态
    // 均为「平台加密器密文」——桌面为 DPAPI 密文,安卓为 AndroidKeyStore
    // (tauri-plugin-campus-keystore)密文,两侧密文互不可解、语义一致
    pub vpn_account: String,
    pub vpn_password_enc: String,
    /// 「校外经 WebVPN 访问」总开关(默认开,对齐桌面 selfServiceViaVpn 默认 true):
    /// 仅控制校外自动回退,校内始终直连
    pub self_service_via_vpn: bool,
    /// 配置结构版本:旧版本文件缺省反序列化为 0,load_from 据此执行一次性
    /// 默认值迁移(0→1:后台检测间隔 15s→60s;1→2:自动化登录/检测与网络验证、
    /// 质量跳过项开关默认改为开启;2→3:网络质量检测默认改为关闭;
    /// 3→4:新增闲时巡检间隔 background_check_idle_interval 默认 5min;
    /// 4→5:校园网检测时段终点默认 0(仅开始时间限制)改为 1380=23:00)。
    /// 新装即 5,不再触发。
    pub config_schema_version: u32,
}

impl Settings {
    /// 保留本机运行时出站状态：这些值由监控写入，前端配置快照可能较早，整份保存时
    /// 用旧快照覆盖会丢失切换态、运营商暂存与还原标记。
    pub fn preserve_runtime_from(&mut self, current: &Self) {
        self.night_operator_restore = current.night_operator_restore.clone();
        self.outbound_metric_restore = current.outbound_metric_restore.clone();
        self.outbound_disabled_adapters = current.outbound_disabled_adapters.clone();
        self.outbound_standby_route = current.outbound_standby_route.clone();
        self.outbound_portal_route = current.outbound_portal_route.clone();
        self.night_outbound_restore = current.night_outbound_restore.clone();
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            user: String::new(),
            password: String::new(),
            self_hello_enabled: true,
            self_reverify_each_action: false,
            self_hello_ttl_minutes: 10,
            allow_2d_face_verify: false,
            operator: String::new(),
            // 2026-10-02 起默认改回关闭(2026-09-20 曾默认开启并经 v6→v7 迁移刷开存量；
            // 本次存量已落盘的 true 不迁移,由用户在设置页自行关闭)
            enable_night_operator_switch: false,
            night_operator_restore: String::new(),
            enable_night_outbound_switch: false,
            // 0 = 未自定义,回落默认 07:30
            night_restore_minutes: 0,
            // 与桌面 default_night_prepare_minutes 同值
            night_prepare_minutes: 60,
            enable_wifi_curfew: false,
            wifi_curfew_excluded: campus_login_lib::config::model::default_wifi_curfew_excluded(),
            wifi_curfew_allowed: Vec::new(),
            wifi_curfew_weak_rssi: 0,
            wifi_curfew_channel: "auto".to_string(),
            outbound_metric_restore: String::new(),
            outbound_disabled_adapters: String::new(),
            outbound_standby_route: String::new(),
            outbound_portal_route: String::new(),
            night_outbound_restore: String::new(),
            dns_optimize_adapters: Vec::new(),
            device_aliases: std::collections::HashMap::new(),
            auto_login_on_start: true,
            enable_background_check: true,
            // 2026-09-09 起 60s:后台检测是稳态周期任务,15s 间隔空转耗电,
            // 旧配置由 migrate_legacy_defaults 按 schema 版本一次性迁移
            background_check_interval: 60_000,
            // 2026-09-13:闲时(蜂窝/灭屏)巡检周期 5min,与 Task B3 的分档判定配套
            background_check_idle_interval: 300_000,
            auto_login_on_preparation: true,
            max_disconnect_reconnect: 3,
            auto_login_cooldown_secs: 60,
            enable_mac_renew_on_auth_error: true,
            mac_renew_cooldown_secs: 900,
            mac_renew_daily_limit: 3,
            theme_mode: "dark".to_string(),
            enable_notification: true,
            custom_theme_color: "#6366f1".to_string(),
            default_panel: "dashboard".to_string(),
            display_name: String::new(),
            active_account: String::new(),
            enable_boot_autostart: false,
            enable_latency_test: false,
            // 2026-09-20 起 60s → 600s(后台留存优化),存量旧默认由 v5→v6 迁移刷新
            latency_test_interval: 600_000,
            // 2026-09-12 起默认关闭(省电:质量检测含 12+ 外网目标,启动即跑一轮数秒;
            // 质量页改由后台检测状态代替展示),旧配置由 migrate_legacy_defaults
            // 按 schema 版本一次性迁移
            enable_network_quality: false,
            skip_ttfb_in_latency: true,
            skip_content_in_latency: true,
            portal_url: "http://10.1.99.100".to_string(),
            fixed_gateway: "10.1.1.1".to_string(),
            // 2026-10-01 对齐桌面三 SSID 名单(桌面 model default_required_network_name):
        // iwxxy-2/3 曾在代码内硬编码额外匹配,并入名单字段
        required_network_name: "i-wxxy、iwxxy-2、iwxxy-3".to_string(),
            enable_network_name_check: true,
            campus_gateway: "10.1.1.1".to_string(),
            // 与桌面 default_campus_check_start_minutes 同值(07:40)
            campus_check_start_minutes: 460,
            // 与桌面默认同值(2026-09-13 起 1380=23:00;旧默认 0=仅开始时间限制,
            // 旧配置由 migrate_legacy_defaults 按 schema 版本一次性迁移)
            campus_check_end_minutes: 1380,
            // 空=沿用上面单一组起止(存量配置零迁移)
            campus_check_windows: Vec::new(),
            // 每日定时登录/注销默认禁用(0=禁用)
            // 每日定时登录/注销默认禁用(2026-09-20 起禁用哨兵为 1440,0=真实的 00:00 时刻;
            // 存量 0 由 v6→v7 迁移刷为 1440)
            scheduled_login_minutes: 1440,
            scheduled_logout_minutes: 1440,
            update_source: "mirror".to_string(),
            log_retention_days: 7,
            log_level: "warning".to_string(),
            log_module_levels: String::new(),
            vpn_account: String::new(),
            vpn_password_enc: String::new(),
            self_service_via_vpn: true,
            // 新装即当前版本,跳过迁移;旧文件缺字段反序列化为 0 触发迁移
            config_schema_version: 8,
        }
    }
}

/// 加解密桥:真机走 AndroidKeyStore 插件;host 测试注入可逆假实现,保证密码路径可测。
#[derive(Clone)]
pub struct CryptoBridge {
    pub encrypt: Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>,
    pub decrypt: Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>,
}

impl CryptoBridge {
    pub fn from_app(app: &tauri::AppHandle) -> Self {
        #[cfg(mobile)]
        {
            use tauri_plugin_campus_keystore::CampusKeystoreExt;
            let handle = app.clone();
            let dhandle = app.clone();
            Self {
                encrypt: Arc::new(move |text| {
                    handle
                        .campus_keystore()
                        .encrypt(text)
                        .map_err(|e| e.to_string())
                }),
                decrypt: Arc::new(move |data| {
                    dhandle
                        .campus_keystore()
                        .decrypt(data)
                        .map_err(|e| e.to_string())
                }),
            }
        }
        #[cfg(not(mobile))]
        {
            let _ = app;
            Self {
                encrypt: Arc::new(|_| Err("Keystore 仅移动端可用".to_string())),
                decrypt: Arc::new(|_| Err("Keystore 仅移动端可用".to_string())),
            }
        }
    }
}

/// 磁盘上的形态:密码字段为密文(加密失败时置空,绝不落明文)
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct EncodedSettings {
    settings: Settings,
    password_cipher: String,
}

pub async fn load_file(path: &Path, bridge: &CryptoBridge) -> Result<Settings, String> {
    let raw = match tokio::fs::read_to_string(path).await {
        Ok(s) => s,
        Err(_) => return Ok(Settings::default()), // 首次启动无文件
    };
    let encoded: EncodedSettings =
        serde_json::from_str(&raw).map_err(|e| format!("配置损坏: {e}"))?;
    let mut s = encoded.settings;
    // 解密密码;密文损坏(密钥变更/文件篡改)时置空而不是让配置不可用
    if !encoded.password_cipher.is_empty() {
        s.password = (bridge.decrypt)(&encoded.password_cipher).unwrap_or_default();
    }
    Ok(s)
}

/// 从已解析的落盘 JSON 判断账号卡"密码是否已保存"，避免清单读取同一文件两次。
pub fn password_saved_in_json(encoded: &serde_json::Value) -> bool {
    encoded["passwordCipher"]
        .as_str()
        .is_some_and(|cipher| !cipher.trim().is_empty())
}

pub async fn save_file(path: &Path, bridge: &CryptoBridge, s: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let mut password_cipher = String::new();
    // 真机排障:加密成败打 stderr(logcat RustStdoutStderr),不打印明文/密文
    if !s.password.is_empty() {
        match (bridge.encrypt)(&s.password) {
            Ok(c) => { eprintln!("[save_config] password encrypt ok len={}", c.len()); password_cipher = c; }
            Err(e) => { eprintln!("[save_config] password encrypt FAILED: {e}"); return Err(format!("password encrypt: {e}")); }
        }
    }
    let encoded = EncodedSettings {
        settings: Settings { password: String::new(), ..s.clone() },
        password_cipher,
    };
    let json = serde_json::to_string_pretty(&encoded).map_err(|e| e.to_string())?;
    // 临时文件名带 pid:同名 tmp(如 config.json.tmp)在进程被杀后遗留时,新一轮
    // 进程的重命名目标与之相同,陈旧内容可能顶替新写入;唯一名让遗留 tmp 只能
    // 由 cleanup_stale_config_tmp 清走,不参与 rename 竞争
    let tmp = path.with_file_name(format!(
        "{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("config.json"),
        std::process::id()
    ));
    tokio::fs::write(&tmp, json).await.map_err(|e| e.to_string())?;
    tokio::fs::rename(&tmp, path).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// 清理进程崩溃遗留的配置临时文件(启动时调用一次):匹配 `*.json.<pid>.tmp`
/// 形状的全部遗留,不区分 pid——能活过一次重启的 tmp 一定是孤儿(当前进程的
/// tmp 写完即 rename 消失)。
pub async fn cleanup_stale_config_tmp(dir: PathBuf) {
    let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
        return;
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !campus_core_logic::config_tmp::is_config_tmp(name) {
            continue;
        }
        let modified_ms = entry
            .metadata()
            .await
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if campus_core_logic::config_tmp::is_stale_tmp(
            name,
            modified_ms,
            now_ms,
            campus_core_logic::config_tmp::CONFIG_TMP_MAX_AGE_MS,
        ) {
            let _ = tokio::fs::remove_file(&path).await;
        }
    }
}

pub async fn load_from(dir: &Path, bridge: &CryptoBridge) -> Result<Settings, String> {
    let mut s = load_file(&dir.join(CONFIG_FILE), bridge).await?;
    migrate_legacy_defaults(dir, bridge, &mut s).await;
    // 旧默认单值 "i-wxxy" 扩为三值(桌面 validate 2026-09-27 同语义:iwxxy-2/3 的
    // 硬编码额外匹配已并入名单字段,旧值不扩会在升级后丢失 SSID 匹配)。
    // 幂等:已是三值原样通过;用户主动收窄到单值会被再扩,与桌面接受过的取舍一致
    if s.required_network_name == "i-wxxy" {
        s.required_network_name = "i-wxxy、iwxxy-2、iwxxy-3".to_string();
    }
    Ok(s)
}

/// 旧默认一次性迁移:
/// v0→v1:后台检测间隔 15s 是历史默认值,统一升为当前默认 60s(稳态功耗);
/// v1→v2(2026-09-10):自动化登录/检测与网络验证、质量跳过项开关历史默认
/// false 改为开启,存量配置文件里显式落的 false 一并刷为 true(开发阶段统一
/// 开箱即用);
/// v2→v3(2026-09-12):网络质量检测默认改为关闭(省电),存量一并刷为 false;
/// v3→v4(2026-09-13):新增 background_check_idle_interval(蜂窝/灭屏 5min 分档省电),
/// 旧文件缺该字段反序列化为 0,此处补默认 300_000。
/// v4→v5(2026-09-13):campus_check_end_minutes 旧默认 0(仅开始时间限制)改为
/// 1380=23:00,存量显式落的 0 一并刷为新默认(与 v2→v3/v3→v4 先例一致:开发阶段
/// 统一开箱即用,显式设过 0 的极少数会被误刷);落盘后不再二次覆盖。
/// v5→v6(2026-09-20):质量测试间隔旧默认 60s→600s(后台留存优化),存量等于
/// 旧默认的值一并刷为新默认;落盘后不再二次覆盖。
/// v6→v7(2026-09-20):夜切开关旧默认 false→true(上线一天即改默认);定时登录/
/// 注销禁用值 0→1440(0 变为真实的 00:00 时刻,禁用改用哨兵 1440)。
/// 迁移结果(含版本号)由 :core 启动时的统一事务写口落盘,此后用户主动改回
/// 不会再次覆盖;load_from 本身只迁移内存,不在读路径无锁回写。
async fn migrate_legacy_defaults(_dir: &Path, _bridge: &CryptoBridge, s: &mut Settings) {
    let legacy = s.config_schema_version < 3;
    if s.config_schema_version < 1 && s.background_check_interval == 15_000 {
        s.background_check_interval = 60_000;
    }
    if legacy {
        s.auto_login_on_start = true;
        s.enable_background_check = true;
        s.auto_login_on_preparation = true;
        s.enable_network_name_check = true;
        s.skip_ttfb_in_latency = true;
        s.skip_content_in_latency = true;
        if s.config_schema_version < 3 {
            s.enable_network_quality = false;
        }
        s.config_schema_version = 3;
    }
    if s.config_schema_version < 4 {
        if s.background_check_idle_interval == 0 {
            s.background_check_idle_interval = 300_000;
        }
        s.config_schema_version = 4;
    }
    if s.config_schema_version < 5 {
        if s.campus_check_end_minutes == 0 {
            s.campus_check_end_minutes = 1380;
        }
        s.config_schema_version = 5;
    }
    if s.config_schema_version < 6 {
        if s.latency_test_interval == 60_000 {
            s.latency_test_interval = 600_000;
        }
        s.config_schema_version = 6;
    }
    if s.config_schema_version < 7 {
        if !s.enable_night_operator_switch {
            s.enable_night_operator_switch = true;
        }
        if s.scheduled_login_minutes == 0 {
            s.scheduled_login_minutes = 1440;
        }
        if s.scheduled_logout_minutes == 0 {
            s.scheduled_logout_minutes = 1440;
        }
        s.config_schema_version = 7;
    }
    // v7→v8(2026-11-10):校园网关与质量检测固定网关默认值由 10.2.127.254 改为
    // 10.1.1.1(学校核心设备,实测各卡绑源均可达);存量等于旧默认的值一并刷新
    if s.config_schema_version < 8 {
        if s.campus_gateway == "10.2.127.254" {
            s.campus_gateway = "10.1.1.1".to_string();
        }
        if s.fixed_gateway == "10.2.127.254" {
            s.fixed_gateway = "10.1.1.1".to_string();
        }
        s.config_schema_version = 8;
    }
}

pub async fn save_to(dir: &Path, bridge: &CryptoBridge, s: &Settings) -> Result<(), String> {
    save_file(&dir.join(CONFIG_FILE), bridge, s).await
}

/// 账号切换等命令的整份配置落盘:调用方必须已持 config_io_lock;
/// 此处只补跨进程锁,避免 tokio::sync::Mutex 重入自死锁。
pub async fn save_to_locked(
    dir: &Path,
    bridge: &CryptoBridge,
    s: &Settings,
) -> Result<(), String> {
    let _xproc = config_lock_guard(dir).await?;
    save_to(dir, bridge, s).await
}

async fn apply_settings_update<F>(
    dir: &Path,
    bridge: &CryptoBridge,
    mutate: F,
) -> Result<Settings, String>
where
    F: FnOnce(&mut Settings),
{
    let mut fresh = load_from(dir, bridge).await?;
    mutate(&mut fresh);
    save_to(dir, bridge, &fresh).await?;
    Ok(fresh)
}

/// 跨进程配置锁:与 :core 进程共用 config.json.lock,防 load→mutate→save 互相覆盖。
/// 阻塞等锁走 spawn_blocking,不占 async 线程;进程内 tokio 锁仍保留(先取)。
async fn config_lock_guard(
    dir: &Path,
) -> Result<campus_core_logic::file_lock::CrossProcessLock, String> {
    let lock_path = dir.join(format!("{CONFIG_FILE}.lock"));
    tokio::task::spawn_blocking(move || campus_core_logic::file_lock::acquire(&lock_path))
        .await
        .map_err(|e| format!("配置锁任务失败: {e}"))?
}

async fn update_at<F, A, Fut>(
    dir: &Path,
    bridge: &CryptoBridge,
    mutate: F,
    after_save: A,
) -> Result<Settings, String>
where
    F: FnOnce(&mut Settings),
    A: FnOnce(Settings) -> Fut,
    Fut: Future<Output = ()>,
{
    let _guard = config_io_lock().await;
    let _xproc = config_lock_guard(dir).await?;
    let fresh = apply_settings_update(dir, bridge, mutate).await?;
    after_save(fresh.clone()).await;
    Ok(fresh)
}

/// 在统一配置 IO 锁内读取最新配置、修改、落盘，成功后刷新缓存并广播。
///
/// 这是「读当前值再改字段」的写口入口；闭包拿到锁内最新文件状态，不会用调用前
/// 的旧快照覆盖其他写者。落盘失败时文件、缓存与前端状态均保持原值。账号档案
/// 同步仍由 `save_config` 在凭据变更后单独负责。
/// 在配置 IO 锁内 load→mutate→save(不依赖 AppHandle)。
/// :core 进程与 UI 进程的写口共用同一把进程内锁与同一磁盘格式。
pub async fn update_at_dir<F>(
    dir: &Path,
    bridge: &CryptoBridge,
    mutate: F,
) -> Result<Settings, String>
where
    F: FnOnce(&mut Settings),
{
    update_at(dir, bridge, mutate, |_| async {}).await
}

pub async fn update<F>(app: &tauri::AppHandle, mutate: F) -> Result<Settings, String>
where
    F: FnOnce(&mut Settings),
{
    let bridge = CryptoBridge::from_app(app);
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取数据目录失败: {e}"))?;
    let app = app.clone();
    update_at(&dir, &bridge, mutate, move |fresh| async move {
        if let Ok(mut cache) = app
            .state::<crate::android_state::AndroidState>()
            .config
            .lock()
        {
            *cache = Some(fresh.clone());
        }
        emit_config_changed(&app, &fresh).await;
    })
    .await
}

/// 出站掩码:非空密码 → "***"(对齐桌面 masked_for_display 唯一出口语义)。
/// vpn_password_enc 同打码:密文本机 Keystore 可解,出站即泄露攻击面(桌面
/// mask_in_place 同理由)
pub fn masked_for_display(s: &Settings) -> serde_json::Value {
    let mut m = s.clone();
    if !m.password.is_empty() {
        m.password = PASSWORD_MASK.to_string();
    }
    if !m.vpn_password_enc.is_empty() {
        m.vpn_password_enc = PASSWORD_MASK.to_string();
    }
    serde_json::to_value(&m).unwrap_or(serde_json::Value::Null)
}

/// 与 masked_for_display 同规则，但返回强类型 Settings（AccountResult.config 用）。
/// 敏感字段只在此处打码，调用方不得自行构造带明文的 Settings 出站。
pub fn masked_for_display_typed(s: &Settings) -> Settings {
    let mut m = s.clone();
    if !m.password.is_empty() {
        m.password = PASSWORD_MASK.to_string();
    }
    if !m.vpn_password_enc.is_empty() {
        m.vpn_password_enc = PASSWORD_MASK.to_string();
    }
    m
}

/// 落盘后广播 config-changed(桌面 save_config_to_disk_encrypted 同语义):前端
/// 依赖该事件同步 store,不广播则 UI 停留旧快照、后续保存会把后端新值覆盖回去。
/// payload 为 { "config": 掩码后配置 }(双端前端契约 data.config);掩码必须复用
/// masked_for_display(敏感信息出站唯一出口),不得另写序列化。
pub async fn emit_config_changed(app: &tauri::AppHandle, s: &Settings) {
    use tauri::Emitter;
    let _ = app.emit("config-changed", serde_json::json!({ "config": masked_for_display(s) }));
}

/// 空串或掩码占位符视为"未修改",回退已存值;由 clear 标志显式清除(桌面 save_config 同构语义)
pub fn resolve_password_field(incoming: &str, current: &str, clear: bool) -> String {
    if clear {
        return String::new();
    }
    if incoming.is_empty() || incoming == PASSWORD_MASK {
        current.to_string()
    } else {
        incoming.to_string()
    }
}

#[tauri::command]
pub async fn get_config(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let bridge = CryptoBridge::from_app(&app);
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取数据目录失败: {e}"))?;
    let s = load_from(&dir, &bridge).await?;
    let state = app.state::<crate::android_state::AndroidState>();
    if let Ok(mut cache) = state.config.lock() {
        *cache = Some(s.clone());
    }
    Ok(masked_for_display(&s))
}

#[tauri::command]
pub async fn save_config(
    app: tauri::AppHandle,
    config: Settings,
    clear_password: Option<bool>,
) -> Result<crate::self_service_cmds::CommandResult, crate::command_error::CommandError> {
    // 全程持配置 IO 锁:load→merge→save 整段与 switch/delete 等账号命令互斥,
    // 防止「save_config 读旧配置→账号命令落盘→save_config 用旧基线覆盖」的
    // 丢更新竞态(此前 save_config 是唯一不经锁的配置写路径)
    let _io_guard = config_io_lock().await;
    let bridge = CryptoBridge::from_app(&app);
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| crate::command_error::CommandError::config_save_failed(format!("获取数据目录失败: {e}")))?;
    let _xproc = config_lock_guard(&dir).await
        .map_err(|e| crate::command_error::CommandError::config_save_failed(format!("配置文件锁失败: {e}")))?;
    let current = load_from(&dir, &bridge).await
        .map_err(|e| crate::command_error::CommandError::config_save_failed(format!("读取当前配置失败: {e}")))?;
    let mut merged = config;
    merged.password =
        resolve_password_field(&merged.password, &current.password, clear_password == Some(true));
    // VPN 凭据不归 save_config 管(前端 Config 类型不含 vpnPasswordEnc,回传恒为
    // 空/MASK/掩码):空或掩码一律回退已存密文,防掩码占位覆盖真实密文(桌面
    // config_cmd save_config 对 vpn_password_enc 的回退同构)
    merged.vpn_password_enc =
        resolve_password_field(&merged.vpn_password_enc, &current.vpn_password_enc, false);
    // 出站运行时状态由监控写入，前端整份回传的是旧快照；不保留会让切换标记/运营商
    // 暂存被空值覆盖，夜切还原失去依据。
    merged.preserve_runtime_from(&current);
    save_to(&dir, &bridge, &merged).await
        .map_err(|e| crate::command_error::CommandError::config_save_failed(format!("配置落盘失败: {e}")))?;
    let state = app.state::<crate::android_state::AndroidState>();
    if let Ok(mut cache) = state.config.lock() {
        *cache = Some(merged.clone());
    }
    // R2 自动建号:落盘成功后同步本地账号档案(失败仅告警,不影响保存结果;
    // helper 只调底层 save_file,不经命令层,无递归风险)
    crate::account_cmds::auto_create_account_for_current(&app, &merged).await;
    // 广播 config-changed(桌面同语义):否则前端 store 停留旧快照,后续任意保存
    // 会把后端刚落盘的值覆盖回去
    emit_config_changed(&app, &merged).await;
    Ok(crate::self_service_cmds::CommandResult::ok())
}

/// 取当前配置(缓存优先,未命中读盘);供登录/自助服务等命令回退已存凭据。
pub async fn current_settings(app: &tauri::AppHandle) -> Result<Settings, String> {
    let state = app.state::<crate::android_state::AndroidState>();
    if let Ok(cache) = state.config.lock() {
        if let Some(s) = cache.clone() {
            return Ok(s);
        }
    }
    let bridge = CryptoBridge::from_app(app);
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取数据目录失败: {e}"))?;
    let s = load_from(&dir, &bridge).await?;
    if let Ok(mut cache) = state.config.lock() {
        *cache = Some(s.clone());
    }
    Ok(s)
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    /// base64 假加密桥:可逆、输出与输入不同,足以验证"落盘路径经过加密层"
    fn fake_bridge() -> CryptoBridge {
        let enc = |text: &str| {
            Ok(base64_encode(text.as_bytes()))
        };
        let dec = |data: &str| {
            base64_decode(data)
                .map(|bytes| String::from_utf8(bytes).expect("假密文应是 UTF-8"))
        };
        CryptoBridge { encrypt: Arc::new(enc), decrypt: Arc::new(dec) }
    }

    fn base64_encode(data: &[u8]) -> String {
        const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
            out.push(TABLE[(n >> 18) as usize & 63] as char);
            out.push(TABLE[(n >> 12) as usize & 63] as char);
            out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
            out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
        }
        out
    }

    fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
        const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut buf = Vec::new();
        let bytes: Vec<u8> = s.bytes().filter(|b| *b != b'=').collect();
        for chunk in bytes.chunks(4) {
            let mut n: u32 = 0;
            for (i, b) in chunk.iter().enumerate() {
                let v = TABLE.iter().position(|t| t == b).ok_or("非法 base64 字符")?;
                n |= (v as u32) << (18 - 6 * i);
            }
            buf.push((n >> 16) as u8);
            if chunk.len() > 2 { buf.push((n >> 8) as u8); }
            if chunk.len() > 3 { buf.push(n as u8); }
        }
        Ok(buf)
    }

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("campus-android-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sample_settings() -> Settings {
        Settings {
            user: "2024001".to_string(),
            password: "secret_pass密码".to_string(),
            operator: "@cmcc".to_string(),
            background_check_interval: 15_000,
            ..Settings::default()
        }
    }

    #[tokio::test]
    async fn 加密落盘_文件不含明文_读回等于原文() {
        let dir = tmp_dir("roundtrip");
        let bridge = fake_bridge();
        let s = sample_settings();
        save_to(&dir, &bridge, &s).await.expect("落盘应成功");
        let raw = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        assert!(!raw.contains("secret_pass"), "磁盘文件不得含明文密码: {raw}");
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back.password, "secret_pass密码");
        assert_eq!(back.user, "2024001");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn 解密失败时置空_配置仍可加载() {
        let dir = tmp_dir("corrupt");
        let bridge = fake_bridge();
        save_to(&dir, &bridge, &sample_settings()).await.unwrap();
        // 换一把"密钥"(不同桥)模拟 Keystore 密钥失效
        let other = CryptoBridge {
            encrypt: Arc::new(|t| Ok(format!("X{t}X"))),
            decrypt: Arc::new(|_| Err("GCM 认证失败".to_string())),
        };
        let back = load_from(&dir, &other).await.unwrap();
        assert_eq!(back.password, "", "解密失败应置空而非报错");
        assert_eq!(back.user, "2024001", "非敏感字段不受影响");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn 旧默认单值SSID_载入时扩为三值() {
        let dir = tmp_dir("ssid-migrate");
        let bridge = fake_bridge();
        let mut s = sample_settings();
        s.required_network_name = "i-wxxy".to_string();
        save_to(&dir, &bridge, &s).await.expect("落盘应成功");
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(
            back.required_network_name,
            "i-wxxy、iwxxy-2、iwxxy-3",
            "旧默认单值载入时扩为三值(桌面 validate 同语义)"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 回归：legacy v0/v5/v7 关键迁移值。直接测 migrate_legacy_defaults 的内存逻辑，
    /// 不依赖文件 IO 或真实 Keystore。
    #[tokio::test]
    async fn legacy_v0_v5_v7_关键迁移值() {
        // v0: 间隔 15s→60s、老默认开关刷开、终点 0→1380、定时 0→1440、网关 10.2.127.254→10.1.1.1
        let mut s = Settings {
            config_schema_version: 0,
            background_check_interval: 15_000,
            auto_login_on_start: false,
            enable_background_check: false,
            auto_login_on_preparation: false,
            enable_network_name_check: false,
            skip_ttfb_in_latency: false,
            skip_content_in_latency: false,
            campus_check_end_minutes: 0,
            background_check_idle_interval: 0,
            scheduled_login_minutes: 0,
            scheduled_logout_minutes: 0,
            campus_gateway: "10.2.127.254".to_string(),
            fixed_gateway: "10.2.127.254".to_string(),
            ..Settings::default()
        };
        migrate_legacy_defaults(std::path::Path::new(""), &fake_bridge(), &mut s).await;
        assert_eq!(s.config_schema_version, 8);
        assert_eq!(s.background_check_interval, 60_000);
        assert!(s.auto_login_on_start && s.enable_background_check && s.auto_login_on_preparation);
        assert!(s.enable_network_name_check && s.skip_ttfb_in_latency && s.skip_content_in_latency);
        assert_eq!(s.campus_check_end_minutes, 1380);
        assert_eq!(s.background_check_idle_interval, 300_000);
        assert_eq!(s.scheduled_login_minutes, 1440);
        assert_eq!(s.scheduled_logout_minutes, 1440);
        assert_eq!(s.campus_gateway, "10.1.1.1");
        assert_eq!(s.fixed_gateway, "10.1.1.1");

        // v5: 只走 v6/v7/v8，不回刷 <3 的老开关；质量间隔 60s→600s、夜切 false→true
        let mut s5 = Settings {
            config_schema_version: 5,
            latency_test_interval: 60_000,
            enable_night_operator_switch: false,
            scheduled_login_minutes: 0,
            ..Settings::default()
        };
        migrate_legacy_defaults(std::path::Path::new(""), &fake_bridge(), &mut s5).await;
        assert_eq!(s5.config_schema_version, 8);
        assert_eq!(s5.latency_test_interval, 600_000);
        assert!(s5.enable_night_operator_switch);
        assert_eq!(s5.scheduled_login_minutes, 1440);

        // v7: 仅网关迁移，夜切/定时已迁移过不再变
        let mut s7 = Settings {
            config_schema_version: 7,
            campus_gateway: "10.2.127.254".to_string(),
            enable_night_operator_switch: false,
            scheduled_login_minutes: 0,
            ..Settings::default()
        };
        migrate_legacy_defaults(std::path::Path::new(""), &fake_bridge(), &mut s7).await;
        assert_eq!(s7.campus_gateway, "10.1.1.1");
        assert!(!s7.enable_night_operator_switch, "v7 已过夜切迁移，不得回刷");
        assert_eq!(s7.scheduled_login_minutes, 0, "v7 已过定时迁移，不得回刷");
    }

    /// 契约 fixture：legacy v0/v5 JSON 必须能反序列化为 Settings 并按版本迁移。
    #[test]
    fn fixture_legacy_json_migrates_to_current() {
        let v0_raw = include_str!("../../../contracts/fixtures/android-legacy-v0.json");
        let mut v0: Settings = serde_json::from_str(v0_raw).expect("v0 fixture 必须可反序列化");
        // 直接测内存迁移逻辑（host 可跑，不依赖 :core 盘的统一写口）
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(migrate_legacy_defaults(std::path::Path::new(""), &fake_bridge(), &mut v0));
        assert_eq!(v0.config_schema_version, 8);
        assert_eq!(v0.background_check_interval, 60_000);
        assert_eq!(v0.campus_check_end_minutes, 1380);
        assert_eq!(v0.scheduled_login_minutes, 1440);
        assert_eq!(v0.campus_gateway, "10.1.1.1");

        let v5_raw = include_str!("../../../contracts/fixtures/android-legacy-v5.json");
        let mut v5: Settings = serde_json::from_str(v5_raw).expect("v5 fixture 必须可反序列化");
        rt.block_on(migrate_legacy_defaults(std::path::Path::new(""), &fake_bridge(), &mut v5));
        assert_eq!(v5.config_schema_version, 8);
        assert_eq!(v5.latency_test_interval, 600_000);
        assert!(v5.enable_night_operator_switch);
    }

    #[test]
    fn serde_roundtrip_全字段保持() {
        let expected: serde_json::Value = serde_json::from_str(
            include_str!("../../../contracts/fixtures/android-default.json"),
        )
        .expect("默认 fixture 必须是合法 JSON");
        let actual = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(actual, expected, "Rust 默认配置与契约 fixture 全字段漂移");

        let back: Settings = serde_json::from_value(actual.clone()).unwrap();
        assert_eq!(serde_json::to_value(back).unwrap(), actual, "round-trip 必须全字段保持");
    }

    #[test]
    fn 整份保存保留出站运行时字段() {
        let mut current = Settings::default();
        current.night_operator_restore = "@cmcc".to_string();
        current.outbound_metric_restore = "metric".to_string();
        current.night_outbound_restore = "logged_out".to_string();
        let mut incoming = Settings::default();
        incoming.night_operator_restore = String::new();
        incoming.outbound_metric_restore = String::new();
        incoming.night_outbound_restore = String::new();
        incoming.preserve_runtime_from(&current);
        assert_eq!(incoming.night_operator_restore, "@cmcc");
        assert_eq!(incoming.outbound_metric_restore, "metric");
        assert_eq!(incoming.night_outbound_restore, "logged_out");
    }

    #[test]
    fn 默认值_业务语义() {
        let s = Settings::default();
        assert_eq!(s.portal_url, "http://10.1.99.100");
        assert_eq!(s.campus_gateway, "10.1.1.1");
        assert_eq!(
            s.required_network_name,
            "i-wxxy、iwxxy-2、iwxxy-3",
            "三 SSID 名单默认(2026-10-01 对齐桌面)"
        );
        assert_eq!(s.theme_mode, "dark");
        assert_eq!(s.background_check_interval, 60_000);
        assert_eq!(s.background_check_idle_interval, 300_000, "闲时巡检默认 5min");
        assert_eq!(s.latency_test_interval, 600_000, "质量间隔默认 600s(2026-09-20)");
        assert_eq!(s.config_schema_version, 8, "新装即当前版本,不触发迁移");
        assert!(!s.enable_night_operator_switch, "夜切默认关闭(2026-10-02)");
        assert_eq!(s.scheduled_login_minutes, 1440, "定时动作默认禁用哨兵 1440");
        assert_eq!(s.scheduled_logout_minutes, 1440);
        assert_eq!(s.campus_check_end_minutes, 1380, "检测时段终点默认 23:00");
        assert_eq!(s.max_disconnect_reconnect, 3);
        assert!(s.self_hello_enabled);
        // 2026-09-12 起默认关闭(省电),质量页由后台检测状态代替展示
        assert!(!s.enable_network_quality);
        // 2026-09-10 起开箱即用:自动化登录/检测、网络验证、质量跳过项默认开启
        assert!(s.auto_login_on_start);
        assert!(s.enable_background_check);
        assert!(s.auto_login_on_preparation);
        assert!(s.enable_network_name_check);
        assert!(s.skip_ttfb_in_latency);
        assert!(s.skip_content_in_latency);
        // 开机自启不属于登录自动化,保持用户主动开启
        assert!(!s.enable_boot_autostart);
        // WebVPN 校外访问(对齐桌面默认:凭据空、总开关开)
        assert_eq!(s.vpn_account, "");
        assert_eq!(s.vpn_password_enc, "");
        assert!(s.self_service_via_vpn, "校外经 WebVPN 访问默认开启(桌面同默认)");
    }

    #[tokio::test]
    async fn 迁移_旧默认15s升60s且落盘后用户值不被覆盖() {
        let dir = tmp_dir("migrate");
        let bridge = fake_bridge();
        // 构造 v0 旧配置:15s 间隔(历史默认值)+ 历史默认开启的质量检测 + 历史默认关闭的自动化/验证开关
        let mut old = sample_settings();
        old.config_schema_version = 0;
        old.background_check_interval = 15_000;
        old.enable_network_quality = true;
        old.auto_login_on_start = false;
        old.enable_background_check = false;
        old.auto_login_on_preparation = false;
        old.enable_network_name_check = false;
        old.skip_ttfb_in_latency = false;
        old.skip_content_in_latency = false;
        save_to(&dir, &bridge, &old).await.unwrap();
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back.background_check_interval, 60_000, "旧默认应迁移为 60s");
        assert!(back.auto_login_on_start, "v2 迁移应刷开自动化登录");
        assert!(back.enable_background_check);
        assert!(back.auto_login_on_preparation);
        assert!(back.enable_network_name_check);
        assert!(back.skip_ttfb_in_latency);
        assert!(back.skip_content_in_latency);
        assert!(!back.enable_network_quality, "v3 迁移应关闭质量检测");
        assert_eq!(back.background_check_idle_interval, 300_000, "v4 迁移应补闲时间隔");
        assert_eq!(back.campus_check_end_minutes, 1380, "v5 迁移应刷检测时段终点旧默认 0→23:00");
        assert_eq!(back.latency_test_interval, 600_000, "v6 迁移应刷质量间隔旧默认 60s→600s");
        assert!(back.enable_night_operator_switch, "v7 迁移应夜切换默认开");
        assert_eq!(back.scheduled_login_minutes, 1440, "v7 迁移应把禁用值 0 刷为哨兵 1440");
        assert_eq!(back.scheduled_logout_minutes, 1440);
        assert_eq!(back.config_schema_version, 8);
        // 迁移已落盘:此后用户主动设回 15s/开质量检测是明确意图,不再被覆盖
        let mut manual = back.clone();
        manual.background_check_interval = 15_000;
        manual.auto_login_on_start = false;
        manual.enable_network_quality = true;
        manual.campus_check_end_minutes = 0; // 用户显式设回 0(仅开始时间限制)
        save_to(&dir, &bridge, &manual).await.unwrap();
        let back2 = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back2.background_check_interval, 15_000, "v3 配置不再迁移间隔");
        assert_eq!(back2.campus_check_end_minutes, 0, "迁移后用户主动设回 0 不被覆盖");
        assert!(!back2.auto_login_on_start, "迁移后用户主动关闭不被覆盖");
        assert!(back2.enable_network_quality, "迁移后用户主动开启质量检测不被覆盖");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn 迁移_非旧默认值保持不动() {
        let dir = tmp_dir("migrate-keep");
        let bridge = fake_bridge();
        let mut old = sample_settings();
        old.config_schema_version = 0;
        old.background_check_interval = 30_000; // 用户主动设过的值
        save_to(&dir, &bridge, &old).await.unwrap();
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back.background_check_interval, 30_000, "非旧默认值不迁移");
        assert_eq!(back.config_schema_version, 8);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn 迁移_v5质量间隔旧默认刷v6且用户值不被覆盖() {
        let dir = tmp_dir("migrate-v6");
        let bridge = fake_bridge();
        // 构造 v5 旧配置:质量间隔 60s(旧默认)
        let mut old = sample_settings();
        old.config_schema_version = 5;
        old.latency_test_interval = 60_000;
        save_to(&dir, &bridge, &old).await.unwrap();
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back.latency_test_interval, 600_000, "v6 迁移应刷质量间隔旧默认");
        assert_eq!(back.config_schema_version, 8);
        // 迁移已落盘:用户主动设回 60s 是明确意图,不再被覆盖
        let mut manual = back.clone();
        manual.latency_test_interval = 60_000;
        save_to(&dir, &bridge, &manual).await.unwrap();
        let back2 = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back2.latency_test_interval, 60_000, "迁移后用户主动设回 60s 不被覆盖");
        assert_eq!(back2.config_schema_version, 8);
        // 用户显式设过的其他值(300s)迁移时保持不动
        let dir2 = tmp_dir("migrate-v6-keep");
        let mut custom = sample_settings();
        custom.config_schema_version = 5;
        custom.latency_test_interval = 300_000;
        save_to(&dir2, &bridge, &custom).await.unwrap();
        let back3 = load_from(&dir2, &bridge).await.unwrap();
        assert_eq!(back3.latency_test_interval, 300_000, "非旧默认值不迁移");
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&dir2).ok();
    }

    #[tokio::test]
    async fn 迁移_v7旧网关默认刷10_1_1_1() {
        let dir = tmp_dir("migrate-v8");
        let bridge = fake_bridge();
        // 构造 v7 旧配置:网关仍是旧默认 10.2.127.254
        let mut old = sample_settings();
        old.config_schema_version = 7;
        old.campus_gateway = "10.2.127.254".to_string();
        old.fixed_gateway = "10.2.127.254".to_string();
        save_to(&dir, &bridge, &old).await.unwrap();
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back.campus_gateway, "10.1.1.1", "v8 迁移应刷校园网关旧默认");
        assert_eq!(back.fixed_gateway, "10.1.1.1", "v8 迁移应刷固定网关旧默认");
        assert_eq!(back.config_schema_version, 8);
        // 用户手填过的其他地址不被迁移覆盖
        let dir2 = tmp_dir("migrate-v8-keep");
        let mut custom = sample_settings();
        custom.config_schema_version = 7;
        custom.campus_gateway = "10.2.38.1".to_string();
        custom.fixed_gateway = "10.2.38.1".to_string();
        save_to(&dir2, &bridge, &custom).await.unwrap();
        let back2 = load_from(&dir2, &bridge).await.unwrap();
        assert_eq!(back2.campus_gateway, "10.2.38.1", "非旧默认值不迁移");
        assert_eq!(back2.fixed_gateway, "10.2.38.1", "非旧默认值不迁移");
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&dir2).ok();
    }

    #[test]
    fn camelCase_序列化契约() {
        let s = sample_settings();
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"backgroundCheckInterval\""));
        assert!(json.contains("\"enableNetworkNameCheck\""));
        // VPN 3 字段与桌面 Config 序列化键名一致(camelCase IPC 契约)
        assert!(json.contains("\"vpnAccount\""));
        assert!(json.contains("\"vpnPasswordEnc\""));
        assert!(json.contains("\"selfServiceViaVpn\""));
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.user, s.user);
    }

    #[test]
    fn 掩码出口_非空变星号_空保持空() {
        let mut s = sample_settings();
        let v = masked_for_display(&s);
        assert_eq!(v["password"], "***");
        assert!(!v.to_string().contains("secret_pass"));
        s.password.clear();
        let v = masked_for_display(&s);
        assert_eq!(v["password"], "");
    }

    #[test]
    fn 掩码出口_vpn密文打码() {
        let mut s = sample_settings();
        s.vpn_password_enc = "keystore-cipher-xyz".to_string();
        let v = masked_for_display(&s);
        assert_eq!(v["vpnPasswordEnc"], "***", "VPN 密文出站必须打码");
        assert!(!v.to_string().contains("keystore-cipher-xyz"), "密文原文不得出站");
        s.vpn_password_enc.clear();
        let v = masked_for_display(&s);
        assert_eq!(v["vpnPasswordEnc"], "");
    }

    #[tokio::test]
    async fn vpn密文落盘回环_原样保留不二次加密() {
        // vpn_password_enc 内存态即密文(Keystore 加密产物),save_file 不再处理,
        // 落盘/读回必须原样保留(与桌面密文即落盘形态同语义)
        let dir = tmp_dir("vpn-enc-roundtrip");
        let bridge = fake_bridge();
        let mut s = sample_settings();
        s.vpn_account = "20250001".to_string();
        s.vpn_password_enc = "keystore-cipher-xyz".to_string();
        s.self_service_via_vpn = true;
        save_to(&dir, &bridge, &s).await.unwrap();
        let raw = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        assert!(raw.contains("\"vpnPasswordEnc\": \"keystore-cipher-xyz\""), "密文原样落盘: {raw}");
        let back = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(back.vpn_account, "20250001");
        assert_eq!(back.vpn_password_enc, "keystore-cipher-xyz");
        assert!(back.self_service_via_vpn);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn vpn密码字段回退_掩码与空保留已存密文() {
        // save_config 对 vpn_password_enc 的回退语义(桌面 config_cmd 同构):
        // 前端 Config 不含该字段,回传恒空;掩码回传不得覆盖真实密文
        assert_eq!(resolve_password_field("", "stored_cipher", false), "stored_cipher");
        assert_eq!(resolve_password_field("***", "stored_cipher", false), "stored_cipher");
        assert_eq!(resolve_password_field("new_cipher", "stored_cipher", false), "new_cipher");
    }

    #[test]
    fn 密码字段回退语义_与桌面同构() {
        // 掩码占位符 → 保留已存值
        assert_eq!(resolve_password_field("***", "real", false), "real");
        // 空串 → 保留已存值
        assert_eq!(resolve_password_field("", "real", false), "real");
        // 新值 → 采用新值
        assert_eq!(resolve_password_field("new_pass", "real", false), "new_pass");
        // 显式清除 → 置空
        assert_eq!(resolve_password_field("***", "real", true), "");
        // 用户真实密码恰为 *** 时也可落盘(加密后无明文风险)
        assert_eq!(resolve_password_field("real", "old", false), "real");
    }

    #[tokio::test]
    async fn 空密码不写密文位() {
        let dir = tmp_dir("emptypwd");
        let bridge = fake_bridge();
        let mut s = sample_settings();
        s.password.clear();
        save_to(&dir, &bridge, &s).await.unwrap();
        let raw = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        assert!(!raw.contains("passwordCipher") || raw.contains("\"passwordCipher\": \"\""),
            "空密码不得产生密文: {raw}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 账号卡"密码是否已保存"判据：必须落在 disk 形态（密文位）上，不能看外露
    /// Settings.password —— 落盘时它被刻意清空（EncodedSettings 只留密文），
    /// 照档案 JSON 的 settings.password 判空会永远得到"未保存"（用户真机反馈）。
    #[tokio::test]
    async fn 密码已保存判据_落盘后仍为已保存() {
        let dir = tmp_dir("savedpwdjudge");
        let bridge = fake_bridge();
        save_to(&dir, &bridge, &sample_settings()).await.unwrap();
        let raw = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert!(password_saved_in_json(&v), "带密码落盘后判据必须为已保存");
        // 外露字段确实为空（说明判据不能取它）
        assert_eq!(v["settings"]["password"], "", "外露 password 应恒空");

        let mut empty = sample_settings();
        empty.password.clear();
        save_to(&dir, &bridge, &empty).await.unwrap();
        let raw = std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert!(!password_saved_in_json(&v), "空密码落盘后判据必须为未保存");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn 并发更新不同字段_后写者不得用旧快照覆盖() {
        let dir = tmp_dir("concurrent-update");
        let bridge = fake_bridge();
        save_to(&dir, &bridge, &Settings::default()).await.unwrap();

        let first_dir = dir.clone();
        let first = tokio::spawn(async move {
            update_at(&first_dir, &fake_bridge(), |s| {
                s.user = "并发甲".to_string();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }, |_| async {})
            .await
            .unwrap();
        });
        let second_dir = dir.clone();
        let second = tokio::spawn(async move {
            update_at(&second_dir, &fake_bridge(), |s| {
                s.portal_url = "并发乙".to_string();
            }, |_| async {})
            .await
            .unwrap();
        });
        first.await.unwrap();
        second.await.unwrap();

        let persisted = load_from(&dir, &bridge).await.unwrap();
        assert_eq!(persisted.user, "并发甲", "先写者字段不得被旧快照覆盖");
        assert_eq!(persisted.portal_url, "并发乙", "后写者字段必须落盘");
        std::fs::remove_dir_all(&dir).ok();
    }
}
