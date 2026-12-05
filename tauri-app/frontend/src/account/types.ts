// @generated DTO 接入：字段集由 Rust AccountResult 生成，本文件只做本端 Config 缩窄。
import type { DesktopAccountResult as Generated } from '../../../../shared/frontend/dto/DesktopAccountResult'
import type { Config } from '@/settings'

/** 账号列表项（复用 settings 定义，id 稳定 / displayName 可编辑）；本轮不动。 */
export type { AccountItem } from '@/settings'

/** 账号命令统一返回（switch/rename/delete/save 共用同一形状）。
 * createAccount 成功只带 success，无 config/activeAccount/displayName/message。 */
export type AccountResult = Omit<Generated, 'config'> & { config?: Config }

/** 兼容旧名：三个别名统一指向 AccountResult，消除重复声明。 */
export type SwitchAccountResult = AccountResult
export type DeleteAccountResult = AccountResult
export type SaveAccountResult = AccountResult
