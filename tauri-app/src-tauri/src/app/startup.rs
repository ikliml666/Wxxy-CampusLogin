use tauri::{Manager, WindowEvent};
use crate::infra::command_context::CommandContext;
use crate::infra::state::AppState;

/// 构建 Tokio runtime
pub fn build_runtime(core_count: usize) -> tokio::runtime::Runtime {
    let worker_threads = core_count.clamp(2, 8);
    let max_blocking_threads = (core_count * 4).clamp(8, 64);

    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_threads)
        .max_blocking_threads(max_blocking_threads)
        .thread_name("campus-worker")
        .enable_all()
        .build()
        .unwrap_or_else(|e| {
            eprintln!("Failed to create Tokio runtime: {e}");
            std::process::exit(1);
        })
}

/// 运行 Tauri 应用
pub fn run(core_count: usize) {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, shortcut, event| {
                crate::app::shortcut::handle_shortcut_event(app, shortcut, event);
            })
            .build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if app.get_webview_window("main").is_some() {
                crate::app::window::show_or_rebuild_main(app);
            } else {
                // 窗口可能尚未创建（NSIS安装器自动启动）或已被轻量化销毁，
                // 延迟后统一走重建入口（入口幂等：窗口在则显示、不在则重建）
                let app_h = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    crate::app::window::show_or_rebuild_main(&app_h);
                });
            }
        }))
        .manage(AppState::new())
        .setup(move |app| {
            setup_app(app, core_count)
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                crate::app::shutdown::handle_window_close_event(window, event);
            }
            #[cfg(target_os = "windows")]
            if matches!(event, WindowEvent::Focused(_)) {
                crate::app::window::handle_window_focus_event(window, event);
            }
            #[cfg(target_os = "windows")]
            if matches!(event, WindowEvent::Resized(_)) {
                crate::app::window::handle_window_resized_event(window, event);
            }
        })
        .invoke_handler(tauri::generate_handler![
            crate::commands::config_cmd::get_config,
            crate::commands::config_cmd::show_window,
            crate::commands::config_cmd::save_config,
            crate::commands::config_cmd::export_config,
            crate::commands::config_cmd::import_config,
            crate::commands::login::do_login,
            crate::commands::login::do_logout,
            crate::commands::network_cmd::get_adapters,
            crate::commands::network_cmd::get_adapter_details,
        crate::commands::network_cmd::get_adapter_traffic,
            crate::commands::network_cmd::check_campus_status,
            crate::commands::network_cmd::check_portal_status,
            crate::commands::network_cmd::enable_adapter,
            crate::commands::network_cmd::disable_adapter,
            crate::commands::network_cmd::set_outbound_night_target,
            crate::commands::network_cmd::get_internet_status,
            crate::commands::network_cmd::list_saved_wifi_networks,
            crate::commands::network_cmd::get_current_wifi_ssid,
            crate::commands::network_cmd::dhcp_renew_all,
            crate::commands::network_cmd::dhcp_release_renew,
            crate::commands::network_cmd::dhcp_release_renew_adapter,
            crate::commands::network_cmd::check_network_quality,
            crate::commands::network_cmd::start_latency_test,
            crate::commands::network_cmd::stop_latency_test,
            crate::commands::network_cmd::check_dns_doh_status,
            crate::commands::network_cmd::setup_dns_doh,
            crate::commands::network_cmd::reset_dns,
            crate::commands::network_cmd::outbound_switch_now,
            crate::commands::network_cmd::outbound_restore_now,
            crate::commands::network_cmd::outbound_switch_to,
            crate::commands::network_cmd::get_adapter_metrics,
            crate::commands::network_cmd::set_adapter_metric,
            crate::commands::network_cmd::get_current_outbound_name,
            crate::commands::account::list_accounts,
            crate::commands::account::switch_account,
            crate::commands::account::rename_account,
            crate::commands::account::save_current_as_account,
            crate::commands::account::create_account,
            crate::commands::account::delete_account,
            crate::commands::account::get_active_account,
            crate::commands::background::start_background_check,
            crate::commands::background::stop_background_check,
            crate::commands::background::trigger_background_check,
            crate::commands::background::get_background_status,
            crate::commands::system::set_auto_launch,
            crate::commands::system::set_core_autostart,
            crate::commands::system::get_core_autostart,
            crate::commands::system::set_notification_enabled,
            crate::commands::system::cancel_auto_exit,
            crate::commands::system::minimize_window,
            crate::commands::system::close_window,
            crate::commands::system::open_external,
            crate::commands::system::get_logs,
            crate::commands::system::clear_logs,
            crate::commands::system::get_init_data,
            crate::commands::system::render_heartbeat,
            crate::commands::system::set_log_retention_days,
            crate::commands::system::export_diagnostics,
            crate::commands::system::notify_window_ready,
            crate::commands::updater::check_update,
            crate::commands::updater::download_update,
            crate::commands::updater::cancel_download_update,
            crate::commands::updater::install_update,
            crate::commands::updater::get_mirror_urls,
            crate::commands::self_service::bind_operator,
            crate::commands::self_service::query_bind_status,
            crate::commands::self_service::verify_windows_identity,
            crate::commands::self_service::reveal_operator_credential,
            crate::commands::self_service::query_self_dashboard,
            crate::commands::self_service::query_self_online_log,
            crate::commands::self_service::self_offline_session,
            crate::commands::self_service::change_self_password,
            crate::commands::vpn::vpn_save_credential,
            crate::commands::vpn::vpn_credential_status,
            crate::commands::vpn::vpn_clear_credential,
            crate::commands::vpn::set_self_service_via_vpn,
            crate::commands::vpn::vpn_test_connection,
            crate::commands::vpn::vpn_verify_credential,
            crate::commands::system::set_log_level,
        ]);

    let app = app.build(tauri::generate_context!()).unwrap_or_else(|e| {
        crate::log_error!("startup", "TAURI 构建错误: {}", e);
        crate::infra::logger::flush();
        std::process::exit(1);
    });
    app.run(|_app, event| match event {
        tauri::RunEvent::ExitRequested { api, .. } => {
            // 仅拦截「轻量化关闭导致最后一个窗口销毁」的隐式退出：
            // 托盘退出（graceful_exit，is_quitting=true）与系统关机不拦截
            let expecting = crate::app::lightweight::take_lightweight_exit_guard();
            let is_quitting = _app
                .try_state::<crate::infra::state::AppState>()
                .map(|s| s.exit.is_quitting.load(std::sync::atomic::Ordering::Acquire))
                .unwrap_or(false);
            if crate::app::lightweight::should_prevent_exit(expecting, is_quitting) {
                api.prevent_exit();
                crate::log_info!("lightweight", "已拦截最后一个窗口销毁触发的进程退出，轻量化常驻");
            } else {
                // 系统关机/注销路径不经过 shutdown_and_exit：窗口还在时补抓一次几何，
                // 窗口已销毁（轻量化常驻后被系统关闭）则沿用上次落盘值
                crate::app::lightweight::persist_window_geometry(_app);
            }
        }
        // 主进程退出：通知常驻提权 worker 一并退出，不在用户注销后残留管理员进程
        tauri::RunEvent::Exit => {
            #[cfg(target_os = "windows")]
            crate::platform::elevated_daemon::shutdown();
        }
        _ => {}
    });
}

