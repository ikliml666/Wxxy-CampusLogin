// @vitest-environment jsdom
import { describe, it, expect, beforeEach } from 'vitest'

/**
 * 外观模式的真实行为验证：跟随系统时必须随系统深浅切换，显式浅/深色必须不受影响
 * （dark-mode.md：应用的外观设置不能盖过系统选择）。
 *
 * matchMedia 在 jsdom 里没有实现，必须在导入 store 之前装上可手动触发的桩——
 * store 在模块求值阶段就读取系统外观并注册监听，晚于导入再桩就拿不到。
 */
const changeListeners: Array<(e: { matches: boolean }) => void> = []
let systemLight = false

;(window as unknown as { matchMedia: unknown }).matchMedia = (query: string) => ({
  matches: systemLight,
  media: query,
  addEventListener: (_event: string, cb: (e: { matches: boolean }) => void) => {
    changeListeners.push(cb)
  },
  removeEventListener: () => {},
})

const { useThemeStore } = await import('./useThemeStore')

function emitSystemChange(light: boolean) {
  systemLight = light
  changeListeners.forEach((cb) => cb({ matches: light }))
}

describe('外观模式', () => {
  beforeEach(() => {
    localStorage.clear()
    useThemeStore.setState({ themeMode: 'dark', isLightMode: false })
  })

  it('跟随系统时随系统外观切换', () => {
    useThemeStore.getState().setThemeMode('system')
    emitSystemChange(true)
    expect(useThemeStore.getState().isLightMode).toBe(true)
    emitSystemChange(false)
    expect(useThemeStore.getState().isLightMode).toBe(false)
  })

  it('显式深色不受系统浅色影响', () => {
    useThemeStore.getState().setThemeMode('dark')
    emitSystemChange(true)
    expect(useThemeStore.getState().isLightMode).toBe(false)
  })

  it("跟随系统时把 'system' 写入首帧脚本读取的键", () => {
    useThemeStore.getState().setThemeMode('system')
    expect(localStorage.getItem('campus-theme-mode')).toBe('system')
    expect(localStorage.getItem('campus-light-mode')).toBe('system')
  })

  it('只存过旧版 campus-light-mode=1 时沿用浅色，不被默认深色配置覆盖', () => {
    localStorage.clear()
    localStorage.setItem('campus-light-mode', '1')
    useThemeStore.setState({ themeMode: 'dark', isLightMode: false })
    useThemeStore.getState().initTheme({ themeMode: 'dark' })
    expect(useThemeStore.getState().themeMode).toBe('light')
    expect(useThemeStore.getState().isLightMode).toBe(true)
  })

  it('显式浅色落成 data-light 且摘掉 dark class', () => {
    useThemeStore.getState().setThemeMode('light')
    expect(localStorage.getItem('campus-theme-mode')).toBe('light')
    expect(localStorage.getItem('campus-light-mode')).toBe('1')
    expect(document.documentElement.getAttribute('data-light')).toBe('1')
    expect(document.documentElement.classList.contains('dark')).toBe(false)
  })
})
