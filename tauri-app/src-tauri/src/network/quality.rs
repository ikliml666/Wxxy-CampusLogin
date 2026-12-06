use std::time::Instant;
use std::sync::Arc;
use serde::Serialize;
#[cfg(feature = "desktop-app")]
use tauri::AppHandle;
#[cfg(feature = "desktop-app")]
use crate::infra::events::EventBus;

pub use tokio_util::sync::CancellationToken;

/// 取消时直接 drop 操作 future；完成与取消同时发生也不交付结果，调用方不得再基于该结果产生新副作用。
pub async fn run_with_cancellation<F, T>(operation: F, cancel: Option<&CancellationToken>) -> Option<T>
where
    F: std::future::Future<Output = T>,
{
    let cancelled = async {
        match cancel {
            Some(token) => token.cancelled().await,
            None => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        result = operation => {
            if cancel.is_some_and(|token| token.is_cancelled()) {
                None
            } else {
                Some(result)
            }
        }
        _ = cancelled => None,
    }
}

/// 质量周期任务代际：取号即失效上一代，避免配置等待期间的旧启动覆盖新启动。
#[cfg(any(target_os = "android", test))]
pub struct QualityRunGeneration(std::sync::atomic::AtomicU64);

#[cfg(any(target_os = "android", test))]
impl QualityRunGeneration {
    pub const fn new() -> Self {
        Self(std::sync::atomic::AtomicU64::new(0))
    }

    /// 返回推进后的新代际，而不是 `fetch_add` 的旧值。
    pub fn advance(&self) -> u64 {
        self.0.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire) == generation
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkQualityResult {
    pub gateway_latency: i64,
    pub external_latency: i64,
    pub average_external_latency: i64,
    pub gateway: String,
    pub quality: String,
    pub timestamp: u64,
    pub details: serde_json::Value,
    pub metrics: serde_json::Value,
}

enum LatencyTask {
    Gateway { name: String, target: String },
    Doh { name: String, doh_server: String, doh_ip: String, doh_host: String },
    Https { name: String, host: String },
    DnsServer { name: String, ip: String, domain: String },
    SystemDns { name: String, domains: Vec<String> },
}

struct LatencyTaskCtx {
    task: LatencyTask,
    bind_addr: Option<std::net::IpAddr>,
}

#[derive(Clone)]
struct LatencyResult {
    name: String,
    target: String,
    latency: i64,
    lat_type: String,
    is_external: bool,
    dns_ms: i64,
    tcp_ms: i64,
    tls_ms: i64,
    udp_ms: i64,
    ttfb_ms: i64,
    content_ms: i64,
}

async fn ping_host_async(host: &str, timeout_ms: u32) -> Result<u64, String> {
    use surge_ping::Client;
    use surge_ping::ICMP;
    use surge_ping::PingIdentifier;
    use surge_ping::PingSequence;

    let addr: std::net::IpAddr = host.parse().map_err(|_| format!("无效的主机地址: {host}"))?;
    let config = match addr {
        std::net::IpAddr::V4(_) => surge_ping::Config::default(),
        std::net::IpAddr::V6(_) => surge_ping::Config::builder().kind(ICMP::V6).build(),
    };
    let client = match Client::new(&config) {
        Ok(c) => c,
        Err(e) => return Err(format!("创建ping客户端失败: {e}")),
    };

    let timeout = std::time::Duration::from_millis(timeout_ms as u64);
    let deadline = std::time::Instant::now() + timeout;
    let mut total_ms = 0u64;
    let mut success_count = 0u32;

    let ident = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().subsec_nanos() & 0xFFFF) as u16;
    let mut pinger = client.pinger(addr, PingIdentifier(ident)).await;
    pinger.timeout(timeout);

    for seq in 0..3u16 {
        let remaining = deadline.checked_duration_since(std::time::Instant::now()).unwrap_or_default();
        if remaining.is_zero() { break; }
        match tokio::time::timeout(remaining, pinger.ping(PingSequence(seq), &[])).await {
            Ok(Ok((_, duration))) => {
                if seq > 0 {
                    total_ms += duration.as_millis() as u64;
                    success_count += 1;
                }
            }
            Ok(Err(_)) => continue,
            Err(_) => continue,
        }
    }

    if success_count > 0 {
        Ok((total_ms / success_count as u64).max(1))
    } else {
        Err("ping failed: 100% packet loss".to_string())
    }
}

async fn check_tcp_latency_async(host: &str, port: u16, timeout_ms: u64, bind_addr: Option<std::net::IpAddr>) -> i64 {
    if host.is_empty() {
        return -1;
    }
    let timeout_ms = timeout_ms.clamp(100, 30000);
    let start = Instant::now();
    let target = match format!("{host}:{port}").parse::<std::net::SocketAddr>() {
        Ok(a) => a,
        Err(_) => return -1,
    };
    let connect_result = if let Some(bind) = bind_addr {
        let bind_sock = std::net::SocketAddr::new(bind, 0);
        let socket = match target {
            std::net::SocketAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
            std::net::SocketAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
        };
        match socket {
            Ok(s) => match s.bind(bind_sock) {
                Ok(()) => tokio::time::timeout(
                    std::time::Duration::from_millis(timeout_ms),
                    s.connect(target),
                ).await,
                Err(_) => return -1,
            },
            Err(_) => return -1,
        }
    } else {
        tokio::time::timeout(
            std::time::Duration::from_millis(timeout_ms),
            tokio::net::TcpStream::connect(&target),
        ).await
    };
    match connect_result {
        Ok(Ok(_)) => {
            let elapsed_us = start.elapsed().as_micros();
            ((elapsed_us + 500) / 1000).max(1) as i64
        }
        _ => -1,
    }
}

async fn tcp_then_icmp_latency(host: &str, ports: &[u16], tcp_timeout_ms: u64, bind_addr: Option<std::net::IpAddr>) -> (i64, &'static str) {
    let mut tcp_tasks = tokio::task::JoinSet::new();
    for &port in ports {
        let h = host.to_string();
        let ba = bind_addr;
        tcp_tasks.spawn(async move {
            check_tcp_latency_async(&h, port, tcp_timeout_ms, ba).await
        });
    }
    while let Some(res) = tcp_tasks.join_next().await {
        if let Ok(lat) = res {
            if lat >= 0 {
                tcp_tasks.abort_all();
                return (lat, "tcp");
            }
        }
    }

    let host_icmp = host.to_string();
    let icmp_lat = ping_host_async(&host_icmp, 500)
        .await
        .map(|v| v as i64)
        .unwrap_or(-1i64);

    if icmp_lat >= 0 {
        (icmp_lat, "icmp")
    } else {
        (-1i64, "icmp")
    }
}

async fn execute_task(ctx: LatencyTaskCtx, skip_ttfb: bool, skip_content: bool) -> LatencyResult {
    match ctx.task {
        LatencyTask::Gateway { name, target } => {
            let (lat, lat_type) = tcp_then_icmp_latency(&target, &[80, 53], 800, ctx.bind_addr).await;
            if lat < 0 {
                crate::log_debug!("quality", "网关测试失败 [{}]: {} (TCP和ICMP均不可达)", name, target);
            }
            LatencyResult { name, target, latency: lat, lat_type: lat_type.to_string(), is_external: false, dns_ms: -1, tcp_ms: -1, tls_ms: -1, udp_ms: -1, ttfb_ms: -1, content_ms: -1 }
        }
        LatencyTask::Doh { name, doh_server, doh_ip, doh_host } => {
            let r = crate::network::timing::measure_doh_timing(&doh_server, &doh_ip, &doh_host, ctx.bind_addr, std::time::Duration::from_millis(2000), skip_ttfb).await;
            let lat = if r.success { r.total_ms } else { -1 };
            if !r.success {
                crate::log_debug!("quality", "DoH测试失败 [{}]: {} - {}", name, doh_server, r.error.as_deref().unwrap_or("未知错误"));
            }
            crate::network::dns::update_doh_server_latency(&doh_server, lat, r.success);
            LatencyResult {
                name,
                target: format!("https://{doh_server}"),
                latency: lat,
                lat_type: "doh".to_string(),
                is_external: true,
                dns_ms: r.dns_ms,
                tcp_ms: r.tcp_ms,
                tls_ms: r.tls_ms,
                udp_ms: -1,
                ttfb_ms: r.http_ms,
                content_ms: -1,
            }
        }
        LatencyTask::Https { name, host } => {
            // HTTPS 测试优先绑定校园网适配器：双网卡场景下系统默认路由可能选中未认证的
            // 另一张网卡（实测：以太网已认证、WLAN 未认证时路由走 WLAN，全部 TLS 握手
            // 超时）。绑定经 Portal 认证的适配器 IP 保证出口正确；DNS 解析内部仍走系统解析。
            //
            // 绑定失败回退系统路由：Clash/mihomo 等代理的 TUN 模式会注入跃点 0 的
            // 0.0.0.0/1 + 128.0.0.0/1 路由劫持全部外网目标，源绑定的直连流量出接口不匹配
            // 被丢弃（实测绑定已认证以太网直连全部 TCP 超时，而网关/DNS/DoH 正常）——
            // 此时回退走系统路由即用户真实出口路径，保证仍有有效结果。
            let mut r = crate::network::timing::measure_https_timing(&host, 443, ctx.bind_addr, std::time::Duration::from_secs(3), skip_ttfb, skip_content).await;
            if !r.success && ctx.bind_addr.is_some() {
                crate::log_info!("quality", "HTTPS绑定直连失败 [{}]: {}，回退系统路由重试（可能存在代理TUN劫持）", name, r.error.as_deref().unwrap_or("未知错误"));
                r = crate::network::timing::measure_https_timing(&host, 443, None, std::time::Duration::from_secs(3), skip_ttfb, skip_content).await;
            }
            let lat = if r.success { r.total_ms } else { -1 };
            if !r.success {
                crate::log_debug!("quality", "HTTPS测试失败 [{}]: {} - {}", name, r.url, r.error.as_deref().unwrap_or("未知错误"));
            }
            LatencyResult {
                name,
                target: format!("https://{host}"),
                latency: lat,
                lat_type: "https".to_string(),
                is_external: true,
                dns_ms: r.dns_ms,
                tcp_ms: r.tcp_ms,
                tls_ms: r.tls_ms,
                udp_ms: -1,
                ttfb_ms: r.ttfb_ms,
                content_ms: r.content_ms,
            }
        }
        LatencyTask::DnsServer { name, ip, domain } => {
            let r = crate::network::timing::measure_dns_query(&ip, &domain, ctx.bind_addr, std::time::Duration::from_millis(3000)).await;
            let lat = if r.tcp_ms >= 0 { r.tcp_ms } else { r.udp_ms };
            if !r.success {
                crate::log_debug!("quality", "DNS服务器测试失败 [{}]: {}:{} - {}", name, ip, domain, r.error.as_deref().unwrap_or("未知错误"));
            }
            crate::network::dns::update_dns_server_latency(&ip, lat, r.success);
            LatencyResult {
                name,
                target: format!("{ip}:53"),
                latency: lat,
                lat_type: "dns".to_string(),
                is_external: true,
                dns_ms: -1,
                tcp_ms: r.tcp_ms,
                tls_ms: -1,
                udp_ms: r.udp_ms,
                ttfb_ms: -1,
                content_ms: -1,
            }
        }
        LatencyTask::SystemDns { name, domains } => {
            // BE-A-03: 域名按 2 个/批并发解析（原 4 域名一次并发）。每域名
            // resolve_host_smart 内部仍有 1 DoH + 传统 DNS 竞速，限制并发避免
            // 瞬时连接叠加；批间串行，但单批最多等 3s（断网最坏约 6s，远优于
            // 原注释担心的全串行 12s）。聚合仍为单个 "DNS解析"（键 dnsResolve）条目，语义不变。
            let mut latencies: Vec<i64> = Vec::new();
            let mut failed_domains: Vec<String> = Vec::new();
            for chunk in domains.chunks(2) {
                let mut set = tokio::task::JoinSet::new();
                for domain in chunk.iter().cloned() {
                    let bind_addr = ctx.bind_addr;
                    set.spawn(async move {
                        let start = Instant::now();
                        let ok = crate::network::dns::resolve_host_smart(&domain, std::time::Duration::from_secs(3), bind_addr).await.is_ok();
                        (domain, ok, start.elapsed().as_millis() as i64)
                    });
                }
                while let Some(res) = set.join_next().await {
                    if let Ok((domain, ok, elapsed)) = res {
                        if ok {
                            latencies.push(elapsed.max(1));
                        } else {
                            failed_domains.push(domain);
                        }
                    }
                }
            }
            let lat = if latencies.is_empty() {
                -1
            } else {
                latencies.iter().sum::<i64>() / latencies.len() as i64
            };
            if !failed_domains.is_empty() {
                crate::log_debug!("quality", "系统DNS测试失败 [{}]: {}/{}个域名解析失败 [{}]", name, failed_domains.len(), domains.len(), failed_domains.join(", "));
            }
            LatencyResult {
                name,
                target: format!("{}个域名", domains.len()),
                latency: lat,
                lat_type: "system-dns".to_string(),
                is_external: true,
                dns_ms: -1,
                tcp_ms: -1,
                tls_ms: -1,
                udp_ms: -1,
                ttfb_ms: -1,
                content_ms: -1,
            }
        }
    }
}

fn get_latency_level(latency: i64) -> usize {
    if latency < 0 { return 5; }
    if latency <= 20 { return 0; }
    if latency <= 50 { return 1; }
    if latency <= 100 { return 2; }
    if latency <= 200 { return 3; }
    if latency <= 400 { return 4; }
    5
}

/// 并发执行一批 Phase1 任务并收集结果（内部 JoinSet，任一时刻退出标志置位即中止）。
/// BE-A-03：把 Phase1 拆成若干小批，避免网关 + 3 DNS×2 协议 + 2 DoH + SystemDns
/// 一次 spawn 出 20+ 瞬时连接。
async fn run_phase1_batch(
    tasks: Vec<LatencyTaskCtx>,
    skip_ttfb: bool,
    skip_content: bool,
    is_quitting: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Vec<LatencyResult> {
    let mut batch_set = tokio::task::JoinSet::new();
    for ctx in tasks {
        let st = skip_ttfb;
        let sc = skip_content;
        batch_set.spawn(async move { execute_task(ctx, st, sc).await });
    }
    let mut results: Vec<LatencyResult> = Vec::new();
    while let Some(res) = batch_set.join_next().await {
        if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
            batch_set.abort_all();
            break;
        }
        if let Ok(r) = res {
            results.push(r);
        }
    }
    results
}

fn build_quality_result<'a>(
    results: impl Iterator<Item = &'a LatencyResult>,
    gateway_str: &str,
    start: Instant,
) -> NetworkQualityResult {
    let mut details = serde_json::Map::new();
    let mut metrics = serde_json::Map::new();
    let mut external_values: Vec<i64> = Vec::new();
    let mut gateway_latency: i64 = -1;

    for r in results {
        if r.is_external && r.latency >= 0 {
            external_values.push(r.latency);
        }
        if r.name == "gateway" {
            gateway_latency = r.latency;
        }
        let mut detail_json = serde_json::json!({
            "target": r.target, "latency": r.latency, "type": r.lat_type
        });
        if r.dns_ms >= 0 {
            detail_json["dnsLatency"] = serde_json::json!(r.dns_ms);
            detail_json["tcpLatency"] = serde_json::json!(r.tcp_ms);
            detail_json["tlsLatency"] = serde_json::json!(r.tls_ms);
            let segments = r.dns_ms.max(0) + r.tcp_ms.max(0) + r.tls_ms.max(0);
            if r.latency > segments {
                detail_json["networkLatency"] = serde_json::json!(r.latency - segments);
            }
        }
        if r.udp_ms >= 0 && r.lat_type == "dns" {
            detail_json["udpLatency"] = serde_json::json!(r.udp_ms);
        }
        if r.tcp_ms >= 0 && r.lat_type == "dns" {
            detail_json["tcpLatency"] = serde_json::json!(r.tcp_ms);
        }
        if r.ttfb_ms >= 0 {
            detail_json["ttfbLatency"] = serde_json::json!(r.ttfb_ms);
        }
        if r.content_ms >= 0 {
            detail_json["contentLatency"] = serde_json::json!(r.content_ms);
        }
        details.insert(r.name.clone(), detail_json);
        metrics.insert(r.name.clone(), serde_json::json!({
            "latency": r.latency, "type": r.lat_type, "elapsed": start.elapsed().as_millis()
        }));
    }

    let (external_latency, average_external_latency) = if !external_values.is_empty() {
        let mut sorted = external_values.clone();
        sorted.sort();
        let mid = sorted.len() / 2;
        let med = if sorted.len() % 2 != 0 {
            sorted[mid]
        } else {
            (sorted[mid - 1] + sorted[mid]) / 2
        };
        let trimmed = if sorted.len() >= 4 {
            let trim = (sorted.len() as f64 * 0.15).ceil() as usize;
            let trim = trim.min(sorted.len() / 2);
            sorted[trim..sorted.len() - trim].to_vec()
        } else if sorted.len() >= 3 {
            let mut v = sorted.clone();
            v.remove(0);
            v.remove(v.len() - 1);
            v
        } else {
            sorted.clone()
        };
        let avg = if !trimmed.is_empty() {
            trimmed.iter().sum::<i64>() / trimmed.len() as i64
        } else {
            sorted.iter().sum::<i64>() / sorted.len() as i64
        };
        (med.max(1), avg.max(1))
    } else {
        (-1, -1)
    };

    const LEVEL_NAMES: [&str; 6] = ["excellent", "great", "good", "fair", "poor", "bad"];

    let quality = if gateway_latency >= 0 && external_latency >= 0 {
        let level = std::cmp::max(get_latency_level(gateway_latency), get_latency_level(external_latency));
        LEVEL_NAMES.get(level).unwrap_or(&"unknown").to_string()
    } else if gateway_latency >= 0 {
        LEVEL_NAMES.get(get_latency_level(gateway_latency)).unwrap_or(&"unknown").to_string()
    } else if external_latency >= 0 {
        LEVEL_NAMES.get(get_latency_level(external_latency)).unwrap_or(&"unknown").to_string()
    } else {
        "unknown".to_string()
    };

    let total_elapsed = start.elapsed().as_millis() as u64;

    NetworkQualityResult {
        gateway_latency,
        external_latency,
        average_external_latency,
        gateway: gateway_str.to_string(),
        quality,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
        details: serde_json::Value::Object(details),
        metrics: serde_json::json!({
            "totalElapsed": total_elapsed,
            "tests": serde_json::Value::Object(metrics),
        }),
    }
}



