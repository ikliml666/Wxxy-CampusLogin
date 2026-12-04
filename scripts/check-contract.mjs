#!/usr/bin/env node
// 零依赖 IPC 契约提取/校验 CLI。
// 公开 seam：--write <快照> 从源码重新生成；--check <快照> 重新提取并逐字段比较。
// 源事实只来自：两端 generate_handler!、前端 IPC adapter 的 invoke/listen 包装、
// 明确的直接 invoke/listen 调用、后端 emit 字面量。动态表达式单独列入 dynamicSites。
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

export const SCHEMA_VERSION = 1
const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const resolvePath = (p) => (path.isAbsolute(p) ? p : path.resolve(REPO_ROOT, p))

// 去掉 // 与 /* */ 注释（保留位置与字符串内容），避免注释里的宏名/调用名被误当源事实。
// lang='rust' 时单引号需区分字符字面量（'a'、'\n'）与生命周期（'static、'a）——
// 生命周期无闭合引号，不能进入 squote 状态吞掉后续真实代码。
export function stripComments(src, lang = 'ts') {
  let out = '', i = 0, state = 'code'
  const rustCharLiteral = (pos) => {
    const a = src[pos + 1]
    if (a === undefined) return false
    if (a === '\\') return true            // 转义字符字面量 '\n'、'\u{...}'
    return src[pos + 2] === "'"              // 单字符字面量 'a'
  }
  while (i < src.length) {
    const ch = src[i], n = src[i + 1]
    if (state === 'code') {
      if (ch === '/' && n === '/') { out += '  '; i += 2; state = 'line'; continue }
      if (ch === '/' && n === '*') { out += '  '; i += 2; state = 'block'; continue }
      if (ch === '"') { state = 'str'; out += ch; i++; continue }
      if (ch === "'") {
        // Rust 生命周期标记：直接输出，不进入字符串状态
        if (lang === 'rust' && !rustCharLiteral(i)) { out += ch; i++; continue }
        state = 'squote'; out += ch; i++; continue
      }
      out += ch; i++
    } else if (state === 'line') {
      if (ch === '\n') { out += '\n'; state = 'code' } else out += ' '
      i++
    } else if (state === 'block') {
      if (ch === '*' && n === '/') { out += '  '; i += 2; state = 'code' }
      else { out += (ch === '\n' ? '\n' : ' '); i++ }
    } else if (state === 'str') {
      out += ch
      if (ch === '\\') { out += src[i + 1] || ''; i += 2; continue }
      if (ch === '"') state = 'code'
      i++
    } else if (state === 'squote') {
      out += ch
      if (ch === '\\') { out += src[i + 1] || ''; i += 2; continue }
      if (ch === "'") state = 'code'
      i++
    }
  }
  return out
}

// 按括号配对截取 generate_handler![...] 的实参，绝不跨宏贪婪匹配
export function extractHandlerEntries(src) {
  const clean = stripComments(src, 'rust')
  const token = 'generate_handler!'
  const entries = []
  let from = 0
  while (true) {
    const idx = clean.indexOf(token, from)
    if (idx < 0) break
    let i = idx + token.length
    while (i < clean.length && /\s/.test(clean[i])) i++
    const open = clean[i]
    const close = { '[': ']', '(': ')', '{': '}' }[open]
    if (!close) { from = i + 1; continue }
    let depth = 0, j = i, inStr = null
    for (; j < clean.length; j++) {
      const c = clean[j]
      if (inStr) {
        if (c === '\\') { j++; continue }
        if (c === inStr) inStr = null
        continue
      }
      if (c === '"' || c === "'") { inStr = c; continue }
      if (c === open) depth++
      else if (c === close) { depth--; if (depth === 0) { j++; break } }
    }
    const body = clean.slice(i + 1, j - 1)
    for (const e of splitTopLevel(body)) entries.push(e)
    from = j
  }
  return entries
}

function splitTopLevel(s) {
  const out = []
  let depth = 0, start = 0, inStr = null
  for (let i = 0; i < s.length; i++) {
    const c = s[i]
    if (inStr) {
      if (c === '\\') { i++; continue }
      if (c === inStr) inStr = null
      continue
    }
    if (c === '"' || c === "'") { inStr = c; continue }
    if ('[({'.includes(c)) depth++
    else if ('])}'.includes(c)) depth--
    else if (c === ',' && depth === 0) { out.push(s.slice(start, i)); start = i + 1 }
  }
  out.push(s.slice(start))
  return out.map((x) => x.trim()).filter(Boolean)
}

