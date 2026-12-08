import type { LogEntry } from '@/shared'
import type { AdapterDetail, Adapter } from '@/network'
import { AUTO_DETECT_ADAPTER } from '@/network/adapters'
import { Button } from '@/components/ui/button'
import { ScrollText, CheckCircle2, AlertCircle, Info, AlertTriangle, Trash2, Wifi, Cable, ChevronDown, ChevronRight } from 'lucide-react'
import { cn } from '@/lib/utils'
import { useRef, useEffect, useCallback, memo, useMemo, useState } from 'react'
import gsap from 'gsap'
import { m, AnimatePresence } from 'framer-motion'
import { createLogEntryVariants } from '@/lib/animations'
import { useAdapterStore } from '@/hooks/useAdapterStore'
import { useConfigStore } from '@/hooks/useConfigStore'
import { useAnimationProfile } from '@/hooks/useAnimationProfile'
import { useBreatheAnimation } from '@/hooks/useBreatheAnimation'
import { RefreshButton } from '@/shared/RefreshButton'
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip'
import { useTranslation } from 'react-i18next'

interface RightPanelProps {
  logs: LogEntry[]
  onClearLogs?: () => void
  outerRef?: (el: HTMLDivElement | null) => void
}

const LOG_ICONS: Record<LogEntry['type'], typeof Info> = {
  info: Info,
  success: CheckCircle2,
  error: AlertCircle,
  warning: AlertTriangle,
}

const LOG_COLORS: Record<LogEntry['type'], string> = {
  info: 'text-sky-700 dark:text-sky-400',
  success: 'text-emerald-700 dark:text-emerald-400',
  error: 'text-destructive',
  warning: 'text-amber-700 dark:text-amber-400',
}

const LOG_BG_COLORS: Record<LogEntry['type'], string> = {
  info: 'bg-sky-500/6',
  success: 'bg-emerald-500/8',
  error: 'bg-destructive/8',
  warning: 'bg-amber-500/8',
}

const LOG_BAR_COLORS: Record<LogEntry['type'], string> = {
  info: 'bg-sky-400',
  success: 'bg-emerald-500',
  error: 'bg-rose-500',
  warning: 'bg-amber-500',
}

// FP-4: 日志条数超过阈值时降级，旧条目用普通 div 替代 m.div，
// 避免 MAX_LOG_ENTRIES=300 上限下大量 framer-motion 组件 reconciliation。
// 与 shared/LogPanel.tsx 中 "displayedLines.length <= 30 才启用动画" 的策略保持一致。
const RIGHT_PANEL_ANIM_THRESHOLD = 50
const RIGHT_PANEL_ANIM_KEEP_COUNT = 30

function getAdapterInfo(
  adapterName: string | undefined,
  adapterDetails: AdapterDetail[],
  adapters: Adapter[]
): { name: string; ip: string; wireless: boolean; subnetMask: string; gateway: string; dhcpServer: string; mac: string } | null {
  if (adapterName && adapterName !== AUTO_DETECT_ADAPTER) {
    const detail = adapterDetails.find(a => a.name === adapterName)
    if (detail) return detail
    const adapter = adapters.find(a => a.name === adapterName)
    if (adapter) return { name: adapter.name, ip: adapter.ip, wireless: adapter.wireless, subnetMask: '', gateway: '', dhcpServer: '', mac: adapter.mac }
    return null
  }
  const wired = adapterDetails.find(a => !a.wireless && a.ip)
  if (wired) return wired
  const first = adapterDetails.find(a => a.ip)
  if (first) return first
  const fallbackWired = adapters.find(a => !a.wireless && a.ip)
  if (fallbackWired) return { name: fallbackWired.name, ip: fallbackWired.ip, wireless: fallbackWired.wireless, subnetMask: '', gateway: '', dhcpServer: '', mac: fallbackWired.mac }
  const fallbackAny = adapters.find(a => a.ip)
  if (fallbackAny) return { name: fallbackAny.name, ip: fallbackAny.ip, wireless: fallbackAny.wireless, subnetMask: '', gateway: '', dhcpServer: '', mac: fallbackAny.mac }
  return null
}

