//! 结构化命令错误：稳定 snake_case 机器码 + message，作为 IPC Err 出站。
//! 与桌面 infra/state::CommandError / 前端 shared/frontend/lib/commandResult.ts 同契约。
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into() }
    }
    pub fn invalid_config(message: impl Into<String>) -> Self {
        Self::new("invalid_config", message)
    }
    pub fn config_save_failed(message: impl Into<String>) -> Self {
        Self::new("config_save_failed", message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("internal", message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_error_序列化_code_message_且非成功信封() {
        let e = CommandError::invalid_config("bad");
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["code"], serde_json::json!("invalid_config"));
        assert_eq!(v["message"], serde_json::json!("bad"));
        assert!(v.get("success").is_none());
        assert_eq!(CommandError::config_save_failed("io").code, "config_save_failed");
        assert_eq!(CommandError::internal("x").code, "internal");
    }
}
