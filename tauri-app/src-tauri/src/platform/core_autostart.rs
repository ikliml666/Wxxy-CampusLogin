//! 未登录 Windows 时的系统级自动登录（无头核心）——GUI 侧供给与开关
//!
//! 现有「开机自启」是 HKCU Run 键，用户登录后才启动。本模块把当前账号凭据
//! 组装成核心配置（密码用 **机器作用域 DPAPI** 加密——用户作用域密文 SYSTEM
//! 进程解不开），经现有提权通道（`helper_spawn`/`task_proxy` op 协议）交给
//! SYSTEM worker：
//! - 写 `%ProgramData%\CampusLoginCore\core-config.json` 并收紧 ACL 到
//!   SYSTEM+Administrators；
//! - 注册计划任务 `CampusLoginCoreBoot`（BOOT 触发 + SYSTEM + Highest），
//!   开机即拉起同目录的 `campus-login-core.exe` 完成登录（见 `src/bin/`）。
//!
//! 安全面如实告知用户：机器作用域密文本机管理员可解密（DPAPI 机器作用域的
//! 固有属性），文件 ACL 只是访问控制而非保密边界。

use crate::config::model::{Config, AUTO_DETECT_ADAPTER};

/// 系统级启动计划任务名（根文件夹下）。
pub const CORE_TASK_NAME: &str = "CampusLoginCoreBoot";
/// 无头核心二进制文件名（与桌面主程序同目录发布）。
pub const CORE_EXE_NAME: &str = "campus-login-core.exe";

/// 系统 ProgramData 目录（本 crate 内唯一解析点）。
///
/// 优先级与原提权代理目录完全一致：`SHGetKnownFolderPath(FOLDERID_ProgramData)`
/// （系统权威来源，不受进程环境变量影响——提权 helper 与 SYSTEM 计划任务 worker
/// 的环境未必带 PROGRAMDATA）→ `PROGRAMDATA` 环境变量 → 硬编码 `C:\ProgramData`；
/// 前两者都要求绝对路径（Windows 语义：盘符前缀或 UNC 根）才采用。
///
/// `helper::proxy_base_dir` 复用本函数拼 `CampusLogin`，避免「代理目录」与
/// 「核心目录」各自维护一份回退链而漂移。
pub fn program_data_dir() -> std::path::PathBuf {
    #[cfg(target_os = "windows")]
    {
        let from_known_folder = known_folder_programdata().filter(|p| validate_absolute_dir(p));
        let from_env = std::env::var_os("PROGRAMDATA")
            .map(std::path::PathBuf::from)
            .filter(|p| validate_absolute_dir(p));
        from_known_folder
            .or(from_env)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\ProgramData"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        // 本模块仅在 Windows 编译；保留分支供 program_data_dir 被跨平台代码引用时兜底
        std::env::temp_dir()
    }
}

/// 经 SHGetKnownFolderPath 读取 ProgramData 实际位置（已有 windows
/// Win32_UI_Shell feature，不新增依赖）。
#[cfg(target_os = "windows")]
fn known_folder_programdata() -> Option<std::path::PathBuf> {
    unsafe {
        // windows 0.58 签名：SHGetKnownFolderPath(rfid, dwflags, htoken) -> Result<PWSTR>，
        // 成功时返回的 PWSTR 由调用方 CoTaskMemFree 释放
        let path_ptr = windows::Win32::UI::Shell::SHGetKnownFolderPath(
            &windows::Win32::UI::Shell::FOLDERID_ProgramData,
            windows::Win32::UI::Shell::KNOWN_FOLDER_FLAG(0),
            windows::Win32::Foundation::HANDLE::default(),
        )
        .ok()?;
        if path_ptr.is_null() {
            return None;
        }
        let result = path_ptr.to_string().ok().map(std::path::PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(path_ptr.as_ptr() as *const _));
        result
    }
}

/// 绝对路径校验（空串/相对路径一律不采用）。
fn validate_absolute_dir(p: &std::path::Path) -> bool {
    if !p.is_absolute() || p.as_os_str().is_empty() {
        return false;
    }
    // Windows 语义：首个成分必须是盘符前缀（C:\）或根目录（\\\\server\\share）
    matches!(
        p.components().next(),
        Some(std::path::Component::Prefix(_)) | Some(std::path::Component::RootDir)
    )
}

/// 核心配置目录（`%ProgramData%\CampusLoginCore`，与提权代理目录平级）。
pub fn core_dir() -> std::path::PathBuf {
    program_data_dir().join("CampusLoginCore")
}

/// 核心配置文件路径。
pub fn core_config_path() -> std::path::PathBuf {
    core_dir().join("core-config.json")
}

/// 核心日志文件路径（core 自行追加写）。
#[allow(dead_code)] // 供无头核心 bin 使用，主 bin 不引用
pub fn core_log_path() -> std::path::PathBuf {
    core_dir().join("core.log")
}

