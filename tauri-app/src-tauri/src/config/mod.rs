pub mod check_window;
pub mod model;
pub mod night_switch;
pub mod outbound_switch;
pub mod schedule;
pub mod scheduled_tick;
pub mod validate;
pub mod wifi_curfew;

// 配置落盘依赖 AppHandle 的 app_data_dir：桌面 GUI 专属，core 构建不编译
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod persist;

pub use model::Config;
