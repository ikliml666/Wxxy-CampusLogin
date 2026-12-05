import { describe, it, expect } from 'vitest'
import { DEFAULT_CONFIG } from './constants'
import fixture from '../../../../contracts/fixtures/desktop-default.json'

// 契约锁：DEFAULT_CONFIG 必须与 Rust Config::default 生成的 fixture 逐字段一致，
// 无例外清单。fixture 由 scripts/config-dto.mjs 的字段集与 Rust default 值共同确定。
describe('桌面 DEFAULT_CONFIG 与 Rust 默认 fixture 一致', () => {
  it('逐字段 deepEqual（含版本号与所有布尔/数组默认值）', () => {
    expect(DEFAULT_CONFIG).toEqual(fixture)
  })
})