// 取每个注册项的末段标识符即为 Tauri 命令名；跳过 #[cfg(...)] 属性宏
export function extractCommands(src) {
  const names = new Set()
  for (let entry of extractHandlerEntries(src)) {
    while (entry.startsWith('#[')) {
      const end = entry.indexOf(']')
      if (end < 0) break
      entry = entry.slice(end + 1).trim()
    }
    if (!entry || entry.startsWith('#')) continue
    const m = entry.match(/(?:^|::)([A-Za-z_][A-Za-z0-9_]*)\s*$/)
    if (m) names.add(m[1])
  }
  return [...names].sort()
}

// 解析 name 之后的调用（可选嵌套泛型 <...>），定位 '(' 的下标；非调用返回 -1
function callParen(src, idx) {
  let i = idx
  while (i < src.length && /\s/.test(src[i])) i++
  if (src[i] === '<') {
    let d = 0
    for (; i < src.length; i++) {
      if (src[i] === '<') d++
      else if (src[i] === '>') { d--; if (d === 0) { i++; break } }
    }
    while (i < src.length && /\s/.test(src[i])) i++
  }
  return src[i] === '(' ? i : -1
}

// 提取字面量实参，并把非字面量实参记为动态站点（不静默漏掉）
// 读取从 i 处开始的字符串字面量，返回 { value, end }；非字面量返回 null
function readStringLiteral(src, i) {
  while (i < src.length && /\s/.test(src[i])) i++
  const q = src[i]
  if (q !== '"' && q !== "'") return null
  i++
  let val = ''
  while (i < src.length && src[i] !== q) {
    if (src[i] === '\\') { i++; val += src[i] || ''; i++; continue }
    val += src[i]; i++
  }
  return { value: val, end: i + 1 }
}

// 返回第 n 个顶层实参的起止下标（n 从 0 开始）
function nthArgSpan(src, paren, wanted) {
  let depth = 0, start = paren + 1, idx = 0, inStr = null
  for (let i = paren + 1; i < src.length; i++) {
    const ch = src[i]
    if (inStr) {
      if (ch === '\\') { i++; continue }
      if (ch === inStr) inStr = null
      continue
    }
    if (ch === '"' || ch === "'") { inStr = ch; continue }
    if ('[({'.includes(ch)) depth++
    else if ('])}'.includes(ch)) {
      if (depth === 0) return idx === wanted ? [start, i] : null
      depth--
    } else if (ch === ',' && depth === 0) {
      if (idx === wanted) return [start, i]
      idx++; start = i + 1
    }
  }
  return null
}

// 计算每个字符是否位于字符串字面量内部（与 stripComments 相同的语言感知规则）。
// scanCalls 据此跳过字符串内容里的假命中（如 log_debug!("... emit 失败 ...")），
// 同时不把 Rust 的 'static 生命周期误当字符串起点。
function stringMask(src, lang) {
  const mask = new Uint8Array(src.length)
  const rustCharLiteral = (pos) => {
    const a = src[pos + 1]
    if (a === undefined) return false
    if (a === '\\') return true
    return src[pos + 2] === "'"
  }
  let state = 'code'
  for (let i = 0; i < src.length; i++) {
    const ch = src[i]
    if (state !== 'code') {
      mask[i] = 1
      // 成对消费转义序列：只看前一个反斜杠会把 \\" 的闭合引号误判为转义，
      // 使后续真实调用一直被遮蔽。与 stripComments 的扫描规则保持一致。
      if (ch === '\\' && i + 1 < src.length) { mask[i + 1] = 1; i++; continue }
      if ((state === 'str' && ch === '"') || (state === 'squote' && ch === "'")) state = 'code'
      continue
    }
    if (ch === '"') { state = 'str'; mask[i] = 1 }
    else if (ch === "'") {
      if (lang === 'rust' && !rustCharLiteral(i)) continue
      state = 'squote'; mask[i] = 1
    }
  }
  return mask
}

export function scanCalls(src, names, lang = 'ts') {
  const clean = stripComments(src, lang)
  const mask = stringMask(clean, lang)
  const literals = new Set()
  const dynamic = []
  const re = new RegExp('\\b(' + names.join('|') + ')\\b', 'g')
  let m
  while ((m = re.exec(clean))) {
    const idx = m.index
    if (mask[idx]) continue
    const paren = callParen(clean, idx + m[0].length)
    if (paren < 0) continue
    // 排除函数定义 fn/fun/function emit(...)
    if (/\b(fn|fun|function)\s+$/.test(clean.slice(Math.max(0, idx - 12), idx))) continue
    // emit_to / emit_to_ui 的第一参是 window label，事件名在第二参；其余调用取第一参
    const argIndex = (m[1] === 'emit_to' || m[1] === 'emit_to_ui') ? 1 : 0
    const span = nthArgSpan(clean, paren, argIndex)
    if (!span) { dynamic.push(m[1]); continue }
    const lit = readStringLiteral(clean, span[0])
    if (lit && lit.value) literals.add(lit.value)
    else dynamic.push(m[1])
  }
  return { literals: [...literals], dynamic }
}

