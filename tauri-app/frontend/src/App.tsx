import { useState, useCallback, useEffect, useRef, useMemo, lazy, Suspense, useDeferredValue } from 'react'
import { useAppInit } from '@/hooks/useAppInit'
import { useAdapterStore } from '@/hooks/useAdapterStore'
import { useConfigStore, flushPendingConfig } from '@/hooks/useConfigStore'
import { useAuthStore } from '@/hooks/useAuthStore'
import { useQualityStore } from '@/hooks/useQualityStore'
import { useLogToastStore } from '@/hooks/useLogToastStore'
import { tauriApiWithRetry as api } from '@/hooks/tauriApi'
import { useAuth } from '@/auth/useAuth'
import { useMonitor } from '@/monitor/useMonitor'
import { useNetwork } from '@/network/useNetwork'
import { useAccount } from '@/account/useAccount'
import { useSettings } from '@/settings/useSettings'
import { useDestructiveVerify } from '@/account/selfServiceState'
import { useShallow } from 'zustand/react/shallow'
import { safeStorage } from '@/lib/utils'
import { AnimatePresence, m } from 'framer-motion'
// 共享基础组件按文件直接导入，避免经 shared barrel 静态引入 LogPanel 等懒加载面板模块
import { ErrorBoundary } from '@/shared/ErrorBoundary'
import { ToastContainer } from '@/shared/ToastContainer'
import { FluidBackground } from '@/shared/FluidBackground'
import { LogPanel } from '@/shared/LogPanel'
import { ConfirmDialog } from '@/shared/ConfirmDialog'
import { SponsorCard } from '@/shared/SponsorCard'
import type { PanelName } from '@/shared'
import { TitleBar } from '@/components/layout/TitleBar'
import { StatusBar } from '@/monitor/StatusBar'
import { DockNav } from '@/components/layout/DockNav'
import { RightPanel } from '@/components/layout/RightPanel'
import { DashboardPanel } from '@/auth/DashboardPanel'
// 常用面板静态导入：切换零等待（消除分包下载卡顿）。仅低频的 LogPanel/对话框保留懒加载。
import { AccountPanel } from '@/account/AccountPanel'
import { SelfServicePanel } from '@/account/SelfServicePanel'
import { NetworkPanel } from '@/network/NetworkPanel'
import { MonitorPanel } from '@/monitor/MonitorPanel'
import { OperatorMismatchDialog } from '@/monitor/OperatorMismatchDialog'
import { QualityPanel } from '@/monitor/QualityPanel'
import { SettingsPanel } from '@/settings/SettingsPanel'
import { createPanelAppleVariants } from '@/lib/animations'
import { useAnimationProfile } from '@/hooks/useAnimationProfile'
import { useStartupBoost } from '@/hooks/useStartupBoost'
import { AnimationActiveProvider } from '@/hooks/usePageIdle'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { cn } from '@/lib/utils'
import { useTranslation } from 'react-i18next'

// 低频对话框按需分包（FE-A-04）+ 启动预热；loader 抽出供 lazy 与启动预加载复用。
// LogPanel 曾保留 lazy，但实测即使 chunk 命中缓存，React.lazy+Suspense 链路仍让
// 切换从 ~65ms 恶化到 ~366ms（多一轮 Suspense 挂载与动画重入），13KB 分包收益
// 远小于切换延迟代价，回归静态导入（其余分包收益来自 vendor 拆分，保持不变）。
const loadAboutDialog = () => import('@/auth/AboutDialog').then((m) => ({ default: m.AboutDialog }))
const loadThemeDialog = () => import('@/settings/ThemeDialog').then((m) => ({ default: m.ThemeDialog }))
const loadOnboardingWizard = () => import('@/settings/OnboardingWizard').then((m) => ({ default: m.OnboardingWizard }))

const AboutDialog = lazy(loadAboutDialog)
const ThemeDialog = lazy(loadThemeDialog)
const OnboardingWizard = lazy(loadOnboardingWizard)

