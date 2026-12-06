import { StrictMode, createElement } from 'react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useAsyncLock } from './useAsyncLock'

// 双端共享 hook 测试：用 react-dom + act 而非 @testing-library/react（安卓端无该依赖）。
// 本文件由两端 shared-primitives.test.ts 转发执行（jsdom 环境）。

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true

let root: Root | null = null
let host: HTMLElement | null = null

function Probe({ fn, cooldown }: { fn: () => Promise<void>; cooldown?: number }) {
  const [isRunning, execute] = useAsyncLock(fn, cooldown)
  return createElement('button', {
    'data-testid': 'run',
    onClick: () => {
      // 锁命中时 execute 返回 undefined（非 Promise），先判空再吞掉 fn 的 reject
      const p = execute()
      if (p) void p.catch(() => {})
    },
  }, isRunning ? 'running' : 'idle')
}

async function mount(node: ReturnType<typeof createElement>): Promise<void> {
  await act(async () => { root!.render(node) })
}

async function clickRun(): Promise<void> {
  await act(async () => { (host!.querySelector('[data-testid="run"]') as HTMLButtonElement).click() })
}

beforeEach(() => {
  host = document.createElement('div')
  document.body.appendChild(host)
  root = createRoot(host)
})

afterEach(async () => {
  if (root) { await act(async () => { root!.unmount() }); root = null }
  host?.remove()
  host = null
  vi.useRealTimers()
})

describe('useAsyncLock', () => {
  it('初始 isRunning=false', async () => {
    const fn = vi.fn(async () => {})
    await mount(createElement(Probe, { fn }))
    expect(host!.textContent).toBe('idle')
    expect(fn).not.toHaveBeenCalled()
  })

  it('执行中 isRunning=true，cooldown 到期后复位', async () => {
    vi.useFakeTimers()
    let resolveFn: (() => void) | null = null
    const fn = vi.fn(() => new Promise<void>(r => { resolveFn = r }))
    await mount(createElement(Probe, { fn, cooldown: 1500 }))

    await clickRun()
    expect(host!.textContent).toBe('running')

    await act(async () => { resolveFn!() })
    // 函数已返回但仍在 cooldown 内
    expect(host!.textContent).toBe('running')

    await act(async () => { vi.advanceTimersByTime(1500) })
    expect(host!.textContent).toBe('idle')
  })

  it('cooldown 内重复触发被短路，到期后可再次执行', async () => {
    vi.useFakeTimers()
    const fn = vi.fn(async () => {})
    await mount(createElement(Probe, { fn, cooldown: 1500 }))

    await clickRun()
    await act(async () => { vi.advanceTimersByTime(0) })
    await clickRun()
    await clickRun()
    expect(fn).toHaveBeenCalledTimes(1)

    await act(async () => { vi.advanceTimersByTime(1500) })
    await clickRun()
    await act(async () => { vi.advanceTimersByTime(0) })
    expect(fn).toHaveBeenCalledTimes(2)
  })

  it('默认 cooldown 为 1500ms', async () => {
    vi.useFakeTimers()
    const fn = vi.fn(async () => {})
    await mount(createElement(Probe, { fn }))

    await clickRun()
    await act(async () => { vi.advanceTimersByTime(0) })
    await act(async () => { vi.advanceTimersByTime(1499) })
    expect(host!.textContent).toBe('running')
    await act(async () => { vi.advanceTimersByTime(1) })
    expect(host!.textContent).toBe('idle')
  })

  it('fn 抛错时仍按 finally 释放锁', async () => {
    vi.useFakeTimers()
    const fn = vi.fn(async () => { throw new Error('boom') })
    await mount(createElement(Probe, { fn, cooldown: 1500 }))

    await clickRun()
    await act(async () => { vi.advanceTimersByTime(1500) })
    await clickRun()
    await act(async () => { vi.advanceTimersByTime(0) })
    expect(fn).toHaveBeenCalledTimes(2)
  })

  it('StrictMode 下锁仍能释放、可重复触发', async () => {
    vi.useFakeTimers()
    const fn = vi.fn(async () => {})
    await mount(createElement(StrictMode, null, createElement(Probe, { fn, cooldown: 1500 })))

    await clickRun()
    await act(async () => { vi.advanceTimersByTime(0) })
    await act(async () => { vi.advanceTimersByTime(1600) })

    await clickRun()
    await act(async () => { vi.advanceTimersByTime(0) })
    expect(fn).toHaveBeenCalledTimes(2)
  })
})
