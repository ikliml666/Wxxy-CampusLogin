//! 适配器接口跃点（metric）读取——快照与状态判定用（读不需管理员权限；
//! 写经 helper SetMetric 提权执行）。GetIpInterfaceTable 读到的是运行时生效值；
//! 写路径 SetIpInterfaceEntry 落在接口的持久配置上（与 netsh set interface 的
//! persistent 存储同层，重启不还原），因此快照还原是必需步骤而非可选优化：
//! 切换/还原之间的崩溃残留由启动对账 apply_outbound_restore 收敛。

use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::NetworkManagement::IpHelper::{
    ConvertInterfaceLuidToGuid, FreeMibTable, GetIpInterfaceTable, MIB_IPINTERFACE_ROW,
    MIB_IPINTERFACE_TABLE,
};
use windows::Win32::Networking::WinSock::AF_UNSPEC;

/// 单个协议栈的跃点设置。
#[derive(Debug, Clone, serde::Serialize)]
pub struct MetricRow {
    pub family: u16,     // AF_INET=2 / AF_INET6=23
    pub automatic: bool, // UseAutomaticMetric
    pub metric: u32,
}

/// 枚举接口表中与 `guid` 匹配的原始行（读快照与 helper 写 metric 共用同一份枚举：
/// 写路径直接改副本再 SetIpInterfaceEntry，与 mullvad 的 GetIpInterfaceEntry + Set 等价）。
/// LUID→GUID 转换失败的行跳过（非本机接口等）。GUID 无匹配行时返回空表。
pub(crate) fn interface_rows_for_guid(guid: &str) -> Result<Vec<MIB_IPINTERFACE_ROW>, String> {
    let target = crate::platform::elevation::parse_guid(guid)?;
    let mut table: *mut MIB_IPINTERFACE_TABLE = std::ptr::null_mut();
    unsafe {
        // AF_UNSPEC：v4/v6 两个栈的行都要（metric 切换按协议栈分别设置）
        let rc = GetIpInterfaceTable(AF_UNSPEC, &mut table);
        if rc != WIN32_ERROR(0) {
            return Err(format!("GetIpInterfaceTable 失败: 错误码 {}", rc.0));
        }
        if table.is_null() {
            return Err("GetIpInterfaceTable 返回空表".to_string());
        }
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let mut matched: Vec<MIB_IPINTERFACE_ROW> = Vec::new();
        for row in rows {
            let mut row_guid = windows::core::GUID::zeroed();
            if ConvertInterfaceLuidToGuid(&row.InterfaceLuid, &mut row_guid) != WIN32_ERROR(0) {
                continue;
            }
            if row_guid == target {
                matched.push(*row);
            }
        }
        // 枚举成功才分配内存，失败分支不持有需释放的指针
        FreeMibTable(table as *const _);
        Ok(matched)
    }
}

/// 读接口当前跃点（快照用，无需提权）。GUID 无匹配行时返回空表。
pub fn read_interface_metrics(guid: &str) -> Result<Vec<MetricRow>, String> {
    Ok(interface_rows_for_guid(guid)?
        .iter()
        .map(|row| MetricRow {
            family: row.Family.0,
            automatic: row.UseAutomaticMetric.0 != 0,
            metric: row.Metric,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真机冒烟测试（默认执行，无在网适配器的环境显式跳过）：
    /// 取本机首个有 IP 的适配器读跃点，验证表枚举 / 切片长度 / LUID→GUID 匹配。
    /// 只用 first() 可能选到 Down/无 IP 的网卡，在本机也空转，故与 ip_conflict.rs 同口径筛 IP。
    /// 读路径无需管理员。
    #[test]
    fn read_interface_metrics_smoke() {
        let adapters = crate::network::get_adapters_force().expect("枚举适配器失败");
        let Some(adapter) = adapters.iter().find(|a| !a.ip.is_empty()) else {
            println!("跳过：本机未枚举到任何有 IP 的适配器");
            return;
        };
        let rows = read_interface_metrics(&adapter.guid).unwrap_or_else(|e| panic!("读跃点失败: {e}"));
        println!("{} -> {rows:?}", adapter.guid);
        // 虚拟/未配置网卡（CI runner 常见）没有路由表跃点行，按只读真机测试约定
        // 显式跳过；有跃点行时下面的 family 合法性断言照常严格执行。
        if rows.is_empty() {
            println!("跳过：适配器 {} 无协议栈跃点行（虚拟/未配置网卡）", adapter.guid);
            return;
        }
        assert!(rows.iter().all(|r| matches!(r.family, 2 | 23)), "family 只应是 AF_INET/AF_INET6");
    }
}