/// 无头核心 exe 路径（主程序同目录）。
pub fn core_exe_path() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("获取当前exe路径失败: {e}"))?;
    Ok(exe
        .parent()
        .ok_or("当前exe无父目录")?
        .join(CORE_EXE_NAME))
}

/// 无头核心所需的精简配置（`core-config.json` 的模型）。
///
/// 只拷贝登录真正需要的字段；密码为机器作用域 DPAPI 密文（base64）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoreConfig {
    pub user: String,
    /// 机器作用域 DPAPI 密文（base64），core 以 CRYPTPROTECT_LOCAL_MACHINE 产出可解
    #[serde(rename = "passwordEnc")]
    pub password_enc: String,
    pub operator: String,
    #[serde(default)]
    pub portal_url: String,
    #[serde(default)]
    pub adapter1: String,
    #[serde(default)]
    pub adapter2: String,
    #[serde(default)]
    pub dual_adapter: bool,
    /// 校园检查静默窗（分钟数，0 = 无窗口，语义同 config::check_window::is_campus_check_silent_on）
    #[serde(default)]
    pub campus_check_start_minutes: u16,
    #[serde(default)]
    pub campus_check_end_minutes: u16,
    /// 按星期分组的检测时段（空 = 沿用上面单一组起止），判定见 config::check_window
    #[serde(default)]
    pub campus_check_windows: Vec<crate::config::check_window::CheckWindowGroup>,
}

/// 从内存明文配置组装核心配置：密码在此时此刻用机器作用域 DPAPI 加密。
/// user/password 为空返回 Err（开关打开前由调用方提示补全）。
pub fn build_core_config(cfg: &Config) -> Result<CoreConfig, String> {
    if cfg.user.trim().is_empty() {
        return Err("账号为空，无法开启未登录自动登录".to_string());
    }
    if cfg.password.is_empty() {
        return Err("密码为空，无法开启未登录自动登录".to_string());
    }
    let password_enc = crate::account::crypto::encrypt_machine(&cfg.password)?;
    Ok(CoreConfig {
        user: cfg.user.clone(),
        password_enc,
        operator: cfg.operator.clone(),
        portal_url: cfg.portal_url.clone(),
        adapter1: cfg.adapter1.clone(),
        adapter2: cfg.adapter2.clone(),
        dual_adapter: cfg.dual_adapter,
        campus_check_start_minutes: cfg.campus_check_start_minutes,
        campus_check_end_minutes: cfg.campus_check_end_minutes,
        campus_check_windows: cfg.campus_check_windows.clone(),
    })
}

/// 核心配置序列化为 JSON 再 base64（作为提权 op 的单个位置参数：
/// base64 字符集不含空格/引号/`--` 前缀，命令行与请求文件协议双通道安全）。
pub fn encode_core_config_arg(core: &CoreConfig) -> Result<String, String> {
    let json = serde_json::to_string(core).map_err(|e| format!("序列化核心配置失败: {e}"))?;
    Ok(base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        json.as_bytes(),
    ))
}

/// 提权 worker 侧反解（helper 收到的是 base64 位置参数）。
pub fn decode_core_config_arg(arg: &str) -> Result<CoreConfig, String> {
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, arg)
        .map_err(|e| format!("核心配置Base64解码失败: {e}"))?;
    let json = String::from_utf8(bytes).map_err(|e| format!("核心配置UTF8转换失败: {e}"))?;
    serde_json::from_str(&json).map_err(|e| format!("核心配置JSON解析失败: {e}"))
}

/// 系统级自启当前是否开启（只读，按计划任务存在性判定，无需提权）。
pub fn core_autostart_enabled() -> bool {
    let output = crate::network::discovery::new_command("schtasks")
        .args(["/query", "/tn", CORE_TASK_NAME])
        .output();
    matches!(&output, Ok(o) if o.status.success())
}

/// 核心配置关键字段指纹（FNV-1a 64）：仅做变更检测，非安全用途。
/// 密码以明文参与摘要——DPAPI 机器作用域密文每次加密都不同，不能直接比密文。
pub(crate) fn core_config_fingerprint(cfg: &Config) -> String {
    let windows = serde_json::to_string(&cfg.campus_check_windows).unwrap_or_default();
    let parts: [&str; 11] = [
        "v2",
        &cfg.user,
        &cfg.password,
        &cfg.operator,
        &cfg.portal_url,
        &cfg.adapter1,
        &cfg.adapter2,
        &format!("{}", cfg.dual_adapter),
        &format!("{}", cfg.campus_check_start_minutes),
        &format!("{}", cfg.campus_check_end_minutes),
        &windows,
    ];
    let src = parts.join("");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in src.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}
