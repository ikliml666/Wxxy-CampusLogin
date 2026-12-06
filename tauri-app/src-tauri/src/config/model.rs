use serde::{Deserialize, Serialize};

pub const PASSWORD_MASK: &str = "***";
pub const AUTO_DETECT_ADAPTER: &str = "自动检测";

#[derive(Debug, Clone, Serialize, Deserialize)]
// 容器级 default：任一字段缺失（旧版本配置/手工编辑）都用 Default 补齐，
// 否则 serde 缺一个字段即整体反序列化失败 → 上层全量重置丢配置
#[serde(default)]
pub struct Config {
    pub user: String,
    #[serde(default)]
    pub password: String,
    /// 是否启用 Windows Hello 操作验证（默认 true）。关闭后自助服务面板与绑定
    /// 操作不再弹验证，但"查看运营商账户密码"仍强制验证（后端 TTL 校验不受此
    /// 开关影响，防止一键关闭保护后明文裸奔）
    #[serde(rename = "selfHelloEnabled", default = "default_true")]
    pub self_hello_enabled: bool,
    /// 自助服务面板每次操作都二次验证（默认 false：切入面板验证一次后共用）；
    /// 与 selfHelloTtlMinutes 叠加——开启后面板内每次刷新/注销/查询都验证，
    /// 验证时效只作用于绑定门与查看明文等其他门
    #[serde(rename = "selfReverifyEachAction", default)]
    pub self_reverify_each_action: bool,
    /// Windows 身份验证时效（分钟，默认 10；0 = 每次操作都验证）：验证通过后在
    /// 该时长内执行敏感操作无需重复验证。修改该值本身需先通过身份验证（前端验证门），
    /// 后端按此校验 reveal 等敏感命令的时效
    #[serde(rename = "selfHelloTtlMinutes", default = "default_verify_ttl_minutes")]
    pub self_hello_ttl_minutes: u64,
    pub operator: String,
    pub adapter1: String,
    pub adapter2: String,
    /// 主适配器绑定的账号 id（R1，设备级配置，仅桌面）；空 = 跟随当前激活账号。
    /// 切换账号时不得被账号档案覆盖（切账号不改变"网卡→账号"映射）
    #[serde(rename = "adapter1Account")]
    pub adapter1_account: String,
    /// 副适配器绑定的账号 id，语义同 adapter1_account
    #[serde(rename = "adapter2Account")]
    pub adapter2_account: String,
    #[serde(rename = "dualAdapter")]
    pub dual_adapter: bool,
    #[serde(rename = "autoLoginOnStart")]
    pub auto_login_on_start: bool,
    #[serde(rename = "autoExitAfterLogin")]
    pub auto_exit_after_login: bool,
    #[serde(rename = "minimizeToTray")]
    pub minimize_to_tray: bool,
    /// 轻量化模式：关闭按钮销毁 WebView 仅留后端与托盘，重建前自动开 Windows
    /// 效率模式并延长检测间隔。桌面专属平台能力，安卓 Settings 无此字段
    #[serde(rename = "lightweightMode", default = "default_true")]
    pub lightweight_mode: bool,
    #[serde(rename = "hiddenStart")]
    pub hidden_start: bool,
    #[serde(rename = "autoLaunch")]
    pub auto_launch: bool,
    #[serde(rename = "enableBackgroundCheck")]
    pub enable_background_check: bool,
    #[serde(rename = "backgroundCheckInterval")]
    pub background_check_interval: u64,
    #[serde(rename = "autoLoginOnPreparation")]
    pub auto_login_on_preparation: bool,
    /// 自动切换运营商（原晚间断网自动切换）总开关：到点把 operator 切至无锡学院（空串），次日
    /// 恢复窗口内切回；判定逻辑见 config::night_switch（跨平台纯函数）
    #[serde(rename = "enableNightOperatorSwitch", default)]
    pub enable_night_operator_switch: bool,
    /// 切至无锡学院前暂存的原运营商；空 = 未处于切换态。恢复后清空
    #[serde(rename = "nightOperatorRestore", default)]
    pub night_operator_restore: String,
    /// 自动出站切换总开关（桌面，默认关）：连续两轮公网失败且登录无法恢复时，
    /// 按优先级切到确认可上网的非校园网卡；定时切换时刻仅是附加检测触发。
    #[serde(rename = "enableNightOutboundSwitch", default)]
    pub enable_night_outbound_switch: bool,
    /// 夜间切换的恢复时刻（当日分钟数，如 450 = 07:30）：恢复窗自此刻开启，
    /// 把夜间切出的出站/运营商还原。0 或越界（≥ 1380 即 23:00 切点）回落默认
    /// 07:30，见 config::night_switch::restore_start_minutes。2026-10-26 起可配置，
    /// 因校园网恢复时刻因作息而异，硬编码 07:30 无法适配。安卓端消费此字段
    #[serde(rename = "nightRestoreMinutes", default)]
    pub night_restore_minutes: u32,
    /// 夜间切换的提前准备分钟数（桌面）：在切换时刻前这么多分钟开始把 WLAN
    /// 切到放行名单里的可用网络（出站/跃点仍在切换时刻才动）。0 = 关闭，
    /// 即到点才开始断与连。上限 180，见 config::wifi_curfew::prepare_lead_minutes
    #[serde(rename = "nightPrepareMinutes", default = "default_night_prepare_minutes")]
    pub night_prepare_minutes: u32,
    /// WiFi 就寝守则总开关（跨平台）: 周日至周四 23:00、周五六 23:30 起阻断
    /// `wifiCurfewExcluded` 里的 WiFi 连接，次日 `nightRestoreMinutes` 恢复。
    /// 时段与夜切共用一份时间表（见 config::wifi_curfew）
    #[serde(rename = "enableWifiCurfew", default)]
    pub enable_wifi_curfew: bool,
    /// 就寝时段阻断的 WiFi 名称列表；默认校园网三值。含 "*" 时表示
    /// 「除 wifiCurfewAllowed 外全部阻断」（宿舍自带路由器的白名单场景）
    #[serde(rename = "wifiCurfewExcluded", default = "default_wifi_curfew_excluded")]
    pub wifi_curfew_excluded: Vec<String>,
    /// 就寝时段仍允许连接的 WiFi 名称列表（优先于排除列表）：宿舍路由器等
    /// 不随校园网断网的 SSID 放这里
    #[serde(rename = "wifiCurfewAllowed", default)]
    pub wifi_curfew_allowed: Vec<String>,
    /// 弱信号断开阈值(dBm,0 = 关闭):连着的 WiFi 信号低于它时关掉 WiFi 走流量,
    /// 之后每分钟开一次 WiFi 复探,信号恢复即保持开启。安卓端执行,桌面端不消费
    #[serde(rename = "wifiCurfewWeakRssi", alias = "wifi_curfew_weak_rssi", default)]
    pub wifi_curfew_weak_rssi: i32,
    /// 执行通道:"auto"(Shizuku 优先,回落 root)/"adb"(只走 Shizuku)/"root"(只走 su)。
    /// 用户显式选定时不再自动回落,便于在两条通道都可用时指定其中一条
    #[serde(rename = "wifiCurfewChannel", alias = "wifi_curfew_channel", default = "default_wifi_curfew_channel")]
    pub wifi_curfew_channel: String,
    /// 就寝守则亲手改过连接模式的 WiFi 快照：`[{ssid, mode}]` JSON（mode 为
    /// "auto"/"manual"）。非空 = 存在待还原的 profile 改动；恢复时逐条还原并清空。
    /// 只记本功能亲手改过的 SSID，不按当前状态推断。安卓端不消费此字段
    #[serde(rename = "wifiCurfewProfileRestore", default)]
    pub wifi_curfew_profile_restore: String,
    /// 出口故障判定：连续多少轮公网不可达才切出站（默认 2，1–5）。网络检测参数弹窗可调
    #[serde(rename = "outboundFailureRounds", default = "default_outbound_failure_rounds")]
    pub outbound_failure_rounds: u32,
    /// 切换态切回原出口所需的连续健康轮数（默认 2，1–5）
    #[serde(rename = "outboundHealthyRounds", default = "default_outbound_healthy_rounds")]
    pub outbound_healthy_rounds: u32,
    /// 切换路径的公网健康探测超时（毫秒，默认 1000，500–5000）
    #[serde(rename = "outboundProbeTimeoutMs", default = "default_outbound_probe_timeout_ms")]
    pub outbound_probe_timeout_ms: u32,
    /// 切换失败退避阶梯起点（秒，默认 60，10–600）：首败等待，之后每失败翻倍
    #[serde(rename = "outboundBackoffStartSecs", default = "default_outbound_backoff_start_secs")]
    pub outbound_backoff_start_secs: u32,
    /// 退避封顶（秒，默认 300，60–1800，且不小于起点）
    #[serde(rename = "outboundBackoffMaxSecs", default = "default_outbound_backoff_max_secs")]
    pub outbound_backoff_max_secs: u32,
    /// 夜间出站目标网卡名（默认 "WLAN"）：用户在网卡卡片上显式指定。选卡时该卡
    /// 提到最前，其后是其余无线卡、有线卡；每张都要过校园网判定与网关/公网探测，
    /// 目标卡不可用（不存在/无 IP/判定为校园网）时自动落到下一张，不会因一张卡
    /// 失效让整夜不切换。平台专属配置，安卓端无出站切换能力，不镜像。
    #[serde(rename = "outboundNightTarget", default = "default_outbound_night_target")]
    pub outbound_night_target: String,
    /// 切换态快照：`[{guid, family, automatic, metric}]` JSON（仅目标卡 IPv4/IPv6 两族）。
    /// 非空 = 桌面处于出站切换态。运行时修改重启即还原，快照跨应用重启仍有效。
    /// 导入配置时清空（本机系统状态不可迁移）。安卓端不消费此字段
    #[serde(rename = "outboundMetricRestore", default)]
    pub outbound_metric_restore: String,
    /// 原出口连接重置现场：`[{guid, name}]` JSON。非空 = 「写跃点→下线→启用」
    /// 尚未完整完成，重放须先续做这段事务；还原与 adapter_watch 闸门也以名单为准，
    /// 不按当前状态推断（USB 网卡状态判定不可靠）。导入配置时保留本机值。
    /// 安卓端不消费此字段
    #[serde(rename = "outboundDisabledAdapters", default)]
    pub outbound_disabled_adapters: String,
    /// 夜间切换新增的兜底默认路由快照：`{dest, mask, gateway, metric, ifIndex}` JSON
    /// （runtime 路由，排在 TUN 等既有默认路由之后，仅当它们全部消失时接管出站）。
    /// 空 = 未加路由。导入配置时清空。安卓端不消费此字段
    #[serde(rename = "outboundStandbyRoute", default)]
    pub outbound_standby_route: String,
    /// Portal 旁路路由快照：`{dest, gateway, ifIndex, metric}` JSON。出站切到别的
    /// 网卡后，登录请求仍需到达校园 Portal——给原网卡加一条 /32 主机路由让这部分
    /// 流量绕回原卡，其余流量照常走新出口。空 = 未加。导入配置时保留本机值。
    /// 安卓端不消费此字段
    #[serde(rename = "outboundPortalRoute", default)]
    pub outbound_portal_route: String,
    /// 手动/故障切换的恢复保持标记（num_days_from_ce；0=无）：只在实际进入切换态后
    /// 写入，冻结当日的自动 Restore，绝不冻结计划 Switch。次日恢复或手动还原后清零。
    /// 与切换态快照同属本机系统状态，导入配置时保留本机值。安卓端不消费此字段
    #[serde(rename = "outboundManualHoldDay", default)]
    pub outbound_manual_hold_day: i32,
    /// 安卓切换态标记：值恒 "logged_out"（纯标记，不暂存账号名）。非空 = 安卓处于
    /// 出站切换态（已注销等待晨间重登）。切账号时清空。桌面端不消费此字段
    #[serde(rename = "nightOutboundRestore", default)]
    pub night_outbound_restore: String,
    /// DNS 优化目标适配器名单（网卡名）。一键优化/恢复 DNS 只作用于这份名单，
    /// 不再跟随适配器设置卡的主/副解析；空 = 用户未选择，操作时提示先去卡片选择。
    /// 安卓端不消费此字段（DNS 优化为桌面专属功能）
    #[serde(rename = "dnsOptimizeAdapters", default)]
    pub dns_optimize_adapters: Vec<String>,
    /// 公网可达性检测目标（HTTPS 443 主机名列表）：夜间/故障切换的候选卡复核与联网
    /// 判定共用这份清单；空 = 使用内置默认（www.baidu.com、cn.bing.com）。
    /// 只接受主机名（不含协议/端口），由 validate 清洗与校验。
    /// 安卓端不消费此字段（无出站切换与多网卡探测）
    #[serde(rename = "internetProbeHosts", default)]
    pub internet_probe_hosts: Vec<String>,
    /// 在线设备自定义名字（键 = 12 位 hex MAC，值 = 显示别名；自助服务面板设备卡
    /// 卡头展示）。与安卓 Settings.deviceAliases 同构同契约；default 保证旧配置
    /// 文件缺字段向后兼容，无需版本迁移
    #[serde(rename = "deviceAliases", default)]
    pub device_aliases: std::collections::HashMap<String, String>,
    #[serde(rename = "autoExitOnOnline")]
    pub auto_exit_on_online: bool,
    #[serde(rename = "themeMode")]
    pub theme_mode: String,
    #[serde(rename = "enableNotification")]
    pub enable_notification: bool,
    #[serde(rename = "activeAccount")]
    pub active_account: String,
    /// 本文件所属账号的显示名（R3，与内部 id 分离，可含空格/emoji 等任意字符）；
    /// 空 → 读取阶段兜底用账号 id
    #[serde(rename = "displayName")]
    pub display_name: String,
    #[serde(rename = "enableLatencyTest")]
    pub enable_latency_test: bool,
    #[serde(rename = "latencyTestInterval")]
    pub latency_test_interval: u64,
    #[serde(rename = "customThemeColor")]
    pub custom_theme_color: String,
    #[serde(rename = "defaultPanel")]
    pub default_panel: String,
    #[serde(rename = "enableNetworkQuality")]
    pub enable_network_quality: bool,
    #[serde(rename = "skipTtfbInLatency", default = "default_true")]
    pub skip_ttfb_in_latency: bool,
    #[serde(rename = "skipContentInLatency", default = "default_true")]
    pub skip_content_in_latency: bool,
    #[serde(rename = "portalUrl", default = "default_portal_url")]
    pub portal_url: String,
    #[serde(rename = "fixedGateway", default = "default_fixed_gateway")]
    pub fixed_gateway: String,
    #[serde(rename = "requiredNetworkName", default = "default_required_network_name", deserialize_with = "deserialize_required_network_name")]
    pub required_network_name: String,
    #[serde(rename = "enableNetworkNameCheck", default = "default_true")]
    pub enable_network_name_check: bool,
    #[serde(rename = "campusGateway", default = "default_campus_gateway", deserialize_with = "deserialize_campus_gateway")]
    pub campus_gateway: String,
    /// 检查/下载更新渠道优先级: "mirror"=镜像加速优先(默认) | "github"=官方优先
    #[serde(rename = "updateSource", default)]
    pub update_source: String,
    #[serde(rename = "campusExitOnFail", default = "default_true")]
    pub campus_exit_on_fail: bool,
    /// 非校园网自动退出生效时段起点（分钟数，480=8:00；结束<=起点时视为仅受起点限制）
    #[serde(rename = "campusExitStartMinutes", default = "default_campus_exit_start_minutes")]
    pub campus_exit_start_minutes: u16,
    /// 非校园网自动退出生效时段终点（分钟数，1380=23:00，不含该时刻）
    #[serde(rename = "campusExitEndMinutes", default = "default_campus_exit_end_minutes")]
    pub campus_exit_end_minutes: u16,
    #[serde(rename = "campusCheckStartMinutes", alias = "campusCheckStartHour", default = "default_campus_check_start_minutes")]
    pub campus_check_start_minutes: u16,
    /// 校园网检测时段终点（分钟数，1380=23:00；<= 开始时间时退化为仅开始时间限制）
    #[serde(rename = "campusCheckEndMinutes", default = "default_campus_check_end_minutes")]
    pub campus_check_end_minutes: u16,
    /// 按星期分组的检测时段：非空时覆盖上面两项单一起止，未被任何组覆盖的星期
    /// 整天不检测。判定见 config::check_window（双端单点）
    #[serde(rename = "campusCheckWindows", default)]
    pub campus_check_windows: Vec<crate::config::check_window::CheckWindowGroup>,
    /// 每日定时登录时刻（分钟数，1440=禁用哨兵、0=真实的 00:00；到点即触发含过点补触发，判定见 config::schedule）
    #[serde(rename = "scheduledLoginMinutes", default)]
    pub scheduled_login_minutes: u16,
    /// 每日定时注销时刻（分钟数，1440=禁用哨兵；语义同 scheduled_login_minutes）
    #[serde(rename = "scheduledLogoutMinutes", default)]
    pub scheduled_logout_minutes: u16,
    #[serde(rename = "logRetentionDays", default = "default_log_retention_days")]
    pub log_retention_days: u32,
    /// 日志等级（debug/info/warning/error/silent，默认 warning）。低于该等级的
    /// 日志在入口过滤，不产生格式化与写盘开销；silent 为完全关闭
    #[serde(rename = "logLevel", default = "default_log_level")]
    pub log_level: String,
    /// 模块级日志过滤（如 login=debug,monitor=info），空 = 只按全局等级过滤。
    /// 环境变量 CAMPUS_LOG_FILTER 存在时以环境变量为准
    #[serde(rename = "logModuleLevels", default)]
    pub log_module_levels: String,
    #[serde(rename = "maxDisconnectReconnect", default = "default_max_disconnect_reconnect")]
    pub max_disconnect_reconnect: u32,
    #[serde(rename = "autoLoginCooldownSecs", default = "default_auto_login_cooldown_secs")]
    pub auto_login_cooldown_secs: u64,
    /// 校园网认证异常（网关可达、Portal 不可达）时自动换 MAC 重新获取 IP 并登录。
    /// 认证入口坏掉后重复登录无效，换一个 DHCP 身份才能恢复；但换 MAC 会短暂断网
    /// 且可能触发校方风控，因此节流（冷却 + 每日上限）并允许关闭
    #[serde(rename = "enableMacRenewOnAuthError", default = "default_true")]
    pub enable_mac_renew_on_auth_error: bool,
    /// 上面这项动作的最小间隔（秒）：一次换 MAC 含网卡重启与 DHCP 等待，恢复期内
    /// 反复触发只会把尚未稳定的链路再打断
    #[serde(rename = "macRenewCooldownSecs", default = "default_mac_renew_cooldown_secs")]
    pub mac_renew_cooldown_secs: u64,
    /// 上面这项动作的每日次数上限：防止判定误报导致整日反复换 MAC
    #[serde(rename = "macRenewDailyLimit", default = "default_mac_renew_daily_limit")]
    pub mac_renew_daily_limit: u32,
    #[serde(rename = "skipSha256WhenMissing", default)]
    pub skip_sha256_when_missing: bool,
    /// WebVPN 登录账号（学号，明文；自助服务校外回退用，与校园网登录 user 允许不同）
    #[serde(rename = "vpnAccount", default)]
    pub vpn_account: String,
    /// WebVPN CAS 登录密码（account::crypto DPAPI 密文，内存与磁盘同值；
    /// 出站经 mask_in_place 一律打码，前端回传空/MASK 时 save_config 保留当前值）
    #[serde(rename = "vpnPasswordEnc", default)]
    pub vpn_password_enc: String,
    /// 自助服务自动 VPN 回退总开关（默认 true）：非校园网且已保存 VPN 凭据时，
    /// 自助服务请求自动经 WebVPN 网关包装访问；关闭则永远直连
    #[serde(rename = "selfServiceViaVpn", default = "default_true")]
    pub self_service_via_vpn: bool,
    #[serde(rename = "configVersion", default)]
    pub config_version: u32,
}

