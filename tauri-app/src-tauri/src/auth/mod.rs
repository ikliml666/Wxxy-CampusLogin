// failure_tracker 以 AppState（桌面 AppState）为参数：桌面 GUI 构建专属。
// 核心协议面（portal/protocol）不依赖它。
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod failure_tracker;
pub mod portal;
pub mod protocol;

// 依赖桌面适配器发现(GetAdaptersAddresses) 或 AppHandle，桌面 GUI 构建才编译
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod dual_adapter_executor;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod session;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod service;
