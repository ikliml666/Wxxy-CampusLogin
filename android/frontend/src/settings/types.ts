import type { PanelName } from '@/shared/ui-types'
import type { AndroidConfig } from '../../../../shared/frontend/dto/AndroidConfig'

export interface AccountItem {
  id: string
  displayName: string
  /** 档案内保存的学号（list_accounts 扩展字段；旧后端缺省时 UI 显示占位） */
  user?: string
  /** 档案内保存的运营商后缀（'' / '@telecom' 等） */
  operator?: string
  /** 档案内是否已保存密码（只显状态不显明文） */
  passwordSaved?: boolean
}

/** 检测时段分组：字段集由 Rust check_window.rs 生成，单一定义在 shared/frontend/dto/CheckWindowGroup.ts */
export type { CheckWindowGroup } from '../../../../shared/frontend/dto/CheckWindowGroup'

/** 安卓 Config：字段集由 Rust config_state::Settings 生成（@generated DTO），TS 侧只做联合类型缩窄。
 * outboundPriority 为 Rust 不存在的死字段，已移除；桌面镜像字段不再生成为安卓类型。 */
export type Config = Omit<
  AndroidConfig,
  'defaultPanel' | 'themeMode' | 'updateSource' | 'wifiCurfewChannel'
> & {
  /** 就寝守则执行通道：auto/adb/root */
  wifiCurfewChannel: 'auto' | 'adb' | 'root'
  /** 主题模式 */
  themeMode: 'light' | 'dark' | 'system'
  /** 默认面板 */
  defaultPanel: PanelName | ''
  /** 更新渠道 */
  updateSource: 'mirror' | 'github'
}
export interface AutoLaunchResult {
  success: boolean
  message?: string
}

export interface InitData {
  config: Partial<Config>
  version: string
  adapters: import('@/network').Adapter[]
  adapterDetails: import('@/network').AdapterDetail[]
  accounts: AccountItem[]
  activeAccount: string
  backgroundStatus: import('@/monitor').BackgroundStatus
  isAutoStart: boolean
  autoLaunch: boolean
  notificationEnabled: boolean
  /** 原一次性 get_log_retention_days 命令并入此处：logger 运行期真实值（与桌面 InitData 同形） */
  logRetentionDays: number
  /** logger 当前日志等级（debug/info/warning/error/silent，与桌面同形） */
  logLevel: string
  refreshRate?: number
}