function listFiles(input, exts) {
  if (fs.statSync(input).isFile()) return [input]
  const out = []
  const walk = (d) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      if (['node_modules', 'target', 'gen', '.git', 'dist'].includes(e.name)) continue
      const p = path.join(d, e.name)
      if (e.isDirectory()) walk(p)
      else if (exts.some((x) => e.name.endsWith(x))) out.push(p)
    }
  }
  walk(input)
  return out.sort()
}

const DEFAULT = {
  desktop: {
    rs: 'tauri-app/src-tauri/src/app/startup.rs',
    emit: ['tauri-app/src-tauri/src'],
    fe: 'tauri-app/frontend/src',
  },
  android: {
    rs: 'android/src-tauri/src/lib.rs',
    emit: ['android/src-tauri/src', 'android/plugins'],
    fe: 'android/frontend/src',
  },
}

export function extractPlatform(opts, key) {
  const def = DEFAULT[key]
  const rsPath = resolvePath(opts[key + 'Rs'] || def.rs)
  const fePath = resolvePath(opts[key + 'Fe'] || def.fe)
  const emitPaths = opts[key + 'Emit']
    ? [resolvePath(opts[key + 'Emit'])]
    : def.emit.map(resolvePath)

  const commands = extractCommands(fs.readFileSync(rsPath, 'utf8'))
  const emit = new Set()
  const dynamic = []
  for (const ep of emitPaths) {
    for (const f of listFiles(ep, ['.rs', '.kt'])) {
      const r = scanCalls(fs.readFileSync(f, 'utf8'), ['emit', 'emit_to', 'emit_all', 'emit_to_ui'], 'rust')
      for (const n of r.literals) emit.add(n)
      for (const n of r.dynamic) dynamic.push('emit:' + n + ':' + path.basename(f))
    }
  }
  const invoke = new Set(), listen = new Set()
  // 测试文件里的 invoke/listen 是 mock 或断言，不是 IPC 源事实，排除
  const feFiles = listFiles(fePath, ['.ts', '.tsx']).filter((f) =>
    !/\.(test|spec)\.[^.]+$/.test(f) && !/[\\/](__tests__|__mocks__)[\\/]/.test(f))
  for (const f of feFiles) {
    const s = fs.readFileSync(f, 'utf8')
    const ri = scanCalls(s, ['invoke'])
    for (const n of ri.literals) invoke.add(n)
    for (const n of ri.dynamic) dynamic.push('invoke:' + n + ':' + path.basename(f))
    const rl = scanCalls(s, ['listen', 'createEventListener'])
    for (const n of rl.literals) listen.add(n)
    for (const n of rl.dynamic) dynamic.push('listen:' + n + ':' + path.basename(f))
  }
  return {
    commands,
    invoke: [...invoke].sort(),
    emit: [...emit].sort(),
    listen: [...listen].sort(),
    dynamicSites: [...new Set(dynamic)].sort(),
  }
}

export function extractSnapshot(opts) {
  return {
    schemaVersion: SCHEMA_VERSION,
    platforms: {
      desktop: extractPlatform(opts, 'desktop'),
      android: extractPlatform(opts, 'android'),
    },
  }
}

function parseArgs(argv) {
  const o = {}
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]
    if (a === '--write') o.write = argv[++i]
    else if (a === '--check') o.check = argv[++i]
    else if (a === '--desktop-rs') o.desktopRs = argv[++i]
    else if (a === '--android-rs') o.androidRs = argv[++i]
    else if (a === '--desktop-fe') o.desktopFe = argv[++i]
    else if (a === '--android-fe') o.androidFe = argv[++i]
    else if (a === '--desktop-emit') o.desktopEmit = argv[++i]
    else if (a === '--android-emit') o.androidEmit = argv[++i]
    else throw new Error('未知参数: ' + a)
  }
  if (!o.write && !o.check) throw new Error('必须指定 --write <path> 或 --check <path>')
  if (o.write && o.check) throw new Error('--write 与 --check 互斥')
  return o
}

