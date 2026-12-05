// @generated 由 scripts/config-dto.mjs 生成，请勿手改。
// 源: tauri-app/src-tauri/src/infra/state/mod.rs
// 已知限制: 只保留影响 JSON 字段名的 serde 属性与字段 doc comment；
// 自定义 deserialize_with / 运行时校验不在 DTO 表达范围。

import type { DesktopConfig as Config } from './DesktopConfig'

export interface DesktopAccountResult {
  success: boolean
  message?: string
  activeAccount?: string
  displayName?: string
  config?: Config
}