/// 公网可达性检测的内置默认目标（HTTPS 443）：配置 `internetProbeHosts` 为空时使用。
/// 双目标并行，任一成功即判可达；两条链路对代理/TUN 的失真容忍度不同。
pub const DEFAULT_INTERNET_PROBE_HOSTS: [&str; 2] = ["www.baidu.com", "cn.bing.com"];

/// 带可选出接口的公网健康判定。传入 if_index 时用 IP_UNICAST_IF 把探测钉在该物理
/// 网卡上，绕开代理/TUN 对默认路由的劫持——这是候选卡「自身能否上网」的可靠判据。
pub async fn check_internet_access_with_if(
    adapter_ip: &str,
    if_index: Option<u32>,
    skip_ttfb: bool,
    skip_content: bool,
    is_quitting: Arc<std::sync::atomic::AtomicBool>,
    allow_system_route_fallback: bool,
    timeout: std::time::Duration,
    probe_hosts: &[String],
) -> bool {
    use std::sync::atomic::Ordering;

    if is_quitting.load(Ordering::Acquire) {
        return false;
    }

    let bind_addr: Option<std::net::IpAddr> = if adapter_ip.is_empty() {
        None
    } else {
        match adapter_ip.parse() {
            Ok(addr) => Some(addr),
            Err(_) => {
                crate::log_debug!("quality", "联网判定: 适配器IP解析失败: {}", adapter_ip);
                return false;
            }
        }
    };

    let adapter_ip_owned = adapter_ip.to_string();
    // 探测目标来自配置（空 = 内置默认）：主机名走 HTTPS 443，逐目标独立绑源
    let hosts: Vec<String> = if probe_hosts.is_empty() {
        DEFAULT_INTERNET_PROBE_HOSTS.iter().map(|h| (*h).to_string()).collect()
    } else {
        probe_hosts.to_vec()
    };
    // 候选卡必须严格绑源；只有已识别的当前物理出口允许复核系统真实路由。
    let mut set = tokio::task::JoinSet::new();
    for host in hosts {
        let adapter_ip_owned = adapter_ip_owned.clone();
        set.spawn(async move {
            let bound = crate::network::timing::measure_https_timing_with_if(
                &host,
                443,
                bind_addr,
                if_index,
                timeout,
                skip_ttfb,
                skip_content,
            )
            .await;
            if !bound.success {
                crate::log_info!(
                    "quality",
                    "联网判定: {host} 绑源(if={if_index:?}, ip={adapter_ip_owned})失败: {}",
                    bound.error.as_deref().unwrap_or("未知错误")
                );
            }
            if bound.success || !allow_system_route_fallback || bind_addr.is_none() {
                return bound.success;
            }
            crate::log_debug!("quality", "联网判定: {} 绑源 TCP 失败，复核当前出口的系统路由", host);
            crate::network::timing::measure_https_timing(
                &host,
                443,
                None,
                timeout,
                skip_ttfb,
                skip_content,
            )
            .await
            .success
        });
    }

    // 代理/TUN 环境会把域名解析成 fake-ip（实测 FlClash 返回 198.18.0.x），绑接口
    // 直连这类假地址必然超时，HTTPS 两路因此失真。补一路到公共 DNS 的 TCP/53：
    // 目标是真实固定 IP，不依赖 DNS 解析与证书校验，只验证「这张卡能否出公网」。
    {
        let quitting = is_quitting.clone();
        set.spawn(async move {
            if quitting.load(Ordering::Acquire) {
                return false;
            }
            let target: std::net::SocketAddr = ([223, 5, 5, 5], 53u16).into();
            crate::network::timing::bind_and_connect_with_if(
                target,
                bind_addr,
                if_index,
                timeout,
            )
            .await
            .is_ok()
        });
    }

    let mut reachable = false;
    while let Some(res) = set.join_next().await {
        if is_quitting.load(Ordering::Acquire) {
            set.abort_all();
            return false;
        }
        if matches!(res, Ok(true)) {
            reachable = true;
            break;
        }
    }
    set.abort_all();

    if is_quitting.load(Ordering::Acquire) {
        return false;
    }
    reachable
}

