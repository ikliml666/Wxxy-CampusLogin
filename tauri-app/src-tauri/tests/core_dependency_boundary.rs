//! 无头核心的依赖边界守卫：core 构建（--no-default-features）不得解析 Tauri。
//!
//! 两类断言必须同时存在：
//! - 静态断言（本文件绝大多数）：防回归**写法**（谁把 optional 去掉、谁给 core bin
//!   加 required-features、谁让 core_autostart 重新引用 tauri/helper）；
//! - 命令断言 no_default_features_keeps_tauri_out_of_normal_tree：真跑 cargo tree，
//!   静态断言不能代替依赖图事实。
//!
//! 已知边界：tauri-build 位于 [build-dependencies] 且非 optional，core 构建仍会编译它
//! （关闭 desktop-app 时不会被执行，见 build.rs 条件分支）；本文件只声称
//! 「normal 依赖树无 tauri」，不声称「全构建图无 tauri」。

use std::process::Command;

/// Windows runner 按 CRLF checkout 源码，多行字面量里的 \n 会与 \r\n 失配。
/// 只在读取入口归一化行尾，断言原文与严格性不变。
fn lf(src: &str) -> String {
    src.replace("\r\n", "\n")
}

fn manifest() -> String {
    lf(include_str!("../Cargo.toml"))
}

fn bin_section(name: &str) -> String {
    manifest()
        .split("[[bin]]")
        // 跳过 [package] 头部：它的 name 是包名，与 bin 名相同会误命中
        .skip(1)
        .map(str::to_string)
        .find(|s| s.contains(&format!("name = \"{name}\"")))
        .unwrap_or_else(|| panic!("Cargo.toml 缺少 [[bin]] {name}"))
}

#[test]
fn tauri_and_plugins_are_optional_behind_desktop_app_feature() {
    let m = manifest();
    assert!(
        m.contains(r#"default = ["desktop-app"]"#),
        "desktop-app 必须是默认 feature（桌面/安卓/常规 cargo test 仍按 GUI 构建）"
    );
    for dep in [
        "tauri",
        "tauri-plugin-notification",
        "tauri-plugin-shell",
        "tauri-plugin-autostart",
        "tauri-plugin-global-shortcut",
        "tauri-plugin-single-instance",
        "webview2-com",
        "webview2-com-sys",
    ] {
        let line = m
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("{dep} =")))
            .unwrap_or_else(|| panic!("Cargo.toml 缺少依赖 {dep}"));
        assert!(
            line.contains("optional = true"),
            "{dep} 必须 optional，否则 core 构建仍会解析它: {line}"
        );
        assert!(
            m.contains(&format!("\"dep:{dep}\"")),
            "desktop-app feature 必须显式包含 dep:{dep}"
        );
    }
}

