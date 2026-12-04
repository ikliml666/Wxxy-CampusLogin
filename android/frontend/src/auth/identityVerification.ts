/**
 * 安卓身份验证门（系统生物识别 + 2D 人脸回退编排）。
 *
 * 从 hooks/tauriApi.ts 迁出：tauriApi 是不依赖应用 store 的低层 IPC adapter，
 * 本模块显式依赖 identity 所需的 store / 插件边界。调用方直接依赖本模块，
 * 避免 tauriApi → faceVerifyStore → useConfigStore → tauriApi 的 eager cycle。
 *
 * 安全语义与迁移前逐字一致：无论哪条链路，都把真实结果上报后端
 * verify_biometric_identity ({success, method})；success!=true 时后端不解锁验证门。
 * 取消/失败归一化为 {success:false,...} 返回，不当 IPC 故障抛出。
 */

import { invoke } from '@tauri-apps/api/core'
import { authenticate as biometricAuthenticate, checkStatus as biometricCheckStatus } from '@tauri-apps/plugin-biometric'
import { useConfigStore } from '@/hooks/useConfigStore'
import { useFaceDialogStore } from '@/face/faceVerifyStore'
import { hasTemplate } from '@/face/faceService'
import type { CommandResult } from './types'

/** 验证门是否应走 2D 人脸回退：开关开启且已录入人脸模板 */
function shouldUseFaceFallback(): boolean {
  return useConfigStore.getState().config.allow2dFaceVerify === true && hasTemplate()
}

/** 把真实验证结果上报后端验证门；后端异常归一化为失败返回，不抛出 */
async function report(success: boolean, method: 'biometric' | 'face2d'): Promise<CommandResult> {
  try {
    return await invoke<CommandResult>('verify_biometric_identity', { success, method })
  } catch (err) {
    return { success: false, message: typeof err === 'string' ? err : '验证未通过' }
  }
}

/**
 * 安卓身份编排入口（公共测试 seam）。
 * 2D 人脸回退：开关开启且已录入人脸、且系统生物识别不可用（国产平板 2D 人脸为
 * Class 1，BiometricPrompt 不可达）时走应用内人脸验证（动作挑战 + 本地比对）。
 * status 查询异常不阻断——回退到系统链路。
 */
export async function verifyWindowsIdentity(params: { consentMessage: string }): Promise<CommandResult> {
  if (shouldUseFaceFallback()) {
    try {
      const status = await biometricCheckStatus()
      if (!status.isAvailable) {
        const r = await useFaceDialogStore.getState().openFaceDialog('verify')
        // 比对失败/异常/用户取消一律上报 success=false（取消/失败不再区分错误码）
        return await report(r.ok, 'face2d')
      }
    } catch {
      // status 查询等基础设施异常：人脸链未得出真实结果，落回系统验证链路
    }
  }
  // 系统 BiometricPrompt（支持锁屏凭据兜底）→ 后端记 TTL 时间戳。
  // 弹框取消/验证失败也是真实结果，上报 success=false 而非把异常抛成 IPC 故障。
  try {
    await biometricAuthenticate(params.consentMessage, { allowDeviceCredential: true })
  } catch {
    return await report(false, 'biometric')
  }
  return await report(true, 'biometric')
}
