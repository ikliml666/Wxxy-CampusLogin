//! 适配器缓存与访问 API
//!
//! 提供 TTL 缓存（5 秒）与公共访问函数，避免重复调用 Win32 GetAdaptersAddresses。
//! 缓存优化（读写锁、后台刷新）将在 T4.3 实施。

#[cfg(desktop)]
#[cfg_attr(not(feature = "desktop-app"), allow(unused_imports))]
use crate::network::discovery::new_command;
use crate::network::discovery::{Adapter, AdapterDetail, AdapterQueryResult, DisabledAdapter};
use lazy_static::lazy_static;
use parking_lot::{Mutex, RwLock};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

/// 缓存条目：(adapters, details, disabled, timestamp)
type AdapterCacheEntry = (
    Vec<Adapter>,
    Vec<AdapterDetail>,
    Vec<DisabledAdapter>,
    Instant,
);

#[derive(Default)]
struct AdapterCache {
    entry: RwLock<Option<AdapterCacheEntry>>,
    query_lock: Mutex<()>,
}

impl AdapterCache {
    fn query<T, F, Q>(&self, query: Q, select: F) -> Result<T, String>
    where
        F: Fn(&AdapterCacheEntry) -> T,
        Q: FnOnce() -> AdapterQueryResult,
    {
        {
            let cache = self.entry.read();
            if let Some(entry @ (_, _, _, ts)) = cache.as_ref() {
                if ts.elapsed().as_secs() < ADAPTER_CACHE_TTL_SECS {
                    return Ok(select(entry));
                }
            }
        }
        let _query_guard = self.query_lock.lock();
        {
            let cache = self.entry.read();
            if let Some(entry @ (_, _, _, ts)) = cache.as_ref() {
                if ts.elapsed().as_secs() < ADAPTER_CACHE_TTL_SECS {
                    return Ok(select(entry));
                }
            }
        }
        let (adapters, details, disabled) = query()?;
        let entry = (adapters, details, disabled, Instant::now());
        let selected = select(&entry);
        *self.entry.write() = Some(entry);
        Ok(selected)
    }

    fn force<F>(&self, query: F) -> AdapterQueryResult
    where
        F: FnOnce() -> AdapterQueryResult,
    {
        let _query_guard = self.query_lock.lock();
        self.entry.write().take();
        let result = query()?;
        *self.entry.write() = Some((
            result.0.clone(),
            result.1.clone(),
            result.2.clone(),
            Instant::now(),
        ));
        Ok(result)
    }

    #[cfg(desktop)]
    fn invalidate(&self) {
        self.entry.write().take();
    }
}

lazy_static! {
    static ref ADAPTER_CACHE: AdapterCache = AdapterCache::default();
}

const ADAPTER_CACHE_TTL_SECS: u64 = 5;

fn query_adapters_with<T, F, Q>(query: Q, select: F) -> Result<T, String>
where
    F: Fn(&AdapterCacheEntry) -> T,
    Q: FnOnce() -> AdapterQueryResult,
{
    ADAPTER_CACHE.query(query, select)
}

fn query_adapters_cached_inner() -> AdapterQueryResult {
    query_adapters_with(
        crate::network::discovery::query_adapters_addresses,
        |(adapters, details, disabled, _)| (adapters.clone(), details.clone(), disabled.clone()),
    )
}

/// 读取缓存的三元组（adapters, details, disabled），缓存过期时才触发全量查询。
///
/// BE-B-05: adapter_watch 每 15s 周期性监测变更，原走 get_all_adapters_force
/// 强制清缓存重查，与 4s 后台常驻刷新叠加。改用本函数读缓存（最多陈旧 4s）。
pub fn get_all_adapters_cached() -> AdapterQueryResult {
    query_adapters_cached_inner()
}

/// 命中缓存时仅克隆调用方需要的 Vec（BE-B-04：命中路径原 clone 全部三个 Vec）；
/// 未命中才全量查询并整体写入缓存（未命中路径仅 adapters 需要一次 clone 进缓存）。
pub fn get_adapters_cached() -> Result<Vec<Adapter>, String> {
    query_adapters_with(
        crate::network::discovery::query_adapters_addresses,
        |(adapters, _, _, _)| adapters.clone(),
    )
}

