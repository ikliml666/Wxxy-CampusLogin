export interface AdapterOnlineStatus {
  name: string
  ip: string
  wireless: boolean
  online: boolean
  message: string
}

interface ConnectionCampusStatus {
  onCampus: boolean
  name: string | null
  message: string
}

/** 逐卡校园网判定结果（每张网卡独立走 名称→网段→网关→Portal 短路判定） */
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

export interface BackgroundStatus {
  isRunning: boolean
  checkCount: number
  serverAvailable: boolean
  online: boolean
  /** 主适配器在线会话的运营商后缀：''=无锡学院、@telecom/@unicom/@cmcc；null=离线/未知/注销保护期 */
  onlineOperator?: string | null
  /** 副适配器在线会话的运营商后缀（口径同上；null=副适配器离线/未启用/未知） */
  secondaryOnlineOperator?: string | null
  adapterStatuses?: AdapterOnlineStatus[]
  currentSsid: string | null
  onCampusNetwork?: boolean
  enableNetworkNameCheck?: boolean
  requiredNetworkName?: string
  campusWifi?: ConnectionCampusStatus | null
  campusWired?: ConnectionCampusStatus | null
  /** 逐卡判定明细（后台巡检事件与 checkCampusStatus 同构）；旧版后端可能不返回 */
  campusAdapters?: AdapterCampusStatus[] | null
  a1CampusMessage?: string | null
  a2CampusMessage?: string | null
  a1OnCampus?: boolean | null
  a2OnCampus?: boolean | null
  loginPreparationMode?: boolean
  interval?: number
  /** 巡检实际生效间隔（毫秒）：含成功退避与轻量化，未运行时缺省/等于设置值 */
  effectiveInterval?: number
  /** 实际间隔的来源：base | successBackoff | lightweight | skipped */
  intervalReason?: string
  enabled?: boolean
}

export type BackgroundCheckEventData = BackgroundStatus & {
  timestamp?: number
  checkCount?: number
  secondaryOnline?: boolean | null
  secondaryMessage?: string
  message?: string
  online?: boolean
  adapter1Name?: string
  adapter2Name?: string
  loginAvailable?: boolean
  serverAvailable?: boolean
}

interface NetworkQualityDetail {
  target: string
  latency: number
  type: string
  dnsLatency?: number
  tcpLatency?: number
  tlsLatency?: number
  udpLatency?: number
  networkLatency?: number
  ttfbLatency?: number
  contentLatency?: number
}

interface NetworkQualityMetrics {
  totalElapsed: number
  tests: Record<string, { latency: number; type: string; elapsed: number }>
}

export interface NetworkQuality {
  gatewayLatency: number
  externalLatency: number
  averageExternalLatency: number
  gateway: string
  quality: 'excellent' | 'great' | 'good' | 'fair' | 'poor' | 'bad' | 'unknown' | 'disabled' | 'busy'
  timestamp: number
  details?: Record<string, NetworkQualityDetail>
  metrics?: NetworkQualityMetrics
}

export interface AutoLoginEventData {
  success: boolean
  message: string
  skipped?: boolean
}