// 平台差异白名单：仅这两条 listen 允许后端无静态 emit 字面量。
const LISTEN_WHITELIST = {
  desktop: {
    'network-changed': 'Windows 平台事件常量 NETWORK_CHANGED_EVENT 经动态 emit 发出（net_notify.rs），静态扫描不覆盖常量引用',
  },
  android: {
    'network-quality-result': '共享 campus-login crate 的 emit（桌面源码扫描范围），安卓 UI 进程不重复发射该事件',
  },
}

function sanity(data) {
  const d = data.platforms.desktop, a = data.platforms.android
  // 防御性 sanity：命令集提取退化为空即视为解析失败（不硬编码具体数量作为测试目标）
  if (!d.commands.length || !a.commands.length) throw new Error('命令集为空，解析疑似退化')
  // 前端 invoke 必须是已注册命令的子集：静默漂移会让已删命令在运行时才炸，必须在检查期失败
  for (const [k, p] of [['desktop', d], ['android', a]]) {
    const unknown = p.invoke.filter((x) => !p.commands.includes(x))
    if (unknown.length) throw new Error(k + ' 前端调用未注册命令: ' + unknown.join(', '))
    // listen 未在静态 emit 中：白名单外一律失败，不让未知事件静默漂移
    const whitelist = LISTEN_WHITELIST[k]
    const unemitted = p.listen.filter((x) => !p.emit.includes(x) && !Object.hasOwn(whitelist, x))
    if (unemitted.length) throw new Error(k + ' 前端监听未见后端 emit（非白名单）: ' + unemitted.join(', '))
  }
  const common = d.commands.filter((c) => a.commands.includes(c))
  const line = (k, p) => '[sanity] ' + k + ' commands=' + p.commands.length +
    ' invoke=' + p.invoke.length + ' emit=' + p.emit.length +
    ' listen=' + p.listen.length + ' dynamic=' + p.dynamicSites.length
  console.log(line('desktop', d))
  console.log(line('android', a))
  console.log('[sanity] common commands=' + common.length)
  // 白名单差异仍显式报告并附原因，不静默漏掉（但不作为失败）
  for (const [k, p] of [['desktop', d], ['android', a]]) {
    const allowed = p.listen.filter((x) => !p.emit.includes(x) && Object.hasOwn(LISTEN_WHITELIST[k], x))
    for (const x of allowed) console.log('[report] ' + k + ' listen ' + x + ' 白名单原因: ' + LISTEN_WHITELIST[k][x])
  }
}

function compareArray(snap, cur, label, diffs) {
  if (JSON.stringify(snap) === JSON.stringify(cur)) return
  const removed = snap.filter((x) => !cur.includes(x))
  const added = cur.filter((x) => !snap.includes(x))
  diffs.push(label + ': 快照有而当前无=[' + removed.join(', ') + '] 当前新出现=[' + added.join(', ') + ']')
}

function main(argv) {
  const opts = parseArgs(argv)
  const data = extractSnapshot(opts)
  sanity(data)
  if (opts.write) {
    fs.mkdirSync(path.dirname(resolvePath(opts.write)), { recursive: true })
    fs.writeFileSync(resolvePath(opts.write), JSON.stringify(data, null, 2) + '\n', 'utf8')
    console.log('[write] 快照已写入: ' + opts.write)
    return 0
  }
  const snap = JSON.parse(fs.readFileSync(resolvePath(opts.check), 'utf8'))
  const diffs = []
  if (snap.schemaVersion !== SCHEMA_VERSION) {
    diffs.push('schemaVersion: 快照=' + snap.schemaVersion + ' 当前=' + SCHEMA_VERSION)
  }
  for (const key of ['desktop', 'android']) {
    const s = snap.platforms && snap.platforms[key]
    if (!s) { diffs.push(key + ': 快照缺少该平台'); continue }
    const c = data.platforms[key]
    for (const field of ['commands', 'invoke', 'emit', 'listen', 'dynamicSites']) {
      compareArray(s[field] || [], c[field], key + '.' + field, diffs)
    }
  }
  if (diffs.length) {
    console.error('[check] 契约漂移（共 ' + diffs.length + ' 项）:')
    for (const d of diffs) console.error('  - ' + d)
    return 1
  }
  console.log('[check] 契约一致 ✓')
  return 0
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  try { process.exit(main(process.argv.slice(2))) }
  catch (e) { console.error('契约检查失败: ' + (e && e.message || e)); process.exit(1) }
}