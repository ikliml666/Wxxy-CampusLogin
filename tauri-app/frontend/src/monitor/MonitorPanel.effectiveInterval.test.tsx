import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen } from '@testing-library/react'

// 面板「实际生效间隔」渲染级用例：后端把成功退避/轻量化后的真实节奏放进
// bgStatus.effectiveInterval，面板必须如实显示——只显示设置值正是用户
// 「设 60s 实际 120s」却无从解释的根源。t 为恒等 mock，断言文案即 i18n key。
const bgStatusState: Record<string, unknown> = { isRunning: true, adapterStatuses: [], checkCount: 0 }
const configState: Record<string, unknown> = {
  backgroundCheckInterval: 60000,
  campusCheckStartMinutes: 460,
  campusCheckEndMinutes: 1380,
  adapter1: 'WLAN',
}

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, opts?: Record<string, unknown>) =>
      opts && opts.seconds !== undefined ? `${key}:${opts.seconds}` : key,
  }),
}))
vi.mock('@/hooks/useAuthStore', () => ({
  useAuthStore: (selector: (s: Record<string, unknown>) => unknown) =>
    selector({ bgStatus: bgStatusState }),
}))
vi.mock('@/hooks/useConfigStore', () => ({
  useConfigStore: (selector: (s: Record<string, unknown>) => unknown) => selector({ config: configState }),
}))
vi.mock('@/hooks/useAsyncLock', () => ({
  useAsyncLock: (fn: (...args: unknown[]) => unknown) => [false, fn],
}))
// 卡片入场动画依赖 GSAP + ResizeObserver（jsdom 都没有），本用例只验文案，降级成普通容器
vi.mock('@/components/ui/animated-card', () => ({
  AnimatedCard: ({ children }: { children: React.ReactNode }) => <div>{children}</div>,
}))

import { MonitorPanel } from './MonitorPanel'

const renderPanel = () =>
  render(
    <MonitorPanel
      onUpdateConfig={() => {}}
      onToggleBackgroundCheck={async () => {}}
      onTriggerCheck={async () => {}}
    />,
  )

describe('MonitorPanel 实际生效间隔', () => {
  beforeEach(() => {
    bgStatusState.isRunning = true
    bgStatusState.effectiveInterval = 60000
    bgStatusState.intervalReason = 'base'
    configState.backgroundCheckInterval = 60000
  })

  it('实际间隔与设置一致时不额外显示', () => {
    renderPanel()
    expect(screen.queryByText(/monitor\.effectiveInterval/)).toBeNull()
  })

  it('成功退避后显示真实间隔与原因', () => {
    bgStatusState.effectiveInterval = 120000
    bgStatusState.intervalReason = 'successBackoff'
    renderPanel()
    expect(screen.getByText('monitor.effectiveInterval:120')).toBeTruthy()
    expect(screen.getByText('monitor.intervalReason.successBackoff')).toBeTruthy()
  })

  it('轻量化时显示真实间隔与轻量化原因', () => {
    bgStatusState.effectiveInterval = 300000
    bgStatusState.intervalReason = 'lightweight'
    renderPanel()
    expect(screen.getByText('monitor.effectiveInterval:300')).toBeTruthy()
    expect(screen.getByText('monitor.intervalReason.lightweight')).toBeTruthy()
  })

  it('未运行时即使残留上次间隔也不显示', () => {
    bgStatusState.isRunning = false
    bgStatusState.effectiveInterval = 120000
    renderPanel()
    expect(screen.queryByText(/monitor\.effectiveInterval/)).toBeNull()
  })
})
