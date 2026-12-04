// @vitest-environment jsdom
// 手机外壳「页签 → 面板」真实渲染回归：从顶栏质量胶囊点入，到主内容区出现
// 质量明细，整条链路用真实 App + 真实 registry 渲染；只 mock 系统/IPC 边界。
// 另外锁定 registry 完整性（底栏可见性 / 渲染白名单 / 恢复白名单同源）。
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import '@/i18n'
import i18next from 'i18next'
import React from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { act } from 'react'
import { MOBILE_TABS, BOTTOM_NAV_TABS, MOBILE_TAB_IDS, isMobileTab, type MobileTab } from '@/shared/mobileTabRegistry'

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true
window.matchMedia = ((query: string) => ({
  matches: false, media: query, onchange: null,
  addEventListener: () => {}, removeEventListener: () => {},
  addListener: () => {}, removeListener: () => {}, dispatchEvent: () => true,
})) as typeof window.matchMedia
class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}
(globalThis as Record<string, unknown>).ResizeObserver = ResizeObserverStub

const invoke = vi.fn(async (cmd: string) => {
  if (cmd === 'get_init_data') return {
    config: { enableNetworkQuality: true, defaultPanel: 'dashboard', configSchemaVersion: 7 },
    accounts: [], activeAccount: '', backgroundStatus: null,
  }
  if (cmd === 'get_config') return { enableNetworkQuality: true }
  return null
})
const listen = vi.fn(async (_event: string, _handler: unknown) => () => {})
vi.mock('@tauri-apps/api/core', () => ({ invoke: (cmd: string) => invoke(cmd) }))
vi.mock('@tauri-apps/api/event', () => ({ listen: (event: string, handler: unknown) => listen(event, handler) }))
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ onCloseRequested: async () => () => {}, close: async () => {} }),
}))
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: async () => {} }))
vi.mock('@tauri-apps/plugin-biometric', () => ({
  authenticate: async () => {}, checkStatus: async () => ({ isAvailable: false }),
}))
vi.mock('@/face/faceService', () => ({ hasTemplate: () => false }))
// render_heartbeat 是桌面专属命令（tauriApi.ts 对安卓显式 reject），useHeartbeat 挂载时
// 仍会调用它并在 DEV 下打印错误。这是与本测试无关的既存安卓端噪声：在公开 tauriApi
// 适配器边界给该能力一个成功 stub，其余 API 全部保留真实实现（含 getInitData → invoke）。
vi.mock('@/hooks/tauriApi', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/hooks/tauriApi')>()
  return {
    ...actual,
    tauriApiWithRetry: {
      ...actual.tauriApiWithRetry,
      renderHeartbeat: () => Promise.resolve({ online: true, checking: false }),
    },
  }
})

function visiblePanels(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('main div')).filter(
    (d) => !(d as HTMLElement).hidden && (d as HTMLElement).style.contain === 'layout style',
  ) as HTMLElement[]
}

async function flush(): Promise<void> {
  // useDeferredValue 追上 tab 需要若干微任务轮次
  for (let i = 0; i < 12; i++) await act(async () => { await Promise.resolve() })
}

let root: Root | null = null
let host: HTMLElement | null = null

beforeEach(async () => {
  localStorage.clear()
  localStorage.setItem('campus-onboarding-done', '1')
  localStorage.setItem('campus-notification-prompt', '1')
  localStorage.setItem('app-language', 'zh')
  await i18next.changeLanguage('zh')
  if (root) { await act(async () => { root!.unmount() }); root = null }
  host = document.createElement('div')
  document.body.appendChild(host)
})

afterEach(async () => {
  if (root) await act(async () => { root!.unmount() })
  root = null
  host?.remove()
  host = null
  window.innerWidth = 1024
  window.innerHeight = 768
})

