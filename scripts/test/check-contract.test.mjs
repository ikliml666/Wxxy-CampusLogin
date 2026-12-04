import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import fs from 'node:fs'
import os from 'node:os'

const here = path.dirname(fileURLToPath(import.meta.url))
const root = path.resolve(here, '../..')
const cli = path.join(root, 'scripts/check-contract.mjs')
const fixture = (name) => path.join(here, 'fixtures', name)

const run = (args) => spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8', cwd: root })

test('generate_handler! 按括号配对解析，不跨宏贪婪吞入后面的内容', async () => {
  const { extractCommands } = await import('../check-contract.mjs')
  const src = fs.readFileSync(fixture('desktop-startup.rs'), 'utf8')
  const commands = extractCommands(src)
  assert.deepEqual(commands, [
    'do_login', 'do_logout', 'get_config', 'save_config', 'set_log_level',
  ])
  // 宏结束后还有 text 也不能被贪婪吞入
  assert.ok(!commands.some((c) => /cfg|target_os/.test(c)))
})

test('同一文件多个 generate_handler! 宏必须全部遍历', async () => {
  const { extractCommands, extractHandlerEntries } = await import('../check-contract.mjs')
  const src = fs.readFileSync(fixture('two-macros.rs'), 'utf8')
  const entries = extractHandlerEntries(src)
  assert.equal(entries.length, 4, '两个宏共四条注册项，不能只取第一个宏')
  assert.deepEqual(extractCommands(src), ['four', 'one', 'three', 'two'])
})

test('emit_to/emit_to_ui 事件名取第二字符串参数，普通 emit 取第一参数', async () => {
  const { scanCalls } = await import('../check-contract.mjs')
  const src = fs.readFileSync(fixture('emit-to.rs'), 'utf8')
  const result = scanCalls(src, ['emit', 'emit_to', 'emit_to_ui'], 'rust')
  assert.deepEqual(result.literals.sort(), ['event-alpha', 'event-beta', 'event-gamma'])
  assert.ok(!result.literals.includes('main-window'), 'window label 不能被当事件名')
  assert.ok(!result.literals.includes('ui-window'))
})

test("Rust &'static 生命周期不当字符串，注释 phantom emit 不采，真实 emit 与字符字面量仍正确处理", async () => {
  const { scanCalls, stripComments } = await import('../check-contract.mjs')
  const src = fs.readFileSync(fixture('rust-lifetime.rs'), 'utf8')
  const result = scanCalls(src, ['emit'], 'rust')
  assert.deepEqual(result.literals, ['real-event'], '只取真实 emit；phantom 与生命周期不得混入')
  // 生命周期不能进入 squote 状态吞掉后面的代码
  const clean = stripComments(src, 'rust')
  assert.ok(clean.includes('real-event'), '真实事件必须保留')
  assert.ok(!clean.includes('phantom-lifetime'), '注释内容必须剥离')
})

test('Rust 字符串末尾偶数反斜杠不错误吞掉后续真实 emit', async () => {
  const { scanCalls } = await import('../check-contract.mjs')
  const src = String.raw`fn f() { let path = "C:\\"; app.emit("after-backslash", payload); }`
  const result = scanCalls(src, ['emit'], 'rust')
  assert.deepEqual(result.literals, ['after-backslash'])
})

test('未知 listen 与 Object 原型链同名事件都必须失败', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'contract-unknown-listen-'))
  try {
    for (const unknown of ['totally-unknown-event', 'toString']) {
      const fe = path.join(dir, 'unknown-listen.ts')
      fs.writeFileSync(fe, `import { listen } from '@tauri-apps/api/event'
listen('config-changed', () => {})
listen('network-changed', () => {})
listen('${unknown}', () => {})
`)
      const write = run([
        '--write', path.join(dir, 'snapshot.json'),
        '--desktop-rs', fixture('desktop-startup.rs'),
        '--android-rs', fixture('android-lib.rs'),
        '--desktop-emit', fixture('emit-desktop'),
        '--desktop-fe', fe,
        '--android-emit', fixture('emit-android'),
        '--android-fe', fixture('android-tauriApi.ts'),
      ])
      assert.ok(write.status !== 0, unknown + ' 在 --write 阶段即应被 sanity 拒绝')
      assert.match(write.stdout + write.stderr, new RegExp(unknown))
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
})

