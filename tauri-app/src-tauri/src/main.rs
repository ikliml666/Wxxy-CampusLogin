#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// 薄 main：模块树与启动顺序全部在库内（campus_login_lib::app::entry），
// 本文件只保留 bin crate 必须自带的 windows_subsystem 属性。
// 历史坑：此前 main.rs 与 lib.rs 各声明一棵模块树，同一份源码编译两遍、
// 同一批单测跑两遍（bin harness 重复 720 个用例）；改回单棵树后 bin harness 为空。
fn main() {
    campus_login_lib::app::entry::run_desktop();
}
