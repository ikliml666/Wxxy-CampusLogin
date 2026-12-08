// 安卓双外壳入口:手机=移动外壳(顶部轻 header + 单列卡流 + 底部 5 tab);
// 平板(sw600dp 语义)=桌面 Dock 布局(TabletShell,桌面件同源复用、面板用安卓版)。
// 手机外壳视觉延续桌面(暗色 surface/主题色/圆角卡/发光 accent),布局专为安卓重做;
// 桌面件(TitleBar/StatusBar/RightPanel/DockNav/FluidBackground/Onboarding/Sponsor)在手机外壳不再渲染。
// 动画:仅保留面板切换的 framer-motion 过渡(交互触发,天然活跃期);氛围动画见 useDeviceProfile。

import { useState, useRef, useEffect, useDeferredValue, lazy, Suspense } from 'react'
import { useAppInit } from '@/hooks/useAppInit'
import { useConfigStore } from '@/hooks/useConfigStore'
import { useAuthStore } from '@/hooks/useAuthStore'
import { operatorLabelKey } from '@/settings/constants'
import { IspMark } from '@/shared/IspMark'
import { useLogToastStore } from '@/hooks/useLogToastStore'
import { tauriApiWithRetry as api } from '@/hooks/tauriApi'
import { useQualityStore } from '@/hooks/useQualityStore'
import { useThemeStore } from '@/hooks/useThemeStore'
import type { ThemeName } from '@/shared'
import { useMonitor } from '@/monitor/useMonitor'
import { useAccount } from '@/account/useAccount'
import { useDestructiveVerify } from '@/account/selfServiceState'
import { useShallow } from 'zustand/react/shallow'
import { safeStorage, cn } from '@/lib/utils'
import { requestNotificationPermission } from '@/lib/notificationPermission'
import { Settings, Palette, Info, Heart, ArrowUpCircle } from 'lucide-react'
import { SponsorCard } from '@/shared/SponsorCard'
import { ErrorBoundary } from '@/shared/ErrorBoundary'
import { ToastContainer } from '@/shared/ToastContainer'
import { ConfirmDialog } from '@/shared/ConfirmDialog'
import { OperatorMismatchDialog } from '@/monitor/OperatorMismatchDialog'
import { UpdateAvailableDialog } from '@/shared/UpdateAvailableDialog'
import { useTranslation } from 'react-i18next'
import { BottomNav } from '@/components/layout/BottomNav'
import { isMobileTab, type MobilePanelFactories, type MobileTab } from '@/shared/mobileTabRegistry'
import { MobileDashboard } from '@/components/mobile/MobileDashboard'
import { MobileMore } from '@/components/mobile/MobileMore'
// 平板外壳按需加载（前台内存）：手机端永不求值 TabletShell 及其整棵模块树
// （TitleBar/DockNav/RightPanel/LogPanel/StatusBar/useSettings），这些模块的
// 顶层代码与看板娘取图逻辑在手机上是纯浪费；静态 import 会让它们在启动时就
// 进入 JS 堆并常驻。useFormFactor 是同步判定，平板端首帧命中懒加载——用
// 下方 TABLET_SHELL_PREFETCH 在判定为平板后立刻预取，正常情况下一帧内到位。
const TabletShell = lazy(() =>
  import('@/components/tablet/TabletShell').then((mod) => ({ default: mod.TabletShell }))
)
import { FaceCaptureDialog } from '@/face/FaceCaptureDialog'
import { useFormFactor } from '@/hooks/useFormFactor'
import { AccountPanel } from '@/account/AccountPanel'
import { SelfServicePanel } from '@/account/SelfServicePanel'
import { NetworkPanel } from '@/network/NetworkPanel'
import { MonitorPanel } from '@/monitor/MonitorPanel'
import { QualityPanel } from '@/monitor/QualityPanel'
import { NetworkQualityCapsule } from '@/monitor/NetworkQualityCapsule'
import { AnimationActiveProvider } from '@/hooks/usePageIdle'
import { useAdaptiveFramePace, markInteraction } from '@/hooks/useAdaptiveFramePace'
import { useAnimationProfile } from '@/hooks/useAnimationProfile'

