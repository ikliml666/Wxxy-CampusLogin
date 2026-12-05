import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import React from 'react'
import { act, cleanup, fireEvent, render } from '@testing-library/react'

// 新建账号档案（create_account）成功路径的编排回归：
// 后端即便回传默认 config 与别的 activeAccount，前端也不得改动当前配置/激活账号，
// 更不得因此触发 save_config 落盘（2026-12 数据丢失缺陷的组件级锁）。
const createAccount = vi.fn()
const listAccounts = vi.fn()
const saveConfig = vi.fn()

vi.mock('@/hooks/tauriApi', () => ({
  tauriApiWithRetry: {
    createAccount: (...args: unknown[]) => createAccount(...args),
    listAccounts: (...args: unknown[]) => listAccounts(...args),
    saveConfig: (...args: unknown[]) => saveConfig(...args),
  },
}))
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
// 只替换弹窗边界：打开时暴露一个提交按钮，回调走真实 handleSaveLoginInfo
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
vi.mock('@/account/SelfOnlineCards', () => ({ OnlineDeviceCardStack: () => null }))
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
  adapters: [],
  accounts: [],
  activeAccount: 'keep-acc',
  onUpdateConfig: () => {},
  onAddAccount: async () => true,
  onDeleteAccount: () => {},
  onSwitchAccount: async () => {},
  onRenameAccount: async () => true,
}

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
})

afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

describe('AccountPanel 新建账号档案', () => {
  it('后端回传默认 config 与其他 activeAccount 时，当前配置/激活账号不变且不落盘', async () => {
    vi.useFakeTimers()
    const { container } = render(<AccountPanel {...props} />)

    const addButton = Array.from(container.querySelectorAll('button'))
      .find(b => b.textContent?.includes('account.addLoginInfo'))
    expect(addButton, '找不到「添加账号」按钮').toBeTruthy()
    fireEvent.click(addButton!)

    const submit = container.querySelector('[data-testid="submit-create"]')
    expect(submit, '登录信息弹窗未打开').toBeTruthy()

    await act(async () => {
      fireEvent.click(submit!)
      await vi.advanceTimersByTimeAsync(700)
    })

    expect(createAccount).toHaveBeenCalledTimes(1)
    expect(useConfigStore.getState().config.user).toBe('keep-user')
    expect(useConfigStore.getState().activeAccount).toBe('keep-acc')
    expect(saveConfig).not.toHaveBeenCalled()
  })
})
