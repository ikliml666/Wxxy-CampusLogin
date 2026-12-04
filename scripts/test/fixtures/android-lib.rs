// 测试夹具：安卓 generate_handler! 注册（含平台独有名）
fn setup() {
    builder
        .invoke_handler(tauri::generate_handler![
            protocol_cmds::ping_test,
            config_state::get_config,
            config_state::save_config,
            core_bridge_cmds::do_login,
            core_bridge_cmds::do_logout,
            battery_cmds::get_battery_optimization_info,
            face_model_cmds::face_models_state,
        ]);
}