fn deserialize_non_empty_or<'de, D>(deserializer: D, default_fn: fn() -> String) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s: String = String::deserialize(deserializer)?;
    if s.is_empty() {
        Ok(default_fn())
    } else {
        Ok(s)
    }
}

fn deserialize_campus_gateway<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_non_empty_or(deserializer, default_campus_gateway)
}

fn deserialize_required_network_name<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_non_empty_or(deserializer, default_required_network_name)
}

fn default_true() -> bool { true }

/// 身份验证时效默认 10 分钟（与 v2.4.x 硬编码的 600s 一致）
fn default_verify_ttl_minutes() -> u64 { 10 }

fn default_campus_check_start_minutes() -> u16 { 460 }

/// 2026-09-13 起 1380=23:00（旧默认 0=仅开始时间限制），存量配置由
/// validate 的 config_version v2→v3 迁移一次性刷新
fn default_campus_check_end_minutes() -> u16 { 1380 }

fn default_campus_exit_start_minutes() -> u16 { 480 }

fn default_campus_exit_end_minutes() -> u16 { 1380 }

pub fn default_fixed_gateway() -> String {
    "10.1.1.1".to_string()
}

pub fn default_log_retention_days() -> u32 { 7 }

fn default_log_level() -> String { "warning".to_string() }
fn default_wifi_curfew_channel() -> String { "auto".to_string() }

