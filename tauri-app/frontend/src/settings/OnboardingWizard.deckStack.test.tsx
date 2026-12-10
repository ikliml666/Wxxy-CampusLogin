import { describe, it, expect, vi } from 'vitest'
import { render, cleanup } from '@testing-library/react'

// 卡堆几何用例：卡等大、等步长上移，层数随 STEP_COUNT 自适应。
// 旧实现把 4 档位姿写死（scale 递减），5 步时第 4/5 张卡取到同一档而完全重合——
// 这里用 transform 的 y 值与 data-depth 分布把它钉住，改回硬编码就会失败。
class FakeResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}
;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = FakeResizeObserver

vi.mock('@/hooks/tauriApi', () => ({
  tauriApiWithRetry: {
    getBindStatus: vi.fn(async () => ({ success: true, message: null, data: null })),
    verifyWindowsIdentity: vi.fn(),
    bindOperator: vi.fn(),
    revealOperatorCredential: vi.fn(),
  },
}))
vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}))
vi.mock('@/hooks/useLogToastStore', () => ({
  useLogToastStore: (selector: (s: { addToast: () => void }) => unknown) => selector({ addToast: () => {} }),
}))
const storeState = {
  config: { user: '', password: '', operator: '', adapter1: '', selfHelloEnabled: false },
  language: 'zh',
  setLanguage: () => {},
}
vi.mock('@/hooks/useConfigStore', () => ({
  useConfigStore: Object.assign(
    (selector: (s: typeof storeState) => unknown) => selector(storeState),
    { getState: () => storeState },
  ),
}))

import { OnboardingWizard } from './OnboardingWizard'

const renderWizard = () =>
  render(
    <OnboardingWizard
      open
      onClose={() => {}}
      adapters={[]}
      onUpdateConfig={() => {}}
      onLogin={async () => true}
      isLoggingIn={false}
    />,
  )

function deckCards(): HTMLElement[] {
  return Array.from(document.querySelectorAll('.onboarding-deck-card')) as HTMLElement[]
}

function translateY(card: HTMLElement): number {
  const match = card.style.transform.match(/calc\(-50% \+ (-?\d+(?:\.\d+)?)px\)/)
  if (!match) throw new Error(`无法解析层的 y 位移: ${card.style.transform}`)
  return Number(match[1])
}

describe('向导卡堆几何', () => {
  it('每张卡各占一层：y 互不相同且等距', () => {
    renderWizard()
    const cards = deckCards()
    // 桌面向导 5 步（含选择网卡步）
    expect(cards).toHaveLength(5)

    const ys = cards.map(translateY).sort((a, b) => a - b)
    expect(new Set(ys).size).toBe(cards.length)
    // 等步长 10px：-20,-10,0,10,20
    expect(ys).toEqual([-20, -10, 0, 10, 20])
    cleanup()
  })

  it('层号与 DOM 位置一一对应且容器按层数留高', () => {
    renderWizard()
    const cards = deckCards()
    const depths = cards.map((c) => c.getAttribute('data-depth'))
    expect(new Set(depths).size).toBe(cards.length)
    // 首帧尚未测出卡高，容器用 fallback：卡高 + (N-1)×10 + 64
    const parent = cards[0].parentElement as HTMLElement
    expect(parent.style.height).toContain('40px')
    cleanup()
  })
})
