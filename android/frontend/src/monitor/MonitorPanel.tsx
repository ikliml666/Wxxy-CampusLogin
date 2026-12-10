import type { Config } from '@/settings'
import { CardContent, CardHeader, CardTitle, CardIcon } from '@/components/ui/card'
import { AnimatedCard } from '@/components/ui/animated-card'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import { Label } from '@/components/ui/label'
import { Badge } from '@/components/ui/badge'
import { Input } from '@/components/ui/input'
import { Play, Square, Clock, Radar, Settings2, Rocket, Wifi, RefreshCw, LogIn, LogOut, AlarmClock, HelpCircle, AlertTriangle, CalendarDays } from 'lucide-react'
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'
import { campusNameList } from '@/lib/campus'
import { daySummary, hasGroups } from '@/lib/checkWindow'
import { CheckWindowDialog } from './CheckWindowDialog'
import { getRefreshIconClass } from '@/shared/RefreshButton'
import React, { memo, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useAsyncLock } from '@/hooks/useAsyncLock'
import { useAuthStore } from '@/hooks/useAuthStore'
import { useConfigStore } from '@/hooks/useConfigStore'
import { tauriApiWithRetry } from '@/hooks/tauriApi'
import { useShallow } from 'zustand/react/shallow'

interface MonitorPanelProps {
  onUpdateConfig: (partial: Partial<Config>) => void
  onToggleBackgroundCheck: (enabled: boolean, interval: number) => Promise<void>
  onTriggerCheck: () => Promise<void>
}

// 设置行：label+description 左、children 右（2026-10-12 重设计，行间不再画分隔线；
// 与桌面 SettingRow 同构但安卓无该组件，本地实现一份）
const MonitorSettingRow = memo(function MonitorSettingRow({ htmlFor, icon, label, description, children }: {
  htmlFor?: string
  icon: React.ReactNode
  label: string
  description?: string
  children: React.ReactNode
}) {
  return (
    <div className="flex items-center justify-between gap-3">
      <div className="flex items-center gap-2.5 min-w-0">
        <div className="w-8 h-8 rounded-lg bg-muted/60 flex items-center justify-center shrink-0">{icon}</div>
        <div className="min-w-0">
          <Label htmlFor={htmlFor} className="text-sm font-medium cursor-pointer">{label}</Label>
          {description && <p className="text-[11px] text-muted-foreground mt-0.5">{description}</p>}
        </div>
      </div>
      {children}
    </div>
  )
})