fn default_max_disconnect_reconnect() -> u32 { 3 }

fn default_auto_login_cooldown_secs() -> u64 { 60 }
fn default_mac_renew_cooldown_secs() -> u64 { 900 }
fn default_mac_renew_daily_limit() -> u32 { 3 }

pub fn default_portal_url() -> String {
    "http://10.1.99.100".to_string()
}

pub fn default_required_network_name() -> String {
    "i-wxxy、iwxxy-2、iwxxy-3".to_string()
}

/// 就寝守则默认排除的校园网 SSID：与 `default_required_network_name` 的三值同源，
/// 但这里是列表形态（可增删），不复用那个逗号/顿号分隔的字符串字段
/// 提前准备默认值：一小时。给无线留出「发现目标网络 → 连接 → 出网探测」的
/// 余量，到点时 WiFi 已经就位，不必在现场等
pub fn default_night_prepare_minutes() -> u32 {
    60
}

pub fn default_wifi_curfew_excluded() -> Vec<String> {
    vec!["i-wxxy".to_string(), "iwxxy-2".to_string(), "iwxxy-3".to_string()]
}

pub fn default_campus_gateway() -> String {
    "10.1.1.1".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            user: String::new(),
            password: String::new(),
            self_hello_enabled: true,
            self_reverify_each_action: false,
            self_hello_ttl_minutes: default_verify_ttl_minutes(),
            operator: String::new(),
            adapter1: AUTO_DETECT_ADAPTER.to_string(),
            adapter2: String::new(),
            adapter1_account: String::new(),
            adapter2_account: String::new(),
            dual_adapter: false,
            auto_login_on_start: true,
            // 2026-09-20 起默认关闭：配合夜切（登录成功即退出会让夜切后的进程
            // 无法常驻，次日 07:30 恢复被推迟到下次启动）；存量显式值不迁移
            auto_exit_after_login: false,
            minimize_to_tray: false,
            lightweight_mode: true,
            hidden_start: false,
            auto_launch: true,
            enable_background_check: true,
            // 2026-09-20 起 15s → 60s（后台留存优化），存量旧默认由 v3→v4 迁移刷新
            background_check_interval: 60000,
            auto_login_on_preparation: true,
            // 2026-10-02 起默认改回关闭（2026-09-20 曾默认开启并经 v4→v5 迁移刷开存量；
            // 本次存量已落盘的 true 不迁移，由用户在设置页自行关闭）
            enable_night_operator_switch: false,
            night_operator_restore: String::new(),
            enable_night_outbound_switch: false,
            // 0 = 未自定义，回落默认 07:30（见 config::night_switch::restore_start_minutes）
            night_restore_minutes: 0,
            night_prepare_minutes: default_night_prepare_minutes(),
            enable_wifi_curfew: false,
            wifi_curfew_excluded: default_wifi_curfew_excluded(),
            wifi_curfew_allowed: Vec::new(),
            wifi_curfew_weak_rssi: 0,
            wifi_curfew_channel: "auto".to_string(),
            wifi_curfew_profile_restore: String::new(),
            outbound_failure_rounds: 2,
            outbound_healthy_rounds: 2,
            outbound_probe_timeout_ms: 1000,
            outbound_backoff_start_secs: 60,
            outbound_backoff_max_secs: 300,
            outbound_night_target: default_outbound_night_target(),
            outbound_metric_restore: String::new(),
            outbound_disabled_adapters: String::new(),
            outbound_standby_route: String::new(),
            outbound_portal_route: String::new(),
            outbound_manual_hold_day: 0,
            dns_optimize_adapters: Vec::new(),
            internet_probe_hosts: Vec::new(),
            device_aliases: std::collections::HashMap::new(),
            night_outbound_restore: String::new(),
            // 2026-09-20 起默认关闭（与 auto_exit_after_login 同因）；存量不迁移
            auto_exit_on_online: false,
            theme_mode: "dark".to_string(),
            enable_notification: true,
            active_account: String::new(),
            display_name: String::new(),
            enable_latency_test: true,
            // 2026-09-20 起 60s → 600s（后台留存优化），存量旧默认由 v3→v4 迁移刷新
            latency_test_interval: 600000,
            custom_theme_color: "#6366f1".to_string(),
            default_panel: String::new(),
            enable_network_quality: true,
            skip_ttfb_in_latency: true,
            skip_content_in_latency: true,
            portal_url: "http://10.1.99.100".to_string(),
            fixed_gateway: "10.1.1.1".to_string(),
            required_network_name: default_required_network_name(),
            enable_network_name_check: true,
            campus_gateway: "10.1.1.1".to_string(),
            update_source: "mirror".to_string(),
            campus_exit_on_fail: true,
            campus_exit_start_minutes: 480,
            campus_exit_end_minutes: 1380,
            campus_check_start_minutes: 460,
            campus_check_end_minutes: 1380,
            // 空 = 沿用上面单一组起止（存量配置零迁移）
            campus_check_windows: Vec::new(),
            // 每日定时登录/注销默认禁用（2026-09-20 起禁用哨兵为 1440，
            // 0=真实的 00:00 时刻；存量 0 由 v4→v5 迁移刷为 1440）
            scheduled_login_minutes: 1440,
            scheduled_logout_minutes: 1440,
            log_retention_days: 7,
            log_level: default_log_level(),
            log_module_levels: String::new(),
            max_disconnect_reconnect: 3,
            auto_login_cooldown_secs: 60,
            enable_mac_renew_on_auth_error: true,
            mac_renew_cooldown_secs: 900,
            mac_renew_daily_limit: 3,
            skip_sha256_when_missing: false,
            vpn_account: String::new(),
            vpn_password_enc: String::new(),
            // 2026-10-25 起自助服务校外自动回退 WebVPN（已保存凭据时），默认开启
            self_service_via_vpn: true,
            // 2026-09-20 起 v5（夜切默认开启 + 定时动作禁用哨兵），见 validate.rs
            config_version: 6,
        }
    }
}

