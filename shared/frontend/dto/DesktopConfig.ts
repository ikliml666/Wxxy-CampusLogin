// @generated 由 scripts/config-dto.mjs 生成，请勿手改。
// 源: tauri-app/src-tauri/src/config/model.rs
// 已知限制: 只保留影响 JSON 字段名的 serde 属性与字段 doc comment；
// 自定义 deserialize_with / 运行时校验不在 DTO 表达范围。

import type { CheckWindowGroup } from './CheckWindowGroup'

export interface DesktopConfig {
  user: string
  password: string
  /** 是否启用 Windows Hello 操作验证（默认 true）。关闭后自助服务面板与绑定 操作不再弹验证，但"查看运营商账户密码"仍强制验证（后端 TTL 校验不受此 开关影响，防止一键关闭保护后明文裸奔） */
  selfHelloEnabled: boolean
  /** 自助服务面板每次操作都二次验证（默认 false：切入面板验证一次后共用）； 与 selfHelloTtlMinutes 叠加——开启后面板内每次刷新/注销/查询都验证， 验证时效只作用于绑定门与查看明文等其他门 */
  selfReverifyEachAction: boolean
  /** Windows 身份验证时效（分钟，默认 10；0 = 每次操作都验证）：验证通过后在 该时长内执行敏感操作无需重复验证。修改该值本身需先通过身份验证（前端验证门）， 后端按此校验 reveal 等敏感命令的时效 */
  selfHelloTtlMinutes: number
  operator: string
  adapter1: string
  adapter2: string
  /** 主适配器绑定的账号 id（R1，设备级配置，仅桌面）；空 = 跟随当前激活账号。 切换账号时不得被账号档案覆盖（切账号不改变"网卡→账号"映射） */
  adapter1Account: string
  /** 副适配器绑定的账号 id，语义同 adapter1_account */
  adapter2Account: string
  dualAdapter: boolean
  autoLoginOnStart: boolean
  autoExitAfterLogin: boolean
  minimizeToTray: boolean
  /** 轻量化模式：关闭按钮销毁 WebView 仅留后端与托盘，重建前自动开 Windows 效率模式并延长检测间隔。桌面专属平台能力，安卓 Settings 无此字段 */
  lightweightMode: boolean
  hiddenStart: boolean
  autoLaunch: boolean
  enableBackgroundCheck: boolean
  backgroundCheckInterval: number
  autoLoginOnPreparation: boolean
  /** 自动切换运营商（原晚间断网自动切换）总开关：到点把 operator 切至无锡学院（空串），次日 恢复窗口内切回；判定逻辑见 config::night_switch（跨平台纯函数） */
  enableNightOperatorSwitch: boolean
  /** 切至无锡学院前暂存的原运营商；空 = 未处于切换态。恢复后清空 */
  nightOperatorRestore: string
  /** 自动出站切换总开关（桌面，默认关）：连续两轮公网失败且登录无法恢复时， 按优先级切到确认可上网的非校园网卡；定时切换时刻仅是附加检测触发。 */
  enableNightOutboundSwitch: boolean
  /** 夜间切换的恢复时刻（当日分钟数，如 450 = 07:30）：恢复窗自此刻开启， 把夜间切出的出站/运营商还原。0 或越界（≥ 1380 即 23:00 切点）回落默认 07:30，见 config::night_switch::restore_start_minutes。2026-10-26 起可配置， 因校园网恢复时刻因作息而异，硬编码 07:30 无法适配。安卓端消费此字段 */
  nightRestoreMinutes: number
  /** 夜间切换的提前准备分钟数（桌面）：在切换时刻前这么多分钟开始把 WLAN 切到放行名单里的可用网络（出站/跃点仍在切换时刻才动）。0 = 关闭， 即到点才开始断与连。上限 180，见 config::wifi_curfew::prepare_lead_minutes */
  nightPrepareMinutes: number
  /** WiFi 就寝守则总开关（跨平台）: 周日至周四 23:00、周五六 23:30 起阻断 `wifiCurfewExcluded` 里的 WiFi 连接，次日 `nightRestoreMinutes` 恢复。 时段与夜切共用一份时间表（见 config::wifi_curfew） */
  enableWifiCurfew: boolean
  /** 就寝时段阻断的 WiFi 名称列表；默认校园网三值。含 "*" 时表示 「除 wifiCurfewAllowed 外全部阻断」（宿舍自带路由器的白名单场景） */
  wifiCurfewExcluded: string[]
  /** 就寝时段仍允许连接的 WiFi 名称列表（优先于排除列表）：宿舍路由器等 不随校园网断网的 SSID 放这里 */
  wifiCurfewAllowed: string[]
  /** 弱信号断开阈值(dBm,0 = 关闭):连着的 WiFi 信号低于它时关掉 WiFi 走流量, 之后每分钟开一次 WiFi 复探,信号恢复即保持开启。安卓端执行,桌面端不消费 */
  /** 读取兼容 alias: wifi_curfew_weak_rssi */
  wifiCurfewWeakRssi: number
  /** 执行通道:"auto"(Shizuku 优先,回落 root)/"adb"(只走 Shizuku)/"root"(只走 su)。 用户显式选定时不再自动回落,便于在两条通道都可用时指定其中一条 */
  /** 读取兼容 alias: wifi_curfew_channel */
  wifiCurfewChannel: string
  /** 就寝守则亲手改过连接模式的 WiFi 快照：`[{ssid, mode}]` JSON（mode 为 "auto"/"manual"）。非空 = 存在待还原的 profile 改动；恢复时逐条还原并清空。 只记本功能亲手改过的 SSID，不按当前状态推断。安卓端不消费此字段 */
  wifiCurfewProfileRestore: string
  /** 出口故障判定：连续多少轮公网不可达才切出站（默认 2，1–5）。网络检测参数弹窗可调 */
  outboundFailureRounds: number
  /** 切换态切回原出口所需的连续健康轮数（默认 2，1–5） */
  outboundHealthyRounds: number
  /** 切换路径的公网健康探测超时（毫秒，默认 1000，500–5000） */
  outboundProbeTimeoutMs: number
  /** 切换失败退避阶梯起点（秒，默认 60，10–600）：首败等待，之后每失败翻倍 */
  outboundBackoffStartSecs: number
  /** 退避封顶（秒，默认 300，60–1800，且不小于起点） */
  outboundBackoffMaxSecs: number
  /** 夜间出站目标网卡名（默认 "WLAN"）：用户在网卡卡片上显式指定。选卡时该卡 提到最前，其后是其余无线卡、有线卡；每张都要过校园网判定与网关/公网探测， 目标卡不可用（不存在/无 IP/判定为校园网）时自动落到下一张，不会因一张卡 失效让整夜不切换。平台专属配置，安卓端无出站切换能力，不镜像。 */
  outboundNightTarget: string
  /** 切换态快照：`[{guid, family, automatic, metric}]` JSON（仅目标卡 IPv4/IPv6 两族）。 非空 = 桌面处于出站切换态。运行时修改重启即还原，快照跨应用重启仍有效。 导入配置时清空（本机系统状态不可迁移）。安卓端不消费此字段 */
  outboundMetricRestore: string
  /** 原出口连接重置现场：`[{guid, name}]` JSON。非空 = 「写跃点→下线→启用」 尚未完整完成，重放须先续做这段事务；还原与 adapter_watch 闸门也以名单为准， 不按当前状态推断（USB 网卡状态判定不可靠）。导入配置时保留本机值。 安卓端不消费此字段 */
  outboundDisabledAdapters: string
  /** 夜间切换新增的兜底默认路由快照：`{dest, mask, gateway, metric, ifIndex}` JSON （runtime 路由，排在 TUN 等既有默认路由之后，仅当它们全部消失时接管出站）。 空 = 未加路由。导入配置时清空。安卓端不消费此字段 */
  outboundStandbyRoute: string
  /** Portal 旁路路由快照：`{dest, gateway, ifIndex, metric}` JSON。出站切到别的 网卡后，登录请求仍需到达校园 Portal——给原网卡加一条 /32 主机路由让这部分 流量绕回原卡，其余流量照常走新出口。空 = 未加。导入配置时保留本机值。 安卓端不消费此字段 */
  outboundPortalRoute: string
  /** 手动/故障切换的恢复保持标记（num_days_from_ce；0=无）：只在实际进入切换态后 写入，冻结当日的自动 Restore，绝不冻结计划 Switch。次日恢复或手动还原后清零。 与切换态快照同属本机系统状态，导入配置时保留本机值。安卓端不消费此字段 */
  outboundManualHoldDay: number
  /** 安卓切换态标记：值恒 "logged_out"（纯标记，不暂存账号名）。非空 = 安卓处于 出站切换态（已注销等待晨间重登）。切账号时清空。桌面端不消费此字段 */
  nightOutboundRestore: string
  /** DNS 优化目标适配器名单（网卡名）。一键优化/恢复 DNS 只作用于这份名单， 不再跟随适配器设置卡的主/副解析；空 = 用户未选择，操作时提示先去卡片选择。 安卓端不消费此字段（DNS 优化为桌面专属功能） */
  dnsOptimizeAdapters: string[]
  /** 公网可达性检测目标（HTTPS 443 主机名列表）：夜间/故障切换的候选卡复核与联网 判定共用这份清单；空 = 使用内置默认（www.baidu.com、cn.bing.com）。 只接受主机名（不含协议/端口），由 validate 清洗与校验。 安卓端不消费此字段（无出站切换与多网卡探测） */
  internetProbeHosts: string[]
  /** 在线设备自定义名字（键 = 12 位 hex MAC，值 = 显示别名；自助服务面板设备卡 卡头展示）。与安卓 Settings.deviceAliases 同构同契约；default 保证旧配置 文件缺字段向后兼容，无需版本迁移 */
  deviceAliases: Record<string, string>
  autoExitOnOnline: boolean
  themeMode: string
  enableNotification: boolean
  activeAccount: string
  /** 本文件所属账号的显示名（R3，与内部 id 分离，可含空格/emoji 等任意字符）； 空 → 读取阶段兜底用账号 id */
  displayName: string
  enableLatencyTest: boolean
  latencyTestInterval: number
  customThemeColor: string
  defaultPanel: string
  enableNetworkQuality: boolean
  skipTtfbInLatency: boolean
  skipContentInLatency: boolean
  portalUrl: string
  fixedGateway: string
  requiredNetworkName: string
  enableNetworkNameCheck: boolean
  campusGateway: string
  /** 检查/下载更新渠道优先级: "mirror"=镜像加速优先(默认) | "github"=官方优先 */
  updateSource: string
  campusExitOnFail: boolean
  /** 非校园网自动退出生效时段起点（分钟数，480=8:00；结束<=起点时视为仅受起点限制） */
  campusExitStartMinutes: number
  /** 非校园网自动退出生效时段终点（分钟数，1380=23:00，不含该时刻） */
  campusExitEndMinutes: number
  /** 读取兼容 alias: campusCheckStartHour */
  campusCheckStartMinutes: number
  /** 校园网检测时段终点（分钟数，1380=23:00；<= 开始时间时退化为仅开始时间限制） */
  campusCheckEndMinutes: number
  /** 按星期分组的检测时段：非空时覆盖上面两项单一起止，未被任何组覆盖的星期 整天不检测。判定见 config::check_window（双端单点） */
  campusCheckWindows: CheckWindowGroup[]
  /** 每日定时登录时刻（分钟数，1440=禁用哨兵、0=真实的 00:00；到点即触发含过点补触发，判定见 config::schedule） */
  scheduledLoginMinutes: number
  /** 每日定时注销时刻（分钟数，1440=禁用哨兵；语义同 scheduled_login_minutes） */
  scheduledLogoutMinutes: number
  logRetentionDays: number
  /** 日志等级（debug/info/warning/error/silent，默认 warning）。低于该等级的 日志在入口过滤，不产生格式化与写盘开销；silent 为完全关闭 */
  logLevel: string
  /** 模块级日志过滤（如 login=debug,monitor=info），空 = 只按全局等级过滤。 环境变量 CAMPUS_LOG_FILTER 存在时以环境变量为准 */
  logModuleLevels: string
  maxDisconnectReconnect: number
  autoLoginCooldownSecs: number
  /** 校园网认证异常（网关可达、Portal 不可达）时自动换 MAC 重新获取 IP 并登录。 认证入口坏掉后重复登录无效，换一个 DHCP 身份才能恢复；但换 MAC 会短暂断网 且可能触发校方风控，因此节流（冷却 + 每日上限）并允许关闭 */
  enableMacRenewOnAuthError: boolean
  /** 上面这项动作的最小间隔（秒）：一次换 MAC 含网卡重启与 DHCP 等待，恢复期内 反复触发只会把尚未稳定的链路再打断 */
  macRenewCooldownSecs: number
  /** 上面这项动作的每日次数上限：防止判定误报导致整日反复换 MAC */
  macRenewDailyLimit: number
  skipSha256WhenMissing: boolean
  /** WebVPN 登录账号（学号，明文；自助服务校外回退用，与校园网登录 user 允许不同） */
  vpnAccount: string
  /** WebVPN CAS 登录密码（account::crypto DPAPI 密文，内存与磁盘同值； 出站经 mask_in_place 一律打码，前端回传空/MASK 时 save_config 保留当前值） */
  vpnPasswordEnc: string
  /** 自助服务自动 VPN 回退总开关（默认 true）：非校园网且已保存 VPN 凭据时， 自助服务请求自动经 WebVPN 网关包装访问；关闭则永远直连 */
  selfServiceViaVpn: boolean
  configVersion: number
}