/// `lightweight` 轻量复核模式：仅执行预览波（网关 + 1 个外网站点 baidu）即返回，
/// 跳过 DNS/DoH 批次与 11 站 HTTPS 批次。供质量恶化复核轮使用——复核只需确认
/// poor/bad 档位是否持续，全量 19 项外网目标会让单次恶化触发 3 倍外网流量。
#[allow(clippy::too_many_arguments)] // 检测入口参数本就 7 个压线，轻量开关不值得一并打包重构
#[cfg(feature = "desktop-app")]
pub async fn check_network_quality_async(_adapter_name: &str, adapter_ip: &str, skip_ttfb: bool, skip_content: bool, fixed_gateway: &str, is_quitting: Arc<std::sync::atomic::AtomicBool>, app_handle: Option<&AppHandle>, lightweight: bool) -> NetworkQualityResult {
    let now = Instant::now();

    let gateway = if !fixed_gateway.is_empty() {
        Some(fixed_gateway.to_string())
    } else {
        Some(crate::config::model::default_fixed_gateway())
    };

    let gateway_str = gateway.as_deref().unwrap_or("");

    let bind_addr: Option<std::net::IpAddr> = if adapter_ip.is_empty() {
        None
    } else {
        match adapter_ip.parse() {
            Ok(addr) => Some(addr),
            Err(_) => {
                crate::log_debug!("quality", "适配器IP解析失败: {}", adapter_ip);
                None
            }
        }
    };

    // 快速预览波(2026-09-09 安卓真机反馈:全量 19 项约 18s 首屏等不起,要求
    // 1-3s 出结果):网关 + 首个外网站点仅 2 连接并发,~1-2s 即得可用结论,以
    // quality="busy" 增量 emit(前端按延迟推断等级显示);完整检测继续后台跑。
    // 网关与 baidu 从原批次挪入本波,避免重复测量。
    let mut phase1_results: Vec<LatencyResult> = Vec::new();
    {
        let mut preview_set = tokio::task::JoinSet::new();
        if let Some(ref gw) = gateway {
            preview_set.spawn({
                let gw = gw.clone();
                async move {
                    execute_task(LatencyTaskCtx {
                        task: LatencyTask::Gateway { name: "gateway".to_string(), target: gw },
                        bind_addr,
                    }, skip_ttfb, skip_content).await
                }
            });
        }
        preview_set.spawn(async move {
            execute_task(LatencyTaskCtx {
                task: LatencyTask::Https { name: "baidu".to_string(), host: "www.baidu.com".to_string() },
                bind_addr,
            }, skip_ttfb, skip_content).await
        });
        while let Some(res) = preview_set.join_next().await {
            if let Ok(r) = res {
                phase1_results.push(r);
            }
        }
        if let Some(ah) = app_handle {
            let mut partial = build_quality_result(phase1_results.iter(), gateway_str, now);
            partial.quality = "busy".to_string();
            if let Ok(val) = serde_json::to_value(&partial) {
                if let Err(e) = EventBus::new(ah).emit_network_quality_result(&val) {
                    crate::log_debug!("quality", "[增量推送] 预览波 emit 失败: {}", e);
                } else {
                    crate::log_info!("quality", "[增量推送] 预览波 emit 成功, details数={}, 耗时{}ms", phase1_results.len(), now.elapsed().as_millis());
                }
            }
        }
    }

    // BE-A-03: Phase1 并发控制——原一次并发网关 + 3 DNS + 2 DoH + SystemDns
    // （内部 4 域名并发），瞬时 20+ 连接。改为分小批，每批并发不超过 3：
    //   批次1: 阿里DNS + 腾讯DNS（网关已挪入上方预览波）
    //   批次2: 信风DNS + 阿里DoH + 腾讯DoH
    //   批次3: SystemDns（内部 2 个域名/批，见 execute_task）
    // 聚合语义不变（details/metrics 按 name 键输出，与收集顺序无关）。
    if lightweight {
        // 预览波结果（网关 + baidu）已足以给出档位结论，直接汇总返回
        return build_quality_result(phase1_results.iter(), gateway_str, now);
    }

    let mut batch1: Vec<LatencyTaskCtx> = Vec::new();
    batch1.push(LatencyTaskCtx { task: LatencyTask::DnsServer {
        name: "aliDns".to_string(),
        ip: "223.5.5.5".to_string(),
        domain: "www.baidu.com".to_string(),
    }, bind_addr });
    batch1.push(LatencyTaskCtx { task: LatencyTask::DnsServer {
        name: "tencentDns".to_string(),
        ip: "1.12.12.12".to_string(),
        domain: "www.baidu.com".to_string(),
    }, bind_addr });
    phase1_results.extend(run_phase1_batch(batch1, skip_ttfb, skip_content, &is_quitting).await);

    phase1_results.extend(run_phase1_batch(vec![
        LatencyTaskCtx { task: LatencyTask::DnsServer {
            name: "xinfengDns".to_string(),
            ip: "114.114.114.114".to_string(),
            domain: "www.baidu.com".to_string(),
        }, bind_addr },
        LatencyTaskCtx { task: LatencyTask::Doh {
            name: "aliDoh".to_string(),
            doh_server: "dns.alidns.com".to_string(),
            doh_ip: "223.5.5.5".to_string(),
            doh_host: "baidu.com".to_string(),
        }, bind_addr },
        LatencyTaskCtx { task: LatencyTask::Doh {
            name: "tencentDoh".to_string(),
            doh_server: "doh.pub".to_string(),
            doh_ip: "1.12.12.12".to_string(),
            doh_host: "baidu.com".to_string(),
        }, bind_addr },
    ], skip_ttfb, skip_content, &is_quitting).await);

    phase1_results.extend(run_phase1_batch(vec![
        LatencyTaskCtx { task: LatencyTask::SystemDns {
            name: "dnsResolve".to_string(),
            domains: vec![
                "www.baidu.com".to_string(),
                "www.bilibili.com".to_string(),
                "www.jd.com".to_string(),
                "cn.bing.com".to_string(),
            ],
        }, bind_addr },
    ], skip_ttfb, skip_content, &is_quitting).await);

    if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
        return NetworkQualityResult {
            gateway_latency: -1, external_latency: -1, average_external_latency: -1,
            gateway: gateway_str.to_string(), quality: "unknown".to_string(),
            timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
            details: serde_json::Value::Object(serde_json::Map::new()),
            metrics: serde_json::json!({ "totalElapsed": now.elapsed().as_millis() }),
        };
    }

    // 增量推送：Phase 1 完成后立即 emit，让前端先显示网关+DNS+DoH结果
    if let Some(ah) = app_handle {
        let mut partial = build_quality_result(phase1_results.iter(), gateway_str, now);
        partial.quality = "busy".to_string();
        if let Ok(val) = serde_json::to_value(&partial) {
            if let Err(e) = EventBus::new(ah).emit_network_quality_result(&val) {
                crate::log_debug!("quality", "[增量推送] Phase 1 emit 失败: {}", e);
            } else {
                crate::log_info!("quality", "[增量推送] Phase 1 emit 成功, details数={}", phase1_results.len());
            }
        }
    }

    let https_hosts: &[(&str, &str)] = &[
        // baidu 已挪入预览波(首屏 1-2s 出结果),此处不再重复测量
        ("jd", "www.jd.com"),
        ("bing", "cn.bing.com"),
        ("railway12306", "www.12306.cn"),
        ("lol", "lol.qq.com"),
        ("genshin", "mhyy.mihoyo.com"),
        ("pubg", "pubg.qq.com"),
        ("naraka", "www.yjwujian.cn"),
        ("bilibili", "www.bilibili.com"),
        ("bilibiliLive", "live.bilibili.com"),
        ("douyin", "www.douyin.com"),
        ("douyinLive", "live.douyin.com"),
    ];

    // HTTPS 测试分批并发：每批最多 4 个，减少校园网环境下并发 TLS 握手竞争带宽导致延迟叠加。
    // 安卓再压一档：请求要经本地旁路代理转发，启动期与登录/Portal 探测抢网关时
    // 4 路 TLS 握手更容易把新连接挤掉。
    #[cfg(target_os = "android")]
    const HTTPS_BATCH_SIZE: usize = 2;
    #[cfg(not(target_os = "android"))]
    const HTTPS_BATCH_SIZE: usize = 4;
    let mut phase2_results: Vec<LatencyResult> = Vec::new();
    for batch in https_hosts.chunks(HTTPS_BATCH_SIZE) {
        if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
            break;
        }
        let mut batch_set = tokio::task::JoinSet::new();
        for (name, host) in batch {
            let ctx = LatencyTaskCtx {
                task: LatencyTask::Https { name: name.to_string(), host: host.to_string() },
                bind_addr,
            };
            let st = skip_ttfb;
            let sc = skip_content;
            batch_set.spawn(async move { execute_task(ctx, st, sc).await });
        }
        while let Some(res) = batch_set.join_next().await {
            if is_quitting.load(std::sync::atomic::Ordering::Acquire) {
                batch_set.abort_all();
                break;
            }
            if let Ok(r) = res {
                phase2_results.push(r);
            }
        }
        // 增量推送：每批 HTTPS 完成后 emit 累计结果（迭代器拼接，避免全量 clone）
        if let Some(ah) = app_handle {
            let mut partial = build_quality_result(phase1_results.iter().chain(phase2_results.iter()), gateway_str, now);
            partial.quality = "busy".to_string();
            if let Ok(val) = serde_json::to_value(&partial) {
                if let Err(e) = EventBus::new(ah).emit_network_quality_result(&val) {
                    crate::log_debug!("quality", "[增量推送] HTTPS 批次 emit 失败: {}", e);
                } else {
                    crate::log_info!("quality", "[增量推送] HTTPS 批次 emit 成功, 累计结果数={}, 耗时{}ms", phase1_results.len() + phase2_results.len(), now.elapsed().as_millis());
                }
            }
        }
    }

    let mut results: Vec<LatencyResult> = phase1_results;
    results.extend(phase2_results);

    let result = build_quality_result(results.iter(), gateway_str, now);

    // 汇总：统计失败数量
    let failed_count = results.iter().filter(|r| r.latency < 0).count();
    let total_count = results.len();
    if failed_count > 0 {
        let failed_names: Vec<&str> = results.iter().filter(|r| r.latency < 0).map(|r| r.name.as_str()).collect();
        crate::log_warn!("quality", "网络质量检测完成: {}/{}项测试失败 [{}]", failed_count, total_count, failed_names.join(", "));
    } else {
        crate::log_info!("quality", "网络质量检测完成: 全部{}项测试成功, 耗时{}ms", total_count, now.elapsed().as_millis());
    }

    result
}

