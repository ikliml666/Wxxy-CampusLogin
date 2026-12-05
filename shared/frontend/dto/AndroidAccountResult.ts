// @generated 由 scripts/config-dto.mjs 生成，请勿手改。
// 源: android/src-tauri/src/account_cmds.rs
// 已知限制: 只保留影响 JSON 字段名的 serde 属性与字段 doc comment；
// 自定义 deserialize_with / 运行时校验不在 DTO 表达范围。

import type { AndroidConfig as Config } from './AndroidConfig'

export interface AndroidAccountResult {
  success: boolean
  message?: string
  activeAccount?: string
  displayName?: string
  config?: Config
}
