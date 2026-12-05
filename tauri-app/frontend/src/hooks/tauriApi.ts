import { invoke } from '@tauri-apps/api/core'
import { unwrapCommandResult } from '@shared/lib/commandResult'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open as shellOpen } from '@tauri-apps/plugin-shell'
import type { PortalStatusResult, CommandResult, LoginResult } from '@/auth'
import type { Adapter, AdapterDetail, AdapterMetric, AdapterTraffic, DnsDohStatus, DhcpRenewResult, DhcpReleaseRenewResult, DnsSetupResult, EnableAdapterResult } from '@/network'
import type { NetworkQuality, BackgroundStatus, BackgroundCheckEventData, AutoLoginEventData } from '@/monitor'
import type { SwitchAccountResult, SaveAccountResult, DeleteAccountResult, AccountResult } from '@/account'
import type { Config, InitData, AutoLaunchResult, CoreAutostartResult, AccountItem } from '@/settings'
import type { UpdateAvailableData, UpdateInfo, DownloadProgress, MirrorSource, AdapterDisabledWarningData, AutoExitCountdownData, SaveConfigResult } from '@/shared'

interface ConnectionCampusStatus {
  onCampus: boolean
  name: string | null
  message: string
}

/** 逐卡校园网判定结果（每张网卡独立走 名称→网段→网关→Portal 短路判定） */
/** 系统已保存的 WiFi（后端 commands::network_cmd::SavedWifiNetwork） */
export interface SavedWifiNetwork {
  ssid: string
}

/** 已保存 WiFi 名单读取结果：error 非空表示读不出来，与"一个都没保存"区分 */
export interface SavedWifiNetworksResult {
  networks: SavedWifiNetwork[]
  error?: string | null
}

/** 单张网卡的公网可达性（后端 monitor::internet_status::AdapterReachability） */
export interface AdapterReachability {
  adapter: string
  online: boolean
  checkedAtMs: number
}

export interface AdapterCampusStatus {
  name: string
  wireless: boolean
  onCampus: boolean
  /** 命中的判定腿：name / gateway / portal；全未命中为 null */
  matchedBy: string | null
  /** 连通状态：online=Portal 可达；auth_broken=仅网关可达（认证异常）；off_campus=不在校园网 */
  health?: 'online' | 'auth_broken' | 'off_campus'
  message: string
}

interface CampusStatusResult {
  onCampusNetwork: boolean
  currentSsid: string | null
  campusMessage: string
  enableNetworkNameCheck: boolean
  requiredNetworkName: string
  campusWifi: ConnectionCampusStatus | null
  campusWired: ConnectionCampusStatus | null
  /** 逐卡判定明细；旧版后端可能不返回，故可选 */
  adapters?: AdapterCampusStatus[]
}

