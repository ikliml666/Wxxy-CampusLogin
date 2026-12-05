// @generated 由 scripts/config-dto.mjs 生成，请勿手改。
// 源: android/src-tauri/src/config_state.rs
// 已知限制: 只保留影响 JSON 字段名的 serde 属性与字段 doc comment；
// 自定义 deserialize_with / 运行时校验不在 DTO 表达范围。

import type { CheckWindowGroup } from './CheckWindowGroup'

export interface AndroidConfig {
  user: string
  password: string
  selfHelloEnabled: boolean
  /** 自助服务面板每次操作都二次验证(默认 false:切入面板验证一次后共用); 与 self_hello_ttl_minutes 叠加,时效只作用于绑定门与查看明文等其他门 */
  selfReverifyEachAction: boolean
  /** 身份验证时效(分钟,默认 10;0 = 每次操作都验证),与桌面 selfHelloTtlMinutes 同口径 */
  selfHelloTtlMinutes: number
  /** 2D 人脸验证开关(默认关):系统生物识别不可用且已录入人脸时,验证门回退到 应用内 2D 人脸比对(低安全,照片可欺骗,开启时前端有风险告知) */
  allow2dFaceVerify: boolean
  operator: string
  /** 自动切换运营商（原晚间断网自动切换）开关:周日/周一 23:00、周五/周六 23:30 电信/移动/联通服务 下线,到点自动把 operator 切至无锡学院(空串),次日 7:30 后恢复。判定复用 共享 crate 纯函数 config::night_switch(与桌面同契约,单点实现)。 */
  enableNightOperatorSwitch: boolean
  /** 夜间切换前的原运营商:切至无锡学院时暂存,次日恢复窗口取回后清空 */
  nightOperatorRestore: string
  /** 夜间出站自动切换总开关(默认关——修改系统路由属侵入性动作);字段随桌面 Config 同口径。安卓端由 monitor_loop 消费判定逻辑:到点注销校园网并触发 系统 WiFi 重检(等系统把默认网络切蜂窝),晨间登录当前账号后清标记还原 */
  enableNightOutboundSwitch: boolean
  /** 夜间切换的恢复时刻(当日分钟数,如 450 = 07:30):恢复窗自此刻开启,把夜间 切出的出站/运营商还原。0 或越界(≥ 1380 即 23:00 切点)回落默认 07:30, 见共享 crate 的 config::night_switch::restore_start_minutes。与桌面同字段 */
  nightRestoreMinutes: number
  /** 夜间切换的提前准备分钟数(0 = 关到点才开始,上限 180):切换时刻前这么久 就先探测并把 WiFi 切到放行名单里的网络。与桌面同字段,窗口判定复用共享 crate 的 config::wifi_curfew::in_prepare_window */
  nightPrepareMinutes: number
  /** WiFi 就寝守则开关(默认关):窗口内把排除名单里的 WiFi 连接切到允许名单或直接关 WiFi,次日 night_restore_minutes 后恢复。实际动作在 Kotlin 侧经 Shizuku/root 执行 (第三方应用拿不到 wifi 权限),窗口判定复用共享 crate 的 config::wifi_curfew */
  enableWifiCurfew: boolean
  /** 就寝守则排除的 WiFi(默认校园网三个 SSID;"*" = 除允许名单外全部断开) */
  wifiCurfewExcluded: string[]
  /** 窗口内允许连接的 WiFi(空 = 不切网络,直接关 WiFi 走流量) */
  wifiCurfewAllowed: string[]
  /** 弱信号断开阈值(dBm,0 = 关闭):连着的 WiFi 信号低于它时关掉 WiFi 走流量, 之后每分钟开一次 WiFi 复探,信号恢复即保持开启。安卓端执行,桌面端不消费 */
  wifiCurfewWeakRssi: number
  /** 执行通道:"auto"(Shizuku 优先,回落 root)/"adb"(只走 Shizuku)/"root"(只走 su)。 用户显式选定时不再自动回落,便于在两条通道都可用时指定其中一条 */
  wifiCurfewChannel: string
  /** 出站网卡优先级(友好名有序列表,首项=夜间出站目标);空=未排序,列表外网卡 不参与夜间切换。安卓端不消费此字段 桌面出站切换态快照(仅目标卡 IPv4/IPv6 两族的 metric JSON);非空=桌面处于 切换态。安卓端不消费此字段 */
  outboundMetricRestore: string
  /** 桌面夜间切换时亲手禁用的校园网卡名单(DisabledRow JSON,只记 GUID+名,USB 永不 入名单);非空=桌面存在待还原的禁用网卡。安卓端无禁用动作,不消费此字段 */
  outboundDisabledAdapters: string
  /** 桌面夜间切换加的兜底默认路由(StandbyRoute JSON,runtime 路由重启即清); 非空=桌面存在待删除的兜底路由。安卓端不消费此字段 */
  outboundStandbyRoute: string
  /** 桌面出站切换后加的 Portal 旁路主机路由(JSON,让登录请求仍走原网卡); 非空=桌面存在待删除的旁路路由。安卓端不消费此字段 */
  outboundPortalRoute: string
  /** 安卓出站切换态标记(值恒 "logged_out",纯标记不暂存账号名):非空=处于出站 切换态(已注销等待晨间重登)。标记生效期间巡检整轮跳过、运营商夜切让位、 定时登录跳过(见 core::monitor::run_scheduled_actions);切账号、删除当前账号、 关闭本功能或还原失败达上限时清空 */
  nightOutboundRestore: string
  /** 桌面 DNS 优化目标适配器名单(网卡名,可多选)。DNS 优化为桌面专属功能, 安卓端不消费此字段,仅镜像配置结构 */
  dnsOptimizeAdapters: string[]
  /** 在线设备自定义名字(键 = 12 位 hex MAC,值 = 显示别名;自助服务面板设备卡 卡头展示)。与桌面 Config.deviceAliases 同构同契约;serde(default) 容器级 兜底保证旧配置文件缺字段向后兼容,无需 schema 版本迁移 */
  deviceAliases: Record<string, string>
  autoLoginOnStart: boolean
  enableBackgroundCheck: boolean
  backgroundCheckInterval: number
  /** 闲时巡检间隔(ms):蜂窝网络或屏幕熄灭时的巡检周期(默认 5min)。 2026-09-13 起:亮屏 + WiFi 走 background_check_interval(60s),其余场景拉长到本值—— 省电(非 WiFi 环境探针必失败、灭屏时用户不在看状态),且不改变在线状态 (无明确离线证据时保持上一拍记忆)。 已废弃：灭屏/蜂窝降频已移除，巡检恒定按 background_check_interval 执行。 保留字段只为兼容既有配置文件，不再有任何消费点。 */
  backgroundCheckIdleInterval: number
  autoLoginOnPreparation: boolean
  maxDisconnectReconnect: number
  autoLoginCooldownSecs: number
  /** 桌面校园网认证异常时自动换 MAC 取新 IP 的开关与节流参数；安卓无 MAC 伪装 能力，仅保持配置结构一致 */
  enableMacRenewOnAuthError: boolean
  macRenewCooldownSecs: number
  macRenewDailyLimit: number
  themeMode: string
  enableNotification: boolean
  customThemeColor: string
  defaultPanel: string
  /** 本文件所属账号的显示名(R3,与桌面 Config.displayName 同契约):空 → 读取 阶段兜底为账号 id;仅是显示用途,可含空格/emoji 等任意可见字符。容器级 serde(default) 保证旧配置文件缺字段向后兼容,无需 schema 版本升级。 */
  displayName: string
  activeAccount: string
  enableBootAutostart: boolean
  enableLatencyTest: boolean
  latencyTestInterval: number
  enableNetworkQuality: boolean
  skipTtfbInLatency: boolean
  skipContentInLatency: boolean
  portalUrl: string
  fixedGateway: string
  requiredNetworkName: string
  enableNetworkNameCheck: boolean
  campusGateway: string
  /** 校园网检测开始时间(当日分钟数,0=禁用):早于此时间周期检测整拍跳过,与桌面 campusCheckStartMinutes 同语义 */
  campusCheckStartMinutes: number
  /** 校园网检测时段终点(当日分钟数,默认 1380=23:00;<= 开始时间时退化为仅开始时间限制),与桌面 campusCheckEndMinutes 同语义 */
  campusCheckEndMinutes: number
  /** 按星期分组的检测时段(空=沿用上面单一组起止),未被任何组覆盖的星期整天不检测; 判定走共享 crate config::check_window,与桌面单点同一份实现 */
  campusCheckWindows: CheckWindowGroup[]
  /** 每日定时登录时刻(当日分钟数,1440=禁用哨兵、0=真实的 00:00;到点即触发含过点补触发),与桌面 scheduledLoginMinutes 同语义 */
  scheduledLoginMinutes: number
  /** 每日定时注销时刻(当日分钟数,1440=禁用哨兵;语义同 scheduled_login_minutes),与桌面 scheduledLogoutMinutes 同语义 */
  scheduledLogoutMinutes: number
  /** 检查/下载更新渠道优先级:"mirror"(镜像加速优先,默认,国内主场景)|"github"(官方优先) */
  updateSource: string
  logRetentionDays: number
  /** 日志等级(debug/info/warning/error/silent,默认 warning),与桌面 Config.logLevel 同口径 */
  logLevel: string
  /** 模块级日志过滤(如 login=debug,monitor=info),空=只按全局等级;与桌面同口径 */
  logModuleLevels: string
  vpnAccount: string
  vpnPasswordEnc: string
  /** 「校外经 WebVPN 访问」总开关(默认开,对齐桌面 selfServiceViaVpn 默认 true): 仅控制校外自动回退,校内始终直连 */
  selfServiceViaVpn: boolean
  /** 配置结构版本:旧版本文件缺省反序列化为 0,load_from 据此执行一次性 默认值迁移(0→1:后台检测间隔 15s→60s;1→2:自动化登录/检测与网络验证、 质量跳过项开关默认改为开启;2→3:网络质量检测默认改为关闭; 3→4:新增闲时巡检间隔 background_check_idle_interval 默认 5min; 4→5:校园网检测时段终点默认 0(仅开始时间限制)改为 1380=23:00)。 新装即 5,不再触发。 */
  configSchemaVersion: number
}
