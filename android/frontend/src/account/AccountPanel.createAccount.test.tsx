// @vitest-environment jsdom
// 新建账号档案（create_account）成功路径的安卓同构回归：
// 后端即便回传默认 config 与别的 activeAccount，前端也不得改动当前配置/激活账号、
// 不得触发 save_config。安卓端当前实现已正确（只 refreshAccounts），本测试防回退。
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import React from 'react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true

const createAccount = vi.fn()
const listAccounts = vi.fn()
const saveConfig = vi.fn()

vi.mock('@/hooks/tauriApi', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/hooks/tauriApi')>()
  return {
    ...actual,
    tauriApiWithRetry: {
      ...actual.tauriApiWithRetry,
      createAccount: (...args: unknown[]) => createAccount(...args),
      listAccounts: (...args: unknown[]) => listAccounts(...args),
      saveConfig: (...args: unknown[]) => saveConfig(...args),
    },
  }
})
vi.mock('react-i18next', () => ({ useTranslation: () => ({ t: (k: string) => k }) }))
vi.mock('@/hooks/useLogToastStore', () => ({
  useLogToastStore: Object.assign(
    (selector: (s: { addToast: () => void }) => unknown) => selector({ addToast: () => {} }),
    { getState: () => ({ addToast: () => {}, addLog: () => {} }) },
  ),
}))
vi.mock('@/hooks/useThemeStore', () => ({
  useThemeStore: { getState: () => ({ setCustomThemeColor: () => {} }) },
}))
vi.mock('i18next', () => ({ default: { t: (k: string) => k } }))
vi.mock('@/components/ui/animated-card', () => ({
  AnimatedCard: ({ children }: { children?: React.ReactNode }) => <div>{children}</div>,
}))
vi.mock('@/account/LoginInfoDialog', () => ({
  LoginInfoDialog: ({ open, onSave }: { open: boolean; onSave: (v: unknown) => Promise<boolean> }) =>
    open
      ? React.createElement('button', {
          'data-testid': 'submit-create',
          type: 'button',
          onClick: () => { void onSave({ accountName: 'acc-x', user: '2438', password: 'p', operator: '' }) },
        }, 'submit')
      : null,
}))
vi.mock('@/account/SelfOnlineStack', () => ({ OnlineDeviceStack: () => null }))
vi.mock('@/account/BindOperatorDialog', () => ({ BindOperatorDialog: () => null }))
vi.mock('@/account/ChangePasswordDialog', () => ({ ChangePasswordDialog: () => null }))
vi.mock('@/account/useOperatorBind', () => ({
  useOperatorBind: () => ({ chpwdOpen: false, setChpwdOpen: () => {}, handleChangePassword: () => {} }),
}))
vi.mock('@/shared/MascotFigure', () => ({ MascotFigure: () => null }))

import { useConfigStore } from '@/hooks/useConfigStore'
import { DEFAULT_CONFIG } from '@/settings/constants'
import { AccountPanel } from './AccountPanel'

const props = {
  accounts: [],
  activeAccount: 'keep-acc',
  onUpdateConfig: () => {},
  onAddAccount: async () => true,
  onDeleteAccount: () => {},
  onSwitchAccount: async () => {},
  onRenameAccount: async () => true,
}

let root: Root | null = null
let host: HTMLElement | null = null

beforeEach(() => {
  createAccount.mockReset()
  listAccounts.mockReset()
  saveConfig.mockReset()
  createAccount.mockResolvedValue({ success: true, config: DEFAULT_CONFIG, activeAccount: 'acc-x' })
  listAccounts.mockResolvedValue([])
  useConfigStore.setState({
    config: { ...DEFAULT_CONFIG, user: 'keep-user', password: '' },
    activeAccount: 'keep-acc',
    passwordSaved: true,
    accounts: [],
  })
  host = document.createElement('div')
  document.body.appendChild(host)
})

afterEach(async () => {
  if (root) { await act(async () => { root!.unmount() }); root = null }
  host?.remove()
  host = null
  vi.useRealTimers()
})

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) await act(async () => { await Promise.resolve() })
}

describe('AccountPanel 新建账号档案（安卓）', () => {
  it('后端回传默认 config 与其他 activeAccount 时，当前配置/激活账号不变且不落盘', async () => {
    vi.useFakeTimers()
    root = createRoot(host!)
    await act(async () => { root!.render(<AccountPanel {...props} />) })
    await flush()

    const addButton = Array.from(host!.querySelectorAll('button'))
      .find(b => b.textContent?.includes('account.loginInfoCreateTitle'))
    expect(addButton, '找不到「添加登录信息」按钮').toBeTruthy()
    await act(async () => { addButton!.dispatchEvent(new MouseEvent('click', { bubbles: true })) })

    const submit = host!.querySelector('[data-testid="submit-create"]')
    expect(submit, '登录信息弹窗未打开').toBeTruthy()

    await act(async () => {
      submit!.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await vi.advanceTimersByTimeAsync(700)
    })

    expect(createAccount).toHaveBeenCalledTimes(1)
    expect(useConfigStore.getState().config.user).toBe('keep-user')
    expect(useConfigStore.getState().activeAccount).toBe('keep-acc')
    expect(saveConfig).not.toHaveBeenCalled()
  })
})