interface TauriApi {
  getConfig: () => Promise<Config>
  saveConfig: (config: Config, clearPassword?: boolean) => Promise<SaveConfigResult>
  /** 导出配置到 <dataDir>/exports/，返回文件路径；includePassword=true 时密码以本机 DPAPI 密文导出（桌面专属） */
  exportConfig: (includePassword?: boolean) => Promise<string>
  /** 从 JSON 文件导入配置（严格校验后走 save_config 同路径落盘，桌面专属） */
  importConfig: (path: string) => Promise<CommandResult>
  /** 导出诊断包（日志+掩码配置+适配器+GPU）到 <dataDir>/diagnostics/，返回目录路径（桌面专属） */
  exportDiagnostics: (days?: number) => Promise<string>
  getAdapters: (force?: boolean) => Promise<Adapter[]>
  enableAdapter: (adapterName: string) => Promise<EnableAdapterResult>
  getAdapterDetails: () => Promise<AdapterDetail[]>
  /** 接口累计字节与实时速率（1s 级轮询；桌面专属，旧后端无此命令） */
  getAdapterTraffic?: () => Promise<AdapterTraffic[]>
  checkPortalStatus: (adapterIp: string) => Promise<PortalStatusResult>
  checkCampusStatus: () => Promise<CampusStatusResult>
  doLogin: (adapterName?: string) => Promise<LoginResult>
  doLogout: (adapterName?: string) => Promise<LoginResult>
  bindOperator: (params: { account: string; password: string; operator: string; phone: string; smsPassword: string }) => Promise<CommandResult>
  getBindStatus: (params: { account: string; password: string }) => Promise<CommandResult>
  verifyWindowsIdentity: (params: { consentMessage: string }) => Promise<CommandResult>
  revealOperatorCredential: (params: { account: string; password: string; operator: string }) => Promise<CommandResult>
  querySelfDashboard: (params: { account: string; password: string }) => Promise<CommandResult>
  selfOfflineSession: (params: { account: string; password: string; sessionId: string }) => Promise<CommandResult>
  querySelfOnlineLog: (params: { account: string; password: string; startTime: string; endTime: string }) => Promise<CommandResult>
  changeSelfPassword: (params: { account: string; password: string; newPassword: string }) => Promise<CommandResult>
  /** 保存自助服务 VPN 凭据（独立于登录密码，经 VPN 访问自助服务系统用） */
  vpnSaveCredential: (params: { account: string; password: string }) => Promise<CommandResult>
  /** VPN 凭据状态：data = { saved, accountMasked, viaVpn } */
  vpnCredentialStatus: () => Promise<CommandResult>
  /** 清除已保存的 VPN 凭据 */
  vpnClearCredential: () => Promise<CommandResult>
  /** 自助服务请求是否经 VPN 出站 */
  setSelfServiceViaVpn: (enabled: boolean) => Promise<CommandResult>
  /** 测试 VPN 到自助服务系统的连通性 */
  vpnTestConnection: () => Promise<CommandResult>
  /** 保存前校验弹窗里输入的凭据（不落盘）：完整链路通过才允许保存 */
  vpnVerifyCredential: (params: { account: string; password: string }) => Promise<CommandResult>
  minimizeWindow: () => Promise<void>
  closeWindow: () => Promise<void>
  onBackgroundCheckResult: (cb: (data: BackgroundCheckEventData) => void) => () => void
  onAutoLoginResult: (cb: (data: AutoLoginEventData) => void) => () => void
  onAdaptersChanged: (cb: (data: Adapter[]) => void) => () => void
  onAdapterDetailsChanged: (cb: (data: AdapterDetail[]) => void) => () => void
  onAdapterDisabledWarning: (cb: (data: AdapterDisabledWarningData) => void) => () => void
  onLoginLog: (cb: (data: { message: string; type: string }) => void) => () => void
  listAccounts: () => Promise<AccountItem[]>
  /** 新建账号档案（携带完整登录信息）；账号已存在时 success=false */
  createAccount: (params: { accountName: string; user: string; password: string; operator: string }) => Promise<AccountResult>
  switchAccount: (accountName: string) => Promise<SwitchAccountResult>
  saveCurrentAsAccount: (accountName: string) => Promise<SaveAccountResult>
  deleteAccount: (accountName: string) => Promise<DeleteAccountResult>
  /** 账号改名：只改显示名，不动 id 与激活状态；成功返回 AccountResult（重名等校验失败 success=false） */
  renameAccount: (params: { accountId: string; displayName: string }) => Promise<AccountResult>
  getActiveAccount: () => Promise<string>
  startBackgroundCheck: () => Promise<CommandResult>
  stopBackgroundCheck: () => Promise<CommandResult>
  triggerBackgroundCheck: () => Promise<CommandResult>
  getBackgroundStatus: () => Promise<BackgroundStatus>
  dhcpRenewAll: () => Promise<DhcpRenewResult>
  dhcpReleaseRenew: () => Promise<DhcpReleaseRenewResult>
  dhcpReleaseRenewAdapter: (adapterName: string) => Promise<DhcpReleaseRenewResult>
  /** 「夜晚切换」：立即执行夜间模式——禁用目标卡以外的所有网卡并保持到还原 */
  outboundSwitchNow: () => Promise<CommandResult>
  /** 禁用单张网卡（与 enableAdapter 共用同一个按钮位置） */
  disableAdapter: (adapterName: string) => Promise<CommandResult>
  /** 把某张卡设为夜间出站目标（独立于列表顺序，默认 WLAN） */
  setOutboundNightTarget: (adapterName: string) => Promise<CommandResult>
  /** 系统网络变更（启停网卡 / 改跃点 / DHCP 换址）事件，返回取消订阅函数 */
  onNetworkChanged: (handler: () => void) => Promise<() => void>
  /** 各网卡最近一次公网可达性（未探测过的卡不在列表里） */
  getInternetStatus: () => Promise<AdapterReachability[]>
  /** 系统已保存的 WiFi 名单（就寝守则名单的勾选来源） */
  listSavedWifiNetworks: () => Promise<SavedWifiNetworksResult>
  /** 当前连接的 WiFi 名称（未连接为 null） */
  getCurrentWifiSsid: () => Promise<string | null>
  /** 各网卡可达性更新事件（整表），返回取消订阅函数 */
  onInternetStatusChanged: (handler: (rows: AdapterReachability[]) => void) => Promise<() => void>
  /** 「立即切换出站」到指定网卡（条目按钮：只改跃点，不动网卡状态） */
  outboundSwitchTo: (adapterName: string) => Promise<CommandResult>
  /** 「还原出口」：把跃点写回切换前快照（切换态下当前出口行的按钮） */
  outboundRestoreNow: () => Promise<CommandResult>
  /** 各网卡当前 IPv4 跃点（展示与编辑） */
  getAdapterMetrics: () => Promise<AdapterMetric[]>
  /** 修改单张网卡跃点（IPv4/IPv6 同步写） */
  setAdapterMetric: (adapterName: string, metric: number) => Promise<CommandResult>
  /** 当前真实出站接口别名（默认路由 metric 求和最小者）；查询失败返回 null（软降级） */
  getCurrentOutboundName: () => Promise<string | null>
  checkNetworkQuality: () => Promise<NetworkQuality>
  onNetworkQualityResult: (cb: (data: NetworkQuality) => void) => () => void
  startLatencyTest: () => Promise<CommandResult>
  stopLatencyTest: () => Promise<CommandResult>
  openExternal: (url: string) => Promise<boolean>
  setAutoLaunch: (enabled: boolean) => Promise<AutoLaunchResult>
  getCoreAutostart: () => Promise<boolean>
  setCoreAutostart: (enabled: boolean) => Promise<CoreAutostartResult>
  setNotificationEnabled: (enabled: boolean) => Promise<boolean>
  cancelAutoExit: () => Promise<CommandResult>
  onAutoExitCountdown: (cb: (data: AutoExitCountdownData) => void) => () => void
  onAutoExitCancelled: (cb: () => void) => () => void
  onCampusExitCountdown: (cb: (data: { minimizeDelay: number; exitDelay: number }) => void) => () => void
  onCampusExitCancelled: (cb: () => void) => () => void
  /** 定时动作因静默窗口外被跳过（payload.kind 指明 login/logout） */
  onScheduledActionSkipped: (cb: (data: { kind: 'login' | 'logout' }) => void) => () => void
  /** MAC 重置循环事件（后端检测到 MAC 反复变化） */
  onMacResetCycle: (cb: (data: Record<string, never>) => void) => () => void
  onConfigChanged: (cb: (data: { config: Config }) => void) => () => void
  showWindow: () => Promise<void>
  getLogs: (lines?: number) => Promise<string>
  clearLogs: () => Promise<boolean>
  setLogLevel: (level: string) => Promise<string>
  getInitData: () => Promise<InitData>
  checkUpdate: () => Promise<UpdateInfo>
  downloadUpdate: (url: string) => Promise<string>
  /** 取消进行中的更新下载（后端中断下载任务）；返回是否成功发起取消 */
  cancelDownloadUpdate: () => Promise<boolean>
  installUpdate: (filePath: string, checksumUrl?: string) => Promise<boolean>
  getMirrorUrls: (githubUrl: string) => Promise<MirrorSource[]>
  onDownloadProgress: (cb: (data: DownloadProgress) => void) => () => void
  onUpdateAvailable: (cb: (data: UpdateAvailableData) => void) => () => void
  onUpdateNotificationClick: (cb: (data: unknown) => void) => () => void
  checkDnsDohStatus: () => Promise<DnsDohStatus>
  setupDnsDoh: (family?: 'ipv4' | 'ipv6' | 'both') => Promise<DnsSetupResult>
  resetDns: () => Promise<CommandResult>
  renderHeartbeat: () => Promise<{ online: boolean; checking: boolean }>
  notifyWindowReady: () => Promise<CommandResult>
  setLogRetentionDays: (days: number) => Promise<void>
}

