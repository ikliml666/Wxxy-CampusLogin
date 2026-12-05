// fixture: 容器 rename_all = camelCase + doc comment
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Simple {
    /// 用户名文档
    pub user_name: String,
    pub enable_flag: bool,
}
