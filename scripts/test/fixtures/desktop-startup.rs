// 测试夹具：桌面 generate_handler! 注册
// 覆盖：属性宏 #[cfg(...)] 内的方括号、路径末段取命令名、尾随逗号
fn setup() {
    builder
        .invoke_handler(tauri::generate_handler![
            crate::commands::config_cmd::get_config,
            #[cfg(target_os = "windows")]
            crate::commands::config_cmd::save_config,
            crate::commands::login::do_login,
            crate::commands::login::do_logout,
            crate::commands::system::set_log_level,
        ]);
}
