//! 自助服务命令面:七个网络命令包装 campus_login_lib::self_service 协议(纯 HTTP,跨平台),
//! 命令名/参数/返回形状与桌面 commands/self_service.rs 同构。
//! 生物识别验证门:改状态命令(bind/offline/reveal)设门,查询类不设门;reveal 不受总开关影响。
//! 通道自动路由(桌面 resolve_self_service_channel 同构):执行前经
//! vpn_cmds::resolve_self_service_channel 决策直连或 WebVPN 包装,校外直连
//! 失败文案附加配置指引。

use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct CommandResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl CommandResult {
    pub fn ok() -> Self {
        Self { success: true, message: None, data: None }
    }
    pub fn ok_msg(msg: &str) -> Self {
        Self { success: true, message: Some(msg.to_string()), data: None }
    }
    pub fn err(msg: &str) -> Self {
        Self { success: false, message: Some(msg.to_string()), data: None }
    }
}

/// 自助密码回退:前端传 MASK/空时回退登录信息密码(config.password,凭据唯一源);
/// 两者皆无返回 None(提示输入)
fn resolve_self_password(incoming: &str, settings: &crate::config_state::Settings) -> Option<String> {
    if !incoming.is_empty() && incoming != crate::config_state::PASSWORD_MASK {
        return Some(incoming.to_string());
    }
    if settings.password.is_empty() {
        None
    } else {
        Some(settings.password.clone())
    }
}

/// 身份验证时效(秒):配置里的分钟值钳制到 0..=1440(手改配置文件不得把免验证窗口
/// 放大到任意值),0 表示每次操作都需验证
fn identity_ttl_secs(settings: &crate::config_state::Settings) -> u64 {
    settings.self_hello_ttl_minutes.min(1440) * 60
}

/// 验证门:总开关关闭 → 放行;未在配置时效内验证 → 拦截文案(桌面 ensure_identity_gate 同构)
pub(crate) fn ensure_identity_gate(settings: &crate::config_state::Settings) -> Option<String> {
    if !settings.self_hello_enabled {
        return None;
    }
    if crate::identity_gate::identity_verified_recently(identity_ttl_secs(settings)) {
        None
    } else {
        Some("生物识别验证已过期,请重新验证".to_string())
    }
}

/// 自服务请求的绑定源地址:按当前接口实时算(缓存值在 WiFi 换网后会滞留旧网段)。
fn local_addr_of(_state: &tauri::State<'_, crate::android_state::AndroidState>) -> Option<std::net::IpAddr> {
    crate::campus_detect::current_source_ip().map(std::net::IpAddr::from)
}

/// 前端在生物识别/2D 人脸**认证成功后**调用;后端据 success 记 TTL 时间戳。
/// success != true 不得解锁验证门——原实现无此参数,前端任何 invoke(含异常路径
/// 或被篡改的调用)都会直接 note_identity_verified(),验证门形同虚设;
/// method 记录验证方式(系统生物识别 biometric / 2D 人脸 face2d)用于失败审计
#[tauri::command]
pub async fn verify_biometric_identity(
    success: bool,
    method: String,
    _consent_message: Option<String>,
) -> Result<CommandResult, String> {
    if success {
        crate::identity_gate::note_identity_verified();
        Ok(CommandResult::ok_msg("验证通过"))
    } else {
        campus_login_lib::log_warn!(
            "self-service",
            "生物识别验证未通过,验证门不解锁(method={method})"
        );
        Ok(CommandResult::err("验证未通过"))
    }
}

#[tauri::command]
pub async fn bind_operator(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
    operator: String,
    phone: String,
    sms_password: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    let operator = operator.trim().to_string();
    let phone = phone.trim().to_string();
    let sms_password = sms_password.trim().to_string();

    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    if let Some(msg) = ensure_identity_gate(&settings) {
        return Ok(CommandResult::err(&msg));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    if phone.len() != 11 || !phone.chars().all(|c| c.is_ascii_digit()) {
        return Ok(CommandResult::err("请输入 11 位手机号"));
    }
    if sms_password.is_empty() {
        return Ok(CommandResult::err("请输入运营商账户密码"));
    }

    let params = campus_login_lib::self_service::BindParams {
        account: &account,
        password: &password,
        operator: &operator,
        phone: &phone,
        sms_password: &sms_password,
    };
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::bind_operator_via(&params, &channel).await {
        Ok(msg) => Ok(CommandResult::ok_msg(&msg)),
        Err(e) => Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint))),
    }
}

#[tauri::command]
pub async fn query_bind_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::query_bind_status_via(&account, &password, &channel).await {
        Ok(bindings) => {
            let to_json = |b: &Option<campus_login_lib::self_service::OperatorBinding>| match b {
                Some(b) => serde_json::json!({ "account": b.masked_account, "passwordSet": b.password_set }),
                None => serde_json::Value::Null,
            };
            let data = serde_json::json!({
                "cmcc": to_json(&bindings[0]),
                "telecom": to_json(&bindings[1]),
                "unicom": to_json(&bindings[2]),
            });
            Ok(CommandResult { success: true, message: None, data: Some(data) })
        }
        Err(e) => Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint))),
    }
}

#[tauri::command]
pub async fn query_self_dashboard(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::query_dashboard_via(&account, &password, &channel).await {
        Ok((online, history)) => Ok(CommandResult {
            success: true,
            message: None,
            data: Some(serde_json::json!({ "onlineList": online, "loginHistory": history })),
        }),
        Err(e) => Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint))),
    }
}