test('--write 生成的快照排序稳定且可机器再提取', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'contract-write-'))
  const snapshot = path.join(dir, 'snapshot.json')
  try {
    const args = [
      '--write', snapshot,
      '--desktop-rs', fixture('desktop-startup.rs'),
      '--android-rs', fixture('android-lib.rs'),
      '--desktop-emit', fixture('emit-desktop'),
      '--desktop-fe', fixture('desktop-tauriApi.ts'),
      '--android-emit', fixture('emit-android'),
      '--android-fe', fixture('android-tauriApi.ts'),
    ]
    const first = run(args)
    assert.equal(first.status, 0, first.stderr)
    const raw1 = fs.readFileSync(snapshot, 'utf8')
    const second = run(args)
    assert.equal(second.status, 0, second.stderr)
    assert.equal(fs.readFileSync(snapshot, 'utf8'), raw1, '重复生成必须字节一致')
    const data = JSON.parse(raw1)
    assert.deepEqual(data.platforms.desktop.commands, [
      'do_login', 'do_logout', 'get_config', 'save_config', 'set_log_level',
    ])
    // 平台独有名必须原样保留
    assert.ok(data.platforms.desktop.commands.includes('set_log_level'))
    assert.ok(data.platforms.android.commands.includes('get_battery_optimization_info'))
    // 动态站点必须显式报告
    assert.ok(data.platforms.desktop.dynamicSites.length > 0)
    assert.ok(data.platforms.android.dynamicSites.length > 0)
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
})

test('--check 对未修改的快照通过（平台独有名不误判为漂移）', () => {
  const result = run([
    '--check', fixture('valid-snapshot.json'),
    '--desktop-rs', fixture('desktop-startup.rs'),
    '--android-rs', fixture('android-lib.rs'),
    '--desktop-emit', fixture('emit-desktop'),
      '--desktop-fe', fixture('desktop-tauriApi.ts'),
    '--android-emit', fixture('emit-android'),
      '--android-fe', fixture('android-tauriApi.ts'),
  ])
  assert.equal(result.status, 0, result.stdout + result.stderr)
})

test('--check 对 stale 快照 exit ≠ 0 并报告差异字段', () => {
  const result = run([
    '--check', fixture('stale-snapshot.json'),
    '--desktop-rs', fixture('desktop-startup.rs'),
    '--android-rs', fixture('android-lib.rs'),
    '--desktop-emit', fixture('emit-desktop'),
      '--desktop-fe', fixture('desktop-tauriApi.ts'),
    '--android-emit', fixture('emit-android'),
      '--android-fe', fixture('android-tauriApi.ts'),
  ])
  assert.notEqual(result.status, 0)
  assert.match(result.stdout + result.stderr, /commands/)
})

test('--check 对未知 invoke 失败（前端调用不在后端命令集）', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'contract-unknown-'))
  try {
    const fe = path.join(dir, 'unknown.ts')
    fs.writeFileSync(fe, `import { invoke } from '@tauri-apps/api/core'
invoke('not_registered_command')
`)
    const result = run([
      '--check', fixture('valid-snapshot.json'),
      '--desktop-rs', fixture('desktop-startup.rs'),
      '--android-rs', fixture('android-lib.rs'),
      '--desktop-fe', fe,
      '--android-emit', fixture('emit-android'),
      '--android-fe', fixture('android-tauriApi.ts'),
    ])
    assert.notEqual(result.status, 0)
    assert.match(result.stdout + result.stderr, /not_registered_command/)
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
})