const createEventListener = <T>(eventName: string): ((cb: (data: T) => void) => () => void) => {
  return (cb: (data: T) => void) => {
    let cancelled = false
    let unlisten: UnlistenFn | null = null

    const listenPromise = listen<T>(eventName, (e) => {
      if (cancelled) return
      cb(e.payload)
    }).then((fn) => {
      if (!cancelled) {
        unlisten = fn
      }
      return fn
    }).catch((err) => {
      if (import.meta.env.DEV) console.error(`[tauriApi] Failed to register listener (${eventName}):`, err)
      return null
    })

    return () => {
      cancelled = true
      if (unlisten) {
        unlisten()
        unlisten = null
      } else {
        // listen 还未完成，等它完成后清理
        listenPromise.then(fn => fn?.())
      }
    }
  }
}

const tauriApi: TauriApi = {
  getConfig: () => invoke<Config>('get_config'),
  saveConfig: async (config, clearPassword) => {
    const result = await invoke<SaveConfigResult>('save_config', { config, clearPassword })
    unwrapCommandResult(result)
    return result
  },
  exportConfig: (includePassword) => invoke<string>('export_config', { includePassword }),
  importConfig: (path) => invoke<CommandResult>('import_config', { path }),
  exportDiagnostics: (days) => invoke<string>('export_diagnostics', { days }),
  getAdapters: (force) => invoke<Adapter[]>('get_adapters', { force }),
  enableAdapter: (adapterName) => invoke<EnableAdapterResult>('enable_adapter', { adapterName }),
  getAdapterDetails: () => invoke<AdapterDetail[]>('get_adapter_details'),
  getAdapterTraffic: () => invoke<AdapterTraffic[]>('get_adapter_traffic'),
  checkPortalStatus: (adapterIp) => invoke<PortalStatusResult>('check_portal_status', { adapterIp }),
  checkCampusStatus: () => invoke<CampusStatusResult>('check_campus_status'),
  doLogin: (adapterName) => invoke<LoginResult>('do_login', { adapterName }),
  doLogout: (adapterName) => invoke<LoginResult>('do_logout', { adapterName }),
  bindOperator: (params) => invoke<CommandResult>('bind_operator', { ...params }),
  getBindStatus: (params) => invoke<CommandResult>('query_bind_status', { ...params }),
  verifyWindowsIdentity: (params) => invoke<CommandResult>('verify_windows_identity', { consentMessage: params.consentMessage }),
  revealOperatorCredential: (params) => invoke<CommandResult>('reveal_operator_credential', { ...params }),
  querySelfDashboard: (params) => invoke<CommandResult>('query_self_dashboard', { ...params }),
  selfOfflineSession: (params) => invoke<CommandResult>('self_offline_session', { ...params }),
  querySelfOnlineLog: (params) => invoke<CommandResult>('query_self_online_log', { ...params }),
  changeSelfPassword: (params) => invoke<CommandResult>('change_self_password', { ...params }),
  vpnSaveCredential: (params) => invoke<CommandResult>('vpn_save_credential', { ...params }),
  vpnCredentialStatus: () => invoke<CommandResult>('vpn_credential_status'),
  vpnClearCredential: () => invoke<CommandResult>('vpn_clear_credential'),
  setSelfServiceViaVpn: (enabled) => invoke<CommandResult>('set_self_service_via_vpn', { enabled }),
  vpnTestConnection: () => invoke<CommandResult>('vpn_test_connection'),
  vpnVerifyCredential: (params) => invoke<CommandResult>('vpn_verify_credential', { ...params }),
  minimizeWindow: () => invoke<void>('minimize_window'),
  closeWindow: () => invoke<void>('close_window'),
  onBackgroundCheckResult: createEventListener<BackgroundCheckEventData>('background-check-result'),
  onAutoLoginResult: createEventListener<AutoLoginEventData>('auto-login-result'),
  onAdaptersChanged: createEventListener<Adapter[]>('adapters-changed'),
  onAdapterDetailsChanged: createEventListener<AdapterDetail[]>('adapter-details-changed'),
  onAdapterDisabledWarning: createEventListener<AdapterDisabledWarningData>('adapter-disabled-warning'),
  onLoginLog: createEventListener<{ message: string; type: string }>('login-log'),
  listAccounts: () => invoke<AccountItem[]>('list_accounts'),
  createAccount: (params) => invoke<AccountResult>('create_account', { ...params }),
  switchAccount: (accountName) => invoke<SwitchAccountResult>('switch_account', { accountName }),
  saveCurrentAsAccount: (accountName) => invoke<SaveAccountResult>('save_current_as_account', { accountName }),
  deleteAccount: (accountName) => invoke<DeleteAccountResult>('delete_account', { accountName }),
  renameAccount: (params) => invoke<AccountResult>('rename_account', { ...params }),
  getActiveAccount: () => invoke<string>('get_active_account'),
  startBackgroundCheck: () => invoke<CommandResult>('start_background_check'),
  stopBackgroundCheck: () => invoke<CommandResult>('stop_background_check'),
  triggerBackgroundCheck: () => invoke<CommandResult>('trigger_background_check'),
  getBackgroundStatus: () => invoke<BackgroundStatus>('get_background_status'),
  dhcpRenewAll: () => invoke<DhcpRenewResult>('dhcp_renew_all'),
  dhcpReleaseRenew: () => invoke<DhcpReleaseRenewResult>('dhcp_release_renew'),
  dhcpReleaseRenewAdapter: (adapterName) => invoke<DhcpReleaseRenewResult>('dhcp_release_renew_adapter', { adapterName }),
  outboundSwitchNow: () => invoke<CommandResult>('outbound_switch_now'),
  disableAdapter: (adapterName) => invoke<CommandResult>('disable_adapter', { adapterName }),
  setOutboundNightTarget: (adapterName) => invoke<CommandResult>('set_outbound_night_target', { adapterName }),
  onNetworkChanged: (handler) =>
    listen('network-changed', () => handler()),
  getInternetStatus: () => invoke<AdapterReachability[]>('get_internet_status'),
  listSavedWifiNetworks: () => invoke<SavedWifiNetworksResult>('list_saved_wifi_networks'),
  getCurrentWifiSsid: () => invoke<string | null>('get_current_wifi_ssid'),
  onInternetStatusChanged: (handler) =>
    listen<AdapterReachability[]>('internet-status-changed', event => handler(event.payload)),
  outboundSwitchTo: (adapterName) => invoke<CommandResult>('outbound_switch_to', { adapterName }),
  outboundRestoreNow: () => invoke<CommandResult>('outbound_restore_now'),
  getAdapterMetrics: () => invoke<AdapterMetric[]>('get_adapter_metrics'),
  setAdapterMetric: (adapterName, metric) => invoke<CommandResult>('set_adapter_metric', { adapterName, metric }),
  getCurrentOutboundName: () => invoke<string | null>('get_current_outbound_name'),
  checkNetworkQuality: () => invoke<NetworkQuality>('check_network_quality'),
  onNetworkQualityResult: createEventListener<NetworkQuality>('network-quality-result'),
  startLatencyTest: () => invoke<CommandResult>('start_latency_test'),
  stopLatencyTest: () => invoke<CommandResult>('stop_latency_test'),
  openExternal: async (url: string) => {
    if (!url.startsWith('http://') && !url.startsWith('https://')) { if (import.meta.env.DEV) console.warn('[openExternal] 非http协议:', url); return false }
    if (url.length > 2048) return false
    try { new URL(url) } catch (e) { if (import.meta.env.DEV) console.warn('[openExternal] URL解析失败:', url, e); return false }
    try {
      const result = await invoke<boolean>('open_external', { url })
      return result
    } catch (invokeErr) {
      if (import.meta.env.DEV) console.warn('[openExternal] invoke失败,尝试shell插件:', invokeErr)
      try {
        await shellOpen(url)
        return true
      } catch (shellErr) {
        if (import.meta.env.DEV) console.error('[openExternal] 全部失败, url:', url, 'invokeErr:', invokeErr, 'shellErr:', shellErr)
        return false
      }
    }
  },
  setAutoLaunch: (enabled) => invoke<AutoLaunchResult>('set_auto_launch', { enabled }),
  getCoreAutostart: () => invoke<boolean>('get_core_autostart'),
  setCoreAutostart: (enabled) => invoke<CoreAutostartResult>('set_core_autostart', { enabled }),
  setNotificationEnabled: (enabled) => invoke<boolean>('set_notification_enabled', { enabled }),
  cancelAutoExit: () => invoke<CommandResult>('cancel_auto_exit'),
  onAutoExitCountdown: createEventListener<AutoExitCountdownData>('auto-exit-countdown'),
  onAutoExitCancelled: createEventListener<Record<string, never>>('auto-exit-cancelled'),
  onCampusExitCountdown: createEventListener<{ minimizeDelay: number; exitDelay: number }>('campus-exit-countdown'),
  onCampusExitCancelled: createEventListener<Record<string, never>>('campus-exit-cancelled'),
  onScheduledActionSkipped: createEventListener<{ kind: 'login' | 'logout' }>('scheduled-action-skipped'),
  onMacResetCycle: createEventListener<Record<string, never>>('mac-reset-cycle'),
  onConfigChanged: createEventListener<{ config: Config }>('config-changed'),
  showWindow: () => invoke<void>('show_window'),
  getLogs: (lines) => invoke<string>('get_logs', { lines }),
  clearLogs: () => invoke<boolean>('clear_logs'),
  setLogLevel: (level) => invoke<string>('set_log_level', { level }),
  getInitData: () => invoke<InitData>('get_init_data'),
  checkUpdate: () => invoke<UpdateInfo>('check_update'),
  downloadUpdate: (url) => invoke<string>('download_update', { url }),
  cancelDownloadUpdate: () => invoke<boolean>('cancel_download_update'),
  installUpdate: (filePath, checksumUrl) => invoke<boolean>('install_update', { filePath, checksumUrl }),
  getMirrorUrls: (githubUrl) => invoke<MirrorSource[]>('get_mirror_urls', { githubUrl }),
  onDownloadProgress: createEventListener<DownloadProgress>('update-download-progress'),
  onUpdateAvailable: createEventListener<UpdateAvailableData>('update-available'),
  onUpdateNotificationClick: createEventListener<unknown>('update-notification-click'),
  checkDnsDohStatus: () => invoke<DnsDohStatus>('check_dns_doh_status'),
  setupDnsDoh: (family) => invoke<DnsSetupResult>('setup_dns_doh', { family }),
  resetDns: () => invoke<CommandResult>('reset_dns'),
  renderHeartbeat: () => invoke<{ online: boolean; checking: boolean }>('render_heartbeat'),
  notifyWindowReady: () => invoke<CommandResult>('notify_window_ready'),
  setLogRetentionDays: (days) => invoke<void>('set_log_retention_days', { days }),
}

