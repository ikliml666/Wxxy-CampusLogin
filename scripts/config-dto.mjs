#!/usr/bin/env node
// 零依赖 Config DTO 生成器。源事实只来自白名单 Rust struct，未知字段/属性/类型硬失败。
// 公开 seam：--write <目录> 生成三份 DTO；--check <目录> 重新生成并逐字节比较。
// 复用 check-contract.mjs 的 stripComments（Rust 生命周期感知）。
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

export const GENERATED_BY = "scripts/config-dto.mjs"
const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..")
const resolvePath = (p) => (path.isAbsolute(p) ? p : path.resolve(REPO_ROOT, p))

const contract = await import(pathToFileURL(path.join(REPO_ROOT, "scripts/check-contract.mjs")).href)
const stripComments = contract.stripComments

const TYPE_MAP = {
  "String": "string", "bool": "boolean", "u8": "number", "u16": "number", "u32": "number", "u64": "number", "i32": "number",
  "Vec<String>": "string[]", "Vec<u8>": "number[]",
  "Vec<crate::config::check_window::CheckWindowGroup>": "CheckWindowGroup[]",
  "Vec<campus_login_lib::config::check_window::CheckWindowGroup>": "CheckWindowGroup[]",
  "std::collections::HashMap<String, String>": "Record<string, string>",
  "crate::config::check_window::CheckWindowGroup": "CheckWindowGroup",
  "campus_login_lib::config::check_window::CheckWindowGroup": "CheckWindowGroup",
  "Option<String>": "string",
  "Option<Config>": "Config",
  "Option<Settings>": "Config",
}
const CONTAINER_ATTRS = new Set(["rename_all", "default", "deny_unknown_fields"])
const FIELD_ATTRS = new Set(["rename", "alias", "default", "serialize_with", "deserialize_with", "skip_serializing_if"])
const ALLOWED_RENAME_ALL = new Set(["camelCase", "snake_case"])
const snakeToCamel = (s) => s.replace(/_([a-z0-9])/g, (_, c) => c.toUpperCase())

// 行尾归一化：Windows checkout（core.autocrlf=true）会把仓库里的 LF 源码与 DTO
// 全部转成 CRLF。doc 正则的 `(.*)$` 遇到尾部 \r 会失配，`--check` 逐字节比较更会
// 把纯行尾差异误判为字段漂移。只在解析与比较的入口归一化为 LF，不改生成物字节。
const toLf = (s) => s.replace(/\r\n?/g, "\n")

function docFor(src, fieldName) {
  const lines = toLf(src).split("\n")
  const idx = lines.findIndex((l) => new RegExp("\\bpub\\s+" + fieldName + "\\s*:").test(l))
  if (idx < 0) return ""
  const docs = []
  for (let i = idx - 1; i >= 0; i--) {
    const m = lines[i].match(/^\s*\/\/\/\s?(.*)$/)
    if (m) docs.unshift(m[1].trim())
    else if (lines[i].trim() === "" || lines[i].trim().startsWith("#[")) continue
    else break
  }
  return docs.join(" ")
}

