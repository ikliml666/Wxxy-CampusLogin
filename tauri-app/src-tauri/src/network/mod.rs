pub mod adapter;
pub mod adapter_cache;
// 安卓 SO_BINDTODEVICE 物理网卡旁路:纯函数(能力分类/接口过滤)全平台编译供桌面单测,
// socket 探测/TCP 连接/HTTP 通道仅 Android 编译(桌面零编译、零行为变化)
pub mod bound_socket;
pub mod client;
pub mod dhcp;
pub mod discovery;
pub mod dns;
pub mod dns_setup;
pub mod ip_conflict;
pub mod quality;
pub mod subnet;
pub mod timing;

// 从源模块直接 re-export（消除 adapter.rs 中转层，与职责迁移后的结构对齐）
pub use discovery::{
    Adapter, AdapterDetail, DisabledAdapter,
    is_blacklisted,
};
pub use dhcp::dhcp_renew_wired_only;
// MAC 重置链路依赖注册表/提权,仅桌面 GUI 构建
#[cfg(all(target_os = "windows", desktop, feature = "desktop-app"))]
pub use dhcp::{dhcp_release_renew_all, dhcp_release_renew_single};
// 非 Windows 或无 GUI 的 core 构建:存根版(skipped 语义),供 failure_tracker 跨平台调用
#[cfg(any(not(target_os = "windows"), not(feature = "desktop-app")))]
pub use dhcp::dhcp_release_renew_single;
pub use subnet::{
    check_gateway_reachable_from, check_gateway_reachable_from_with_timeout,
    get_wireless_ssid, get_wired_network_profile,
};

// adapter.rs 原生符号（适配器选择职责）
pub use adapter::{
    resolve_adapter_names, select_adapter_for_quality, filter_operation_adapters,
    find_by_name, find_with_valid_ip, find_dual_adapters,
    is_secondary_adapter_enabled,
};
// 需要 AppHandle 的续租入口：仅桌面 GUI 构建
#[cfg(all(desktop, feature = "desktop-app"))]
pub use adapter::ensure_ethernet_ip_for_login;

pub use adapter_cache::{
    get_adapters_cached, get_adapters_cached_async, get_adapters_force,
    get_adapter_details_cached,
    get_all_adapters_cached,
    wait_for_adapter,
};
// 适配器启用走 netsh+提权,仅桌面 GUI 构建
#[cfg(all(desktop, feature = "desktop-app"))]
pub use adapter_cache::enable_adapter;

pub use client::update_portal_url;

#[cfg(feature = "desktop-app")]
pub use quality::check_network_quality_async;