function isRetryableError(e: unknown): boolean {
  if (typeof e === 'string') {
    const s = e.toLowerCase()
    return s.includes('timeout') || s.includes('network') || s.includes('fetch') || s.includes('connection')
  }
  if (e instanceof Error) {
    const msg = e.message.toLowerCase()
    return msg.includes('timeout') || msg.includes('network') || msg.includes('fetch') || msg.includes('connection')
  }
  return false
}

async function withRetry<T>(fn: () => Promise<T>, maxRetries: number = 2, baseDelay: number = 500): Promise<T> {
  let lastError: unknown
  for (let attempt = 0; attempt <= maxRetries; attempt++) {
    try {
      return await fn()
    } catch (e) {
      lastError = e
      if (attempt < maxRetries && isRetryableError(e)) {
        const delay = baseDelay * Math.pow(2, attempt) + Math.random() * 200
        await new Promise(resolve => setTimeout(resolve, delay))
      } else {
        throw e
      }
    }
  }
  throw lastError
}

export const tauriApiWithRetry: TauriApi = {
  ...tauriApi,
  // 仅 saveConfig 保留重试：保存是一次性关键操作、无其他兜底机制。
  // checkPortalStatus 由 checkOnline 高频调用且后台检测循环本身周期性重试，
  // checkNetworkQuality 有后端 latency loop 事件流兜底，包 3 次指数退避重试会放大高频调用流量
  saveConfig: (config, clearPassword) => withRetry(() => tauriApi.saveConfig(config, clearPassword)),
}
