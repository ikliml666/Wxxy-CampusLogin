// fixture: skip_serializing_if 但类型没有 Option（TS 不应加 ?）
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingQuestion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: String,
}
