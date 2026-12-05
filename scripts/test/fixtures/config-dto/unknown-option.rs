// fixture: Option 内白名单外类型必须硬失败
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BadOption {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
}
