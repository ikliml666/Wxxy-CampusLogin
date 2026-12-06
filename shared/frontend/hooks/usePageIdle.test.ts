import { createElement } from 'react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AnimationActiveProvider, useAnimationActive } from './usePageIdle'

// 页面空闲/可见/聚焦组合逻辑：AnimationActiveProvider 顶层只挂一次，
// 消费者读 useAnimationActive() = visible && focused && !idle。
// 用 react-dom + act（安卓端无 @testing-library/react），jsdom 环境。

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true

let root: Root | null = null
let host: HTMLElement | null = null

function Consumer() {
  const active = useAnimationActive()
  return createElement('span', { 'data-testid': 'active' }, active ? 'yes' : 'no')
}

function withProvider() {
  return createElement(AnimationActiveProvider, null, createElement(Consumer))
}

async function mount(node: ReturnType<typeof createElement>): Promise<void> {
  await act(async () => { root!.render(node) })
}

async function advance(ms: number): Promise<void> {
  await act(async () => { vi.advanceTimersByTime(ms) })
}

async function fire(target: EventTarget, type: string): Promise<void> {
  await act(async () => { target.dispatchEvent(new Event(type)) })
}

const active = () => host!.querySelector('[data-testid="active"]')?.textContent
const idleClass = () => document.body.classList.contains('anim-idle')

beforeEach(() => {
  host = document.createElement('div')
  document.body.appendChild(host)
  root = createRoot(host)
  // jsdom 默认 document.hasFocus() = false，会让组合值恒为 false；显式聚焦
  vi.spyOn(document, 'hasFocus').mockReturnValue(true)
  document.body.classList.remove('anim-idle')
})

afterEach(async () => {
  if (root) { await act(async () => { root!.unmount() }); root = null }
  host?.remove()
  host = null
  vi.restoreAllMocks()
  document.body.classList.remove('anim-idle')
  vi.useRealTimers()
})

describe('AnimationActiveProvider / usePageIdle', () => {
  it('初始状态：可见且聚焦且未空闲 → active，无 anim-idle', async () => {
    await mount(withProvider())
    expect(active()).toBe('yes')
    expect(idleClass()).toBe(false)
  })

  it('无 Provider 时 useAnimationActive 取 context 默认值 true', async () => {
    await mount(createElement(Consumer))
    expect(active()).toBe('yes')
  })

  it('阈值边界：1500ms 仍活跃、1999ms 仍活跃、2000ms 判定空闲', async () => {
    vi.useFakeTimers()
    await mount(withProvider())

    await advance(1500)
    expect(active()).toBe('yes')

    await advance(499)
    expect(active()).toBe('yes')
    expect(idleClass()).toBe(false)

    await advance(1)
    expect(active()).toBe('no')
    expect(idleClass()).toBe(true)
  })

  it('空闲后 5 个触发源都立即恢复活跃并清 anim-idle', async () => {
    vi.useFakeTimers()
    await mount(withProvider())
    await advance(2000)
    expect(active()).toBe('no')

    for (const evt of ['mousemove', 'mousedown', 'keydown', 'touchstart', 'scroll']) {
      await advance(2000)
      expect(active(), evt + ' 前应已空闲').toBe('no')
      await fire(document, evt)
      expect(active(), evt + ' 应恢复活跃').toBe('yes')
      expect(idleClass()).toBe(false)
    }
  })

  it('visibilitychange：隐藏即空闲，恢复可见后刷新活跃时间', async () => {
    vi.useFakeTimers()
    let hidden = false
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden })
    await mount(withProvider())

    hidden = true
    await fire(document, 'visibilitychange')
    expect(active()).toBe('no')
    expect(idleClass()).toBe(true)

    // 隐藏期间时间流逝，恢复可见应把 lastActive 刷到现在，而不是沿用旧值
    await advance(5000)
    hidden = false
    await fire(document, 'visibilitychange')
    expect(active()).toBe('yes')
    await advance(1500)
    expect(active()).toBe('yes')
  })

  it('窗口 blur 失活、focus 恢复', async () => {
    vi.useFakeTimers()
    await mount(withProvider())

    await fire(window, 'blur')
    expect(active()).toBe('no')

    await fire(window, 'focus')
    expect(active()).toBe('yes')
  })

  it('卸载时移除 5 个活动事件与 visibilitychange 监听并清 interval', async () => {
    vi.useFakeTimers()
    const removeSpy = vi.spyOn(document, 'removeEventListener')
    const clearSpy = vi.spyOn(globalThis, 'clearInterval')
    await mount(withProvider())

    await act(async () => { root!.unmount() })
    root = null

    const removed = removeSpy.mock.calls.map(c => c[0])
    for (const evt of ['mousemove', 'mousedown', 'keydown', 'touchstart', 'scroll', 'visibilitychange']) {
      expect(removed, evt + ' 未被移除').toContain(evt)
    }
    expect(clearSpy).toHaveBeenCalled()
    // 卸载后推进时间不应再触发 setState（无异常即可）
    await advance(10000)
  })
})
