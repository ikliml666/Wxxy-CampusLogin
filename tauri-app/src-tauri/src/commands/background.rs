use tauri::{AppHandle, State};
use crate::infra::command_context::CommandContext;
use crate::infra::state::{AppState, CommandResult};
use crate::monitor::watcher;

#[tauri::command]
pub fn start_background_check(app_handle: AppHandle, state: State<'_, AppState>) -> Result<CommandResult, String> {
    let ctx = CommandContext::new(&app_handle, &state);
    watcher::start_background_check_inner(ctx.app, ctx.state)
}

#[tauri::command]
pub fn stop_background_check(_state: State<'_, AppState>, app_handle: AppHandle) -> Result<CommandResult, String> {
    let s = CommandContext::from_app(&app_handle);
    s.task_manager.cancel("background_check");
    // 审计 A9：一次性检测也走 task_manager 注册（background_check_once），
    // 停止时一并取消
    s.task_manager.cancel("background_check_once");
    if let Err(e) = super::config_cmd::mutate_config_and_save(&app_handle, &s, |cfg| {
        cfg.enable_background_check = false;
        Ok(())
    }) {
        crate::log_warn!("background", "保存停止检测配置失败: {}", e);
    }
    Ok(CommandResult::ok_msg("后台检测已停止"))
}

#[tauri::command]
pub fn trigger_background_check(_state: State<'_, AppState>, app_handle: AppHandle) -> Result<CommandResult, String> {
    let s = CommandContext::from_app(&app_handle);
    if s.tasks.is_checking.is_active() {
        return Ok(CommandResult::err("检测正在进行中"));
    }
    // 审计 A9：改走统一注册入口——检测任务经 task_manager 注册运行，
    // 取消令牌全程可达（旧实现取不到周期任务令牌时新建孤儿令牌，不可取消）
    // 手动触发用 Manual：校园网检测静默期（暂停时段）内照常刷新状态，只是不自动登录
    crate::monitor::background_task::spawn_background_check_once_with(
        &app_handle,
        crate::monitor::background_check::CheckTrigger::Manual,
    );
    Ok(CommandResult::ok_msg("已触发后台检测"))
}

/// `adapters` 由调用方提供（如 get_init_data 已取好的快照），避免本函数内部
/// 再全量取一次适配器并 clone 整个 Vec；无现成快照的调用方先自行
/// `get_adapters_cached()`（失败按空切片处理，行为与原失败分支一致）。
pub fn get_background_status_value(state: &AppState, _app_handle: &AppHandle, adapters: &[crate::network::Adapter]) -> serde_json::Value {
    let config = state.config.load_full();
    let running = state.task_manager.is_running("background_check");
    // 单次原子快照，避免多次 load 拼出跨时刻不一致的状态
    let snap = state.network.load();
    let server_avail = snap.server_available;

    let adapter_statuses = {
        let mut adapter_statuses = Vec::new();
        let a1_online = snap.last_a1_online;

        {
            let (adapter1_name, adapter2_name) = crate::network::resolve_adapter_names(adapters, &config);

            if let Some(a1) = crate::network::find_by_name(adapters, &adapter1_name) {
                if a1.ip.is_empty() {
                    adapter_statuses.push(watcher::adapter_disconnected_entry(&adapter1_name, a1.wireless));
                } else {
                    adapter_statuses.push(watcher::adapter_status_entry(&adapter1_name, &a1.ip, a1.wireless, a1_online, if a1_online { "已在线" } else { "未在线" }));
                }
            } else if !adapter1_name.is_empty() {
                adapter_statuses.push(watcher::adapter_disabled_entry(&adapter1_name));
            }

            if crate::network::is_secondary_adapter_enabled(&config, &adapter2_name) {
                let a2_online_state = snap.last_a2_online;
                if let Some(a2) = crate::network::find_by_name(adapters, &adapter2_name) {
                    if a2.ip.is_empty() {
                        adapter_statuses.push(watcher::adapter_disconnected_entry(&adapter2_name, a2.wireless));
                    } else {
                        adapter_statuses.push(watcher::adapter_status_entry(&adapter2_name, &a2.ip, a2.wireless, a2_online_state, if a2_online_state { "已在线" } else { "未在线" }));
                    }
                } else {
                    adapter_statuses.push(watcher::adapter_disabled_entry(&adapter2_name));
                }
            }
        }

        serde_json::Value::Array(adapter_statuses)
    };

    let any_online = adapter_statuses.as_array().map(|arr| arr.iter().any(|s| s["online"].as_bool().unwrap_or(false))).unwrap_or(false);

    let check_count = snap.background_check_count;
    let current_ssid = snap.current_ssid.clone();
    let on_campus = snap.on_campus_network;
    // 实际生效间隔：巡检每拍写入（含成功退避/轻量化），未跑过时回落到设置值。
    // 面板据此显示真实节奏，用户设置值只是基准。
    let (effective_ms, reason_code) = state.check.background_interval();
    let effective_interval = if effective_ms > 0 { effective_ms } else { config.background_check_interval };
    let interval_reason = crate::monitor::dynamic_interval::IntervalReason::from_code(reason_code).as_str();

    serde_json::json!({
        "serverAvailable": server_avail,
        "loginPreparationMode": config.auto_login_on_preparation,
        "checkCount": check_count,
        "isRunning": running,
        "interval": config.background_check_interval,
        "effectiveInterval": effective_interval,
        "intervalReason": interval_reason,
        "enabled": config.enable_background_check,
        "adapterStatuses": adapter_statuses,
        "online": any_online,
        "currentSsid": current_ssid.as_ref(),
        "onCampusNetwork": on_campus,
        "enableNetworkNameCheck": config.enable_network_name_check,
        "requiredNetworkName": config.required_network_name,
        "campusWifi": serde_json::Value::Null,
        "campusWired": serde_json::Value::Null,
        "a1OnCampus": serde_json::Value::Null,
        "a2OnCampus": serde_json::Value::Null,
        "a1CampusMessage": serde_json::Value::Null,
        "a2CampusMessage": serde_json::Value::Null,
    })
}

#[tauri::command]
pub async fn get_background_status(app_handle: AppHandle) -> Result<serde_json::Value, String> {
    let state = CommandContext::from_app(&app_handle);
    let adapters = crate::network::get_adapters_cached().unwrap_or_default();
    Ok(get_background_status_value(&state, &app_handle, &adapters))
}

