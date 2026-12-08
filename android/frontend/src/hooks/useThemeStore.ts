// 主题领域 store：负责主题名称、外观模式（浅色/深色/跟随系统）、自定义主题色、玻璃档位及 DOM 副作用
import { create } from 'zustand'
import type { ThemeName, GlassLevel } from '@/shared'
import { VALID_THEMES, VALID_GLASS_LEVELS } from '@/settings/constants'
import type { Config } from '@/settings'
import { safeStorage } from '@/lib/utils'
import { hexToHsl } from '@/lib/color'

/**
 * 外观模式。`system` 是 HIG 要求的默认答案：应用不该用自己的一套外观开关
 * 覆盖系统选择，系统在浅色/深色之间切换时应用必须跟着变
 * （dark-mode.md：Avoid offering an app-specific appearance setting）。
 * 显式的 light/dark 仍然保留——用户明确选过就尊重用户的明确选择。
 */
export type ThemeMode = 'light' | 'dark' | 'system'

const MODE_STORAGE_KEY = 'campus-theme-mode'
const LIGHT_STORAGE_KEY = 'campus-light-mode'

function readStoredMode(): ThemeMode | null {
  const raw = safeStorage.get(MODE_STORAGE_KEY)
  return raw === 'light' || raw === 'dark' || raw === 'system' ? raw : null
}

/**
 * 系统外观查询。浏览器/WebView2 里一定存在；测试与 SSR 环境可能没有 matchMedia，
 * 此时按深色处理（产品默认观感），而不是让整个 store 模块在导入阶段就抛错。
 */
const systemQuery: MediaQueryList | null =
  typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    ? window.matchMedia('(prefers-color-scheme: light)')
    : null

function systemPrefersLight(): boolean {
  return systemQuery ? systemQuery.matches : false
}

function resolveLight(mode: ThemeMode): boolean {
  if (mode === 'light') return true
  if (mode === 'dark') return false
  return systemPrefersLight()
}

/** 首帧脚本（index.html）读这个键：跟随系统时存 'system'，由脚本自己查媒体查询，
    避免首帧先按某一侧渲染再跳变。 */
function persistMode(mode: ThemeMode, isLightMode: boolean) {
  safeStorage.set(MODE_STORAGE_KEY, mode)
  safeStorage.set(LIGHT_STORAGE_KEY, mode === 'system' ? 'system' : isLightMode ? '1' : '0')
}

/**
 * 旧版本只存过 'campus-light-mode'（'1'/'0'）而没有 'campus-theme-mode'：升级后必须
 * 沿用这份偏好，不能被 cfg.themeMode 的默认值（'dark'）覆盖，否则浅色用户升级即变深色。
 */
function inferModeFromLightStorage(): ThemeMode | null {
  const raw = safeStorage.get(LIGHT_STORAGE_KEY)
  if (raw === 'system') return 'system'
  if (raw === '1') return 'light'
  if (raw === '0') return 'dark'
  return null
}

const initialMode: ThemeMode = readStoredMode() ?? inferModeFromLightStorage() ?? 'dark'

interface ThemeStore {
  themeName: ThemeName
  /** 派生状态：当前实际是否浅色。存量组件只关心这个布尔值。 */
  isLightMode: boolean
  /** 权威状态：用户选的是浅色、深色，还是跟随系统 */
  themeMode: ThemeMode
  customThemeColor: string
  glassLevel: GlassLevel
  setThemeName: (name: ThemeName) => void
  setThemeMode: (mode: ThemeMode) => void
  setGlassLevel: (v: GlassLevel) => void
  initTheme: (cfg: Partial<Config>) => void
  setCustomThemeColor: (color: string) => void
}