fn default_outbound_failure_rounds() -> u32 { 2 }
fn default_outbound_healthy_rounds() -> u32 { 2 }
fn default_outbound_probe_timeout_ms() -> u32 { 1000 }
fn default_outbound_backoff_start_secs() -> u32 { 60 }
fn default_outbound_backoff_max_secs() -> u32 { 300 }
fn default_outbound_night_target() -> String { "WLAN".to_string() }

impl Config {
    /// 校园网检测静默期判定（按星期分组，双端单点实现见 config::check_window）。
    ///
    /// 调用方必须传入同一时刻取到的星期与分钟（`infra::local_now_weekday_minutes`）。
    pub fn campus_check_silent_at(&self, weekday: u32, now_minutes: u16) -> bool {
        crate::config::check_window::is_campus_check_silent_on(
            weekday,
            now_minutes,
            self.campus_check_start_minutes,
            self.campus_check_end_minutes,
            &self.campus_check_windows,
        )
    }

    /// 出站掩码（唯一出口约定：所有把 Config 发往前端的路径必须经由本方法，
    /// 不得手工逐字段打码——漏一个字段就是一次明文泄露，account 三命令即前车之鉴）。
    /// 空值保留（未设置语义），非空一律替换为 MASK。
    pub fn masked_for_display(&self) -> Config {
        let mut c = self.clone();
        c.mask_in_place();
        c
    }

