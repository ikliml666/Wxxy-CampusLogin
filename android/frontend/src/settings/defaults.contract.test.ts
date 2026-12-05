import { describe, it, expect } from 'vitest'
import { DEFAULT_CONFIG } from './constants'
import fixture from '../../../../contracts/fixtures/android-default.json'

// 契约锁：安卓 DEFAULT_CONFIG 必须与 Rust Settings::default 生成的 fixture 逐字段一致。
describe('安卓 DEFAULT_CONFIG 与 Rust 默认 fixture 一致', () => {
  it('逐字段 deepEqual（含版本号与所有布尔/数组默认值）', () => {
    expect(DEFAULT_CONFIG).toEqual(fixture)
  })
})
