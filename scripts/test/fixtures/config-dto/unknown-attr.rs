// fixture: 白名单外 serde 属性必须硬失败
#[derive(Serialize, Deserialize)]
pub struct BadAttr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maybe: String,
}