    /// 保留本机运行时出站状态字段：这些值由监控写入，前端配置快照可能较早，
    /// 整份保存/导入时用旧快照覆盖会导致切换态、跃点快照与还原标记丢失。
    pub fn preserve_outbound_runtime_from(&mut self, current: &Config) {
        self.night_operator_restore = current.night_operator_restore.clone();
        self.outbound_metric_restore = current.outbound_metric_restore.clone();
        self.outbound_disabled_adapters = current.outbound_disabled_adapters.clone();
        self.outbound_standby_route = current.outbound_standby_route.clone();
        self.outbound_portal_route = current.outbound_portal_route.clone();
        self.outbound_manual_hold_day = current.outbound_manual_hold_day;
        self.night_outbound_restore = current.night_outbound_restore.clone();
        self.wifi_curfew_profile_restore = current.wifi_curfew_profile_restore.clone();
    }

    pub fn mask_in_place(&mut self) {
        if !self.password.is_empty() {
            self.password = PASSWORD_MASK.to_string();
        }
        // VPN 密码密文同样不出站：密文本机可解（DPAPI），出站即泄露可离线
        // 尝试的攻击面，且前端 VpnManageDialog 只需要 saved 布尔与掩码账号
        if !self.vpn_password_enc.is_empty() {
            self.vpn_password_enc = PASSWORD_MASK.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_reconnect_and_cooldown_config() {
        let config = Config::default();
        assert_eq!(config.max_disconnect_reconnect, 3);
        assert_eq!(config.auto_login_cooldown_secs, 60);
    }

    #[test]
    fn serde_missing_reconnect_field_uses_default() {
        // 从默认 Config 序列化的 JSON 中删除新字段，验证反序列化时回退到默认值
        let mut json = serde_json::to_value(Config::default()).unwrap();
        let obj = json.as_object_mut().unwrap();
        obj.remove("maxDisconnectReconnect");
        obj.remove("autoLoginCooldownSecs");
        let config: Config = serde_json::from_value(json).unwrap();
        assert_eq!(config.max_disconnect_reconnect, 3);
        assert_eq!(config.auto_login_cooldown_secs, 60);
    }

    #[test]
    fn 出站运行时字段保留包含运营商暂存() {
        let mut current = Config::default();
        current.night_operator_restore = "@cmcc".to_string();
        current.outbound_metric_restore = "metric".to_string();
        let mut incoming = Config::default();
        incoming.night_operator_restore = String::new();
        incoming.outbound_metric_restore = String::new();
        incoming.preserve_outbound_runtime_from(&current);
        assert_eq!(incoming.night_operator_restore, "@cmcc");
        assert_eq!(incoming.outbound_metric_restore, "metric");
    }

    #[test]
    fn serde_custom_reconnect_config() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        json["maxDisconnectReconnect"] = serde_json::json!(5);
        json["autoLoginCooldownSecs"] = serde_json::json!(120);
        let config: Config = serde_json::from_value(json).unwrap();
        assert_eq!(config.max_disconnect_reconnect, 5);
        assert_eq!(config.auto_login_cooldown_secs, 120);
    }

    /// 新增账号字段 serde 契约锁（双端一致，字段名不得擅改）：
    /// displayName / adapter1Account / adapter2Account，缺省回退空串
    #[test]
    fn serde_account_fields_json_names_and_defaults() {
        let json = serde_json::to_value(Config::default()).unwrap();
        assert_eq!(json["displayName"], "");
        assert_eq!(json["adapter1Account"], "");
        assert_eq!(json["adapter2Account"], "");

        // 旧版本配置文件缺这三个字段 → 容器级 serde(default) 补空串，不整体失败
        let mut old = serde_json::to_value(Config::default()).unwrap();
        let obj = old.as_object_mut().unwrap();
        obj.remove("displayName");
        obj.remove("adapter1Account");
        obj.remove("adapter2Account");
        let config: Config = serde_json::from_value(old).unwrap();
        assert_eq!(config.display_name, "");
        assert_eq!(config.adapter1_account, "");
        assert_eq!(config.adapter2_account, "");

        // 序列化回读
        let config = Config {
            display_name: "我的账号".to_string(),
            adapter1_account: "acc-1".to_string(),
            adapter2_account: "acc_2".to_string(),
            ..Default::default()
        };
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["displayName"], "我的账号");
        assert_eq!(json["adapter1Account"], "acc-1");
        assert_eq!(json["adapter2Account"], "acc_2");
    }