async function renderApp(startTab: MobileTab): Promise<HTMLElement> {
  window.innerWidth = 360
  window.innerHeight = 800
  localStorage.setItem('campus-mobile-tab', startTab)
  const { default: App } = await import('@/App')
  root = createRoot(host!)
  await act(async () => { root!.render(React.createElement(App)) })
  await flush()
  return host!
}

describe('手机页签 registry 完整性', () => {
  it('每个允许的 tab 恰好注册一次，且底栏可见性语义正确', () => {
    const ids = MOBILE_TABS.map((t) => t.id)
    expect(new Set(ids).size).toBe(ids.length)
    expect(ids).toEqual(MOBILE_TAB_IDS)
    expect(new Set(BOTTOM_NAV_TABS.map((t) => t.id)).size).toBe(BOTTOM_NAV_TABS.length)
    expect(BOTTOM_NAV_TABS.map((t) => t.id)).not.toContain('quality')
    expect(MOBILE_TAB_IDS).toContain('quality')
    // quality 在表里存在且带图标：顶栏胶囊的入口语义不能从注册表中消失
    const quality = MOBILE_TABS.find((t) => t.id === 'quality')!
    expect(quality.labelKey).toBe('nav.quality')
    expect(quality.Icon).toBeTruthy()
  })

  it('恢复白名单接受所有注册 tab，拒绝未知值/空值/非字符串', () => {
    for (const id of MOBILE_TAB_IDS) expect(isMobileTab(id)).toBe(true)
    for (const bad of ['speedtest', 'settings', 'log', '', null, undefined, 123, {}]) {
      expect(isMobileTab(bad)).toBe(false)
    }
  })
})

describe('手机外壳面板真实渲染', () => {
  it('顶栏质量胶囊点击进入后主内容区显示质量明细面板', async () => {
    const el = await renderApp('dashboard')
    const panelBefore = visiblePanels(el)
    expect(panelBefore).toHaveLength(1)
    expect(panelBefore[0].textContent).not.toContain(i18next.t('quality.testDetails'))
    const capsule = Array.from(el.querySelectorAll('button')).find(
      (b) => b.getAttribute('aria-label') === i18next.t('quality.latencyDetails'),
    )
    expect(capsule).toBeTruthy()
    await act(async () => { capsule!.dispatchEvent(new MouseEvent('click', { bubbles: true })) })
    await flush()
    const panel = visiblePanels(el)
    expect(panel).toHaveLength(1)
    expect(panel[0].textContent).toContain(i18next.t('quality.networkQuality'))
    expect(panel[0].textContent).toContain(i18next.t('quality.testDetails'))
    // 顶栏胶囊点击 → tab 已切到 quality 并写入持久化（恢复白名单覆盖该值）
    expect(localStorage.getItem('campus-mobile-tab')).toBe('quality')
    expect(isMobileTab(localStorage.getItem('campus-mobile-tab'))).toBe(true)
  })

  it('底栏每个常驻 tab 点击后都渲染出非空面板（渲染出口无遗漏）', async () => {
    const el = await renderApp('dashboard')
    for (const def of BOTTOM_NAV_TABS) {
      const btn = Array.from(el.querySelectorAll('nav button')).find(
        (b) => b.querySelector('span')?.textContent === i18next.t(def.labelKey),
      )
      expect(btn, '底栏缺少 tab: ' + def.id).toBeTruthy()
      await act(async () => { btn!.dispatchEvent(new MouseEvent('click', { bubbles: true })) })
      await flush()
      const panel = visiblePanels(el)
      expect(panel, 'tab 渲染出口缺失: ' + def.id).toHaveLength(1)
      expect(panel[0].textContent!.length, 'tab 渲染空白: ' + def.id).toBeGreaterThan(0)
    }
  })

  it('非法保存的 tab 被恢复逻辑拒绝，回落 dashboard', async () => {
    const el = await renderApp('speedtest' as MobileTab)
    expect(visiblePanels(el)).toHaveLength(1)
    expect(visiblePanels(el)[0].textContent).toContain(i18next.t('mobile.networkStatus'))
  })
})
