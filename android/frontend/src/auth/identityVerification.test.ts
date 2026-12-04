import type { Mock } from 'vitest'
import { describe, it, expect, vi, beforeEach } from 'vitest'

// 公共 seam identityVerification.verifyWindowsIdentity 的红→绿测试：
// 只 mock 系统生物识别 / IPC / 人脸弹窗边界，编排逻辑保持真实。
const authenticate = vi.fn()
const checkStatus = vi.fn()
const invoke = vi.fn()
const openFaceDialog = vi.fn()
let allow2dFaceVerify = false
let hasTemplate = false

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }))
vi.mock('@tauri-apps/plugin-biometric', () => ({
  authenticate: (...args: unknown[]) => authenticate(...args),
  checkStatus: (...args: unknown[]) => checkStatus(...args),
}))
vi.mock('@/face/faceService', () => ({ hasTemplate: () => hasTemplate }))
vi.mock('@/hooks/useConfigStore', () => ({
  useConfigStore: Object.assign(
    (selector: (s: unknown) => unknown) => selector({ config: { allow2dFaceVerify } }),
    { getState: () => ({ config: { allow2dFaceVerify } }) },
  ),
}))
vi.mock('@/face/faceVerifyStore', () => ({
  useFaceDialogStore: { getState: () => ({ openFaceDialog }) },
}))

import { verifyWindowsIdentity } from './identityVerification'

const consent = '请验证身份'

beforeEach(() => {
  authenticate.mockReset()
  checkStatus.mockReset()
  invoke.mockReset()
  openFaceDialog.mockReset()
  allow2dFaceVerify = false
  hasTemplate = false
})

describe('verifyWindowsIdentity 安卓身份编排', () => {
  it('生物识别成功 → 上报 success=true/method=biometric', async () => {
    checkStatus.mockResolvedValue({ isAvailable: true })
    authenticate.mockResolvedValue(undefined)
    invoke.mockResolvedValue({ success: true, message: '验证通过' })

    const result = await verifyWindowsIdentity({ consentMessage: consent })

    expect(authenticate).toHaveBeenCalledWith(consent, { allowDeviceCredential: true })
    expect(invoke).toHaveBeenCalledWith('verify_biometric_identity', { success: true, method: 'biometric' })
    expect(result.success).toBe(true)
  })

  it('生物识别失败/取消 → 上报 success=false/method=biometric，不抛异常', async () => {
    checkStatus.mockResolvedValue({ isAvailable: true })
    authenticate.mockRejectedValue({ code: 'userCancel', message: '用户取消' })
    invoke.mockResolvedValue({ success: false, message: '验证未通过' })

    const result = await verifyWindowsIdentity({ consentMessage: consent })

    expect(invoke).toHaveBeenCalledWith('verify_biometric_identity', { success: false, method: 'biometric' })
    expect(result.success).toBe(false)
  })

  it('人脸回退：开关+模板+系统不可用 → 2D 人脸成功上报 face2d', async () => {
    allow2dFaceVerify = true
    hasTemplate = true
    checkStatus.mockResolvedValue({ isAvailable: false })
    openFaceDialog.mockResolvedValue({ ok: true })
    invoke.mockResolvedValue({ success: true, message: '验证通过' })

    const result = await verifyWindowsIdentity({ consentMessage: consent })

    expect(openFaceDialog).toHaveBeenCalledWith('verify')
    expect((authenticate as Mock).mock.calls.length).toBe(0)
    expect(invoke).toHaveBeenCalledWith('verify_biometric_identity', { success: true, method: 'face2d' })
    expect(result.success).toBe(true)
  })

  it('人脸回退：取消/失败 → 上报 success=false/method=face2d，不落回系统链', async () => {
    allow2dFaceVerify = true
    hasTemplate = true
    checkStatus.mockResolvedValue({ isAvailable: false })
    openFaceDialog.mockResolvedValue({ ok: false, reason: 'cancel' })
    invoke.mockResolvedValue({ success: false, message: '验证未通过' })

    const result = await verifyWindowsIdentity({ consentMessage: consent })

    expect(openFaceDialog).toHaveBeenCalledTimes(1)
    expect(invoke).toHaveBeenCalledWith('verify_biometric_identity', { success: false, method: 'face2d' })
    expect(result.success).toBe(false)
  })

  it('人脸回退：status 查询异常 → 落回系统生物识别链', async () => {
    allow2dFaceVerify = true
    hasTemplate = true
    checkStatus.mockRejectedValue(new Error('status 不可用'))
    authenticate.mockResolvedValue(undefined)
    invoke.mockResolvedValue({ success: true })

    await verifyWindowsIdentity({ consentMessage: consent })

    expect(authenticate).toHaveBeenCalledTimes(1)
    expect((openFaceDialog as Mock).mock.calls.length).toBe(0)
    expect(invoke).toHaveBeenCalledWith('verify_biometric_identity', { success: true, method: 'biometric' })
  })

  it('回退条件不成立（未开开关/未录入）时走系统生物识别链', async () => {
    checkStatus.mockResolvedValue({ isAvailable: false })
    authenticate.mockResolvedValue(undefined)
    invoke.mockResolvedValue({ success: true })

    await verifyWindowsIdentity({ consentMessage: consent })

    expect((checkStatus as Mock).mock.calls.length).toBe(0)
    expect((openFaceDialog as Mock).mock.calls.length).toBe(0)
    expect(authenticate).toHaveBeenCalledTimes(1)
  })

  it('系统生物识别可用时不走人脸回退', async () => {
    allow2dFaceVerify = true
    hasTemplate = true
    checkStatus.mockResolvedValue({ isAvailable: true })
    authenticate.mockResolvedValue(undefined)
    invoke.mockResolvedValue({ success: true })

    await verifyWindowsIdentity({ consentMessage: consent })

    expect((openFaceDialog as Mock).mock.calls.length).toBe(0)
    expect(invoke).toHaveBeenCalledWith('verify_biometric_identity', { success: true, method: 'biometric' })
  })

  it('后端上报失败 → 归一化为 success=false 而非抛出', async () => {
    checkStatus.mockResolvedValue({ isAvailable: true })
    authenticate.mockResolvedValue(undefined)
    invoke.mockRejectedValue('backend down')

    const result = await verifyWindowsIdentity({ consentMessage: consent })

    expect(result.success).toBe(false)
    expect(result.message).toBe('backend down')
  })
})