export const RightPanel = memo(function RightPanel({ logs, onClearLogs, outerRef }: RightPanelProps) {
  const { t } = useTranslation()
  const profile = useAnimationProfile()
  const logVariants = useMemo(() => createLogEntryVariants(profile.easing), [profile.easing])
  const emptyBreatheRef = useBreatheAnimation({ minOpacity: 0.2, maxOpacity: 0.4, minScale: 1, maxScale: 1.05, minRotation: 3, maxRotation: 0, duration: 6 })
  const adapterDetails = useAdapterStore((s) => s.adapterDetails)
  const adapters = useAdapterStore((s) => s.adapters)
  // 粒度订阅：仅消费 adapter1/adapter2/dualAdapter 三个字段（displayAdapters），
  // 避免任意 config 字段变化触发右侧面板（含日志列表）重渲染
  const adapter1 = useConfigStore((s) => s.config.adapter1)
  const adapter2 = useConfigStore((s) => s.config.adapter2)
  const dualAdapter = useConfigStore((s) => s.config.dualAdapter)
  const isRefreshingAdapters = useAdapterStore((s) => s.isRefreshingAdapters)
  const refreshAdapters = useAdapterStore((s) => s.refreshAdapters)
  const scrollRef = useRef<HTMLDivElement>(null)
  const isAutoScrollRef = useRef(true)
  const prevLogCountRef = useRef(0)
  const [adapterExpanded, setAdapterExpanded] = useState(false)
  const [isClearing, setIsClearing] = useState(false)

  const handleClearWithAnimation = useCallback(() => {
    if (isClearing || !onClearLogs || logs.length === 0) return
    setIsClearing(true)

    // 统一用 GSAP 对当前可见的 DOM 元素做一条一条删除动画
    const container = scrollRef.current
    if (container) {
      const entries = container.querySelectorAll('.log-entry-hover')
      if (entries.length > 0) {
        // 动态 stagger：条目越多间隔越短，总时长封顶（与 LogPanel 同策略），
        // 否则日志满 300 条时清空动画 ≈ 60 秒且期间按钮禁用无法取消
        const staggerEach = entries.length > 8 ? 0.05 : entries.length > 4 ? 0.1 : 0.2
        let settled = false
        let failsafe: ReturnType<typeof setTimeout> | undefined
        const finishClear = () => {
          if (settled) return
          settled = true
          if (failsafe) clearTimeout(failsafe)
          // 不 revert：条目 DOM 交由 React 在 logs=[] 后卸载；
          // revert 会先把条目恢复可见再卸载，产生"日志重现"闪现
          onClearLogs()
          setIsClearing(false)
        }
        const ctx = gsap.context(() => {
          gsap.to(entries, {
            autoAlpha: 0,
            x: 50,
            scaleX: 0.8,
            stagger: { each: staggerEach, from: 'start' },
            duration: 0.4,
            ease: 'back.out(1.2)',
            force3D: true,
            // 历史缺陷：tween 被中断（组件卸载等）时 onComplete 不执行，
            // isClearing 永久 true、清空按钮禁用。onInterrupt 复位（放弃本次清空）。
            onComplete: finishClear,
            onInterrupt: () => {
              if (settled) return
              settled = true
              if (failsafe) clearTimeout(failsafe)
              ctx.revert()
              setIsClearing(false)
            },
          })
        }, container)
        // GSAP 回调依赖 rAF ticker：窗口被遮挡/最小化（WebView2/安卓 WebView rAF 停摆）
        // 时 tween 冻结，onComplete/onInterrupt 均不触发，isClearing 卡死、
        // 已隐藏条目还会被 framer-motion 重渲染拉回可见（表现为"日志又出现了"）。
        // setTimeout 不受 rAF 影响，到点按"完成"兜底（幂等），与动画时序解耦。
        failsafe = setTimeout(() => {
          // 先结算再 revert：revert kill 冻结的 tween 会同步触发 onInterrupt，
          // 顺序颠倒会让 onInterrupt 抢先置 settled，onClearLogs 被跳过
          finishClear()
          ctx.revert()
        }, (0.4 + staggerEach * (entries.length - 1)) * 1000 + 600)
        return
      }
    }

    // fallback: 无 DOM 元素时直接清空
    onClearLogs()
    setIsClearing(false)
  }, [isClearing, onClearLogs, logs.length])

  const handleScroll = useCallback(() => {
    if (!scrollRef.current) return
    const { scrollTop, scrollHeight, clientHeight } = scrollRef.current
    isAutoScrollRef.current = scrollHeight - scrollTop - clientHeight < 40
  }, [])


  useEffect(() => {
    if (scrollRef.current && isAutoScrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight
    }
  }, [logs])

  const [isNewLog, setIsNewLog] = useState(false)
  useEffect(() => {
    setIsNewLog(logs.length > prevLogCountRef.current)
    prevLogCountRef.current = logs.length
  }, [logs.length])

  const displayAdapters = useMemo(() => {
    const result: { name: string; ip: string; wireless: boolean; subnetMask: string; gateway: string; dhcpServer: string; mac: string }[] = []
    const primary = getAdapterInfo(adapter1, adapterDetails, adapters)
    if (primary) result.push(primary)
    const dualEnabled = dualAdapter && adapter2 && adapter2 !== AUTO_DETECT_ADAPTER
    if (dualEnabled) {
      const secondary = getAdapterInfo(adapter2, adapterDetails, adapters)
      if (secondary) result.push(secondary)
    }
    return result
  }, [adapterDetails, adapters, adapter1, adapter2, dualAdapter])

  // FP-4: 日志分片。logs.length > 50 时，前段用普通 div 渲染（无进出场动画），
  // 最近 30 条保留 m.div + AnimatePresence 动画。降低 300 条日志频繁追加时的 reconciliation 成本。
  const { staticLogs, animLogs, staticCount } = useMemo(() => {
    const enableAnim = logs.length <= RIGHT_PANEL_ANIM_THRESHOLD
    const animCount = enableAnim ? logs.length : RIGHT_PANEL_ANIM_KEEP_COUNT
    const staticCount = logs.length - animCount
    return {
      staticLogs: staticCount > 0 ? logs.slice(0, staticCount) : [],
      animLogs: enableAnim ? logs : logs.slice(staticCount),
      staticCount,
    }
  }, [logs])

  return (
    <div
      ref={outerRef}
      className="flex flex-col w-72 shrink-0 z-10 h-full surface-side-square overflow-hidden"
      style={{ background: 'var(--surface-side)' }}
    >
      {/* 右栏是一个连续的面，不是一组浮起来的卡片：日志区与适配器区都直接铺在
          --surface-side 底色上，靠一条 1px 分隔线分区。再套圆角卡片会把这一栏切成
          几枚孤岛，看起来像主区旁边随手摆了几个盒子（用户 2026-10-20 反馈）。 */}
      <div className="relative overflow-hidden flex flex-col flex-1 min-h-0">
        <div className="flex items-center justify-between px-4 py-3 shrink-0">
          <div className="flex items-center gap-2 text-[13px] font-semibold text-muted-foreground">
            <ScrollText className="h-3.5 w-3.5" />
            <span>{t('rightPanel.runtimeLog')}</span>
            {logs.length > 0 && (
              <m.span
                key={logs.length}
                className="text-[11px] px-1.5 py-0.5 rounded-full bg-accent text-muted-foreground"
                initial={{ scale: 1.2, opacity: 0.5 }}
                animate={{ scale: 1, opacity: 1 }}
                transition={{ duration: 0.25, ease: profile.easing.enter as [number, number, number, number] }}
              >
                {logs.length}
              </m.span>
            )}
          </div>
          {onClearLogs && logs.length > 0 && (
            <Button variant="ghost" size="icon-sm" className="h-6 w-6 text-muted-foreground hover:text-destructive btn-physical" onClick={handleClearWithAnimation} disabled={isClearing} aria-label={t('rightPanel.clearLog')}>
              <Trash2 className="h-3 w-3" />
            </Button>
          )}
        </div>

        {/* 运行日志卡背景看板娘:卡片内底部的水印装饰,日志条目少时从空白处露出,不参与交互 */}
        <img
          src="/girl/mascot-bg-tea.webp"
          alt=""
          aria-hidden="true"
          draggable={false}
          loading="lazy"
          className="pointer-events-none select-none absolute bottom-3 left-1/2 -translate-x-1/2 w-40 opacity-[0.08] dark:opacity-[0.05] z-0"
        />

        <div
          ref={scrollRef}
          onScroll={handleScroll}
          className={cn('relative z-10 overflow-y-auto px-4 pb-3 min-h-0', logs.length > 0 ? 'flex-1' : '')}
          style={{
            overscrollBehavior: 'contain',
          }}
        >
          {logs.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-6 text-tertiary-foreground">
              <div ref={emptyBreatheRef}>
                <ScrollText className="h-8 w-8 mb-2" />
              </div>
              <p className="text-[11px]">{t('rightPanel.noLogs')}</p>
            </div>
          ) : (
            <div className="space-y-1">
            {staticLogs.map((log) => {
              const Icon = LOG_ICONS[log.type]
              return (
                <div
                  key={log.id}
                  className={cn(
                    'flex items-start gap-1.5 text-[11px] py-1 px-1.5 rounded-xl relative overflow-hidden log-entry-hover flex-shrink-0',
                    LOG_BG_COLORS[log.type],
                  )}
                >
                  <div className={cn('absolute inset-y-0 left-0 w-[2px] rounded-full log-left-bar', LOG_BAR_COLORS[log.type])} />
                  <Icon className={cn('h-3 w-3 shrink-0 mt-0.5 ml-0.5', LOG_COLORS[log.type])} />
                  <div className="flex-1 min-w-0">
                    <span className="text-tertiary-foreground font-mono">{log.time}</span>
                    {(log.count ?? 1) > 1 && (
                      <span className="ml-1 inline-block text-[11px] leading-none px-1.5 py-0.5 rounded-full bg-muted text-muted-foreground font-mono align-middle">
                        ×{log.count}
                      </span>
                    )}
                    <span className={cn('ml-1 break-words', LOG_COLORS[log.type])}>{log.message}</span>
                  </div>
                </div>
              )
            })}
            <AnimatePresence initial={false}>
              {animLogs.map((log, i) => {
                const Icon = LOG_ICONS[log.type]
                const idx = staticCount + i
                const isLatest = isNewLog && idx === logs.length - 1
                return (
                  <m.div
                    key={log.id}
                    variants={logVariants}
                    initial="initial"
                    animate="animate"
                    exit="exit"
                    className={cn(
                      'flex items-start gap-1.5 text-[11px] py-1 px-1.5 rounded-xl relative overflow-hidden log-entry-hover flex-shrink-0',
                      LOG_BG_COLORS[log.type],
                      isLatest && 'log-entry-flash'
                    )}
                  >
                    <div className={cn('absolute inset-y-0 left-0 w-[2px] rounded-full log-left-bar', LOG_BAR_COLORS[log.type])} />
                    <Icon className={cn('h-3 w-3 shrink-0 mt-0.5 ml-0.5', LOG_COLORS[log.type])} />
                    <div className="flex-1 min-w-0">
                      <span className="text-tertiary-foreground font-mono">{log.time}</span>
                      {(log.count ?? 1) > 1 && (
                        <span className="ml-1 inline-block text-[11px] leading-none px-1.5 py-0.5 rounded-full bg-muted text-muted-foreground font-mono align-middle">
                          ×{log.count}
                        </span>
                      )}
                      <span className={cn('ml-1 break-words', LOG_COLORS[log.type])}>{log.message}</span>
                    </div>
                  </m.div>
                )
              })}
            </AnimatePresence>
            </div>
          )}
        </div>
      </div>

      <div className="mx-4 border-t border-border/60" />

      <div className="shrink-0">
        <div
          className="px-4 py-3 shrink-0 select-none"
        >
          <div className="flex items-center gap-2 text-[13px] font-semibold text-muted-foreground">
            <Cable className="h-3.5 w-3.5" />
            <span>{t('rightPanel.networkAdapter')}</span>
            <span className="ml-auto flex items-center gap-0.5">
              <button
                onClick={() => setAdapterExpanded(v => !v)}
                className="flex items-center justify-center h-6 w-6 rounded-lg cursor-pointer hover:bg-accent/60 transition-colors"
                aria-label={adapterExpanded ? t('rightPanel.collapseAdapter') : t('rightPanel.expandAdapter')}
              >
                {adapterExpanded ? <ChevronDown className="h-3 w-3" /> : <ChevronRight className="h-3 w-3" />}
              </button>
              <TooltipProvider delayDuration={300}>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <RefreshButton
                      onClick={(e) => { e.stopPropagation(); refreshAdapters() }}
                      disabled={isRefreshingAdapters}
                      isRefreshing={isRefreshingAdapters}
                      aria-label={t('rightPanel.refreshAdapter')}
                      className="h-6 w-6 p-1"
                      iconClassName="h-2.5 w-2.5"
                    />
                  </TooltipTrigger>
                  <TooltipContent side="left">
                    <p>{isRefreshingAdapters ? t('rightPanel.refreshing') : t('rightPanel.refreshAdapter')}</p>
                  </TooltipContent>
                </Tooltip>
              </TooltipProvider>
            </span>
          </div>
          {!adapterExpanded && displayAdapters.length > 0 && (
            <div className="mt-1.5 space-y-1">
              {displayAdapters.map((adapter) => (
                <div key={adapter.name} className="flex items-center gap-2 text-[11px]">
                  {adapter.wireless ? <Wifi className="h-3 w-3 text-primary/70" /> : <Cable className="h-3 w-3 text-primary/70" />}
                  <span className="truncate flex-1 min-w-0 text-foreground/80">{adapter.name}</span>
                  {adapter.ip && adapter.ip !== '0.0.0.0' && (
                    <span className="font-mono text-tertiary-foreground shrink-0">{adapter.ip}</span>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
        <AnimatePresence>
          {adapterExpanded && (
            <m.div
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: 'auto', opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: 0.3, ease: profile.easing.enter as [number, number, number, number] }}
              style={{ overflow: 'hidden' }}
            >
              <div className="px-4 pb-4">
                {displayAdapters.length > 0 ? displayAdapters.map((adapter, idx) => {
                  const hasIp = adapter.ip && adapter.ip !== '0.0.0.0'
                  return (
                  <div
                    key={adapter.name}
                    className={cn(
                      'rounded-xl px-3 py-2.5 cursor-default',
                      hasIp ? 'bg-accent' : 'bg-rose-500/5',
                      idx > 0 && 'mt-2'
                    )}
                  >
                    <div className="flex items-center gap-2 mb-1.5">
                      {adapter.wireless ? <Wifi className="h-3.5 w-3.5 text-primary/80" /> : <Cable className="h-3.5 w-3.5 text-primary/80" />}
                      <span className="text-[12px] font-medium truncate flex-1 min-w-0">{adapter.name}</span>
                      {displayAdapters.length > 1 && (
                        <span className={cn('text-[11px] px-1.5 py-0.5 rounded-full shrink-0', idx === 0 ? 'bg-primary/10 text-primary/80' : 'bg-muted text-tertiary-foreground')}>
                          {idx === 0 ? t('rightPanel.primary') : t('rightPanel.secondary')}
                        </span>
                      )}
                    </div>
                    <div className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[12px] pl-5">
                      <span className="text-muted-foreground">IP</span>
                      <span className="font-mono text-right truncate">{adapter.ip}</span>
                      {adapter.subnetMask && (<><span className="text-muted-foreground">{t('rightPanel.mask')}</span><span className="font-mono text-right truncate">{adapter.subnetMask}</span></>)}
                      {adapter.gateway && (<><span className="text-muted-foreground">{t('rightPanel.gateway')}</span><span className="font-mono text-right truncate">{adapter.gateway}</span></>)}
                      {adapter.dhcpServer && (<><span className="text-muted-foreground">DHCP</span><span className="font-mono text-right truncate">{adapter.dhcpServer}</span></>)}
                      {adapter.mac && (<><span className="text-muted-foreground">MAC</span><span className="font-mono text-right truncate text-[11px]">{adapter.mac}</span></>)}
                    </div>
                  </div>
                  )
                }) : (
                  <div className="text-[12px] text-tertiary-foreground text-center py-4">{t('rightPanel.waitingNetwork')}</div>
                )}
              </div>
            </m.div>
          )}
        </AnimatePresence>
      </div>

    </div>
  )
})
