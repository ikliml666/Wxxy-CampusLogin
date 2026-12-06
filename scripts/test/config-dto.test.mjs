import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import fs from 'node:fs'
import os from 'node:os'

const here = path.dirname(fileURLToPath(import.meta.url))
const root = path.resolve(here, '../..')
const cli = path.join(root, 'scripts/config-dto.mjs')
const fixture = (name) => path.join(here, 'fixtures/config-dto', name)
const run = (args) => spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8', cwd: root })

const common = [
  '--desktop-config', path.join(root, 'tauri-app/src-tauri/src/config/model.rs'),
  '--android-settings', path.join(root, 'android/src-tauri/src/config_state.rs'),
  '--check-window', path.join(root, 'tauri-app/src-tauri/src/config/check_window.rs'),
]

test('rename_all=camelCase 与 doc comment 生成正确', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  const result = parseStruct(fs.readFileSync(fixture('rename-all.rs'), 'utf8'), 'Simple')
  assert.deepEqual(result.fields.map((f) => f.json), ['userName', 'enableFlag'])
  assert.equal(result.fields[0].doc, '用户名文档')
})

test('CRLF 行尾下 doc comment 与 LF 解析一致（Windows checkout 不丢 doc）', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  const lf = fs.readFileSync(fixture('rename-all.rs'), 'utf8')
  const crlf = lf.replace(/\n/g, '\r\n')
  const a = parseStruct(lf, 'Simple')
  const b = parseStruct(crlf, 'Simple')
  assert.deepEqual(b.fields.map((f) => f.json), a.fields.map((f) => f.json))
  assert.equal(b.fields[0].doc, '用户名文档', 'CRLF 下 doc comment 不得丢失')
})

test('CRLF 行尾的生成物不得被 --check 误判为字段漂移', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'config-dto-crlf-'))
  try {
    const out = path.join(dir, 'out')
    fs.mkdirSync(out, { recursive: true })
    const write = run(['--write', out, ...common])
    assert.equal(write.status, 0, write.stderr)
    const file = path.join(out, 'DesktopConfig.ts')
    fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/\n/g, '\r\n'))
    const check = run(['--check', out, ...common])
    assert.equal(check.status, 0, '行尾差异不是字段漂移：' + check.stdout + check.stderr)
  } finally { fs.rmSync(dir, { recursive: true, force: true }) }
})

test('逐字段 rename/alias/default 与嵌套类型生成正确', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  const result = parseStruct(fs.readFileSync(fixture('explicit-rename.rs'), 'utf8'), 'Explicit')
  assert.deepEqual(result.fields.map((f) => f.json), ['selfHelloEnabled', 'maxCount', 'plain', 'windows'])
  assert.equal(result.fields[0].doc, '验证总开关')
  assert.ok(result.fields[0].optional, 'default=true 的字段保留可选元数据')
})

test('Option<T>/skip_serializing_if 生成可选字段（?），Config/Settings 正确映射', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  const parsed = parseStruct(fs.readFileSync(fixture('account-result.rs'), 'utf8'), 'AccountResult')
  const byJson = Object.fromEntries(parsed.fields.map((f) => [f.json, f]))
  assert.deepEqual(parsed.fields.map((f) => f.json), ['success', 'message', 'activeAccount', 'displayName', 'config', 'settings'])
  assert.equal(byJson.success.optional, false, '非 Option 必填')
  for (const name of ['message', 'activeAccount', 'displayName', 'config', 'settings']) {
    assert.equal(byJson[name].isOption, true, name + ' 必须是 Option（TS 输出 ?）')
  }
  assert.equal(byJson.config.ts, 'Config')
  assert.equal(byJson.settings.ts, 'Config')
  const { renderDto } = await import('../config-dto.mjs')
  const out = renderDto('AccountResult', 'fixture', parsed)
  assert.match(out, /message\?: string/)
  assert.match(out, /config\?: Config/)
  assert.match(out, /settings\?: Config/)
})

test('未知 Option<f64> 硬失败', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  assert.throws(() => parseStruct(fs.readFileSync(fixture('unknown-option.rs'), 'utf8'), 'BadOption'), /f64/)
})

test('skip_serializing_if 但非 Option 类型：必须硬失败（错误 optional 红）', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  assert.throws(() => parseStruct(fs.readFileSync(fixture('missing-question.rs'), 'utf8'), 'MissingQuestion'),
    /skip_serializing_if.*仅允许 Option/, '非 Option 不得静默接受 skip_serializing_if')
})

test('白名单外类型硬失败（f64）', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  assert.throws(() => parseStruct(fs.readFileSync(fixture('unknown-type.rs'), 'utf8'), 'BadType'), /f64/)
})

test('白名单外 serde 属性硬失败（skip_serializing_if）', async () => {
  const { parseStruct } = await import('../config-dto.mjs')
  assert.throws(() => parseStruct(fs.readFileSync(fixture('unknown-attr.rs'), 'utf8'), 'BadAttr'), /skip_serializing_if/)
})

test('CheckWindowGroup 单一声明：Config DTO 用 import type，不内联重复 interface', () => {
  for (const name of ['DesktopConfig.ts', 'AndroidConfig.ts']) {
    const content = fs.readFileSync(path.join(root, 'shared/frontend/dto', name), 'utf8')
    assert.ok(!/export interface CheckWindowGroup/.test(content), name + ' 不得内联 CheckWindowGroup')
    assert.match(content, /import type \{ CheckWindowGroup \} from '\.\/CheckWindowGroup'/)
  }
  const single = fs.readFileSync(path.join(root, 'shared/frontend/dto/CheckWindowGroup.ts'), 'utf8')
  assert.equal((single.match(/export interface CheckWindowGroup/g) || []).length, 1, '只允许一处定义')
})

test('新增/删字段会让 --check 变红（快照冻结字段集）', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'config-dto-'))
  try {
    const out = path.join(dir, 'out')
    fs.mkdirSync(out, { recursive: true })
    const write = run(['--write', out, ...common])
    assert.equal(write.status, 0, write.stderr)
    // 篡改生成物：删掉一个字段后 --check 必须红
    const file = path.join(out, 'DesktopConfig.ts')
    let c = fs.readFileSync(file, 'utf8')
    const line = c.split('\n').find((l) => /^  \w+[?]?:/.test(l))
    assert.ok(line, '生成物应有字段行')
    c = c.replace(line + '\n', '')
    fs.writeFileSync(file, c)
    const check = run(['--check', out, ...common])
    assert.notEqual(check.status, 0, '删字段必须让 --check 失败')
    assert.match(check.stdout + check.stderr, /字段|field|漂移|drift|DesktopConfig/)
  } finally { fs.rmSync(dir, { recursive: true, force: true }) }
})