    /// 回归：wifi_curfew_weak_rssi / wifi_curfew_channel 必须与双端 TS camelCase 契约一致。
    /// 此前两字段无 rename，serde 输出 snake_case，前端读 wifiCurfewWeakRssi 恒为 undefined。
    /// 契约 fixture 锁定完整默认形状；仅检查几个字段会让漏字段的假快照通过。
    #[test]
    fn fixture_desktop_default_json_matches_rust_default() {
        let raw = include_str!("../../../../contracts/fixtures/desktop-default.json");
        let expected: serde_json::Value = serde_json::from_str(raw).expect("fixture 必须是合法 JSON");
        let actual = serde_json::to_value(Config::default()).unwrap();
        assert_eq!(actual, expected, "Rust 默认配置与契约 fixture 全字段漂移");

        let cfg: Config = serde_json::from_value(expected.clone()).expect("默认 fixture 必须能反序列化");
        assert_eq!(serde_json::to_value(cfg).unwrap(), expected, "默认配置 round-trip 必须逐字段保持");
    }

    /// 契约 fixture：legacy snake_case 键必须能被 alias 读取（旧配置兼容）。
    #[test]
    fn fixture_desktop_legacy_wifi_curfew_readable() {
        let raw = include_str!("../../../../contracts/fixtures/desktop-legacy-wifi-curfew.json");
        let cfg: Config = serde_json::from_str(raw).expect("legacy fixture 必须可反序列化");
        assert_eq!(cfg.wifi_curfew_weak_rssi, -70);
        assert_eq!(cfg.wifi_curfew_channel, "adb");
    }