#[cfg(test)]
mod tests {
    use super::{run_with_cancellation, QualityRunGeneration};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use tokio_util::sync::CancellationToken;

    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }

    #[tokio::test]
    async fn 取消会丢弃在途检测且不交付迟到结果() {
        let token = CancellationToken::new();
        let dropped = Arc::new(AtomicBool::new(false));
        let operation = {
            let dropped = dropped.clone();
            async move {
                let _flag = DropFlag(dropped);
                std::future::pending::<()>().await
            }
        };
        let mut task = Box::pin(run_with_cancellation(operation, Some(&token)));
        tokio::select! {
            _ = &mut task => panic!("在途检测不应在取消前完成"),
            _ = tokio::task::yield_now() => {}
        }
        assert!(!dropped.load(Ordering::Acquire));

        token.cancel();
        assert!(task.await.is_none());
        assert!(dropped.load(Ordering::Acquire), "取消必须 drop 检测 future");

        let late_token = CancellationToken::new();
        let late = run_with_cancellation(
            async {
                late_token.cancel();
                42
            },
            Some(&late_token),
        )
        .await;
        assert_eq!(late, None, "完成与取消同时发生时不得交付结果");
        assert_eq!(run_with_cancellation(async { 42 }, None).await, Some(42));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn 真机当前出口双目标绑源探测() {
        // 只读真机测试：无物理默认路由/校园网的环境（CI runner）按既有约定显式跳过，
        // 而非 unwrap panic。环境满足时下面的双目标绑源断言照常严格执行。
        let Ok(current) = crate::platform::best_route::current_outbound_v4() else {
            println!("跳过：本机无可用物理默认路由");
            return;
        };
        let Ok(adapters) = crate::network::get_adapters_cached() else {
            println!("跳过：无法枚举适配器缓存");
            return;
        };
        let Some(adapter) = adapters.iter().find(|adapter| adapter.name == current.alias) else {
            println!("跳过：当前出口 {} 不在适配器列表中", current.alias);
            return;
        };
        let started = std::time::Instant::now();
        let ok = crate::infra::async_util::block_on_sync(super::check_internet_access_with_if(
            &adapter.ip,
            None,
            true,
            true,
            Arc::new(AtomicBool::new(false)),
            true,
            std::time::Duration::from_secs(3),
            &[],
        ));
        println!("当前出口={} 源IP={} 公网可达={} 耗时={}ms", current.alias, adapter.ip, ok, started.elapsed().as_millis());
        let detail = crate::infra::async_util::block_on_sync(crate::network::timing::measure_https_timing(
            "www.baidu.com",
            443,
            Some(adapter.ip.parse().unwrap()),
            std::time::Duration::from_secs(3),
            true,
            true,
        ));
        println!("HTTPS诊断: success={} error={:?} dns={} tcp={} tls={} http={}", detail.success, detail.error, detail.dns_ms, detail.tcp_ms, detail.tls_ms, detail.ttfb_ms);
        let system = crate::infra::async_util::block_on_sync(crate::network::timing::measure_https_timing(
            "www.baidu.com",
            443,
            None,
            std::time::Duration::from_secs(3),
            true,
            true,
        ));
        println!("系统路由复核: success={} error={:?}", system.success, system.error);
        if !system.success {
            println!("跳过：本机当前无外网连通（系统路由也不可达），不判定当前出口健康");
            return;
        }
        assert!(ok, "当前出口双目标绑源 HTTPS 均失败");
    }

    #[test]
    fn 代际推进作废旧启动且只允许当前代际收尾() {
        let generation = QualityRunGeneration::new();
        let first = generation.advance();
        assert!(generation.is_current(first));

        let second = generation.advance();
        assert!(second > first);
        assert!(!generation.is_current(first));
        assert!(generation.is_current(second));
    }
}
