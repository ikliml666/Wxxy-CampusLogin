// fixture: 逐字段 rename / alias / default + 嵌套 Vec<T>
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Explicit {
    /// 验证总开关
    #[serde(rename = "selfHelloEnabled", default = "default_true")]
    pub self_hello_enabled: bool,
    #[serde(rename = "maxCount", alias = "max_count", default)]
    pub max_count: u32,
    #[serde(default)]
    pub plain: String,
    pub windows: Vec<crate::config::check_window::CheckWindowGroup>,
}