/// 异步版本的 get_adapters_cached，供 async 上下文调用。
///
/// 快速路径：缓存命中时仅 Mutex lock + clone（非阻塞），直接返回，避免 spawn_blocking 开销。
/// 慢路径：缓存未命中时，通过 spawn_blocking 把阻塞的 Win32 GetAdaptersAddresses 调用
///        转移到阻塞线程池，避免阻塞 async 运行时。
pub async fn get_adapters_cached_async() -> Result<Vec<Adapter>, String> {
    // 快速路径：缓存命中直接返回（仅 Mutex lock + clone，非阻塞）
    {
        let cache = ADAPTER_CACHE.entry.read();
        if let Some((adapters, _details, _disabled, ts)) = cache.as_ref() {
            if ts.elapsed().as_secs() < ADAPTER_CACHE_TTL_SECS {
                return Ok(adapters.clone());
            }
        }
    }
    // 慢路径：缓存未命中，spawn_blocking 执行阻塞的 Win32 GetAdaptersAddresses 调用
    tokio::task::spawn_blocking(get_adapters_cached)
        .await
        .map_err(|e| format!("适配器查询任务失败: {e}"))?
}

fn query_adapters_force_with<F>(query: F) -> AdapterQueryResult
where
    F: FnOnce() -> AdapterQueryResult,
{
    ADAPTER_CACHE.force(query)
}

pub fn get_adapters_force() -> Result<Vec<Adapter>, String> {
    query_adapters_force_with(crate::network::discovery::query_adapters_addresses)
        .map(|(adapters, _, _)| adapters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};

    #[test]
    fn 缓存失效并发查询只执行一次系统发现() {
        let cache = AdapterCache::default();
        const READERS: usize = 8;
        let barrier = Arc::new(Barrier::new(READERS));
        let queries = Arc::new(AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..READERS {
                let barrier = barrier.clone();
                let queries = queries.clone();
                let cache = &cache;
                scope.spawn(move || {
                    barrier.wait();
                    let result = cache.query(
                        || {
                            queries.fetch_add(1, Ordering::SeqCst);
                            std::thread::sleep(std::time::Duration::from_millis(30));
                            Ok((Vec::new(), Vec::new(), Vec::new()))
                        },
                        |(adapters, _, _, _)| adapters.clone(),
                    );
                    assert!(result.is_ok());
                });
            }
        });
        assert_eq!(queries.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn 强制查询即使缓存新鲜也重新发现() {
        let cache = AdapterCache::default();
        cache.query(
            || Ok((Vec::new(), Vec::new(), Vec::new())),
            |(adapters, _, _, _)| adapters.clone(),
        )
        .unwrap();
        let queries = AtomicUsize::new(0);
        let result = cache.force(|| {
            queries.fetch_add(1, Ordering::SeqCst);
            Ok((Vec::new(), Vec::new(), Vec::new()))
        });
        assert!(result.is_ok());
        assert_eq!(queries.load(Ordering::SeqCst), 1);
    }
}

pub fn get_adapter_details_cached() -> Result<Vec<AdapterDetail>, String> {
    query_adapters_with(
        crate::network::discovery::query_adapters_addresses,
        |(_, details, _, _)| details.clone(),
    )
}

pub fn validate_adapter_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("适配器名称不能为空".to_string());
    }
    if name.len() > 128 {
        return Err("适配器名称过长".to_string());
    }
    const FORBIDDEN: &[char] = &[
        '&', '|', ';', '`', '$', '(', ')', '<', '>', '"', '\'', '/', '\n', '\r', '\0',
    ];
    if name.chars().any(|c| FORBIDDEN.contains(&c)) {
        return Err("适配器名称包含非法字符".to_string());
    }
    Ok(())
}