const AboutDialog = lazy(() => import('@/auth/AboutDialogMobile').then((mod) => ({ default: mod.AboutDialogMobile })))
const MobileQuickActions = lazy(() => import('@/components/mobile/MobileQuickActions').then((mod) => ({ default: mod.MobileQuickActions })))
const ThemeDialog = lazy(() => import('@/settings/ThemeDialog').then((mod) => ({ default: mod.ThemeDialog })))
const OnboardingWizard = lazy(() => import('@/settings/OnboardingWizard').then((mod) => ({ default: mod.OnboardingWizard })))

function AppInner() {
  useAppInit()
  useAdaptiveFramePace()
  const { t } = useTranslation()

  const [tab, setTab] = useState<MobileTab>(() => {
    const saved = safeStorage.get('campus-mobile-tab') as MobileTab | null
    // KI#14：白名单须覆盖 handleTabChange 可写入的全部页签（含 monitor），
    // 否则停在后台检测页杀进程重开会回落 dashboard
    return isMobileTab(saved) ? saved : 'dashboard'
  })
  const deferredTab = useDeferredValue(tab)

  const accounts = useConfigStore((s) => s.accounts)
  const activeAccount = useConfigStore((s) => s.activeAccount)
  const configEnableNetworkQuality = useConfigStore((s) => s.config.enableNetworkQuality)
  // 质量检测默认关闭(省电):顶栏胶囊改显后台检测在线状态
  const status = useAuthStore((s) => s.status)
  // 顶栏状态点旁的在线运营商标（手机壳 StatusBar 不渲染，此处为一眼可见位；详情在总览状态卡）
  const onlineOperator = useAuthStore((s) => s.bgStatus.onlineOperator)
  const onlineOperatorLabel = status?.state === 'online' ? operatorLabelKey(onlineOperator) : undefined

  const updateConfig = useConfigStore((s) => s.updateConfig)
  const refreshQuality = useQualityStore((s) => s.refreshQuality)
  const networkQuality = useQualityStore((s) => s.networkQuality)
  const setUpdateAvailable = useQualityStore((s) => s.setUpdateAvailable)
  const setLatestVersion = useQualityStore((s) => s.setLatestVersion)
  const setReleaseNotes = useQualityStore((s) => s.setReleaseNotes)
  // 顶栏更新胶囊（与桌面 TitleBar 同款）：发现新版本时显示，点击弹出现有更新弹窗
  const updateAvailable = useQualityStore((s) => s.updateAvailable)
  const latestVersion = useQualityStore((s) => s.latestVersion)

  const { handleToggleLatencyTest, handleToggleBackgroundCheck, handleTriggerCheck } = useMonitor()
  const { handleAddAccount, handleDeleteAccount, handleSwitchAccount, handleRenameAccount } = useAccount()
  // 删除账号属破坏性操作：二次确认开关开启时每次都要验证，不受验证时效影响
  const ensureDestructiveVerified = useDestructiveVerify()

  const { toasts, removeToast } = useLogToastStore(
    useShallow((s) => ({
      toasts: s.toasts,
      removeToast: s.removeToast,
    }))
  )

  const [aboutOpen, setAboutOpen] = useState(false)
  const [themeOpen, setThemeOpen] = useState(false)
  const [sponsorOpen, setSponsorOpen] = useState(false)
  const [onboardingOpen, setOnboardingOpen] = useState(false)
  const [confirmDelete, setConfirmDelete] = useState<{ open: boolean; name: string; displayName: string }>({ open: false, name: '', displayName: '' })

  const doLogin = useAuthStore((s) => s.doLogin)
  const isLoggingIn = useAuthStore((s) => s.isLoggingIn)

  // 动画档位仍要初始化（它负责把 GPU 档位写进 CSS 变量），但面板转场已不再用它
  useAnimationProfile()
  /** 已挂载过的页签：切页只切可见性，不再卸载/挂载整棵面板 */
  const visitedTabsRef = useRef<Set<MobileTab>>(new Set([tab]))

  const handleTabChange = (next: MobileTab) => {
    markInteraction()
    setTab(next)
    safeStorage.set('campus-mobile-tab', next)
  }

  useEffect(() => {
    // 首次启动无账号 → 弹手机端新手向导（原实现是"直奔账号页"并立刻写
    // campus-onboarding-done，等于没有引导：用户不知道填什么、哪个密码）。
    // 标记改由向导在「跳过」或「登录成功」时写入，未完成则下次启动继续引导。
    const done = safeStorage.get('campus-onboarding-done')
    if (!done && !useConfigStore.getState().config.user) {
      setOnboardingOpen(true)
    }
  }, [])

  // 页面面板工厂：同一份 switch，但渲染侧改成「首次访问后常驻」（见下方 mountedTabs）。
  //
  // 第一性原理：切页掉帧的根因是 **DOM 重建**，不是内容复杂度，也不是玻璃层。
  // 真机实测（Android 15 / RMX3300 / 60Hz）：把主内容整块 visibility:hidden 后切页
  // 仍有 43% janky、去掉阴影/模糊/渐变仍有 31%、完全关掉玻璃层 20-30%，而 JS 采样
  // 77.5% idle、GPU 仅 6-9ms。AnimatePresence + key={tab} 每次切页都卸载旧面板、
  // 挂载新面板，整棵子树要重新样式重算、布局、生成绘制命令——这才是每帧超预算的来源。
  // 改成「已访问过的面板常驻、只切换 hidden」后，切页只剩一次可见性翻转。
  // 面板工厂表：每个允许的移动 tab 必须有一个渲染出口。
  // MobilePanelFactories<React.ReactNode> = Record<MobileTab, () => ReactNode>，
  // 新增页签若漏登记，tsc 立即报缺属性；不会再出现「顶栏可点进 quality，
  // 主内容却没有 case、返回 undefined 渲染空白」的漂移。
  const panelFactories: MobilePanelFactories<React.ReactNode> = {
    dashboard: () => <MobileDashboard />,
    account: () => (
      <AccountPanel
        accounts={accounts}
        activeAccount={activeAccount}
        onUpdateConfig={updateConfig}
        onAddAccount={handleAddAccount}
        onDeleteAccount={(id, displayName) => setConfirmDelete({ open: true, name: id, displayName })}
        onSwitchAccount={handleSwitchAccount}
        onRenameAccount={handleRenameAccount}
      />
    ),
    selfservice: () => <SelfServicePanel />,
    network: () => <NetworkPanel onUpdateConfig={updateConfig} />,
    quality: () => (
      <QualityPanel
        onUpdateConfig={updateConfig}
        onRefreshQuality={refreshQuality}
        onToggleLatencyTest={handleToggleLatencyTest}
      />
    ),
    monitor: () => (
      <MonitorPanel
        onUpdateConfig={updateConfig}
        onToggleBackgroundCheck={handleToggleBackgroundCheck}
        onTriggerCheck={handleTriggerCheck}
      />
    ),
    more: () => (
      <MobileMore
        onShowOnboarding={() => setOnboardingOpen(true)}
        onUpdateConfig={updateConfig}
        onRefreshQuality={refreshQuality}
        onToggleLatencyTest={handleToggleLatencyTest}
        qualityEnabled={configEnableNetworkQuality !== false}
      />
    ),
  }
  // 渲染直接走工厂表：panelFactories 已由 Record<MobileTab, ...> 类型强制穷尽，
  // tabId 来自同一 registry 的 MobileTab，查找不可能落空，无需运行时 map/find/throw。
  const panelFor = (tabId: MobileTab): React.ReactNode => panelFactories[tabId]()

  // 已挂载过的页签：首帧就含当前页，之后只增不减（内存换掉帧）。
  // 用 ref 累积而不是 state，避免「先渲染空 → 再补一次」的两帧抖动。
  visitedTabsRef.current.add(deferredTab)
  const mountedTabs = Array.from(visitedTabsRef.current)

  return (
    <div
      className="relative flex flex-col h-full overflow-hidden font-sans bg-background text-foreground"
      style={{ background: 'var(--surface-main)' }}
    >
      {/* 顶部轻 header:状态色点 + 网络质量胶囊(质量开启时,关闭同步隐藏) + 主题/关于入口。
          absolute 覆盖在 main 上方——滚动内容从 header 背后穿过。
          上/下各留 12px：与系统状态栏(通知栏)和正文卡片都保持呼吸间距 */}
      {/* 顶栏不再挂 backdrop-blur-md。
          第一性原理：底色本来就有 85% 不透明度，背后只有 15% 透出来、还要被 12px
          模糊抹平——这个模糊几乎看不见，但它是**全宽 × 每帧**的离屏采样，滚动与切页
          时背景一变就要重算。真机实测（Android 15 / 60Hz）在页面里注入
          header{backdrop-filter:none}：切页 janky 7.46% → 5.04%，再把所有模糊关掉
          降到 2.7%、GPU 50 分位 7ms → 4ms。把底色提到 92% 补偿掉失去的柔化，观感
          差别只在「背后内容贴到顶栏下沿时少了一层雾」。 */}
      <header
        className="absolute inset-x-0 top-0 shrink-0 flex items-center gap-3 px-4 pt-[calc(env(safe-area-inset-top)+12px)] pb-3 z-10"
        style={{ background: 'color-mix(in srgb, var(--surface-main) 92%, transparent)' }}
      >
        <span
          className={cn(
            'h-2.5 w-2.5 rounded-full',
            status?.state === 'online' && 'bg-emerald-500 shadow-[0_0_8px_currentColor] text-emerald-700 dark:text-emerald-400',
            status?.state === 'loading' && 'bg-amber-500 text-amber-700 dark:text-amber-400 animate-pulse',
            (status?.state === 'offline' || status?.state === 'error') && 'bg-zinc-500'
          )}
        />
        {/* 在线运营商 chip（与桌面 StatusBar 同款：logo+名称；挤压时由质量胶囊让位） */}
        {onlineOperatorLabel && (
          <span
            className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-[11px] font-medium font-sans cursor-default bg-muted/40 text-muted-foreground shrink-0"
            aria-label={t('statusbar.onlineOperator.badge', { operator: t(onlineOperatorLabel) })}
          >
            <IspMark suffix={onlineOperator} />
            <span>{t(onlineOperatorLabel)}</span>
          </span>
        )}
        {/* 更新提醒胶囊（对齐桌面 TitleBar 同款并放大一档适配手机顶栏）：不再自动弹窗，点击弹出现有更新弹窗 */}
        {updateAvailable && latestVersion && (
          <button
            type="button"
            aria-label={t('titlebar.newVersionFound', { version: latestVersion })}
            onClick={() => useQualityStore.getState().setUpdatePromptOpen(true)}
            className="shrink-0 flex items-center gap-1.5 text-xs px-2.5 py-1 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 dark:text-emerald-400 font-medium rounded-full active:scale-[0.98] transition-transform"
          >
            <ArrowUpCircle className="h-3.5 w-3.5" aria-hidden="true" />
            v{latestVersion}
          </button>
        )}
        {/* 应用名移除(用户要求);原位置放桌面版同款网络质量胶囊,点击进质量页看明细;质量关闭时同步隐藏 */}
        {configEnableNetworkQuality !== false && (
          <button
            type="button"
            aria-label={t('quality.latencyDetails')}
            onClick={() => handleTabChange('quality')}
            className="flex-1 min-w-0 flex justify-start active:scale-[0.98] transition-transform"
          >
            <NetworkQualityCapsule networkQuality={networkQuality} />
          </button>
        )}
        {/* ml-auto:胶囊隐藏(质量关闭)时图标组仍固定右侧,由第一个图标接管 flex-1 的推开职责 */}
        <button type="button" aria-label={t('titlebar.sponsor')} onClick={() => setSponsorOpen(true)} className="ml-auto p-1 text-muted-foreground active:text-rose-700 active:dark:text-rose-400">
          <Heart className="h-5 w-5" />
        </button>
        <button type="button" aria-label={t('panel.settings')} onClick={() => handleTabChange('more')} className="p-1 text-muted-foreground active:text-foreground">
          <Settings className="h-5 w-5" />
        </button>
        <button type="button" aria-label={t('titlebar.themeSettings')} onClick={() => setThemeOpen(true)} className="p-1 text-muted-foreground active:text-foreground">
          <Palette className="h-5 w-5" />
        </button>
        <button type="button" aria-label={t('titlebar.about')} onClick={() => setAboutOpen(true)} className="p-1 text-muted-foreground active:text-foreground">
          <Info className="h-5 w-5" />
        </button>
      </header>

      {/* 快捷登录浮条（仅总览）：底栏上方独立动作条，页签与登录/注销各归其位 */}
      {deferredTab === 'dashboard' && (
        <Suspense fallback={null}>
          <MobileQuickActions />
        </Suspense>
      )}

      {/* main 与 absolute header 同层：顶部内边距 = header 上间距(12px)+行高(40px)+下间距(12px)+呼吸间距(14px)，另加安全区 */}
      <main
        className="scrollbar-none flex-1 overflow-y-auto overflow-x-hidden overscroll-contain px-4"
        style={{
          paddingTop: 'calc(env(safe-area-inset-top) + 78px)',
          // 悬浮底栏(底缝20px+栏高68px)+安全区;首页另有快捷登录浮条(底100px、条高48px)
          paddingBottom: deferredTab === 'dashboard'
            ? 'calc(env(safe-area-inset-bottom) + 216px)'
            : 'calc(env(safe-area-inset-bottom) + 108px)',
        }}
      >
        <div className="mx-auto max-w-[560px]">
          {/* 常驻面板：非当前页只 hidden，不卸载。hidden 的元素不参与布局与绘制，
              所以「切页」退化成一次可见性翻转 + 一次样式重算，不再重建整棵子树。 */}
          {mountedTabs.map((tabId) => (
            <div key={tabId} hidden={tabId !== deferredTab} style={{ contain: 'layout style' }}>
              <ErrorBoundary>
                <Suspense fallback={null}>{panelFor(tabId)}</Suspense>
              </ErrorBoundary>
            </div>
          ))}
        </div>
      </main>

      <BottomNav tab={tab} onChange={handleTabChange} />

      <ToastContainer toasts={toasts} onRemove={removeToast} />

      <SponsorCard open={sponsorOpen} onClose={() => setSponsorOpen(false)} />

      <Suspense fallback={null}>
        <AboutDialog
          open={aboutOpen}
          onClose={() => setAboutOpen(false)}
          openExternal={(url) => api.openExternal?.(url)}
          onUpdateAvailable={(hasUpdate, version, notes) => {
            setUpdateAvailable(hasUpdate)
            if (version) setLatestVersion(version)
            if (notes) setReleaseNotes(notes)
          }}
        />
      </Suspense>

      <UpdateAvailableDialog onGoUpdate={() => setAboutOpen(true)} />

      {/* 监测中运营商不符提醒（自订阅 bgStatus/config，无 props） */}
      <OperatorMismatchDialog />

      <Suspense fallback={null}>
        <ThemeDialog
          open={themeOpen}
          onClose={() => setThemeOpen(false)}
          onSetTheme={(name) => {
            // 与 useSettings.handleSetTheme 同构:store + 持久化,移动外壳无 useSettings 实例故内联
            useThemeStore.getState().setThemeName(name as ThemeName)
            safeStorage.set('campus-theme', name)
          }}
          onSetThemeMode={(mode) => {
            // 与 useSettings.handleSetThemeMode 同构:store 即时生效 + config 持久化,
            // 存储键与首帧脚本的协作统一在 useThemeStore.persistMode 内处理
            useThemeStore.getState().setThemeMode(mode)
            updateConfig({ themeMode: mode })
          }}
          // 自定义主色调：store 由 ThemeDialog 内部即时写入（预览），这里负责持久化到 config
          onSetCustomColor={(hex) => updateConfig({ customThemeColor: hex })}
        />
      </Suspense>

      <ConfirmDialog
        open={confirmDelete.open}
        title={t('account.deleteAccountTitle')}
        // 展示文案用显示名（与列表一致，避免弹窗出现 id 让用户困惑）；删除调用仍传 id
        message={t('account.deleteAccountMessage', { name: confirmDelete.displayName })}
        onConfirm={async () => {
          if (!(await ensureDestructiveVerified())) return
          await handleDeleteAccount(confirmDelete.name)
          setConfirmDelete({ open: false, name: '', displayName: '' })
        }}
        onCancel={() => setConfirmDelete({ open: false, name: '', displayName: '' })}
      />

      {/* 新手向导：与 Windows 版同一形态的小窗 Dialog（Radix Portal 到 body，不受外壳布局裁剪） */}
      <Suspense fallback={null}>
        <OnboardingWizard
          open={onboardingOpen}
          onClose={() => setOnboardingOpen(false)}
          onUpdateConfig={updateConfig}
          onLogin={doLogin}
          isLoggingIn={isLoggingIn}
        />
      </Suspense>
    </div>
  )
}

