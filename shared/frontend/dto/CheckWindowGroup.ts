// @generated 由 scripts/config-dto.mjs 生成，请勿手改。
// 源: tauri-app/src-tauri/src/config/check_window.rs
// 已知限制: 只保留影响 JSON 字段名的 serde 属性与字段 doc comment；
// 自定义 deserialize_with / 运行时校验不在 DTO 表达范围。

export interface CheckWindowGroup {
  /** 生效星期（去重后的 0..=6；空组由校验层丢弃，进入本模块的组至少一天） */
  weekdays: number[]
  start: number
  end: number
}
