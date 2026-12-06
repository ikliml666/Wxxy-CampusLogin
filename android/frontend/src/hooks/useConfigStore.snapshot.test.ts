// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest'

// 配置快照语义回归（安卓同构）：与桌面 useConfigStore.snapshot.test.ts 保持同一组用例，
// 防止两端在"快照落地/密码口径"上再次分叉。
const saveConfig = vi.fn()
const setCustomThemeColor = vi.fn()

vi.mock('@/hooks/tauriApi', () => ({
  tauriApiWithRetry: { saveConfig: (...args: unknown[]) => saveConfig(...args) },
}))
vi.mock('@/hooks/useLogToastStore', () => ({
  useLogToastStore: { getState: () => ({ addToast: () => {}, addLog: () => {} }) },
}))
vi.mock('@/hooks/useThemeStore', () => ({
  useThemeStore: { getState: () => ({ setCustomThemeColor }) },
}))
vi.mock('i18next', () => ({ default: { t: (k: string) => k } }))

import { DEFAULT_CONFIG } from '@/settings/constants'
import { PASSWORD_MASK } from '@/shared/ui-constants'

type StoreModule = typeof import('./useConfigStore')

/** dirtyFields 是 store 模块级私有状态：每个用例重新加载模块图，避免相互污染。 */
async function freshStore(): Promise<StoreModule['useConfigStore']> {
  vi.resetModules()
  const mod = await import('./useConfigStore')
  return mod.useConfigStore
}

beforeEach(() => {
  saveConfig.mockReset()
  saveConfig.mockResolvedValue({ success: true })
  setCustomThemeColor.mockReset()
})

describe('mergeConfigFromBackend：密码「已保存」口径', () => {
  it('后端回传空密码 → passwordSaved=false（清除密码后不得残留 true）', async () => {
    const store = await freshStore()
    store.setState({ passwordSaved: true, config: { ...DEFAULT_CONFIG, password: PASSWORD_MASK } })

    store.getState().mergeConfigFromBackend({ password: '' })

    expect(store.getState().config.password).toBe('')
    expect(store.getState().passwordSaved).toBe(false)
  })

  it('后端回传 MASK → passwordSaved=true', async () => {
    const store = await freshStore()
    store.setState({ passwordSaved: false, config: { ...DEFAULT_CONFIG, password: '' } })

    store.getState().mergeConfigFromBackend({ password: PASSWORD_MASK })

    expect(store.getState().passwordSaved).toBe(true)
  })

  it('本地 dirty 的密码被跳过时不改密码口径（未确认的本地输入优先）', async () => {
    const store = await freshStore()
    store.setState({ passwordSaved: true, config: { ...DEFAULT_CONFIG, password: '' } })
    store.getState().updateConfigLocal({ password: 'typed' })

    store.getState().mergeConfigFromBackend({ password: '' })

    expect(store.getState().config.password).toBe('typed')
    expect(store.getState().passwordSaved).toBe(true)
  })
})

describe('applyBackendSnapshot：整份落地但不落盘', () => {
  it('快照落地后 600ms 内不调度 save_config', async () => {
    vi.useFakeTimers()
    try {
      const store = await freshStore()
      store.getState().applyBackendSnapshot({ ...DEFAULT_CONFIG, user: 'B', password: '' })

      await vi.advanceTimersByTimeAsync(700)

      expect(saveConfig).not.toHaveBeenCalled()
      expect(store.getState().config.user).toBe('B')
      expect(store.getState().passwordSaved).toBe(false)
    } finally {
      vi.useRealTimers()
    }
  })

  it('清掉本地 dirty：后续 config-changed 能覆盖本地旧编辑', async () => {
    const store = await freshStore()
    store.getState().updateConfigLocal({ user: 'x' })

    store.getState().applyBackendSnapshot({ user: 'y' })
    store.getState().mergeConfigFromBackend({ user: 'z' })

    expect(store.getState().config.user).toBe('z')
  })

  it('password 三态：MASK→true、空→false、无该字段→保持', async () => {
    const store = await freshStore()
    store.setState({ passwordSaved: false })

    store.getState().applyBackendSnapshot({ password: PASSWORD_MASK })
    expect(store.getState().passwordSaved).toBe(true)

    store.getState().applyBackendSnapshot({ password: '' })
    expect(store.getState().passwordSaved).toBe(false)

    store.setState({ passwordSaved: true })
    store.getState().applyBackendSnapshot({ user: 'x' })
    expect(store.getState().passwordSaved).toBe(true)
  })

  it('保留 customThemeColor 现有副作用', async () => {
    const store = await freshStore()
    store.getState().applyBackendSnapshot({ customThemeColor: '#112233' })

    expect(setCustomThemeColor).toHaveBeenCalledWith('#112233')
  })
})

describe('saveConfigDirect：结构化失败不得当成功（假成功回归）', () => {
  it('success:false 时 reject，dirty 字段不被清（后端快照仍被跳过），passwordSaved 不置 true', async () => {
    const store = await freshStore()
    saveConfig.mockResolvedValueOnce({ success: false, code: 'invalid_config', message: 'bad' })
    store.setState({ passwordSaved: false, config: { ...DEFAULT_CONFIG, password: '' } })
    store.getState().updateConfigLocal({ user: 'local-user', password: 'typed-secret' })

    await expect(store.getState().saveConfigDirect({ user: 'local-user', password: 'typed-secret' })).rejects.toMatchObject({
      code: 'invalid_config', message: 'bad',
    })

    // 失败后字段仍 dirty：后端回传应被跳过（不清 dirty）
    store.getState().mergeConfigFromBackend({ user: 'backend-user', password: '' })
    expect(store.getState().config.user).toBe('local-user')
    expect(store.getState().passwordSaved).toBe(false)
  })

  it('success:true 才清 dirty：后端快照随后可覆盖', async () => {
    const store = await freshStore()
    saveConfig.mockResolvedValueOnce({ success: true })
    store.getState().updateConfigLocal({ user: 'local-user' })

    await store.getState().saveConfigDirect({ user: 'local-user' })

    store.getState().mergeConfigFromBackend({ user: 'backend-user' })
    expect(store.getState().config.user).toBe('backend-user')
  })
})