// 双外壳:平板(sw600dp 语义,短边≥600dp)渲染桌面 Dock 布局(TabletShell,
// 面板内容仍为安卓版),手机维持移动底部导航外壳(AppInner)
//
// TabletShell 是 lazy 的（见顶部注释）：手机形态下它连模块求值都不发生，
// 只有平板形态才下载并执行平板外壳那棵树。fallback 用外壳同款底色占位，
// 避免平板端首帧出现白闪——正常情况下预取已在同一帧内完成，用户看不到它。
export default function App() {
  const formFactor = useFormFactor()
  const isTablet = formFactor === 'tablet'
  // 平板形态一旦判定就预取外壳块：lazy 的首次渲染会同步触发同一 import，
  // 这里提前一拍发起，让 chunk 在 Suspense 落地前已在路上（手机端不执行）。
  useEffect(() => {
    if (isTablet) void import('@/components/tablet/TabletShell')
  }, [isTablet])
  return (
    <ErrorBoundary>
      <AnimationActiveProvider>
        {isTablet ? (
          <Suspense
            fallback={<div className="h-full" style={{ background: 'var(--surface-main)' }} />}
          >
            <TabletShell />
          </Suspense>
        ) : (
          <AppInner />
        )}
        {/* 2D 人脸录入/验证弹窗单例:验证门(tauriApi)命令式驱动,双外壳共用 */}
        <FaceCaptureDialog />
        <NotificationPermissionGate />
      </AnimationActiveProvider>
    </ErrorBoundary>
  )
}

// 首启通知权限引导:Android 13+ 弹系统框,13 以下/国产 ROM 无弹框可弹,
// 直接降级跳应用通知设置页。仅询问一次(点过任意按钮即标记),后续入口是
// 设置页通知开关与后台检查启动;新手向导为后挂载的全屏覆盖层,天然先于
// 本弹窗展示,无需额外时序协调。
function NotificationPermissionGate() {
  const { t } = useTranslation()
  const [ask, setAsk] = useState(false)
  useEffect(() => {
    if (!safeStorage.get('campus-notification-prompt')) setAsk(true)
  }, [])
  const close = () => {
    safeStorage.set('campus-notification-prompt', '1')
    setAsk(false)
  }
  return (
    <ConfirmDialog
      open={ask}
      title={t('settings.notificationPermissionTitle')}
      message={t('settings.notificationPermissionMessage')}
      confirmLabel={t('settings.notificationPermissionConfirm')}
      confirmVariant="default"
      onConfirm={() => {
        close()
        void requestNotificationPermission({ openSettingsIfDenied: true })
      }}
      onCancel={close}
    />
  )
}
