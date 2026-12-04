// 手机外壳移动页签 registry：页签 id 集合、底栏可见性、渲染映射契约、恢复白名单
// 的唯一事实源。三处若各写一份，新增/删除页签时漏一处就会出现「入口存在但主内容
// 空白」或「恢复后停在没有高亮的页签」。这里把 id 定义在唯一一张表里，其余全部
// 由它派生；渲染映射用 Record<MobileTab, ...> 在类型层强制穷尽。
import type { ComponentType, ReactNode } from 'react'
import { LayoutDashboard, UserCircle, Globe, Wifi, Activity, Ellipsis, Signal } from 'lucide-react'

export type TabIcon = ComponentType<{ className?: string; strokeWidth?: number }>

export interface MobileTabDefinition {
  id: string
  labelKey: string
  /** 是否出现在底栏常驻导航；quality 仅由顶栏质量胶囊进入，不占底栏格位 */
  bottomNav: boolean
  Icon: TabIcon
}

// 语义边界：MobileTab 是**手机外壳**页签集合；NAV_ITEMS（ui-constants）是桌面
// Dock 的 PanelName 集合（含 settings/log，无 more/network），两者不是同一集合，
// 禁止互相派生或混用。
//
// 顺序即底栏与渲染顺序：monitor 插在 network 之后，与历史底栏六项布局一致。
export const MOBILE_TABS = [
  { id: 'dashboard', labelKey: 'nav.dashboard', bottomNav: true, Icon: LayoutDashboard },
  { id: 'account', labelKey: 'nav.account', bottomNav: true, Icon: UserCircle },
  { id: 'selfservice', labelKey: 'nav.selfservice', bottomNav: true, Icon: Globe },
  { id: 'network', labelKey: 'nav.network', bottomNav: true, Icon: Wifi },
  { id: 'quality', labelKey: 'nav.quality', bottomNav: false, Icon: Signal },
  { id: 'monitor', labelKey: 'nav.monitor', bottomNav: true, Icon: Activity },
  { id: 'more', labelKey: 'nav.more', bottomNav: true, Icon: Ellipsis },
] as const satisfies readonly MobileTabDefinition[]

/** 手机页签联合类型（从唯一表派生，新增页签只需改 MOBILE_TABS） */
export type MobileTab = (typeof MOBILE_TABS)[number]['id']

/** 底栏常驻页签（quality 被过滤掉，仍由顶栏胶囊进入） */
export const BOTTOM_NAV_TABS = MOBILE_TABS.filter((t) => t.bottomNav)

/** 恢复白名单与渲染穷举共用：所有允许的页签 id */
export const MOBILE_TAB_IDS: readonly MobileTab[] = MOBILE_TABS.map((t) => t.id)

/** storage/config 边界读出的未知字符串是否是合法手机页签 */
export function isMobileTab(value: unknown): value is MobileTab {
  return typeof value === 'string' && (MOBILE_TAB_IDS as readonly string[]).includes(value)
}

/** App 渲染映射的类型契约：每个 MobileTab 必须有工厂，漏一项即 TS2741 编译失败 */
export type MobilePanelFactories<T = ReactNode> = Record<MobileTab, () => T>