fn setup_app(app: &mut tauri::App, core_count: usize) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir().unwrap_or_else(|_| {
        dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."))
    });
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        crate::log_warn!("main", "创建数据目录失败: {}", e);
    }

    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    // per-machine 安装到 Program Files 时安装目录不可写，日志会静默丢失（writer=None）；
    // 先探测安装目录 logs 可写，失败则 fallback 到用户数据目录
    let install_log_dir = install_dir.join("logs");
    let log_dir = if std::fs::create_dir_all(&install_log_dir).is_ok()
        && std::fs::write(install_log_dir.join(".log_probe"), b"").is_ok()
    {
        let _ = std::fs::remove_file(install_log_dir.join(".log_probe"));
        install_log_dir
    } else {
        let fallback = data_dir.join("logs");
        let _ = std::fs::create_dir_all(&fallback);
        crate::log_warn!("startup", "安装目录日志不可写，回退到数据目录: {:?}", fallback);
        fallback
    };

    let config = {
        // 先完成 logger 初始化，再加载 config，避免 config 加载日志丢失
        if let Err(e) = crate::infra::logger::init_logger_with_tag(log_dir.clone(), "app") {
            eprintln!("Logger 初始化失败: {e}");
        }
        let app_handle = app.handle().clone();
        crate::commands::config_cmd::load_config_from_disk_or_default(&app_handle)
    };

    // 系统网络变更 → 前端事件（用户在系统设置里启用/禁用网卡、改跃点、DHCP 换地址
    // 都会立即反映到界面，不再等 60s 兜底轮询）
    crate::platform::net_notify::watch_network_changes(app.handle().clone());
    crate::log_info!("startup", "应用启动, CPU核心: {}, 安装目录: {:?}, 日志目录: {:?}", core_count, install_dir, log_dir);
    crate::log_info!("app", "应用启动, 版本: v{}", env!("APP_VERSION"));

    // RTSS hook 冲突预防：实际处理已提前到 main 入口（WebView2 环境创建之前，见 main.rs）——
    // 实测放在 setup 里为时已晚（浏览器进程已创建，6 个 WebView2 进程中 3 个已被注入）。
    // 此处只把那次处理的结果留痕（logger 此时才就绪）；Program Files 下需管理员权限，
    // 失败仅告警不影响启动（安装期由 NSIS POSTINSTALL hook 以管理员身份静默兜底）
    #[cfg(all(desktop, target_os = "windows"))]
    crate::platform::rtss_compat::log_preinit_outcome();
    // 浏览器参数在 main 极早期设置（先于 logger），此处补记 env 实际值（含 crash 转储参数）
    crate::log_info!(
        "gpu",
        "WebView2 浏览器参数: {}",
        std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_else(|_| "<未设置>".into())
    );

    let state = CommandContext::from_app(app.handle());

    state.config.store(config.clone());
    crate::network::update_portal_url(&config.portal_url);

    // 恢复上次窗口几何（物理像素口径，轻量化/托盘退出前落盘）；窗口此刻
    // visible(false)，设置位置不产生可见闪烁。离屏（拔显示器/分辨率变化）
    // 回退 tauri.conf 的居中默认。
    if let Some(window) = app.get_webview_window("main") {
        match crate::app::lightweight::load_geometry(app.handle()) {
            Some(geo) => {
                let monitors = crate::app::lightweight::available_monitor_rects(app.handle());
                match crate::app::lightweight::restore_geometry(&window, &geo, &monitors) {
                    Ok(maximized) => {
                        crate::log_info!(
                            "startup",
                            "已恢复上次窗口位置: ({}, {}) {}x{}{}",
                            geo.x,
                            geo.y,
                            geo.width,
                            geo.height,
                            if maximized { "（最大化）" } else { "" }
                        );
                        // 回填基准几何：首次启动后直接最大化时才有普通几何可沿用
                        crate::app::lightweight::remember_geometry(geo);
                        if maximized {
                            // 窗口尚未显示：show 后再 maximize，避免提前显示或清掉最大化
                            crate::app::lightweight::request_maximize_on_show();
                        }
                    }
                    Err(reason) => {
                        crate::log_warn!("lightweight", "未恢复上次窗口位置（{}），保持居中默认", reason);
                        // 默认尺寸按大屏定，小屏上等比缩进工作区再记录几何
                        crate::app::lightweight::fit_default_window(&window);
                        crate::app::lightweight::capture_geometry(&window);
                    }
                }
            }
            None => {
                crate::app::lightweight::fit_default_window(&window);
                crate::app::lightweight::capture_geometry(&window);
            }
        }
    }

    // 历史缺陷：logRetentionDays 仅保存不生效，重启后日志保留天数回退默认 7 天，
    // 直到用户再次进入日志面板触发 set_log_retention_days。启动时按配置应用。
    // set 应用时即触发一次按天清理（见 logger），重装/升级后旧日志首次启动即被清。
    crate::infra::logger::set_log_retention_days(config.log_retention_days);
    // 日志等级以配置为准（默认 warning）：init_logger 用默认等级起步，
    // 读到配置后立即应用，比等用户打开日志面板再切换可靠
    crate::infra::logger::apply_config_level(&config.log_level);
    crate::infra::logger::apply_module_levels(&config.log_module_levels);

    // 静默启动（开机自启 + 启动时隐藏）：窗口 visible(false) 起步本就不显示，
    // 兜底显示线程与前端 show_window 都须知道「这是用户要的隐藏」，否则被当成
    // 启动黑屏强行拉前台（v2.4.2 强拉缺陷）
    let silent_start =
        config.hidden_start && std::env::args().any(|a| a == "--autostart");
    if silent_start {
        crate::app::window::mark_hidden_by_design(true);
        crate::log_info!("startup", "静默启动：主窗口保持隐藏，后台完成启动任务");
    }

    crate::app::tray::build_tray(app.handle(), &install_dir)?;

    let app_h = app.handle().clone();
    if let Err(e) = crate::monitor::adapter_watch::start_adapter_watch(&app_h) {
        crate::log_warn!("startup", "启动适配器监听失败: {}", e);
    }
    if let Err(e) = crate::network::adapter_cache::start_cache_refresh_task(&state.task_manager) {
        crate::log_warn!("startup", "启动适配器缓存后台刷新失败: {}", e);
    }

    crate::update::updater::start_update_check_loop(&app_h);
    // 启动期兜底清理 %TEMP%/campus-login-update 残留安装包：schedule_update_cleanup
    // 的 24h 定时挂在进程 runtime 上，用户提前退出即失效（见 updater.rs 注释）
    crate::update::updater::cleanup_stale_update_dir();

    crate::monitor::watcher::run_startup_tasks(&app_h);

    // WebView2 运行时版本记录（白屏诊断证据链第一环）+ ProcessFailed 崩溃订阅
    // （2026-09-11：渲染/浏览器进程崩溃由事件驱动立即恢复，不再只能等心跳超时推断）
    crate::app::webview_recovery::record_webview2_runtime_version();
    #[cfg(target_os = "windows")]
    crate::app::webview_recovery::subscribe_process_failed(&app_h);

    crate::app::heartbeat::spawn_heartbeat_thread(app_h.clone());
    crate::app::heartbeat::spawn_window_safety_thread(app_h);

    // GPU/刷新率检测预热（后台线程）：get_init_data 关键路径读取缓存即可，
    // 首次 DXGI 枚举的耗时不阻塞前端拿到配置（2026-09-06 启动流程优化）
    std::thread::Builder::new()
        .name("gpu-warmup".into())
        .spawn(|| {
            let info = crate::platform::gpu::detect_gpu_info();
            let rate = crate::platform::gpu::detect_display_refresh_rate();
            crate::log_info!("startup", "GPU 预热完成: {} {}Hz", info.model, rate);
        })
        .map_err(|e| crate::log_warn!("startup", "GPU 预热线程启动失败: {e}"))
        .ok();

    Ok(())
}