/// YYYY-MM-DD 严格校验(桌面 is_iso_date 同构)
fn is_iso_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

#[tauri::command]
pub async fn query_self_online_log(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
    start_time: String,
    end_time: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    if !is_iso_date(&start_time) || !is_iso_date(&end_time) {
        return Ok(CommandResult::err("日期格式应为 YYYY-MM-DD"));
    }
    if start_time > end_time {
        return Ok(CommandResult::err("开始日期不能晚于结束日期"));
    }
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::query_online_log_via(&account, &password, &start_time, &end_time, &channel).await {
        Ok(log) => Ok(CommandResult { success: true, message: None, data: Some(log) }),
        Err(e) => Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint))),
    }
}

#[tauri::command]
pub async fn self_offline_session(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
    session_id: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    if let Some(msg) = ensure_identity_gate(&settings) {
        return Ok(CommandResult::err(&msg));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    if session_id.trim().is_empty() {
        return Ok(CommandResult::err("缺少会话标识"));
    }
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::offline_session_via(&account, &password, &session_id, &channel).await {
        Ok(()) => Ok(CommandResult::ok_msg("注销成功")),
        Err(e) => Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint))),
    }
}

/// 修改自助服务系统密码(= 校园网登录密码,凭据统一语义,桌面 change_self_password 同构)。
/// 旧密码取已保存登录密码(resolve_self_password 回退);成功后服务端强制下线,
/// 前端负责把本地登录密码同步为新密码。改状态敏感操作,与 bind/offline 同源走验证门。
/// 新密码校验与桌面完全同口径:6-11 位、仅 ASCII 字母数字(改密页内嵌 jQuery validate)。
#[tauri::command]
pub async fn change_self_password(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
    new_password: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    let new_password = new_password.trim().to_string();
    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    if let Some(msg) = ensure_identity_gate(&settings) {
        return Ok(CommandResult::err(&msg));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    let is_valid_new = (6..=11).contains(&new_password.len())
        && new_password.chars().all(|c| c.is_ascii_alphanumeric());
    if !is_valid_new {
        return Ok(CommandResult::err("新密码应为 6-11 位数字或英文"));
    }
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::change_password_via(&account, &password, &new_password, &channel).await {
        Ok(msg) => {
            campus_login_lib::log_info!("self", "修改自助服务密码成功");
            Ok(CommandResult::ok_msg(&msg))
        }
        Err(e) => {
            campus_login_lib::log_warn!("self", "修改自助服务密码失败: {}", e);
            Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint)))
        }
    }
}

/// 明文揭示手机号/短信密码:无论总开关如何都强制验证门(桌面同构,防 webview 侧绕过)
#[tauri::command]
pub async fn reveal_operator_credential(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::android_state::AndroidState>,
    account: String,
    password: String,
    operator: String,
) -> Result<CommandResult, String> {
    let settings = crate::config_state::current_settings(&app).await?;
    let account = account.trim().to_string();
    let operator = operator.trim().to_string();
    if account.is_empty() {
        return Ok(CommandResult::err("请输入学号"));
    }
    if !crate::identity_gate::identity_verified_recently(identity_ttl_secs(&settings)) {
        return Ok(CommandResult::err("生物识别验证已过期,请重新验证"));
    }
    let Some(password) = resolve_self_password(&password, &settings) else {
        return Ok(CommandResult::err("请输入自助服务系统密码"));
    };
    let (channel, _via_vpn, hint) =
        crate::vpn_cmds::resolve_self_service_channel(&app, local_addr_of(&state)).await?;
    match campus_login_lib::self_service::reveal_credential_via(&account, &password, &operator, &channel).await {
        Ok((phone, sms_password)) => Ok(CommandResult {
            success: true,
            message: None,
            data: Some(serde_json::json!({ "phone": phone, "smsPassword": sms_password })),
        }),
        Err(e) => Ok(CommandResult::err(&crate::vpn_cmds::append_hint(e, hint))),
    }
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn settings_with_password(pw: &str) -> crate::config_state::Settings {
        crate::config_state::Settings {
            password: pw.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn 自助密码回退_掩码与空回退_新值直用() {
        let s = settings_with_password("stored");
        assert_eq!(resolve_self_password("***", &s), Some("stored".into()));
        assert_eq!(resolve_self_password("", &s), Some("stored".into()));
        assert_eq!(resolve_self_password("fresh", &s), Some("fresh".into()));
        // 已存为空 → None(提示输入)
        assert_eq!(resolve_self_password("***", &settings_with_password("")), None);
    }

    #[test]
    fn 验证门_总开关关闭放行_开启走TTL() {
        crate::identity_gate::reset_for_tests();
        // 开关关 → 放行
        let mut s = settings_with_password("");
        s.self_hello_enabled = false;
        assert_eq!(ensure_identity_gate(&s), None);
        // 开关开 + 未验证 → 拦截
        s.self_hello_enabled = true;
        assert!(ensure_identity_gate(&s).is_some());
        // 验证后 → 放行
        crate::identity_gate::note_identity_verified();
        assert_eq!(ensure_identity_gate(&s), None);
    }

    #[test]
    fn is_iso_date_严格校验() {
        assert!(is_iso_date("2026-09-07"));
        assert!(!is_iso_date("2026-9-07"));
        assert!(!is_iso_date("2026/09/07"));
        assert!(!is_iso_date("2026-09-0a"));
        assert!(!is_iso_date("20260907"));
    }
}