export const useThemeStore = create<ThemeStore>((set) => ({
  themeName: 'default',
  themeMode: initialMode,
  isLightMode: resolveLight(initialMode),
  customThemeColor: '#6366f1',
  glassLevel: (() => {
    const gl = safeStorage.get('campus-glass-level') as GlassLevel | null
    // 默认档位取极致：完整玻璃（深模糊 + 提饱和 + 边缘光）是产品想要的观感，
    // 未设置过或存了非法值的用户直接落在 ultra，避免默认看起来「没材质」。
    return gl && VALID_GLASS_LEVELS.includes(gl) ? gl : 'ultra'
  })(),

  setThemeName: (name) => set({ themeName: name }),
  setThemeMode: (mode) => set({ themeMode: mode, isLightMode: resolveLight(mode) }),
  setGlassLevel: (v) => set({ glassLevel: v }),

  initTheme: (cfg) => {
    const savedTheme = safeStorage.get('campus-theme') as ThemeName | null
    if (savedTheme && VALID_THEMES.includes(savedTheme)) set({ themeName: savedTheme })

    // 外观模式：用户显式选过（localStorage）优先，其次是持久化配置，最后默认深色
    const cfgMode: ThemeMode | null =
      cfg.themeMode === 'light' || cfg.themeMode === 'dark' || cfg.themeMode === 'system'
        ? cfg.themeMode
        : null
    const mode: ThemeMode = readStoredMode() ?? inferModeFromLightStorage() ?? cfgMode ?? 'dark'
    const isLight = resolveLight(mode)
    set({ themeMode: mode, isLightMode: isLight })
    // subscribe 只在值变化时落盘；首次把配置里的模式写进存储时值可能没变，
    // 必须显式写一次，否则下次启动的首帧脚本读不到 'system'
    persistMode(mode, isLight)

    if (cfg.customThemeColor) set({ customThemeColor: cfg.customThemeColor })
  },

  setCustomThemeColor: (color) => set({ customThemeColor: color }),
}))

// 系统外观变化：仅在「跟随系统」档下跟随，显式浅/深色不受影响
systemQuery?.addEventListener('change', (e) => {
  if (useThemeStore.getState().themeMode !== 'system') return
  useThemeStore.setState({ isLightMode: e.matches })
})

// 主题副作用：监听 isLightMode/themeName/customThemeColor/glassLevel 变化，切换 DOM class 与 CSS 变量
useThemeStore.subscribe((state, prev) => {
  // 玻璃档位：只切一个 data 属性，三档强度全在 CSS 变量里派生
  if (state.glassLevel !== prev.glassLevel) {
    document.documentElement.setAttribute('data-glass', state.glassLevel)
    safeStorage.set('campus-glass-level', state.glassLevel)
  }
  // 外观模式与派生布尔一起持久化，保证下次启动首帧（index.html 内联脚本）读到同一结论
  if (state.themeMode !== prev.themeMode || state.isLightMode !== prev.isLightMode) {
    persistMode(state.themeMode, state.isLightMode)
  }
  if (state.isLightMode !== prev.isLightMode) {
    document.documentElement.classList.toggle('dark', !state.isLightMode)
    if (state.isLightMode) {
      document.documentElement.setAttribute('data-light', '1')
    } else {
      document.documentElement.removeAttribute('data-light')
    }
  }
  if (state.themeName !== prev.themeName || state.customThemeColor !== prev.customThemeColor || state.isLightMode !== prev.isLightMode) {
    const root = document.documentElement
    const themeClasses = ['theme-vibrant', 'theme-forest', 'theme-midnight', 'theme-ocean', 'theme-cherry', 'theme-custom']
    root.classList.remove(...themeClasses)
    if (state.themeName === 'custom') {
      root.classList.add('theme-custom')
      const hex = state.customThemeColor || '#6366f1'
      const hsl = hexToHsl(hex)
      // 历史缺陷：cssText += 累积声明，多次切换主题后 inline style 无界增长。
      // 改用 setProperty 覆盖同名变量。
      root.style.setProperty('--primary', `${hsl.h} ${hsl.s}% ${hsl.l}%`)
      root.style.setProperty('--ring', `${hsl.h} ${hsl.s}% ${hsl.l}%`)
      root.style.setProperty('--accent', `${hsl.h} ${Math.min(hsl.s, 33)}% ${state.isLightMode ? 94 : 17}%`)
      root.style.setProperty('--accent-foreground', `${hsl.h} ${hsl.s}% ${state.isLightMode ? 20 : 85}%`)
    } else {
      root.style.removeProperty('--primary')
      root.style.removeProperty('--ring')
      root.style.removeProperty('--accent')
      root.style.removeProperty('--accent-foreground')
      if (state.themeName !== 'default') {
        root.classList.add(`theme-${state.themeName}`)
      }
    }
  }
})