export const MonitorPanel = memo(function MonitorPanel({ onUpdateConfig, onToggleBackgroundCheck, onTriggerCheck }: MonitorPanelProps) {
  const { t } = useTranslation()
  const bgStatus = useAuthStore((s) => s.bgStatus)
  // 自订阅 config（useShallow 浅比较，语义与原先 App 传入 config prop 一致），
  // 使 App 外壳不再因任意 config 字段变化而级联重渲染
  const config = useConfigStore(useShallow((s) => s.config))
  const intervalSec = useMemo(() => (config.backgroundCheckInterval || 60000) / 1000, [config.backgroundCheckInterval])
  // 实际生效间隔：与桌面同一契约（安卓端恒等于设置值，差异时才显示，避免噪音）
  const effectiveIntervalSec = useMemo(() => {
    const ms = bgStatus.effectiveInterval ?? config.backgroundCheckInterval
    return ms ? Math.round(ms / 100) / 10 : intervalSec
  }, [bgStatus.effectiveInterval, config.backgroundCheckInterval, intervalSec])
  // 安卓后端把间隔夹到 5s 下限，比较基准必须同口径
  const configuredIntervalMs = Math.max(5000, config.backgroundCheckInterval || 60000)
  const intervalAdjusted = bgStatus.isRunning
    && typeof bgStatus.effectiveInterval === 'number'
    && bgStatus.effectiveInterval !== configuredIntervalMs
  const intervalReason = bgStatus.intervalReason ?? 'base'
  // 数字输入本地草稿：blur/Enter 时 clamp 提交，避免 clamp 后的值回灌输入框
  // 导致用户无法输入（清空瞬回 10/60、120 变 1020）（历史缺陷 P1-F6）。
  const [intervalDraft, setIntervalDraft] = useState<string | null>(null)
  // 文本输入本地草稿：blur/Enter 时一次性提交，
  // 避免每键写 store 触发级联渲染与防抖保存（与 intervalDraft 同模式）
  const [isRefreshing, handleTriggerCheck] = useAsyncLock(async () => {
    await onTriggerCheck()
  }, 2000)
  // 启动/停止加锁：快速连点会并发触发 start/stop 与 saveConfigDirect（与上方触发检测同一锁模式）
  const [isTogglingDetection, toggleBackgroundCheck] = useAsyncLock(async (enabled: boolean, interval: number) => {
    await onToggleBackgroundCheck(enabled, interval)
  })

  const commitInterval = () => {
    if (intervalDraft === null) return
    const v = Math.min(600, Math.max(10, parseInt(intervalDraft) || 60))
    if (v * 1000 !== config.backgroundCheckInterval) {
      onUpdateConfig({ backgroundCheckInterval: v * 1000 })
    }
    setIntervalDraft(null)
  }

  // 星期设置弹窗：分组下每天起止可不同，行内两个时间框表达不了，改由弹窗编辑
  const [checkWindowOpen, setCheckWindowOpen] = useState(false)
  // 未分组时行内仍按单一起止显示/编辑，兜底值与后端默认对齐
  const startMinutes = config.campusCheckStartMinutes ?? 460
  const endMinutes = config.campusCheckEndMinutes ?? 1380

  return (
    <div className="space-y-4">
      {/* 控制条：标题/徽章/开关/间隔/按钮 单卡收口 */}
      <div className="card-enter" style={{ '--stagger-i': 0 } as React.CSSProperties}>
        <AnimatedCard noEnterAnimation>
          <CardContent className="p-4 space-y-3">
            <div className="flex items-center gap-3 min-w-0">
              <CardIcon className={bgStatus.isRunning ? 'bg-emerald-500/10' : 'bg-muted'}>
                <Radar className={cn('h-5 w-5', bgStatus.isRunning ? 'text-emerald-700 dark:text-emerald-400 animate-pulse' : 'text-muted-foreground')} />
              </CardIcon>
              <div className="min-w-0 flex-1">
                <CardTitle>{t('monitor.networkStatusDetection')}</CardTitle>
              </div>
              <Badge variant={bgStatus.isRunning ? 'success' : 'secondary'} className="text-[11px] h-[20px] shrink-0">
                <Clock className="h-2.5 w-2.5 mr-1" />
                {bgStatus.checkCount > 9999 ? `${(bgStatus.checkCount / 1000).toFixed(1)}k` : bgStatus.checkCount} {t('common.times')}
              </Badge>
            </div>
            <div className="flex items-center gap-5 flex-wrap">
              <div className="flex items-center gap-2.5">
                <Switch
                  checked={bgStatus.isRunning}
                  onCheckedChange={(checked) => toggleBackgroundCheck(checked, intervalSec)}
                />
                <Label className="text-sm font-medium">{bgStatus.isRunning ? t('monitor.running') : t('monitor.stopped')}</Label>
              </div>
              <div className="flex items-center gap-2">
                <Label className="text-xs text-muted-foreground shrink-0">{t('monitor.checkInterval')}</Label>
                <Input
                  type="number"
                  min={10}
                  max={600}
                  value={intervalDraft ?? intervalSec}
                  onChange={e => setIntervalDraft(e.target.value)}
                  onBlur={commitInterval}
                  onKeyDown={e => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur() }}
                  className="w-16 h-8 text-center font-mono"
                />
                <span className="text-xs text-muted-foreground">{t('common.seconds')}</span>
              </div>
              <div className="flex items-center gap-2 ml-auto">
                <Button
                  size="sm"
                  variant="outline"
                  className="h-8 text-xs gap-1.5"
                  onClick={handleTriggerCheck}
                  disabled={isRefreshing}
                >
                  <RefreshCw className={getRefreshIconClass(isRefreshing, 'h-3 w-3')} />
                  {isRefreshing ? t('monitor.detecting') : t('monitor.refreshNow')}
                </Button>
                <Button
                  size="sm"
                  variant={bgStatus.isRunning ? 'destructive' : 'default'}
                  className="h-8 text-xs gap-1.5"
                  onClick={() => toggleBackgroundCheck(!bgStatus.isRunning, intervalSec)}
                  disabled={isTogglingDetection}
                >
                  {bgStatus.isRunning ? <Square className="h-3 w-3" /> : <Play className="h-3 w-3" />}
                  {bgStatus.isRunning ? t('monitor.stop') : t('monitor.start')}
                </Button>
              </div>
            </div>
            {intervalAdjusted && (
              <div className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                <Clock className="h-3 w-3 shrink-0" />
                <span>{t('monitor.effectiveInterval', { seconds: effectiveIntervalSec })}</span>
                <span className="opacity-60">·</span>
                <span>{t(`monitor.intervalReason.${intervalReason}`)}</span>
              </div>
            )}
            {/* watcher 降级提示：后端监控循环崩溃后仅前台服务的通知还在跑，
                不提示用户会以为检测照常（status_value.watcherFailed，重启后端复位） */}
            {bgStatus.watcherFailed === true && (
              <div className="flex items-start gap-1.5 text-[11px] text-amber-700 dark:text-amber-400">
                <AlertTriangle className="h-3.5 w-3.5 shrink-0 mt-[1px]" />
                <span>{t('monitor.watcherFailed')}</span>
              </div>
            )}
          </CardContent>
        </AnimatedCard>
      </div>

      {/* 卡一：自动化（安卓无在线退出/非校园网退出/退出生效时段能力，仅两行） */}
      <div className="card-enter" style={{ '--stagger-i': 1 } as React.CSSProperties}>
        <AnimatedCard noEnterAnimation>
          <CardHeader className="pb-3">
            <div className="flex items-center gap-3">
              <CardIcon>
                <Rocket className="h-5 w-5 text-primary" />
              </CardIcon>
              <div className="min-w-0">
                <CardTitle>{t('monitor.groupAutomation')}</CardTitle>
              </div>
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <MonitorSettingRow
              htmlFor="bg-auto"
              icon={<Rocket className="h-4 w-4 text-primary" />}
              label={t('monitor.autoStartDetection')}
            >
              <Switch
                id="bg-auto"
                checked={config.enableBackgroundCheck || false}
                onCheckedChange={checked => onUpdateConfig({ enableBackgroundCheck: checked })}
                className="shrink-0"
              />
            </MonitorSettingRow>
            <MonitorSettingRow
              htmlFor="auto-login-ready"
              icon={<LogIn className="h-4 w-4 text-blue-700 dark:text-blue-400" />}
              label={t('monitor.autoLoginWhenReady')}
            >
              <Switch
                id="auto-login-ready"
                checked={config.autoLoginOnPreparation || false}
                onCheckedChange={checked => onUpdateConfig({ autoLoginOnPreparation: checked })}
                className="shrink-0"
              />
            </MonitorSettingRow>
          </CardContent>
        </AnimatedCard>
      </div>

      {/* 卡二：校园网校验 */}
      <div className="card-enter" style={{ '--stagger-i': 2 } as React.CSSProperties}>
        <AnimatedCard noEnterAnimation>
          <CardHeader className="pb-3">
            <div className="flex items-center gap-3">
              <CardIcon>
                <Settings2 className="h-5 w-5 text-primary" />
              </CardIcon>
              <div className="min-w-0">
                <CardTitle>{t('monitor.groupCampusCheck')}</CardTitle>
              </div>
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <MonitorSettingRow
              htmlFor="network-name-check"
              icon={<Wifi className="h-4 w-4 text-violet-700 dark:text-violet-400" />}
              label={t('monitor.campusNetworkVerification')}
              description={t('monitor.campusNetworkVerificationDesc')}
            >
              <div className="flex items-center shrink-0">
                {/* 检测逻辑说明收进问号 Tooltip(与 QualityPanel 指标说明同模式),节约纵向空间 */}
                <TooltipProvider delayDuration={200}>
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <button
                        type="button"
                        aria-label={t('monitor.detectionLogic')}
                        className="w-6 h-6 rounded-full bg-muted/50 flex items-center justify-center shrink-0 hover:bg-muted transition-colors"
                      >
                        <HelpCircle className="h-3.5 w-3.5 text-muted-foreground" />
                      </button>
                    </TooltipTrigger>
                    <TooltipContent side="bottom" align="start" className="max-w-[320px]">
                      <div className="space-y-1 text-[11px]">
                        <p className="font-medium">{t('monitor.detectionLogic')}</p>
                        <p>{t('monitor.detectionLogicStep1')}</p>
                        <p>{t('monitor.detectionLogicStep2')}</p>
                        <p>{t('monitor.detectionLogicStep3')}</p>
                        <p>{t('monitor.detectionLogicAny')}</p>
                      </div>
                    </TooltipContent>
                  </Tooltip>
                </TooltipProvider>
                <Switch
                  id="network-name-check"
                  checked={config.enableNetworkNameCheck || false}
                  onCheckedChange={checked => {
                    onUpdateConfig({ enableNetworkNameCheck: checked })
                    // 开启即请求"附近的设备"权限（API 33+，幂等；已授权/低版本无感返回）：
                    // 免费读数路径；拒绝后仍有 Shizuku/root 通道兜底，无通道才恒「未获取」
                    if (checked) void tauriApiWithRetry.requestWifiSsidPermission().catch(() => {})
                  }}
                  className="shrink-0 ml-2"
                />
              </div>
            </MonitorSettingRow>
            {config.enableNetworkNameCheck && (
              <>
                <div className="space-y-3 ml-[42px]">
                  <div className="space-y-1.5">
                    <Label className="text-xs font-medium text-muted-foreground">{t('monitor.campusNetworkName')}</Label>
                    {/* 固定匹配（2026-09-20）：不再提供手填入口；名单按配置逐项展示，
                        与后端 campus_name_list 同一拆分口径（2026-11-10 与桌面同步去掉 i-wxxy 特判） */}
                    <div className="h-8 flex items-center gap-1.5 px-3 text-sm font-mono bg-muted/50 border border-border/50 rounded-md text-muted-foreground flex-wrap overflow-hidden">
                      {campusNameList(config.requiredNetworkName || 'i-wxxy、iwxxy-2、iwxxy-3').join('、')}
                    </div>
                    <p className="text-[11px] text-muted-foreground">{t('monitor.campusNetworkNameTip')}</p>
                  </div>
                  <div className="space-y-1.5">
                    <Label className="text-xs font-medium text-muted-foreground">{t('monitor.campusGateway')}</Label>
                    {/* 固定匹配（2026-09-20）：不再提供手填入口，展示具体值；后端字段与兜底逻辑保留 */}
                    <div className="h-8 flex items-center px-3 text-sm font-mono bg-muted/50 border border-border/50 rounded-md text-muted-foreground">
                      {config.campusGateway || '10.1.1.1'}
                    </div>
                    <p className="text-[11px] text-muted-foreground">{t('monitor.campusGatewayTip')}</p>
                  </div>
                </div>
                {/* 检测时间段:安卓后端 run_check_once 同样消费 campusCheckStart/EndMinutes,两平台均显示 */}
                {/* 右侧控件（两个 time input 或摘要+星期按钮）合计 300px 以上不可压缩，行宽不够时
                    会把左侧标题挤成竖排。这里用 flex-wrap 按「实际可用宽度」换行：
                    不能用 sm: 断点——它看的是视口宽度，手机视口足够宽而卡片列只有 ~370px 时判断是错的 */}
                <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1.5">
                  <div className="flex shrink-0 items-center gap-2.5 min-w-0">
                    <div className="w-7 h-7 rounded-lg bg-sky-500/10 flex items-center justify-center shrink-0">
                      <AlarmClock className="h-3.5 w-3.5 text-sky-700 dark:text-sky-400" />
                    </div>
                    <div className="min-w-0">
                      <Label htmlFor="campus-check-start-time" className="text-sm font-medium cursor-pointer">{t('monitor.campusCheckTimeRange')}</Label>
                    </div>
                  </div>
                  {/* 右侧控件组整体作为一个不可拆的换行单元：窄屏时「时间框 + 星期」一起落到下一行，
                      避免星期按钮被单独挤走、与它控制的时间框分离 */}
                  <div className="flex items-center justify-end gap-1.5">
                  {hasGroups(config.campusCheckWindows) ? (
                    <span
                      className="h-7 inline-flex shrink-0 items-center px-2.5 rounded-lg border border-input bg-card text-xs font-mono tabular-nums text-foreground/80"
                      title={t('monitor.checkWeekdayTodayHint')}
                    >
                      {daySummary(new Date().getDay(), config.campusCheckWindows, startMinutes, endMinutes, { allDayOff: t('monitor.checkWeekdayAllDayOff') })}
                    </span>
                  ) : (
                    <div className="flex items-center gap-1.5 shrink-0">
                      <Input
                        id="campus-check-start-time"
                        type="time"
                        value={(() => {
                          const m = config.campusCheckStartMinutes ?? 460
                          return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`
                        })()}
                        onChange={e => {
                          const [h, min] = e.target.value.split(':').map(Number)
                          if (!isNaN(h) && !isNaN(min)) {
                            onUpdateConfig({ campusCheckStartMinutes: Math.min(1439, Math.max(0, h * 60 + min)) })
                          }
                        }}
                        className="w-[104px] h-7 text-xs font-mono tabular-nums"
                      />
                      <span className="text-xs text-muted-foreground">–</span>
                      <Input
                        type="time"
                        aria-label={t('monitor.campusCheckWindowEnd')}
                        value={(() => {
                          // 兜底值与后端 Settings::default / DEFAULT_CONFIG 对齐(1380=23:00),避免字段缺失时 UI 显示 00:00 而后端按 23:00 判定
                          const m = config.campusCheckEndMinutes ?? 1380
                          return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`
                        })()}
                        onChange={e => {
                          const [h, min] = e.target.value.split(':').map(Number)
                          if (!isNaN(h) && !isNaN(min)) {
                            onUpdateConfig({ campusCheckEndMinutes: Math.min(1439, Math.max(0, h * 60 + min)) })
                          }
                        }}
                        className="w-[104px] h-7 text-xs font-mono tabular-nums"
                      />
                    </div>
                  )}
                  {/* 星期入口做成与时间框同族的小胶囊（同高 h-7、同圆角、同描边、同字号）：
                      此前是默认灰底按钮，和两侧白底时间框不在一个体系里，显得孤立突兀。
                      已启用分组时转为强调色，一眼看出这一行有按星期配置。 */}
                  <button
                    type="button"
                    onClick={() => setCheckWindowOpen(true)}
                    title={t('monitor.checkWeekdayTitle')}
                    aria-label={t('monitor.checkWeekdayTitle')}
                    className={cn(
                      'h-7 inline-flex shrink-0 items-center gap-1 rounded-lg border px-2 text-xs transition-colors duration-150',
                      'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2',
                      hasGroups(config.campusCheckWindows)
                        ? 'border-sky-500/40 bg-sky-500/10 text-sky-700 dark:text-sky-400'
                        : 'border-input bg-card text-muted-foreground',
                    )}
                  >
                    <CalendarDays className="h-3.5 w-3.5" />
                    {t('monitor.checkWeekdayButton')}
                  </button>
                  </div>
                </div>
                {/* 定时登录/定时注销(P2-32):安卓 monitor_loop 每拍判定,与桌面同语义 */}
                {/* 窄屏右侧 time input 会把左侧描述挤成竖排,同时间段行:窄屏纵向堆叠 */}
                <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                  <div className="flex items-center gap-2.5 min-w-0">
                    <div className="w-7 h-7 rounded-lg bg-emerald-500/10 flex items-center justify-center shrink-0">
                      <LogIn className="h-3.5 w-3.5 text-emerald-700 dark:text-emerald-400" />
                    </div>
                    <div className="min-w-0">
                      <Label htmlFor="scheduled-login-time" className="text-sm font-medium cursor-pointer">{t('monitor.scheduledLoginTime')}</Label>
                      <p className="text-[11px] text-muted-foreground mt-0.5">{t('monitor.scheduledLoginTimeDesc')}</p>
                    </div>
                  </div>
                  {/* Input 组件对 time 类型自带 relative w-full 包装层,直接作 flex 子项会吃满剩余空间使选择器悬中,外包 shrink-0 容器约束为内容宽 */}
                  <div className="flex shrink-0 items-center gap-2">
                    <Switch
                      aria-label={t('monitor.scheduledLoginEnable')}
                      checked={(config.scheduledLoginMinutes ?? 1440) < 1440}
                      onCheckedChange={checked => {
                        // 关闭 → 哨兵 1440；开启时若仍是哨兵则给默认时刻 08:00
                        if (!checked) { onUpdateConfig({ scheduledLoginMinutes: 1440 }); return }
                        const cur = config.scheduledLoginMinutes ?? 1440
                        onUpdateConfig({ scheduledLoginMinutes: cur >= 1440 ? 480 : cur })
                      }}
                      className="shrink-0"
                    />
                    <Input
                      id="scheduled-login-time"
                      type="time"
                      aria-label={t('monitor.scheduledLoginTime')}
                      disabled={(config.scheduledLoginMinutes ?? 1440) >= 1440}
                      value={(() => {
                        const m = config.scheduledLoginMinutes ?? 1440
                        if (m >= 1440) return ''
                        return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`
                      })()}
                      onChange={e => {
                        const [h, min] = e.target.value.split(':').map(Number)
                        if (!isNaN(h) && !isNaN(min)) {
                          onUpdateConfig({ scheduledLoginMinutes: Math.min(1439, Math.max(0, h * 60 + min)) })
                        }
                      }}
                      className="w-32 h-7 text-sm font-mono"
                    />
                  </div>
                </div>
                <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                  <div className="flex items-center gap-2.5 min-w-0">
                    <div className="w-7 h-7 rounded-lg bg-rose-500/10 flex items-center justify-center shrink-0">
                      <LogOut className="h-3.5 w-3.5 text-rose-700 dark:text-rose-400" />
                    </div>
                    <div className="min-w-0">
                      <Label htmlFor="scheduled-logout-time" className="text-sm font-medium cursor-pointer">{t('monitor.scheduledLogoutTime')}</Label>
                      <p className="text-[11px] text-muted-foreground mt-0.5">{t('monitor.scheduledLogoutTimeDesc')}</p>
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <Switch
                      aria-label={t('monitor.scheduledLogoutEnable')}
                      checked={(config.scheduledLogoutMinutes ?? 1440) < 1440}
                      onCheckedChange={checked => {
                        // 关闭 → 哨兵 1440；开启时若仍是哨兵则给默认时刻 08:00
                        if (!checked) { onUpdateConfig({ scheduledLogoutMinutes: 1440 }); return }
                        const cur = config.scheduledLogoutMinutes ?? 1440
                        onUpdateConfig({ scheduledLogoutMinutes: cur >= 1440 ? 480 : cur })
                      }}
                      className="shrink-0"
                    />
                    <Input
                      id="scheduled-logout-time"
                      type="time"
                      aria-label={t('monitor.scheduledLogoutTime')}
                      disabled={(config.scheduledLogoutMinutes ?? 1440) >= 1440}
                      value={(() => {
                        const m = config.scheduledLogoutMinutes ?? 1440
                        if (m >= 1440) return ''
                        return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`
                      })()}
                      onChange={e => {
                        const [h, min] = e.target.value.split(':').map(Number)
                        if (!isNaN(h) && !isNaN(min)) {
                          onUpdateConfig({ scheduledLogoutMinutes: Math.min(1439, Math.max(0, h * 60 + min)) })
                        }
                      }}
                      className="w-32 h-7 text-sm font-mono"
                    />
                  </div>
                </div>
                <div className="flex items-center gap-2 pt-1">
                  {(() => {
                    if (bgStatus.currentSsid) {
                      return <Badge variant="outline" className="text-[11px]">{t('monitor.currentSsid', { ssid: bgStatus.currentSsid })}</Badge>
                    }
                    return <Badge variant="outline" className="text-[11px] text-muted-foreground">{t('monitor.ssidNotObtained')}</Badge>
                  })()}
                  {bgStatus.onCampusNetwork !== undefined && (
                    <Badge variant={bgStatus.onCampusNetwork ? 'success' : 'destructive'} className="text-[11px]">
                      {bgStatus.onCampusNetwork ? t('monitor.connectedToCampus') : t('monitor.notCampusNetwork')}
                    </Badge>
                  )}
                </div>
              </>
            )}
          </CardContent>
        </AnimatedCard>
      </div>
      <CheckWindowDialog
        open={checkWindowOpen}
        onOpenChange={setCheckWindowOpen}
        groups={config.campusCheckWindows ?? []}
        startMinutes={startMinutes}
        endMinutes={endMinutes}
        onChange={groups => onUpdateConfig({ campusCheckWindows: groups })}
      />
    </div>
  )
})