/// 启用指定适配器（netsh + 提权）。
///
/// `allow_uac_prompt`：非管理员且 COM 静默提权失败时是否允许降级弹 UAC。
/// 手动按钮路径传 true；监控循环自动启用路径按失败计数决定——首试传 false
/// （兼容 CMSTPLUA 可用的环境，零打扰），重试传 true（CMSTPLUA 已被系统封堵时
/// 弹 UAC 是唯一恢复通道），弹窗频率由调用方的退避阶梯限制。
#[cfg(all(desktop, feature = "desktop-app"))]
pub fn enable_adapter(adapter_name: &str, allow_uac_prompt: bool) -> Result<(), String> {
    validate_adapter_name(adapter_name)?;

    // 设备级禁用（PnP problem 22）分流：netsh enable 只翻 NDIS admin 层，清不掉
    // 设备管理器式禁用——外接 USB 网卡被系统禁用后，netsh 表现为反复重连却始终
    // 不启用。命中时改走 pnputil 设备级启用（含 problem 22 解除复核），
    // 未命中维持下方 netsh 原路径（NDIS admin 层，对已启动设备零重枚举）。
    #[cfg(target_os = "windows")]
    {
        use crate::network::discovery::devnode::{
            classify_post_reenumerate, enable_device, find_disabled_device, reenumerate_device,
            DeviceState,
        };
        match find_disabled_device(adapter_name)? {
            // 设备管理器式禁用：直接 pnputil 设备级启用
            Some(DeviceState::Disabled(instance_id)) => {
                crate::log_info!(
                    "adapter",
                    "适配器处于设备级禁用(PnP problem 22)，走 pnputil 启用: {} ({})",
                    adapter_name,
                    instance_id
                );
                enable_device(&instance_id, allow_uac_prompt)?;
                crate::log_info!("adapter", "设备级启用复核通过: {}", adapter_name);
                invalidate_adapter_caches();
                return Ok(());
            }
            // 设备实例不可定位（USB 端口复位后的幽灵态）：此时 pnputil 无从下手、
            // netsh 找不到接口行，只有重扫总线能把设备拉回来
            Some(DeviceState::Unlocatable(instance_id)) => {
                crate::log_info!(
                    "adapter",
                    "设备实例不可定位(USB 幽灵态)，触发总线重枚举: {} ({})",
                    adapter_name,
                    instance_id
                );
                reenumerate_device(&instance_id, allow_uac_prompt)?;
                // 重枚举后必须复核设备真的回来了且真的启用了。判定逻辑在
                // classify_post_reenumerate（含假成功缺陷的回归测试）。
                match classify_post_reenumerate(adapter_name, find_disabled_device(adapter_name)?)?
                {
                    Some(id) => {
                        crate::log_info!(
                            "adapter",
                            "重枚举后设备仍处禁用态，走 pnputil 启用: {}",
                            adapter_name
                        );
                        enable_device(&id, allow_uac_prompt)?;
                    }
                    None => {}
                }
                // 设备级恢复即完成，不再落 netsh：此时接口行可能仍在重建，worker 的
                // 「必须存在于本机适配器列表」校验会误报「未找到本机适配器」。
                // NDIS admin 层在 PnP 恢复后默认为启用（netsh disable 走的是另一条
                // 分支：那时 PnP problem 为 0，根本不会进到这里）。
                crate::log_info!("adapter", "设备实例已恢复: {}", adapter_name);
                invalidate_adapter_caches();
                return Ok(());
            }
            None => {}
        }
    }

    if crate::platform::elevation::is_admin() {
        // 管理员：直接执行 netsh
        crate::log_info!("adapter", "管理员直写启用适配器: {}", adapter_name);
        let output = new_command("netsh")
            .args(["interface", "set", "interface", adapter_name, "enable"])
            .output()
            .map_err(|e| format!("启用适配器失败: {e}"))?;
        if !output.status.success() {
            let stderr = crate::platform::console_output::decode_console_bytes(&output.stderr);
            let stderr_trimmed = stderr.trim();
            return Err(if stderr_trimmed.is_empty() {
                "启用适配器失败：netsh 返回非零退出码但未输出错误信息".to_string()
            } else {
                format!("启用适配器失败: {stderr_trimmed}")
            });
        }
    } else {
        // 非管理员：经 helper 框架（计划任务代理 → CMSTPLUA 静默 → runas 弹 UAC），
        // worker 内双校验（适配器名 + 存在性）后执行 netsh
        crate::log_info!(
            "adapter",
            "非管理员运行，经提权通道启用适配器: {}",
            adapter_name
        );
        let result_name = crate::platform::helper_spawn::new_result_name();
        let v = crate::platform::helper_spawn::spawn_elevated_helper(
            "enable_adapter",
            &[adapter_name],
            &result_name,
            // netsh 路径无复核窗口，30s 覆盖提权触发 + worker 执行足够
            std::time::Duration::from_secs(30),
            allow_uac_prompt,
        )?;
        if !v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
            return Err(v
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("启用适配器失败（helper 无 message）")
                .to_string());
        }
        crate::log_info!("adapter", "提权启用适配器成功: {}", adapter_name);
    }

    invalidate_adapter_caches();
    Ok(())
}

