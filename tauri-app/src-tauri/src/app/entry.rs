//! 桌面进程入口实现体（薄 main 的唯一落点）。
//!
//! 顺序契约——本文件的结构就是契约，改顺序前先读这六条：
//! 1. panic hook 最先注册，早于所有 helper 早退：helper 子进程 panic 也要留日志，
//!    release 下 `windows_subsystem = "windows"` 让 eprintln 不可见（见下方注释）。
//! 2. helper 四种模式早退顺序 daemon → task → register-proxy → helper：task 必须
//!    优先于 `--helper`（计划任务 worker 与单次提权共用同一 argv 前缀）。
//! 3. RTSS 预检在任何 WebView2 环境创建前。
//! 4. `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 必须在 Tokio runtime 创建前 set_var
//!    （set_var 与 worker 线程并发读 env 竞态）。
//! 5. `tauri::async_runtime::set(handle)` 在 `startup::run` 前。
//! 6. 退出序列 flush → shutdown → `shutdown_timeout(5s)`。
//!
//! 这些顺序都没有测试能兜住（都需要真实进程），只能靠本文件保持。

/// 桌面端主入口：原 `main.rs` 的全部启动逻辑。
///
/// 返回即进程正常退出（helper 各模式内部以 `std::process::exit` 结束）。
pub fn run_desktop() {
    // 注册 panic hook：panic=abort 时 hook 仍会执行，确保日志 flush
    // 使用 flush_quick（500ms 超时）避免 panic=abort 模式下阻塞进程终止 5s
    // release 模式 windows_subsystem=windows，eprintln 不可见，必须用 log_error 写入日志文件
    std::panic::set_hook(Box::new(|info| {
        crate::log_error!("panic", "进程崩溃: {}", info);
        crate::infra::logger::flush_quick();
        eprintln!("panic: {info}");
    }));

    let args: Vec<String> = std::env::args().collect();

    // 常驻提权 worker 模式：管理员身份常驻，后续提权操作经命名管道请求。
    if args.iter().any(|a| a == "--helper-daemon") {
        #[cfg(target_os = "windows")]
        {
            std::process::exit(crate::platform::elevated_daemon::run_daemon());
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::process::exit(2);
        }
    }

    // 计划任务 worker 模式：SYSTEM 主体任务拉起本 exe 处理提权请求目录，
    // 优先于 --helper 拦截（无请求/目录不存在时空转安全退出）。
    if args.iter().any(|a| a == "--helper-task") {
        std::process::exit(crate::helper::run_helper_task());
    }

    // 安装器模式：perMachine 安装时 NSIS 安装器已提权，此刻注册 SYSTEM 提权代理，
    // 运行期（含 UAC 最高档 / Administrator Protection）完全免 UAC。perUser 安装
    // 无管理员权限，直接返回非零由安装器忽略，留给运行期按需注册。
    if args.iter().any(|a| a == "--register-proxy") {
        #[cfg(target_os = "windows")]
        {
            std::process::exit(crate::helper::run_register_proxy_cli());
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::process::exit(2);
        }
    }

    // helper 模式：主进程以管理员身份重启自身执行提权操作（改 MAC / 设 DNS+DoH）。
    // 必须在 Tauri Builder / 单实例 / 托盘等装配之前拦截并退出，不进入正常应用流程。
    // 参数非法时不启动正常应用（避免 --helper 参数被误传导致正常 UI 启动）。
    match crate::helper::parse_helper_args(&args) {
        Ok(Some((op, result_path))) => {
            std::process::exit(crate::helper::run_helper(op, result_path));
        }
        Ok(None) => {}
        Err(e) => {
            eprintln!("helper 参数解析失败: {e}");
            std::process::exit(2);
        }
    }

    // RTSS(MSI Afterburner) hook 注入风险检测：在 WebView2 环境创建之前执行，
    // 结果暂存、待 startup 里 logger 就绪后留痕（详见 platform/rtss_compat.rs 模块注释：
    // 自动写排除 profile 已被 RTSS 实测忽略，这里只检测与告知）。
    #[cfg(all(desktop, target_os = "windows"))]
    crate::platform::rtss_compat::preinit_detect();

    // 必须在 Tokio runtime 创建前设置：set_var 与 worker 线程并发读 env 存在竞态
    // （std::env::set_var 非线程安全），先设 env 再起线程
    let mut browser_args = crate::platform::gpu::build_browser_args();
    // 开启 WebView2 Crashpad 转储：默认禁用（EBWebView/Crashpad/reports/ 一直为空），
    // 开启后浏览器进程崩溃落盘 minidump，与 ProcessFailed 的 Reason/ExitCode 组成完整诊断链。
    // 路径与 app_data_dir 同源（Roaming\com.campus.login，与 tauri.conf.json identifier 同步）
    if let Some(data_dir) = dirs::data_dir() {
        let dump_dir = data_dir.join("com.campus.login").join("crashdumps");
        let _ = std::fs::create_dir_all(&dump_dir);
        browser_args.push_str(&format!(
            " --enable-crash-reporter --crash-dumps-dir=\"{}\"",
            dump_dir.display()
        ));
    }
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", &browser_args);

    let core_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);

    let runtime = crate::app::startup::build_runtime(core_count);
    let handle = runtime.handle().clone();
    tauri::async_runtime::set(handle);
    crate::app::startup::run(core_count);
    crate::infra::logger::flush();
    crate::infra::logger::shutdown();
    runtime.shutdown_timeout(std::time::Duration::from_secs(5));
}