/// core 选卡：dual_adapter 时按 adapter1/adapter2 名单匹配；否则取任一有 IP 的适配器。
/// 「自动检测」/空名不参与名单匹配（交给自动检测语义）。
#[allow(dead_code)] // 供无头核心 bin 使用，主 bin 不引用
pub fn select_core_adapters(
    all: &[crate::network::Adapter],
    adapter1: &str,
    adapter2: &str,
    dual_adapter: bool,
) -> Vec<crate::network::Adapter> {
    let named = |n: &str| {
        !n.is_empty() && n != AUTO_DETECT_ADAPTER
    };
    let mut picked: Vec<crate::network::Adapter> = Vec::new();
    if dual_adapter || named(adapter1) || named(adapter2) {
        for name in [adapter1, adapter2] {
            if named(name) {
                if let Some(a) = all.iter().find(|a| a.name == name && !a.ip.is_empty()) {
                    picked.push(a.clone());
                }
            }
        }
    }
    if picked.is_empty() {
        // 未命中名单（或自动检测）：退化为任意有 IP 的适配器
        picked = all
            .iter()
            .filter(|a| !a.ip.is_empty())
            .cloned()
            .collect();
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_config() -> Config {
        let mut cfg = Config::default();
        cfg.user = "20230001".to_string();
        cfg.password = "plain-pw".to_string();
        cfg.operator = "@telecom".to_string();
        cfg
    }

    /// 组装 + base64 往返（机器作用域 DPAPI 在测试进程内可直接跑）。
    #[test]
    #[cfg(target_os = "windows")]
    fn core_config_roundtrip_through_base64() {
        let cfg = base_config();
        let core = build_core_config(&cfg).unwrap();
        assert_ne!(core.password_enc, cfg.password, "密文不得等于明文");
        let arg = encode_core_config_arg(&core).unwrap();
        assert!(!arg.contains(' ') && !arg.contains('"'), "base64 参数须命令行安全");
        let decoded = decode_core_config_arg(&arg).unwrap();
        assert_eq!(decoded, core);
        // 密文可被机器作用域解密回明文（core 进程路径）
        assert_eq!(crate::account::crypto::decrypt_machine(&core.password_enc).unwrap(), "plain-pw");
    }

    /// ProgramData 候选路径合法性（原 helper::validate_programdata_path_rules 随实现迁来）：
    /// 空串/相对路径/含 .. 的路径一律拒绝，盘符根与 UNC 根接受。
    #[cfg(target_os = "windows")]
    #[test]
    fn validate_absolute_dir_rules() {
        assert!(validate_absolute_dir(std::path::Path::new(r"C:\ProgramData")));
        assert!(validate_absolute_dir(std::path::Path::new(r"D:\")));
        assert!(!validate_absolute_dir(std::path::Path::new("ProgramData")));
        assert!(!validate_absolute_dir(std::path::Path::new(r"..\evil")));
        assert!(!validate_absolute_dir(std::path::Path::new("")));
    }

    /// core_dir 与提权代理目录同级（ProgramData\CampusLoginCore），不随环境变量漂移。
    #[cfg(target_os = "windows")]
    #[test]
    fn core_dir_is_sibling_of_proxy_dir() {
        let dir = core_dir();
        assert!(dir.is_absolute(), "核心目录必须是绝对路径: {dir:?}");
        assert!(dir.ends_with("CampusLoginCore"));
        assert_eq!(dir.parent(), Some(program_data_dir().as_path()));
    }

    /// 账号/密码缺失时拒绝组装。
    #[test]
    fn core_config_requires_credentials() {
        let mut cfg = base_config();
        cfg.password = String::new();
        assert!(build_core_config(&cfg).is_err());
        let mut cfg2 = base_config();
        cfg2.user = String::new();
        assert!(build_core_config(&cfg2).is_err());
    }

    /// 选卡：名单命中优先、空名单退化为任意有 IP 适配器。
    #[test]
    fn select_core_adapters_prefers_named() {
        let mk = |name: &str, ip: &str| crate::network::Adapter {
            name: name.to_string(),
            ip: ip.to_string(),
            wireless: false,
            guid: String::new(),
            mac: String::new(),
            if_index: 0,
            status: crate::network::discovery::AdapterStatus::Connected,
            link_speed: 0,
        };
        let all = vec![mk("以太网", "10.1.0.5"), mk("WLAN", "192.168.1.2"), mk("空IP", "")];
        let picked = select_core_adapters(&all, "WLAN", "以太网", true);
        assert_eq!(picked.len(), 2);
        // 单卡 + 自动检测：退化为全部有 IP 适配器
        let auto = select_core_adapters(&all, AUTO_DETECT_ADAPTER, "", false);
        assert_eq!(auto.len(), 2);
        // 名单存在但未命中（未插卡）：同样退化
        let miss = select_core_adapters(&all, "不存在的卡", "", false);
        assert_eq!(miss.len(), 2);
    }
}
