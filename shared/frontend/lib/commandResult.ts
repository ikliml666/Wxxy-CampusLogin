/** 结构化命令错误码：稳定 snake_case 机器码，前端据此分支，后端 IPC Err 出站。 */
export type CommandErrorCode = 'invalid_config' | 'config_save_failed' | 'internal' | (string & {})

/** 后端 IPC Err 的结构化形状（serde CommandError）。 */
export interface CommandFailureShape {
  code: CommandErrorCode
  message: string
}

/** 命令成功信封（serde CommandResult）。success:false 是回归场景，统一在边界拒绝。 */
export interface CommandResultShape {
  success: boolean
  message?: string | null
  code?: CommandErrorCode | null
  data?: Record<string, unknown> | null
}

/** 构造带 code 的错误对象，保留 message 供日志/toast 展示。 */
export function commandFailure(code: CommandErrorCode, message: string): Error & CommandFailureShape {
  const e = new Error(message) as Error & CommandFailureShape
  e.code = code
  return e
}

/**
 * IPC 边界归一化：把任意 IPC reject 值转为带 code 的 Error。
 * 结构化 {code,message} → 保留两者；未知字符串/Error → code='internal'，不吞错。
 */
export function normalizeCommandFailure(reason: unknown): Error & CommandFailureShape {
  if (typeof reason === 'object' && reason !== null) {
    const r = reason as { code?: unknown; message?: unknown }
    const message = typeof r.message === 'string' && r.message ? r.message : String(reason)
    const code = typeof r.code === 'string' && r.code ? r.code : 'internal'
    return commandFailure(code, message)
  }
  return commandFailure('internal', typeof reason === 'string' ? reason : String(reason))
}

/**
 * 拆封命令结果：success:true 通过；success:false / 非对象 / undefined 一律抛错，
 * 杜绝 store 把失败信封当成功清 dirty。
 */
export function unwrapCommandResult(result: unknown): void {
  if (typeof result !== 'object' || result === null) {
    throw commandFailure('internal', '命令返回不是结构化结果: ' + String(result))
  }
  const r = result as CommandResultShape
  if (r.success === true) return
  if (r.success === false) {
    const code = typeof r.code === 'string' && r.code ? r.code : 'internal'
    throw commandFailure(code, typeof r.message === 'string' && r.message ? r.message : '命令返回失败')
  }
  throw commandFailure('internal', '命令返回缺少 success 字段: ' + JSON.stringify(result))
}