    #[test]
    fn serde_wifi_curfew_channel_fields_json_names_and_legacy_alias() {
        let json = serde_json::to_value(Config::default()).unwrap();
        assert_eq!(json["wifiCurfewWeakRssi"], 0, "新 JSON 名必须是 camelCase");
        assert_eq!(json["wifiCurfewChannel"], "auto", "新 JSON 名必须是 camelCase");
        assert!(json.get("wifi_curfew_weak_rssi").is_none(), "新序列化不得再输出 snake_case");
        assert!(json.get("wifi_curfew_channel").is_none(), "新序列化不得再输出 snake_case");

        // 旧配置里 snake_case 键仍须能读取（alias 兼容）
        let mut legacy = serde_json::to_value(Config::default()).unwrap();
        let obj = legacy.as_object_mut().unwrap();
        obj.remove("wifiCurfewWeakRssi");
        obj.remove("wifiCurfewChannel");
        obj.insert("wifi_curfew_weak_rssi".to_string(), serde_json::json!(-70));
        obj.insert("wifi_curfew_channel".to_string(), serde_json::json!("adb"));
        let config: Config = serde_json::from_value(legacy).unwrap();
        assert_eq!(config.wifi_curfew_weak_rssi, -70, "旧 snake_case 键必须可读");
        assert_eq!(config.wifi_curfew_channel, "adb", "旧 snake_case 键必须可读");

        // camelCase 新键 + roundtrip
        let custom = Config { wifi_curfew_weak_rssi: -80, wifi_curfew_channel: "root".to_string(), ..Default::default() };
        let json = serde_json::to_value(&custom).unwrap();
        assert_eq!(json["wifiCurfewWeakRssi"], -80);
        assert_eq!(json["wifiCurfewChannel"], "root");
        let back: Config = serde_json::from_value(json).unwrap();
        assert_eq!(back.wifi_curfew_weak_rssi, -80);
        assert_eq!(back.wifi_curfew_channel, "root");
    }
}
