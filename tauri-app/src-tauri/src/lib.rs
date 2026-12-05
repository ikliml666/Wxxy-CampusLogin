// 跨平台协议核心:安卓端(path 依赖)唯一可见面,保持无桌面依赖
//
// core（--no-default-features）组合下桌面 GUI 专属函数被 cfg 掉，其私有 helper/
// 常量失去唯一调用者；它们仍是默认构建的活跃代码，所以只在本组合允许 dead_code，
// 不逐项铺 cfg_attr、也不改默认构建的警告口径。
#![cfg_attr(not(feature = "desktop-app"), allow(dead_code))]
pub mod account; // 仅 crypto 子模块,内部 cfg(windows) 分支;config/persist 引用所需
pub mod auth;
pub mod campus; // 校园网判定纯规则层,双端(桌面 monitor / 安卓 campus_detect)共用
pub mod config;
pub mod infra;
pub mod network;
pub mod platform; // mod.rs 内部已按文件拆分:console_output/core_autostart 无 Tauri,其余 desktop-app
pub mod self_service;
pub mod vpn; // WebVPN 协议核心(移植自 Wxxy-CampusHub 2026-10-25):包装/会话/CAS/路由
pub mod version; // 版本号比较纯函数,桌面更新检查与安卓 APK 更新共用(update 模块为桌面门控)

// 桌面 GUI 壳:托盘/窗口/命令/监控/提权/更新。
//
// 门控条件是 `all(desktop, feature = "desktop-app")` 而非仅 `desktop`：Windows 上
// `desktop` 由 tauri-build 的 cfg_alias 恒为 true，单靠它无法区分「桌面 GUI 构建」
// 与「无头核心构建」。campus-login-core 以 --no-default-features 构建时这些模块
// 整体不声明，Tauri 及其插件作为 optional 依赖完全不进入依赖解析
// （验证见 tests/core_dependency_boundary.rs 与 cargo tree -i tauri）。
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod app;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod commands;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod helper;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod monitor;
#[cfg(all(desktop, feature = "desktop-app"))]
pub mod update;
