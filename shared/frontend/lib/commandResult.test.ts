import { describe, it, expect } from 'vitest'
import { commandFailure, normalizeCommandFailure, unwrapCommandResult } from './commandResult'

// 静态字段锁：双端 save_config 必须走结构化 {code,message}；unknown IPC 字符串不吞错。
describe('CommandResult 边界拆封', () => {
  it('success:true 通过，success:false/undefined/非对象均抛带 code 的 Error', () => {
    expect(() => unwrapCommandResult({ success: true })).not.toThrow()
    expect(() => unwrapCommandResult({ success: true, data: null })).not.toThrow()
    for (const bad of [{ success: false }, { success: false, code: 'invalid_config', message: 'bad' }, undefined, 42, {}]) {
      let caught: unknown
      try { unwrapCommandResult(bad) } catch (e) { caught = e }
      expect(caught, JSON.stringify(bad)).toBeInstanceOf(Error)
      expect((caught as { code: string }).code).toBeTruthy()
    }
  })

  it('结构化失败保留 code/message，未知字符串归一化为 internal', () => {
    const structured = normalizeCommandFailure({ code: 'config_save_failed', message: '磁盘满' })
    expect(structured.code).toBe('config_save_failed')
    expect(structured.message).toBe('磁盘满')
    const text = normalizeCommandFailure('IPC failed')
    expect(text.code).toBe('internal')
    expect(text.message).toBe('IPC failed')
    expect(commandFailure('invalid_config', 'bad').code).toBe('invalid_config')
  })
})
