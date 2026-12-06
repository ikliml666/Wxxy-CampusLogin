import { NAV_ITEMS } from '@/shared/ui-constants'
import type { ThemeName, GlassLevel } from '@/shared/ui-types'
import type { Config } from '@/settings/types'
import { AUTO_DETECT_ADAPTER } from '@/network/adapters'

export const DEFAULT_CONFIG: Config = {
  user: '',
  password: '',
  selfHelloEnabled: true,
  selfReverifyEachAction: false,
  selfHelloTtlMinutes: 10,
  operator: '',
  adapter1: AUTO_DETECT_ADAPTER,
  adapter2: '',
  dualAdapter: false,
  autoLoginOnStart: true,
  autoExitAfterLogin: false,
  minimizeToTray: false,
  lightweightMode: true,
  hiddenStart: false,
  autoLaunch: true,
  enableBackgroundCheck: true,
  backgroundCheckInterval: 60000,
  autoLoginOnPreparation: true,
  enableNightOperatorSwitch: false,
  nightOperatorRestore: '',
  enableNightOutboundSwitch: false,
  nightRestoreMinutes: 0,
  nightPrepareMinutes: 60,
  enableWifiCurfew: false,
  wifiCurfewExcluded: ['i-wxxy', 'iwxxy-2', 'iwxxy-3'],
  wifiCurfewAllowed: [],
  wifiCurfewWeakRssi: 0,
  wifiCurfewChannel: 'auto',
  wifiCurfewProfileRestore: '',
  outboundNightTarget: 'WLAN',
  outboundMetricRestore: '',
  outboundDisabledAdapters: '',
  outboundStandbyRoute: '',
  outboundManualHoldDay: 0,
  outboundPortalRoute: '',
  nightOutboundRestore: '',
  enableMacRenewOnAuthError: true,
  macRenewCooldownSecs: 900,
  macRenewDailyLimit: 3,
  dnsOptimizeAdapters: [],
  internetProbeHosts: [],
  outboundFailureRounds: 2,
  outboundHealthyRounds: 2,
  outboundProbeTimeoutMs: 1000,
  outboundBackoffStartSecs: 60,
  outboundBackoffMaxSecs: 300,
  autoExitOnOnline: false,
  themeMode: 'dark',
  enableNotification: true,
  activeAccount: '',
  enableLatencyTest: true,
  latencyTestInterval: 600000,
  customThemeColor: '#6366f1',
  defaultPanel: '',
  enableNetworkQuality: true,
  skipTtfbInLatency: true,
  skipContentInLatency: true,
  portalUrl: 'http://10.1.99.100',
  fixedGateway: '10.1.1.1',
  requiredNetworkName: 'i-wxxy、iwxxy-2、iwxxy-3',
  enableNetworkNameCheck: true,
  campusGateway: '10.1.1.1',
  updateSource: 'mirror',
  campusExitOnFail: true,
  campusExitStartMinutes: 480,
  campusExitEndMinutes: 1380,
  campusCheckStartMinutes: 460,
  // 2026-09-13 起 1380=23:00(旧默认 0=仅开始时间限制),存量配置由后端 config_version v2→v3 迁移一次性刷新
  campusCheckEndMinutes: 1380,
  // 空 = 沿用上面单一组起止（存量配置零迁移）
  campusCheckWindows: [],
  // 2026-09-20 起禁用哨兵 1440(0=真实的 00:00 时刻)
  scheduledLoginMinutes: 1440,
  scheduledLogoutMinutes: 1440,
  maxDisconnectReconnect: 3,
  autoLoginCooldownSecs: 60,
  logRetentionDays: 7,
  logLevel: 'warning',
  logModuleLevels: '',
  // 以下字段由 Rust Config 生成 DTO 引入，默认值与后端 serde default 对齐
  adapter1Account: '',
  adapter2Account: '',
  deviceAliases: {},
  displayName: '',
  skipSha256WhenMissing: false,
  vpnAccount: '',
  vpnPasswordEnc: '',
  selfServiceViaVpn: true,
  configVersion: 6,
}

