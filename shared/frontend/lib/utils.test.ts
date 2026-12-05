import { describe, it, expect } from 'vitest'
import { cn, extractErrorMessage } from './utils'
import { campusNameList } from './campus'

// 双端共享原语测试：桌面 src/lib/utils.test.ts 迁入（原断言一条未改），
// 另加校园网名称名单解析用例。两端 Vitest 都会真实执行本文件。

describe('cn', () => {
  it('merges class names and dedupes conflicting tailwind classes', () => {
    expect(cn('px-2', 'px-4')).toBe('px-4')
  })

  it('preserves non-conflicting classes while deduping conflicts', () => {
    expect(cn('px-2 py-1', 'px-4')).toBe('py-1 px-4')
  })

  it('filters out falsy values', () => {
    expect(cn('foo', false, null, undefined, '', 'bar')).toBe('foo bar')
  })

  it('returns empty string when given no arguments', () => {
    expect(cn()).toBe('')
  })
})

describe('extractErrorMessage', () => {
  it('returns the string as-is when given a string', () => {
    expect(extractErrorMessage('network error')).toBe('network error')
  })

  it('extracts message from an Error instance', () => {
    expect(extractErrorMessage(new Error('boom'))).toBe('boom')
  })

  it('stringifies plain objects', () => {
    expect(extractErrorMessage({ code: 500 })).toBe('[object Object]')
  })

  it('stringifies numbers', () => {
    expect(extractErrorMessage(42)).toBe('42')
  })
})

describe('campusNameList', () => {
  it('按顿号/中英文逗号/分号/空白切分并去空项', () => {
    expect(campusNameList('i-wxxy、iwxxy-2，iwxxy-3,extra;last whitespace')).toEqual([
      'i-wxxy', 'iwxxy-2', 'iwxxy-3', 'extra', 'last', 'whitespace',
    ])
  })

  it('去掉首尾空白与连续分隔符产生的空项', () => {
    expect(campusNameList('  a 、、 b；；c  ')).toEqual(['a', 'b', 'c'])
  })

  it('全空输入返回空数组', () => {
    expect(campusNameList('')).toEqual([])
    expect(campusNameList('  、，; 	')).toEqual([])
  })
})