// 启动后尽早并行预加载剩余的懒加载 chunk（对话框），避免首次打开时等待
function preloadPanels() {
  const loaders = [loadAboutDialog, loadThemeDialog, loadOnboardingWizard]
  Promise.allSettled(loaders.map((loader) => loader()))
}

const PANEL_TITLES: Record<string, { titleKey: string; descKey: string }> = {
  dashboard: { titleKey: 'panel.dashboard', descKey: 'panel.dashboardDesc' },
  account: { titleKey: 'panel.account', descKey: 'panel.accountDesc' },
  selfservice: { titleKey: 'panel.selfservice', descKey: 'panel.selfserviceDesc' },
  network: { titleKey: 'panel.network', descKey: 'panel.networkDesc' },
  monitor: { titleKey: 'panel.monitor', descKey: 'panel.monitorDesc' },
  quality: { titleKey: 'panel.quality', descKey: 'panel.qualityDesc' },
  settings: { titleKey: 'panel.settings', descKey: 'panel.settingsDesc' },
  log: { titleKey: 'panel.log', descKey: 'panel.logDesc' },
}

// 赞助外挂窗：启动后 1s 弹出（等启动入场动画完成）+ 两次自动展示的最小间隔
const SPONSOR_SHOW_DELAY_MS = 1_000
const SPONSOR_SHOW_INTERVAL_MS = 7 * 24 * 60 * 60 * 1000

// contain 只到 layout style：paint 会把后代裁到 content box，编辑模式卡片右上角
// -right-1.5 的删除按钮越出 6px 被裁掉右缘（实测裁剪线=panel-content 右缘）
const PANEL_CONTAINER_STYLE: React.CSSProperties = { contain: 'layout style', willChange: 'transform', transform: 'translateZ(0)' }

// 侧边看板娘图池:按本地日期做种子每日随机,同日固定、左右不重复
const SIDE_MASCOT_POOL = [
  'side-wave', 'side-laptop', 'side-phone', 'side-mug', 'side-music', 'side-heart',
  'side-stretch', 'side-book', 'side-game', 'side-plant', 'side-victory',
  'side-snack', 'side-umbrella', 'side-think',
] as const

function pickDailySideMascots(dayKey: string): [string, string] {
  // 按天序号轮转:14×13=182 种有序组合,连续 182 天不重样后循环
  const CYCLE = SIDE_MASCOT_POOL.length * (SIDE_MASCOT_POOL.length - 1)
  const k = ((Math.floor(Date.parse(dayKey) / 86_400_000) % CYCLE) + CYCLE) % CYCLE
  const pool = [...SIDE_MASCOT_POOL]
  const left = pool.splice(Math.floor(k / (SIDE_MASCOT_POOL.length - 1)), 1)[0]
  const right = pool[k % (SIDE_MASCOT_POOL.length - 1)]
  return [left, right]
}

// 懒加载面板 chunk 加载期间的轻量骨架，避免切换面板时整块空白
function PanelSkeleton() {
  return (
    <div className="space-y-4" aria-busy="true">
      <div className="rounded-2xl border border-border/60 bg-background/60 p-6 animate-pulse space-y-3">
        <div className="h-5 w-1/3 rounded bg-muted" />
        <div className="h-4 w-1/2 rounded bg-muted/70" />
        <div className="h-3 w-2/3 rounded bg-muted/50" />
      </div>
    </div>
  )
}