export const ISP_OPTIONS = [
  { value: '__default__', label: '无锡学院', labelKey: 'settings.isp.wxxy' },
  { value: '@telecom', label: '中国电信', labelKey: 'settings.isp.telecom' },
  { value: '@unicom', label: '中国联通', labelKey: 'settings.isp.unicom' },
  { value: '@cmcc', label: '中国移动', labelKey: 'settings.isp.cmcc' },
] as const

/**
 * 运营商后缀 → i18n labelKey 映射。
 * bgStatus.onlineOperator 用 '' 表示校园网默认线路（无锡学院），ISP_OPTIONS 用 '__default__' 作选择值；
 * null/undefined（离线/未知）返回 undefined，调用方据此隐藏徽标。
 */
export const operatorLabelKey = (suffix: string | null | undefined): string | undefined =>
  suffix === null || suffix === undefined
    ? undefined
    : ISP_OPTIONS.find((o) => o.value === (suffix === '' ? '__default__' : suffix))?.labelKey

/** query_bind_status 返回的三家运营商键 */
export type OperatorStatusKey = 'telecom' | 'unicom' | 'cmcc'
/** 绑定状态展示/检测顺序（ISP_OPTIONS 剔除学校默认项后的顺序） */
export const OPERATOR_STATUS_ORDER: OperatorStatusKey[] = ['telecom', 'unicom', 'cmcc']
/** 绑定状态键反查回 ISP 后缀值 */
export const OPERATOR_VALUE_BY_KEY: Record<OperatorStatusKey, string> = {
  telecom: '@telecom',
  unicom: '@unicom',
  cmcc: '@cmcc',
}

export const THEME_OPTIONS = [
  { id: 'default' as ThemeName, label: '默认蓝', labelKey: 'settings.defaultBlue', color: '#3b82f6' },
  { id: 'vibrant' as ThemeName, label: '活力紫', labelKey: 'settings.vibrantPurple', color: '#a855f7' },
  { id: 'forest' as ThemeName, label: '森林绿', labelKey: 'settings.forestGreen', color: '#22c55e' },
  { id: 'midnight' as ThemeName, label: '午夜橙', labelKey: 'settings.midnightOrange', color: '#f97316' },
  { id: 'ocean' as ThemeName, label: '海洋青', labelKey: 'settings.oceanCyan', color: '#06b6d4' },
  { id: 'cherry' as ThemeName, label: '樱桃红', labelKey: 'settings.cherryRed', color: '#f43f5e' },
  { id: 'custom' as ThemeName, label: '自定义', labelKey: 'settings.custom', color: '#6366f1' },
] as const

export const VALID_THEMES: ThemeName[] = ['default', 'vibrant', 'forest', 'midnight', 'ocean', 'cherry', 'custom']

/**
 * 玻璃质感三档：off（不模糊、最低开销）/ standard（默认，单层雾化）/ ultra（完整液体玻璃）。
 * 参数区间参考 FlClash 的 LiquidGlassQuality（standard=整体雾化、ultra=完整折射边缘光）
 * 与 Apple Liquid Glass 的观感拆分；具体数值是 CSS backdrop-filter 下自调的结果，
 * 未复制上游任何源码（FlClash 为 GPL-3.0，本项目 MIT，只借鉴设计语汇）。
 */
export const GLASS_OPTIONS = [
  { value: 'off' as GlassLevel, labelKey: 'themeDialog.glassOff', descKey: 'themeDialog.glassOffDesc' },
  { value: 'standard' as GlassLevel, labelKey: 'themeDialog.glassStandard', descKey: 'themeDialog.glassStandardDesc' },
  { value: 'ultra' as GlassLevel, labelKey: 'themeDialog.glassUltra', descKey: 'themeDialog.glassUltraDesc' },
] as const

export const VALID_GLASS_LEVELS: GlassLevel[] = ['off', 'standard', 'ultra']

export const DEFAULT_PANEL_OPTIONS = NAV_ITEMS.map(item => ({
  value: item.id,
  labelKey: item.labelKey,
}))