#[test]
fn core_bin_has_no_required_features_and_main_bin_is_gated() {
    let core = bin_section("campus-login-core");
    assert!(
        !core.contains("required-features"),
        "core bin 不得有 required-features：--no-default-features 必须能直接构建它"
    );
    let main = bin_section("campus-login");
    assert!(
        main.contains(r#"required-features = ["desktop-app"]"#),
        "桌面主 bin 必须要求 desktop-app，避免无 Tauri 时静默产出空壳"
    );
}

#[test]
fn desktop_shell_modules_are_feature_gated_in_lib_rs() {
    let source = lf(include_str!("../src/lib.rs"));
    for module in ["app", "commands", "helper", "monitor", "update"] {
        let needle = format!(
            r##"#[cfg(all(desktop, feature = "desktop-app"))]
pub mod {module};"##
        );
        assert!(
            source.contains(&needle),
            "lib.rs 的 {module} 必须以 all(desktop, feature = desktop-app) 门控"
        );
    }
    assert!(
        source.contains(r#"#![cfg_attr(not(feature = "desktop-app"), allow(dead_code))]"#),
        "core 组合的 dead_code 口径应集中声明在 lib.rs"
    );
}

#[test]
fn platform_core_autostart_stays_outside_the_gui_feature() {
    let source = lf(include_str!("../src/platform/mod.rs"));
    let core_line = source
        .lines()
        .position(|l| l.trim() == "pub mod core_autostart;")
        .expect("platform/mod.rs 缺少 core_autostart");
    let gate = source.lines().nth(core_line.saturating_sub(1)).unwrap_or("");
    assert!(
        !gate.contains("desktop-app"),
        "core_autostart 必须无 desktop-app 门控（core bin 直接引用它）: {gate}"
    );
    assert!(
        source.contains(r##"#[cfg(all(desktop, target_os = "windows", feature = "desktop-app"))]
pub mod core_autostart_app;"##),
        "core_autostart_app（AppHandle 适配）必须随 desktop-app 门控"
    );
}

#[test]
fn core_autostart_model_has_no_tauri_dependency() {
    let source = include_str!("../src/platform/core_autostart.rs");
    assert!(
        !source.contains("tauri::"),
        "core_autostart.rs 不得重新引入 Tauri；AppHandle 适配放 core_autostart_app.rs"
    );
    assert!(
        !source.contains("crate::helper"),
        "core_autostart.rs 不得依赖 helper（提权通道属 GUI 侧）：提权开关已迁到 core_autostart_app.rs"
    );
    assert!(
        source.contains("pub fn program_data_dir()"),
        "ProgramData 解析必须是 core 侧单点（helper::proxy_base_dir 复用它）"
    );
    assert!(
        source.contains("SHGetKnownFolderPath"),
        "ProgramData 解析必须保留系统权威来源（不能退化为只读环境变量）"
    );
}

#[test]
fn gui_side_owns_the_elevated_toggles() {
    let core = include_str!("../src/platform/core_autostart.rs");
    assert!(
        !core.contains("pub fn enable_core_autostart"),
        "提权开关不得留在无 Tauri 的 core 模型层"
    );
    let app = include_str!("../src/platform/core_autostart_app.rs");
    for f in ["pub fn enable_core_autostart", "pub fn disable_core_autostart"] {
        assert!(app.contains(f), "core_autostart_app.rs 应提供 {f}");
    }
}

#[test]
fn build_script_skips_tauri_build_without_the_gui_feature() {
    let source = include_str!("../build.rs");
    assert!(
        source.contains("CARGO_FEATURE_DESKTOP_APP"),
        "build.rs 必须按 desktop-app 条件化 tauri_build::build()（无 tauri 依赖时它会 panic）"
    );
    assert!(
        source.contains("rustc-cfg=desktop"),
        "关闭 desktop-app 时要自行注入 desktop cfg（复刻 tauri-build 的 cfg_alias）"
    );
}

#[test]
fn android_shared_surface_uses_feature_only_gating() {
    // 安卓 crate 走 path 依赖并调用这些符号；若按 all(desktop, ...) 门控，安卓
    // （desktop=false）会直接编译失败——这里钉住「共用面只按 feature 门控」。
    let quality = lf(include_str!("../src/network/quality.rs"));
    assert!(
        quality.contains("#[cfg(feature = \"desktop-app\")]\npub async fn check_network_quality_async("),
        "check_network_quality_async 是安卓共用面，不得叠 desktop 门控"
    );
    let logger = lf(include_str!("../src/infra/logger.rs"));
    for f in ["pub fn read_recent_logs(", "pub fn clear_logs("] {
        let needle = format!("#[cfg(feature = \"desktop-app\")]\n{f}");
        assert!(
            logger.contains(&needle),
            "{f} 是安卓共用面（system_cmds 调用），不得叠 desktop 门控"
        );
    }
}
/// 启动入口守卫：main.rs 必须是薄入口，把模块树与测试全留在 lib/集成测试。
///
/// 历史回归是 main.rs 与 lib.rs 各声明一棵模块树，同一批 lib 用例在 bin harness
/// 重复执行（720 个），thin main 后 bin harness 为 0。cargo test 全绿不会拦住
/// 把 `#[cfg(test)]` 写回 main.rs，所以这里钉住「薄入口」这一事实。
#[test]
fn main_bin_stays_thin_without_its_own_test_tree() {
    let main = include_str!("../src/main.rs");
    assert!(
        !main.contains("#[cfg(test)]"),
        "main.rs 不得声明 #[cfg(test)]：模块树与测试应留在 lib 与集成测试，否则 bin harness 重复运行整套用例"
    );
    assert!(
        !main.contains("mod app;"),
        "main.rs 不得重新声明桌面模块树（应调用 campus_login_lib::app::entry::run_desktop）"
    );
}

/// 命令级验证：no-default-features 下 tauri 不在 normal 依赖树。
///
/// 这是「core 不依赖 Tauri」的硬证据之一——上面的静态断言只能防回归写法。
/// cargo tree -i tauri 在包不存在时以非零退出并输出 did not match any packages。
#[test]
fn no_default_features_keeps_tauri_out_of_normal_tree() {
    let out = Command::new(env!("CARGO"))
        .args(["tree", "-e", "normal", "--no-default-features", "-i", "tauri"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree 无法执行");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !out.status.success(),
        "no-default-features 时 tauri 仍出现在 normal 依赖树，core 构建没有真正脱离 Tauri:\n{text}"
    );
    assert!(
        text.contains("did not match any packages"),
        "cargo tree 失败原因不是「tauri 不存在」，需要人工确认:\n{text}"
    );
}
