import type { PanelName } from '@/shared/ui-types'
import type { DesktopConfig } from '../../../../shared/frontend/dto/DesktopConfig'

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

/** 桌面 Config：字段集由 Rust config::Config 生成（@generated DTO），TS 侧只做联合类型缩窄。
 * wifiCurfewChannel 曾因 Rust 无 rename 输出 snake_case，已由后端补 camelCase+alias 修复。 */
export type Config = Omit<
  DesktopConfig,
  'defaultPanel' | 'themeMode' | 'updateSource' | 'wifiCurfewChannel'
> & {
  /** 默认打开面板（PanelName 联合，空 = 由启动逻辑决定） */
  defaultPanel: PanelName | ''
  /** 主题模式：亮/暗/跟随系统 */
  themeMode: 'light' | 'dark' | 'system'
  /** 更新渠道：mirror=镜像优先 / github=官方优先 */
  updateSource: 'mirror' | 'github'
  /** 就寝守则执行通道：auto=Shizuku 优先回落 root / adb / root */
  wifiCurfewChannel: 'auto' | 'adb' | 'root'
}

export interface AutoLaunchResult {
  success: boolean
  message?: string
}

/** set_core_autostart 返回体（开启=注册 SYSTEM 计划任务 + 写机器级加密配置） */
export interface CoreAutostartResult {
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
  /** 系统级（未登录 Windows）自动登录是否已开启：SYSTEM 计划任务存在即 true */
  notificationEnabled: boolean
  /** 原一次性 get_log_retention_days 命令并入此处：logger 运行期真实值 */
  logRetentionDays: number
  /** logger 当前日志等级（debug/info/warning/error/silent） */
  logLevel: string
  refreshRate?: number
}