/// 适配器可见性变更后的统一缓存失效：适配器列表缓存 + 注册表两层缓存。
///
/// 启用路径的三条分支（设备级启用、总线重枚举、netsh）都要做同一件事，
/// 旧实现三处逐字重复，漏改一处就会留下陈旧缓存。
#[cfg(desktop)]
fn invalidate_adapter_caches() {
    // 让下次查询拿到最新状态
    ADAPTER_CACHE.invalidate();
    // 同步刷新注册表缓存，避免 is_admin_disabled_via_registry 返回过时结果
    #[cfg(target_os = "windows")]
    crate::network::discovery::registry::refresh_class_subkey_cache();
    // 适配器启用属于可见性变更事件，同步失效 ShowInNetworkConnections 查询缓存
    //（BE-B-04：该缓存平时按 TTL 失效，变更路径必须立即失效避免短窗陈旧）
    #[cfg(target_os = "windows")]
    crate::network::discovery::registry::invalidate_show_in_ncpa_cache();
    crate::log_info!("adapter", "已清空适配器缓存");
}

pub fn wait_for_adapter(
    max_wait_ms: u64,
    is_quitting: &std::sync::atomic::AtomicBool,
) -> Result<Vec<Adapter>, String> {
    let start = std::time::Instant::now();
    let mut delay_ms: u64 = 1000;

    while start.elapsed().as_millis() < max_wait_ms as u128 {
        if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
            return Ok(vec![]);
        }

        let adapters = get_adapters_force()?;
        if !adapters.is_empty() {
            return Ok(adapters);
        }

        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        delay_ms = (delay_ms * 2).min(5000);
    }

    get_adapters_cached()
}

pub fn poll_adapter_ip_quick(
    adapter_name: &str,
    timeout_ms: u64,
    is_quitting: &AtomicBool,
) -> bool {
    let start = std::time::Instant::now();
    // BE-A-04: 原为 100ms 轮询，每次 get_adapters_force 强刷 GetAdaptersAddresses，
    // 续租等待期高频系统调用。放宽到 300ms（保持 5s 超时语义，IP 变更检测至多延迟 300ms）。
    let interval = std::time::Duration::from_millis(300);
    let timeout = std::time::Duration::from_millis(timeout_ms);
    // 记录初始 IP，只有 IP 变为非空且与初始值不同时才认为续租成功
    let initial_ip = get_adapters_force()
        .ok()
        .and_then(|list| {
            list.iter()
                .find(|a| a.name == adapter_name)
                .map(|a| a.ip.clone())
        })
        .unwrap_or_default();
    while start.elapsed() < timeout {
        if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
            return false;
        }
        std::thread::sleep(interval);
        if let Ok(adapters) = get_adapters_force() {
            if let Some(a) = crate::network::find_by_name(&adapters, adapter_name) {
                if !a.ip.is_empty() && a.ip != initial_ip {
                    return true;
                }
            }
        }
    }
    false
}

/// 适配器缓存后台刷新间隔（秒）。
/// 略短于 TTL（5 秒），保证缓存始终新鲜。
const CACHE_REFRESH_INTERVAL_SECS: u64 = 4;

/// 启动适配器缓存后台刷新任务。
///
/// 每 4 秒主动刷新一次适配器缓存，保证缓存始终新鲜，避免调用方在缓存过期后同步等待。
/// 刷新失败时记录日志并保留旧缓存，避免缓存雪崩。
/// 通过 BackgroundTaskManager 统一管理生命周期，shutdown 时自动取消。
#[cfg(all(desktop, feature = "desktop-app"))]
pub fn start_cache_refresh_task(
    task_manager: &crate::infra::task_manager::BackgroundTaskManager,
) -> Result<(), String> {
    task_manager.spawn("adapter_cache_refresh", |cancel_token| async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(CACHE_REFRESH_INTERVAL_SECS));
        interval.tick().await; // 跳过第一次立即触发
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    // 在 spawn_blocking 中执行阻塞的 Win32 GetAdaptersAddresses 调用
                    let result = tokio::task::spawn_blocking(query_adapters_cached_inner).await;
                    match result {
                        Ok(Ok(_)) => {
                            crate::log_debug!("adapter", "后台刷新适配器缓存成功");
                        }
                        Ok(Err(e)) => {
                            crate::log_warn!("adapter", "后台刷新适配器缓存失败（保留旧缓存）: {}", e);
                        }
                        Err(e) => {
                            crate::log_warn!("adapter", "后台刷新任务 join 异常: {}", e);
                        }
                    }
                }
                _ = cancel_token.cancelled() => {
                    crate::log_info!("adapter", "适配器缓存后台刷新任务已停止");
                    break;
                }
            }
        }
    })
}
