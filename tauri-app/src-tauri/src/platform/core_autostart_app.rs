use crate::config::model::Config;

/// 无头核心凭据跟随：配置落盘后检测核心关心的关键字段（账号/密码/运营商/
/// 门户/适配器/静默窗）是否与上次写入 core-config.json 时一致，不一致则重写
/// 配置并重注册任务（COM 注册幂等覆盖）。指纹文件存用户配置目录（仅 FNV-1a
/// 摘要，不含明文）。账号或密码为空时无法重建核心配置，跳过（保持旧配置，
/// 待用户在设置页重新保存完整凭据）。
pub fn refresh_core_config_if_changed(
    app_handle: &tauri::AppHandle,
    cfg: &Config,
) -> Option<Result<(), String>> {
    if !super::core_autostart::core_autostart_enabled() {
        return None;
    }
    if cfg.user.trim().is_empty() || cfg.password.is_empty() {
        return None;
    }
    let fingerprint = super::core_autostart::core_config_fingerprint(cfg);
    let marker = core_config_marker_path(app_handle);
    if let Ok(prev) = std::fs::read_to_string(&marker) {
        if prev.trim() == fingerprint {
            return None;
        }
    }
    crate::log_info!("core_autostart", "核心凭据关键字段变化，重写无头核心配置");
    let result = enable_core_autostart(cfg);
    if result.is_ok() {
        let _ = std::fs::write(&marker, &fingerprint);
    }
    Some(result)
}

/// 凭据指纹文件路径（用户配置目录，非 ProgramData——用户态可写）。
fn core_config_marker_path(app_handle: &tauri::AppHandle) -> std::path::PathBuf {
    crate::config::persist::get_data_dir(app_handle).join("core-config-fingerprint.txt")
}

/// 开启系统级自启成功后写入指纹，避免下一次 save_config 因指纹缺失多做一次重写。
pub fn write_core_config_marker(app_handle: &tauri::AppHandle, cfg: &Config) {
    let _ = std::fs::write(
        core_config_marker_path(app_handle),
        super::core_autostart::core_config_fingerprint(cfg),
    );
}

/// 关闭系统级自启后清除指纹（下次重新开启时会重新写入）。
pub fn clear_core_config_marker(app_handle: &tauri::AppHandle) {
    let _ = std::fs::remove_file(core_config_marker_path(app_handle));
}

// === 提权开关（原在 core_autostart.rs）===
//
// core_autostart 是无 Tauri、无 helper 的模型层（core bin 直接引用），提权调用
// 依赖 helper_spawn 的桌面通道，因此这两个 GUI 侧动作必须住在本文件：
// 依赖方向是 core_autostart_app → core_autostart（单向），core 侧永不反向引用 helper。

/// 开启系统级自启：组装配置（机器作用域加密）→ 提权 worker 写配置文件 +
/// 注册 BOOT 触发的 SYSTEM 计划任务。全程复用现有三级提权通道（代理优先，
/// 无 UAC；首次注册代理时可能弹一次 UAC，属既有机制）。
pub fn enable_core_autostart(cfg: &Config) -> Result<(), String> {
    let core = super::core_autostart::build_core_config(cfg)?;
    let arg = super::core_autostart::encode_core_config_arg(&core)?;
    let result_name = crate::platform::helper_spawn::new_result_name();
    let v = crate::platform::helper_spawn::spawn_elevated_helper(
        "register_boot_task",
        &[arg.as_str()],
        &result_name,
        std::time::Duration::from_secs(90),
        true,
    )?;
    if v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
        Ok(())
    } else {
        Err(v
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("注册系统级自启结果缺少 message")
            .to_string())
    }
}

/// 关闭系统级自启：提权 worker 删除计划任务 + 配置文件（密码密文随配置一并清除）。
pub fn disable_core_autostart() -> Result<(), String> {
    let result_name = crate::platform::helper_spawn::new_result_name();
    let v = crate::platform::helper_spawn::spawn_elevated_helper(
        "remove_boot_task",
        &[],
        &result_name,
        std::time::Duration::from_secs(90),
        true,
    )?;
    if v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
        Ok(())
    } else {
        Err(v
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("移除系统级自启结果缺少 message")
            .to_string())
    }
}
