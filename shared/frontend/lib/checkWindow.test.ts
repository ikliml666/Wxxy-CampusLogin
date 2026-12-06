import { describe, it, expect } from 'vitest'
import {
  WEEKDAY_KEYS,
  WEEKDAY_ORDER,
  daySummary,
  formatClock,
  groupFor,
  hasGroups,
  nightSwitchMinutes,
} from './checkWindow'
import type { CheckWindowGroup } from '../dto/CheckWindowGroup'

// 检测时段纯函数（与后端 config::check_window / night_switch 同口径）。
// 双端共享：桌面 jsdom、安卓默认 node 都真实执行本文件。

const group = (weekdays: number[], start: number, end: number): CheckWindowGroup => ({ weekdays, start, end })

describe('WEEKDAY_ORDER / WEEKDAY_KEYS', () => {
  it('周一到周日顺序，周日编码为 0（与后端 num_days_from_sunday 同序）', () => {
    expect(WEEKDAY_ORDER).toEqual([1, 2, 3, 4, 5, 6, 0])
  })

  it('i18n 键与星期逐个对应且长度一致', () => {
    expect(WEEKDAY_KEYS).toEqual(['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'])
    expect(WEEKDAY_KEYS).toHaveLength(WEEKDAY_ORDER.length)
  })
})

describe('formatClock', () => {
  it('边界值：0 → 00:00、1439 → 23:59', () => {
    expect(formatClock(0)).toBe('00:00')
    expect(formatClock(1439)).toBe('23:59')
  })

  it('越界值收敛到 [0, 1439]', () => {
    expect(formatClock(-30)).toBe('00:00')
    expect(formatClock(1440)).toBe('23:59')
    expect(formatClock(99999)).toBe('23:59')
  })

  it('小数四舍五入到整分', () => {
    expect(formatClock(59.6)).toBe('01:00')
    expect(formatClock(59.4)).toBe('00:59')
  })

  it('夜间切换时刻格式化', () => {
    expect(formatClock(1380)).toBe('23:00')
    expect(formatClock(1410)).toBe('23:30')
  })
})

describe('groupFor', () => {
  it('命中该星期的第一个组（顺序即优先级）', () => {
    const groups = [group([1, 2], 480, 1380), group([2, 3], 600, 1200)]
    expect(groupFor(2, groups)).toBe(groups[0])
    expect(groupFor(3, groups)).toBe(groups[1])
  })

  it('未被任何组覆盖的星期返回 undefined', () => {
    expect(groupFor(0, [group([1, 2], 480, 1380)])).toBeUndefined()
  })

  it('空数组返回 undefined', () => {
    expect(groupFor(1, [])).toBeUndefined()
  })
})

describe('hasGroups', () => {
  it('undefined / 空数组视为未分组', () => {
    expect(hasGroups(undefined)).toBe(false)
    expect(hasGroups([])).toBe(false)
  })

  it('非空数组视为已分组', () => {
    expect(hasGroups([group([1], 0, 0)])).toBe(true)
  })
})

describe('daySummary', () => {
  it('未分组时回落到单一起止（存量配置）', () => {
    expect(daySummary(3, undefined, 480, 1380, { allDayOff: '不检测' })).toBe('08:00 – 23:00')
    expect(daySummary(0, [], 0, 1439, { allDayOff: '不检测' })).toBe('00:00 – 23:59')
  })

  it('分组命中时展示该组起止', () => {
    expect(daySummary(1, [group([1, 2, 3, 4, 5], 480, 1380)], 0, 0, { allDayOff: '不检测' }))
      .toBe('08:00 – 23:00')
  })

  it('分组非空但该星期未被覆盖 → 整天不检测文案', () => {
    expect(daySummary(6, [group([1, 2, 3, 4, 5], 480, 1380)], 480, 1380, { allDayOff: '不检测' }))
      .toBe('不检测')
  })

  it('组内 start=0 仅原样展示（门控禁用语义在后端，前端不特判）', () => {
    expect(daySummary(1, [group([1], 0, 0)], 480, 1380, { allDayOff: '不检测' }))
      .toBe('00:00 – 00:00')
  })
})

describe('nightSwitchMinutes', () => {
  it('周日~周四 23:00（1380）', () => {
    for (const d of [0, 1, 2, 3, 4]) expect(nightSwitchMinutes(d)).toBe(1380)
  })

  it('周五、周六 23:30（1410）', () => {
    expect(nightSwitchMinutes(5)).toBe(1410)
    expect(nightSwitchMinutes(6)).toBe(1410)
  })

  it('星期编码越界时按非周五六处理（当前实现口径）', () => {
    expect(nightSwitchMinutes(7)).toBe(1380)
    expect(nightSwitchMinutes(-1)).toBe(1380)
  })
})
