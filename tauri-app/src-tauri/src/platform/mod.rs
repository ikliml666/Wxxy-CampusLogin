// 跨平台:控制台输出解码(协议响应/子网查询共用,安卓侧同样需要 GBK 解码)
pub mod console_output;

// 未登录 Windows 的系统级自动登录（无头核心）：
// - core_autostart：模型/路径/适配器选择，**无 Tauri、无 helper 依赖**（core bin 直接用）
// - core_autostart_app：AppHandle 适配（注册/刷新/指纹），仅桌面 GUI 构建
#[cfg(all(desktop, target_os = "windows"))]
pub mod core_autostart;
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod core_autostart_app;

// 桌面 GUI 专属（Windows 为主）：安卓 target 与无头 core 构建都不编译。
// 门控用 all(desktop, feature = "desktop-app")——Windows 上 desktop 恒为 true，
// 必须叠加 feature 才能在 --no-default-features 的 core 构建里排除 Tauri 面。
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod autostart;
// Windows 效率模式（EcoQoS）：轻量化模式期间启用，非 Windows 为空实现
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod ecoqos;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod dns_config;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod elevation;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod gpu;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod helper_spawn;
// 计划任务提权代理（SYSTEM 主体哑任务 + 请求文件协议）：提权通道的首选层
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod task_proxy;
// 常驻提权 worker（命名管道）：提权一次后进程常驻，通道首选层
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod elevated_daemon;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod identity;
// 接口跃点读写（夜间出站切换）：全量 Win32 IpHelper，仅 Windows
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod metric;
// 接口累计收发字节（适配器条目流量显示）：GetIfTable2，仅 Windows
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod if_stats;
// 路由级切换验证（GetBestRoute，夜间出站切换完成后校验禁用效果）：仅 Windows
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod best_route;
/// 系统网络变更通知：非 Windows 平台是空实现，故不在此门控（文件内按平台分支）
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod net_notify;
// IPv4 路由表读取 + 四元组精确删除（清理历史兜底路由）：仅 Windows
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod route_table;
// ICMP 绑源探测（IcmpSendEcho2Ex，网关可达性判定）：仅 Windows
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod icmp_probe;
// 绑源 TCP connect 探测（校园判定补「明确拒绝」应答）：桌面
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod tcp_probe;
// RTSS(MSI Afterburner) hook 注入致 WebView 白屏崩溃的预防(写排除 profile)
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod rtss_compat;
#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod toast;
// 隐藏/最小化后的工作集回收（SetProcessWorkingSetSize；非 Windows 空实现）
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod memory_trim;