function AppInner() {
  useAppInit()
  const { t } = useTranslation()

  const [dailySideMascots, setDailySideMascots] = useState(() => pickDailySideMascots(new Date().toDateString()))
  useEffect(() => {
    // 应用常驻托盘可能数日不重启:每分钟比对日期,跨天即切换当日组合
    const timer = setInterval(() => {
      setDailySideMascots((prev) => {
        const next = pickDailySideMascots(new Date().toDateString())
        return next[0] === prev[0] && next[1] === prev[1] ? prev : next
      })
    }, 60_000)
    return () => clearInterval(timer)
  }, [])

  const activePanel = useAdapterStore((s) => s.activePanel)
  // 面板内容低优先级渲染：快速连续切换时 React 并发会跳过中间面板的
  // mount（重排/栅格化只花在最终面板上），切换动画不再被挂载工作阻塞
  const deferredPanel = useDeferredValue(activePanel)
  const adapters = useAdapterStore((s) => s.adapters)
  const accounts = useConfigStore((s) => s.accounts)
  const activeAccount = useConfigStore((s) => s.activeAccount)
  const isLoggingIn = useAuthStore((s) => s.isLoggingIn)

  // 粒度订阅：App 外壳只消费 user/enableNetworkQuality/autoLaunch/enableNotification 四个字段，
  // 各 Panel 自行从 store 订阅 config，避免任意 config 字段变化（文本输入、主题色拖拽等）
  // 触发 App 外壳 + 全部子组件级联重渲染
  const configUser = useConfigStore((s) => s.config.user)
  const configEnableNetworkQuality = useConfigStore((s) => s.config.enableNetworkQuality)
  const configAutoLaunch = useConfigStore((s) => s.config.autoLaunch)
  const initLogLevel = useConfigStore((s) => s.initLogLevel)
  const initLogRetentionDays = useConfigStore((s) => s.initLogRetentionDays)
  const configEnableNotification = useConfigStore((s) => s.config.enableNotification)

  useEffect(() => {
    // 轻量化重建窗口的 ready 门信号：挂载完成即通知后端可显示窗口。
    // 首次启动时该信号被 window_safety 兜底线程之前的等待方消费，无副作用
    void api.notifyWindowReady?.().catch(() => {})
  }, [])

  const updateConfig = useConfigStore((s) => s.updateConfig)
  const setActivePanel = useAdapterStore((s) => s.setActivePanel)
  const setUpdateAvailable = useQualityStore((s) => s.setUpdateAvailable)
  const setLatestVersion = useQualityStore((s) => s.setLatestVersion)
  const setReleaseNotes = useQualityStore((s) => s.setReleaseNotes)
  // 响应式订阅传给 AboutDialog（此前在 JSX props 里 getState() 取快照，非响应式）
  const latestVersion = useQualityStore((s) => s.latestVersion)
  const releaseNotes = useQualityStore((s) => s.releaseNotes)
  const qualityUpdateAvailable = useQualityStore((s) => s.updateAvailable)
  const addToast = useLogToastStore((s) => s.addToast)
  const doLogin = useAuthStore((s) => s.doLogin)
  const refreshQuality = useQualityStore((s) => s.refreshQuality)

  const { handleOpenPortal, handleOpenSelfService } = useAuth()
  const { handleToggleBackgroundCheck, handleTriggerCheck, handleToggleLatencyTest } = useMonitor()
  const { handleDhcpRenew, handleDhcpReleaseRenew, handleDhcpReleaseRenewAdapter } = useNetwork()
  const { handleAddAccount, handleDeleteAccount, handleSwitchAccount, handleRenameAccount } = useAccount()
  // 删除账号属破坏性操作：二次确认开关开启时每次都要验证，不受验证时效影响
  const ensureDestructiveVerified = useDestructiveVerify()
  const { handleToggleLightMode, handleSetThemeMode, handleToggleNotification, handleSetAutoLaunch, handleSetTheme } = useSettings()

  const { logs, toasts, removeToast, setLogs } = useLogToastStore(
    useShallow((s) => ({
      logs: s.logs,
      toasts: s.toasts,
      removeToast: s.removeToast,
      setLogs: s.setLogs,
    }))
  )

  const panelChangeLock = useRef(false)
  const panelLockTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  // 卸载时清掉挂起的锁释放定时器，避免卸载后写 ref 之外还拖着无主计时器
  useEffect(() => () => {
    if (panelLockTimerRef.current) clearTimeout(panelLockTimerRef.current)
  }, [])
  const [aboutOpen, setAboutOpen] = useState(false)
  const [themeOpen, setThemeOpen] = useState(false)
  const [confirmDelete, setConfirmDelete] = useState<{ open: boolean; name: string; displayName: string }>({ open: false, name: '', displayName: '' })
  const [onboardingOpen, setOnboardingOpen] = useState(false)
  const [sponsorOpen, setSponsorOpen] = useState(false)
  const [isMaximized, setIsMaximized] = useState(false)

  const profile = useAnimationProfile()
  const panelVariants = useMemo(() => createPanelAppleVariants(profile.easing), [profile.easing])
  const { setRef, runStartupSequence } = useStartupBoost()
  useEffect(() => {
    const raf = requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        runStartupSequence()
        // 启动动画开始即并行预加载所有面板 chunk（import 异步不阻塞渲染），
        // 不等空闲回调，让 chunk 尽早下载就绪，消除首次切换卡顿
        preloadPanels()
      })
    })
    return () => cancelAnimationFrame(raf)
  }, [runStartupSequence])

  useEffect(() => {
    let resizeTimer: ReturnType<typeof setTimeout> | null = null
    let disposed = false
    const syncMaximized = () => {
      getCurrentWindow().isMaximized().then((maximized) => {
        // 节流窗口内卸载：invoke 已在飞，返回后不再 setState
        if (!disposed) setIsMaximized(maximized)
      }).catch((e) => {
        if (import.meta.env.DEV) console.error('获取窗口最大化状态失败:', e)
      })
    }
    const unlisten = getCurrentWindow().onResized(() => {
      // 拖拽窗口边缘时本回调高频触发，逐次 await isMaximized() 产生大量 IPC 往返；
      // 100ms 尾节流合并为拖拽停止后的一次查询，最终最大化状态仍保证同步
      if (resizeTimer) clearTimeout(resizeTimer)
      resizeTimer = setTimeout(syncMaximized, 100)
    })
    getCurrentWindow().isMaximized().then(m => setIsMaximized(m)).catch((e) => { if (import.meta.env.DEV) console.error(e) })
    return () => {
      disposed = true
      if (resizeTimer) clearTimeout(resizeTimer)
      unlisten.then(fn => fn()).catch((e) => { if (import.meta.env.DEV) console.error(e) })
      useLogToastStore.getState().cleanupToasts()
    }
  }, [])

  // 系统通知"发现新版本"被点击（后端 WinRT toast Activated 回调发事件）→ 打开关于界面
  useEffect(() => {
    const unlisten = api.onUpdateNotificationClick?.(() => setAboutOpen(true))
    return () => { unlisten?.() }
  }, [api])

  useEffect(() => {
    const done = safeStorage.get('campus-onboarding-done')
    if (!done && !configUser) {
      const timer = setTimeout(() => setOnboardingOpen(true), 800)
      return () => clearTimeout(timer)
    }
  }, [configUser])

  // 赞助下拉浮层自动弹出：已有账号才弹（与 onboarding 天然互斥），启动 1s 且窗口可见时
  // 在标题栏赞助按钮下方展开（与手动入口同一浮层），7 天频控（localStorage 持久化）；
  // 窗口不可见（静默启动/最小化）时推迟到可见再弹，弹出瞬间即写时间戳。
  // 手动入口（标题栏心形按钮 / 关于对话框）不受频控、不写时间戳
  useEffect(() => {
    if (!configUser) return
    const last = Number(safeStorage.get('sponsor-last-shown') || 0)
    if (Date.now() - last < SPONSOR_SHOW_INTERVAL_MS) return

    let listening = false
    const showIfVisible = () => {
      if (document.visibilityState !== 'visible') return
      document.removeEventListener('visibilitychange', showIfVisible)
      listening = false
      safeStorage.set('sponsor-last-shown', String(Date.now()))
      setSponsorOpen(true)
    }
    const timer = setTimeout(() => {
      document.addEventListener('visibilitychange', showIfVisible)
      listening = true
      showIfVisible()
    }, SPONSOR_SHOW_DELAY_MS)
    return () => {
      clearTimeout(timer)
      if (listening) document.removeEventListener('visibilitychange', showIfVisible)
    }
  }, [configUser])

  const handleToggleMaximize = useCallback(async () => {
    try {
      await getCurrentWindow().toggleMaximize()
      const maximized = await getCurrentWindow().isMaximized()
      setIsMaximized(maximized)
    } catch (e) {
      if (import.meta.env.DEV) console.error('切换最大化失败:', e)
    }
  }, [])

  // 关窗前 flush 防抖配置（上限 2s）。历史缺陷：此前依赖全局 onCloseRequested
  // JS 监听收尾——Tauri core 只要检测到该监听存在就无条件 prevent_close
  // （tauri-2.11.0 src/manager/window.rs:170-174），窗口销毁被转嫁给 JS 异步
  // 收尾链，一旦未完成窗口即永久留存（v2.4.2 实测 6 连击关闭无效）。
  // 现约定：前端不注册 onCloseRequested，flush 由关闭发起方就地完成，
  // 销毁控制权回归 Rust（app/shutdown.rs 三分支）。
  const handleCloseWindow = useCallback(async () => {
    try {
      const inFlight = flushPendingConfig()
      if (inFlight) {
        // 等待保存完成（最多 2s，避免卡死关闭）；race 输掉的定时器须清理
        let timeoutId: ReturnType<typeof setTimeout> | null = null
        try {
          await Promise.race([
            inFlight,
            new Promise(r => { timeoutId = setTimeout(r, 2000) }),
          ])
        } finally {
          if (timeoutId !== null) clearTimeout(timeoutId)
        }
      }
    } catch {
      // flush 失败不阻塞关窗（轻量化待机仅销毁界面，进程内保存仍可能已完成）
    }
    await api.closeWindow?.()
  }, [])

  const handleClearLogs = useCallback(() => {
    setLogs([])
  }, [setLogs])

  const handlePanelChange = useCallback((p: PanelName) => {
    if (panelChangeLock.current) return
    panelChangeLock.current = true
    setActivePanel(p)
    safeStorage.set('campus-active-panel', p)
    // 锁只需覆盖 AnimatePresence mode="wait" 的退出动画时长（0.04s），
    // 原固定 500ms 会吞掉快速连续点击
    if (panelLockTimerRef.current) clearTimeout(panelLockTimerRef.current)
    panelLockTimerRef.current = setTimeout(() => { panelChangeLock.current = false }, 60)
  }, [setActivePanel])

  const panelInfo = PANEL_TITLES[deferredPanel] || PANEL_TITLES.dashboard

  let panelContent: React.ReactNode = null
  switch (deferredPanel) {
    case 'dashboard':
      panelContent = (
        <DashboardPanel
          accounts={accounts}
          activeAccount={activeAccount}
          onUpdateConfig={updateConfig}
          onSwitchAccount={handleSwitchAccount}
          onDhcpRenew={handleDhcpRenew}
          onDhcpReleaseRenew={handleDhcpReleaseRenew}
          onDhcpReleaseRenewAdapter={handleDhcpReleaseRenewAdapter}
          onRefreshQuality={refreshQuality}
        />
      )
      break
    case 'account':
      panelContent = (
        <AccountPanel
          adapters={adapters}
          accounts={accounts}
          activeAccount={activeAccount}
          onUpdateConfig={updateConfig}
          onAddAccount={handleAddAccount}
          onDeleteAccount={(id, displayName) => setConfirmDelete({ open: true, name: id, displayName })}
          onSwitchAccount={handleSwitchAccount}
          onRenameAccount={handleRenameAccount}
        />
      )
      break
    case 'selfservice':
      panelContent = <SelfServicePanel />
      break
    case 'network':
      panelContent = (
        <NetworkPanel
          adapters={adapters}
          onUpdateConfig={updateConfig}
        />
      )
      break
    case 'monitor':
      panelContent = (
        <MonitorPanel
          onUpdateConfig={updateConfig}
          onToggleBackgroundCheck={handleToggleBackgroundCheck}
          onTriggerCheck={handleTriggerCheck}
        />
      )
      break
    case 'quality':
      panelContent = configEnableNetworkQuality !== false ? (
        <QualityPanel
          onUpdateConfig={updateConfig}
          onRefreshQuality={refreshQuality}
          onToggleLatencyTest={handleToggleLatencyTest}
        />
      ) : null
      break
    case 'settings':
      panelContent = (
        <SettingsPanel
          autoLaunch={configAutoLaunch !== false}
          onUpdateConfig={updateConfig}
          onSetAutoLaunch={handleSetAutoLaunch}
          onShowOnboarding={() => setOnboardingOpen(true)}
        />
      )
      break
    case 'log':
      panelContent = (
        <LogPanel
          api={api}
          addToast={addToast}
          initialLogLevel={initLogLevel}
          initialLogRetentionDays={initLogRetentionDays}
        />
      )
      break
  }

  return (
    <div className={cn("flex flex-col h-screen w-screen overflow-hidden font-sans bg-background text-foreground min-w-[800px] relative app-outer-square", isMaximized && 'app-maximized')} style={{ background: 'var(--surface-main)' }}>
      <div aria-hidden="true" className="window-reveal-veil" />

      <FluidBackground />

      <div ref={setRef('titleBar')} className="relative z-[1]" style={{ contain: 'layout style paint' }}>
        <TitleBar
          notificationEnabled={configEnableNotification !== false}
          onToggleNotification={handleToggleNotification}
          onShowTheme={() => setThemeOpen(true)}
          onShowAbout={() => setAboutOpen(true)}
          onShowSponsor={() => setSponsorOpen((v) => !v)}
          onToggleLightMode={handleToggleLightMode}
          onMinimize={() => api.minimizeWindow?.()}
          onToggleMaximize={handleToggleMaximize}
          isMaximized={isMaximized}
          onClose={handleCloseWindow}
        />
      </div>

      <div ref={setRef('statusBar')} className="relative z-[1]" style={{ contain: 'layout style paint' }}>
        <StatusBar
          onOpenPortal={handleOpenPortal}
          onOpenSelfService={handleOpenSelfService}
        />
      </div>

      <div className="flex flex-1 min-h-0 overflow-hidden layout-smooth-resize">
        {/* pb 对准「悬浮栏顶边到视口底」的距离（dock 高 55 + bottom-5 的 20 = 75px）：
            滚到底时最后一条内容刚好贴在玻璃上缘、不被遮住，而滚动过程中每条内容
            都会从玻璃背后穿过——那才是玻璃能看出折射的时机。原先 pb-28（112px）
            会在底部留 37px 空档，滚到底时玻璃背后永远是空的。 */}
        <main className="flex-1 overflow-y-auto overflow-x-hidden px-4 py-6 pb-[75px] min-w-0 z-[1] surface-main-square" style={{ background: 'var(--surface-main)', contain: 'layout style paint' }}>
          <div className={cn("mx-auto", isMaximized ? "max-w-[880px]" : "max-w-[720px]")}>
            <div ref={setRef('title')} className="mb-6 relative z-[1]">
              {/* 标题/描述与内容同向滑入：复用 panelVariants（y:8→0 spring 进入），与内容区同款变体与时序 */}
              <AnimatePresence mode="wait">
                <m.div
                  key={deferredPanel}
                  variants={panelVariants}
                  initial="initial"
                  animate="animate"
                  exit="exit"
                >
                  <h1 className="text-xl font-semibold tracking-tight">{t(panelInfo.titleKey)}</h1>
                  <p className="text-sm text-muted-foreground mt-1">{t(panelInfo.descKey)}</p>
                </m.div>
              </AnimatePresence>
            </div>

            <AnimatePresence mode="wait">
              <m.div
                key={deferredPanel}
                variants={panelVariants}
                initial="initial"
                animate="animate"
                exit="exit"
                className="panel-content"
                style={PANEL_CONTAINER_STYLE}
              >
                <ErrorBoundary>
                  <Suspense fallback={<PanelSkeleton />}>{panelContent}</Suspense>
                </ErrorBoundary>
              </m.div>
            </AnimatePresence>
          </div>
        </main>

        <RightPanel
          logs={logs}
          onClearLogs={handleClearLogs}
          outerRef={setRef('rightPanel')}
        />
      </div>

      {/* 侧边看板娘:≥1360px 宽视口两侧垂直居中显示,随页面滚动恒定可见的低透明度装饰,不参与交互。
          右侧偏移 304px 避让 w-72(288px) 的 RightPanel;1360px 以下无侧边空间,隐藏。
          每日随机:按本地日期做种子从池中选左右各一张(同日固定、左右不重复),跨天轮换。 */}
      <img
        src={`/girl/mascot-${dailySideMascots[0]}.webp`}
        alt=""
        aria-hidden="true"
        draggable={false}
        loading="lazy"
        className="fixed left-2 top-1/2 -translate-y-1/2 z-0 hidden min-[1360px]:block w-36 opacity-[0.26] dark:opacity-[0.16] select-none pointer-events-none"
      />
      <img
        src={`/girl/mascot-${dailySideMascots[1]}.webp`}
        alt=""
        aria-hidden="true"
        draggable={false}
        loading="lazy"
        className="fixed right-[304px] top-1/2 -translate-y-1/2 z-0 hidden min-[1360px]:block w-36 opacity-[0.26] dark:opacity-[0.16] select-none pointer-events-none"
      />

      <DockNav
        outerRef={setRef('dockNav')}
        onPanelChange={handlePanelChange}
      />

      <ToastContainer toasts={toasts} onRemove={removeToast} />

      <SponsorCard open={sponsorOpen} onClose={() => setSponsorOpen(false)} />

      <Suspense fallback={null}>
        <AboutDialog
          open={aboutOpen}
          onClose={() => setAboutOpen(false)}
          openExternal={(url) => api.openExternal?.(url)}
          initialLatestVersion={latestVersion}
          initialReleaseNotes={releaseNotes}
          initialUpdateAvailable={qualityUpdateAvailable}
          onUpdateAvailable={(hasUpdate, version, notes) => {
            setUpdateAvailable(hasUpdate)
            if (version) setLatestVersion(version)
            if (notes) setReleaseNotes(notes)
            if (hasUpdate && version) {
              addToast(t('about.newVersionFound'), 'info', `CampusLogin v${version}`, undefined, 'update')
              useLogToastStore.getState().addLog(t('notify.newVersionFoundLog', { version }), 'info')
            }
          }}
        />
      </Suspense>

      <Suspense fallback={null}>
        <ThemeDialog
          open={themeOpen}
          onClose={() => setThemeOpen(false)}
          onSetTheme={handleSetTheme}
          onSetThemeMode={handleSetThemeMode}
          // 自定义主色调：store 由 ThemeDialog 内部即时写入（预览），这里负责持久化到 config
          onSetCustomColor={(hex) => updateConfig({ customThemeColor: hex })}
        />
      </Suspense>

      {/* 监测中运营商不符提醒（自订阅 bgStatus/config，无 props） */}
      <OperatorMismatchDialog />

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

      <Suspense fallback={null}>
        <OnboardingWizard
          open={onboardingOpen}
          onClose={() => setOnboardingOpen(false)}
          adapters={adapters}
          onUpdateConfig={updateConfig}
          onLogin={doLogin}
          isLoggingIn={isLoggingIn}
        />
      </Suspense>
    </div>
  )
}

export default function App() {
  return (
    <ErrorBoundary>
      <AnimationActiveProvider>
        <AppInner />
      </AnimationActiveProvider>
    </ErrorBoundary>
  )
}