export function parseStruct(src, name, opts = {}) {
  src = toLf(src)
  const clean = stripComments(src, "rust")
  const structIdx = clean.indexOf("pub struct " + name)
  if (structIdx < 0) throw new Error("找不到 struct " + name)
  // 容器属性只取紧邻 struct 声明的连续 #[...] 属性区；before 里其它 struct 的
  // 字段级 #[serde] 不是本 struct 的容器属性，绝不能混入（否则 AccountResult 会把
  // 前一个 struct 的 skip_serializing_if 误当容器属性而硬失败）。
  const linesBefore = clean.slice(0, structIdx).split("\n")
  const attrLines = []
  for (let i = linesBefore.length - 1; i >= 0; i--) {
    const t = linesBefore[i].trim()
    if (t === "" || /^#\[[^\]]*\]$/.test(t)) { attrLines.unshift(t); continue }
    break
  }
  const attrZone = attrLines.join("\n")
  const containerAttrs = []
  const serdeRe = /#\[serde\(([^)]*)\)\]/g
  let m
  while ((m = serdeRe.exec(attrZone))) {
    containerAttrs.length = 0
    for (const item of m[1].split(",")) {
      const key = item.trim().split(/[=(]/)[0].trim()
      if (!CONTAINER_ATTRS.has(key)) throw new Error(name + ": 未知容器 serde 属性 " + key)
      containerAttrs.push(item.trim())
    }
  }
  let renameAll = ""
  let containerDefault = false
  for (const a of containerAttrs) {
    if (a.startsWith("rename_all")) {
      const v = a.match(/=\s*"([^"]+)"/)
      if (!v || !ALLOWED_RENAME_ALL.has(v[1])) throw new Error(name + ": 不支持的 rename_all=" + (v && v[1]))
      renameAll = v[1]
    }
    if (a === "default") containerDefault = true
  }
  let open = clean.indexOf("{", structIdx + "pub struct ".length + name.length)
  if (open < 0) throw new Error(name + ": struct 无 body")
  let depth = 0, close = -1
  for (let i = open; i < clean.length; i++) {
    if (clean[i] === "{") depth++
    else if (clean[i] === "}") { depth--; if (depth === 0) { close = i; break } }
  }
  if (close < 0) throw new Error(name + ": struct body 未闭合")
  let body = clean.slice(open + 1, close)
  const fields = []
  for (;;) {
    const m = /pub\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*/.exec(body)
    if (!m) break
    const rust = m[1]
    let i = m.index + m[0].length, angle = 0, end = i
    for (; end < body.length; end++) {
      const ch = body[end]
      if (ch === '<') angle++
      else if (ch === '>') angle--
      else if ((ch === ',' || ch === ';') && angle === 0) break
    }
    const type = body.slice(i, end).trim()
    const consumed = end - m.index + (body[end] === ',' || body[end] === ';' ? 1 : 0)
    if (!(type in TYPE_MAP)) throw new Error(name + "." + rust + ": 白名单外类型 " + type)
    const preceding = body.slice(0, m.index)
    const attrBlocks = [...preceding.matchAll(/#\[serde\(([^)]*)\)\]/g)]
    // 只取紧邻字段的最后一个 serde 块，且其后再无其它 pub 字段（避免张冠李戴）
    const last = attrBlocks.length && preceding.slice(attrBlocks[attrBlocks.length - 1].index + attrBlocks[attrBlocks.length - 1][0].length).trim() === '' ? attrBlocks[attrBlocks.length - 1] : null
    const fieldParts = last ? last[1].split(",").map((s) => s.trim()) : []
    for (const p of fieldParts) {
      const key = p.split(/[=(]/)[0].trim()
      if (!FIELD_ATTRS.has(key)) throw new Error(name + "." + rust + ": 未知字段 serde 属性 " + key)
      if (key === "skip_serializing_if") {
        const v = p.match(/=\s*"([^"]*)"/)?.[1]
        if (v !== "Option::is_none" || !type.startsWith("Option<")) {
          throw new Error(name + "." + rust + ": 未知字段 serde 属性 skip_serializing_if（仅允许 Option 字段 + Option::is_none）")
        }
      }
    }
    const rename = fieldParts.find((p) => /^rename\s*=/.test(p))?.match(/=\s*"([^"]+)"/)?.[1]
    const alias = fieldParts.find((p) => /^alias\s*=/.test(p))?.match(/=\s*"([^"]+)"/)?.[1]
    const hasDefault = fieldParts.some((p) => /^default(\s*=|$)/.test(p)) || containerDefault
    const json = rename || (renameAll === "camelCase" ? snakeToCamel(rust) : rust)
    const isOption = type.startsWith("Option<")
    const ts = TYPE_MAP[type]
    fields.push({ rust, json, ts, optional: hasDefault, isOption, doc: docFor(src, rust),
      attributes: { rename: rename || null, alias: alias || null, default: hasDefault } })
    body = " ".repeat(consumed) + body.slice(m.index + consumed)
  }
  if (!fields.length) throw new Error(name + ": 没有解析到任何字段")
  return { name, fields }
}

export function renderDto(kind, source, parsed) {
  const lines = [
    "// @generated 由 " + GENERATED_BY + " 生成，请勿手改。",
    "// 源: " + source,
    "// 已知限制: 只保留影响 JSON 字段名的 serde 属性与字段 doc comment；",
    "// 自定义 deserialize_with / 运行时校验不在 DTO 表达范围。",
    "",
  ]
  const imports = []
  if (parsed.fields.some((f) => f.ts.includes("CheckWindowGroup"))) imports.push("import type { CheckWindowGroup } from './CheckWindowGroup'")
  if (parsed.fields.some((f) => f.ts === "Config" || f.ts === "Settings")) {
    const configModule = kind.startsWith("Android") || source.includes("android/") ? "AndroidConfig" : "DesktopConfig"
    imports.push("import type { " + configModule + " as Config } from './" + configModule + "'")
  }
  if (imports.length) lines.push(...imports, "")
  lines.push("export interface " + kind + " {")
  for (const f of parsed.fields) {
    if (f.doc) lines.push("  /** " + f.doc.replace(/\*\//g, "* /") + " */")
    if (f.attributes.alias) lines.push("  /** 读取兼容 alias: " + f.attributes.alias + " */")
    lines.push("  " + f.json + (f.isOption ? "?" : "") + ": " + f.ts)
  }
  lines.push("}", "")
  return lines.join("\n")
}

const DEFAULTS = {
  desktopRs: "tauri-app/src-tauri/src/config/model.rs",
  androidRs: "android/src-tauri/src/config_state.rs",
  windowRs: "tauri-app/src-tauri/src/config/check_window.rs",
  desktopAccountRs: "tauri-app/src-tauri/src/infra/state/mod.rs",
  androidAccountRs: "android/src-tauri/src/account_cmds.rs",
}

function parseArgs(argv) {
  const o = {}
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]
    if (a === "--write") o.write = argv[++i]
    else if (a === "--check") o.check = argv[++i]
    else if (a === "--desktop-config") o.desktopRs = argv[++i]
    else if (a === "--android-settings") o.androidRs = argv[++i]
    else if (a === "--check-window") o.windowRs = argv[++i]
    else if (a === "--desktop-account") o.desktopAccountRs = argv[++i]
    else if (a === "--android-account") o.androidAccountRs = argv[++i]
    else throw new Error("未知参数: " + a)
  }
  if (!o.write && !o.check) throw new Error("必须指定 --write <目录> 或 --check <目录>")
  if (o.write && o.check) throw new Error("--write 与 --check 互斥")
  return o
}

function generate(o) {
  const desktopRs = resolvePath(o.desktopRs || DEFAULTS.desktopRs)
  const androidRs = resolvePath(o.androidRs || DEFAULTS.androidRs)
  const windowRs = resolvePath(o.windowRs || DEFAULTS.windowRs)
  const infraRs = resolvePath(o.desktopAccountRs || DEFAULTS.desktopAccountRs)
  const androidAccountRs = resolvePath(o.androidAccountRs || DEFAULTS.androidAccountRs)
  const rp = (p) => path.relative(REPO_ROOT, p).replace(/\\/g, "/")
  return {
    "DesktopConfig.ts": renderDto("DesktopConfig", rp(desktopRs), parseStruct(fs.readFileSync(desktopRs, "utf8"), "Config")),
    "AndroidConfig.ts": renderDto("AndroidConfig", rp(androidRs), parseStruct(fs.readFileSync(androidRs, "utf8"), "Settings")),
    "CheckWindowGroup.ts": renderDto("CheckWindowGroup", rp(windowRs), parseStruct(fs.readFileSync(windowRs, "utf8"), "CheckWindowGroup")),
  "DesktopAccountResult.ts": renderDto("DesktopAccountResult", rp(infraRs), parseStruct(fs.readFileSync(infraRs, "utf8"), "AccountResult")),
  "AndroidAccountResult.ts": renderDto("AndroidAccountResult", rp(androidAccountRs), parseStruct(fs.readFileSync(androidAccountRs, "utf8"), "AccountResult")),
  }
}

function main(argv) {
  const o = parseArgs(argv)
  const files = generate(o)
  if (o.write) {
    const dir = resolvePath(o.write)
    fs.mkdirSync(dir, { recursive: true })
    for (const [name, content] of Object.entries(files)) fs.writeFileSync(path.join(dir, name), content, "utf8")
    console.log("[write] 已生成 " + Object.keys(files).length + " 份 DTO: " + o.write)
    return 0
  }
  const dir = resolvePath(o.check)
  const diffs = []
  for (const [name, content] of Object.entries(files)) {
    const p = path.join(dir, name)
    if (!fs.existsSync(p)) { diffs.push(name + ": 缺失"); continue }
    if (toLf(fs.readFileSync(p, "utf8")) !== content) diffs.push(name + ": 字段/属性已漂移，请重新 --write")
  }
  if (diffs.length) { console.error("[check] DTO 漂移:"); for (const d of diffs) console.error("  - " + d); return 1 }
  console.log("[check] DTO 一致 ✓")
  return 0
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  try { process.exit(main(process.argv.slice(2))) }
  catch (e) { console.error("DTO 生成失败: " + (e && e.message || e)); process.exit(1) }
}
