// fixture: 白名单外类型必须硬失败
#[derive(Serialize, Deserialize)]
pub struct BadType {
    pub ratio: f64,
}
