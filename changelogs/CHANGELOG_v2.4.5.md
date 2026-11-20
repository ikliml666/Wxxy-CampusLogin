### 无头核心凭据跟随修复：目录 ACL 收紧拆两步，单文件失败不再卡死每次保存（2026-11-20，分支 fix/core-acl-follow-and-real-ssid）

**为什么**：用户机器上每次保存配置都报「无头核心凭据跟随更新失败: 收紧核心目录 ACL 失败: C:\ProgramData\CampusLoginCore\core.log: 拒绝访问」。实测取证（提权 icacls）：目录与 core-config.json 的 ACL 均正常（SYSTEM+Administrators），但 core.log 遗留 DACL owner=SYSTEM 且拒绝 Administrators 访问——它是历史版本（2026-10-25 评审修复引入 `/T` 之前）创建的文件，当时收紧只作用于目录自身。新实现把「`/T` 遍历中单文件失败」升级成了整体失败，于是凭据跟随在这台机器上永久卡死：新密码永远写不进无头核心配置。

**改了什么**（`tauri-app/src-tauri/src/helper/mod.rs` 的 `run_register_boot_task`）

- ACL 收紧拆成两步：**目录自身**（`/inheritance:r` + 显式 grant，不带 `/T`）失败仍整体失败——含密码密文的新配置会落在这个目录下，这是安全边界；**既有文件清理**（`/T`）失败降级为 helper 日志继续执行——core-config.json 稍后原子重写并单独设 ACL（既有双保险），其余文件不含凭据，单个文件 ACL 异常不该阻断凭据更新。
- 配置文件写完后的单独 ACL 设置保持不变，保密边界不受影响。

**验证**：桌面 `cargo test` 全绿（714 passed / 0 failed）、`cargo check --target aarch64-linux-android --all-targets` 通过；用户机器提权实测复现过「core.log 拒绝访问」，另对现场做了一次 core.log ACL 修复（takeown + 恢复 SYSTEM+Administrators:F、owner 归还 SYSTEM），旧版本应用的凭据跟随即恢复可用。

### 免定位机器读真实 SSID：免定位兜底链改为直调 → 事件日志 → NLA，就寝守则放行判定不再被连接名后缀骗过（2026-11-20，分支 fix/core-acl-follow-and-real-ssid）

**为什么**：位置服务关闭的机器上 `netsh wlan show interfaces` 被位置权限拦截，SSID 读取走 NLA COM 兜底——但 NLA 返回的是**网络连接名**而非 SSID：同 SSID 的网络实例变化后 Windows 会加序号后缀。用户机器实测：热点广播 SSID 为 "Realme GT 8 Pro"（profile 与 WLAN 事件日志 8001 均为原名），NLA 却报 "Realme GT 8 Pro 105"，就寝守则按全等匹配放行名单永远判不中——连着放行网络仍被反复要求切换，且第一次连接尝试「受理成功但判定仍未达成」后即计入本窗口失败名单，整晚静默不再尝试，表现为「不会自动连接放行名单中的 WiFi」。

**改了什么**（`tauri-app/src-tauri/src/network/subnet.rs`）

- 新增 `ssid_from_wlan_query_interface`：`WlanQueryInterface(wlan_intf_opcode_current_connection)` 直调读当前连接的 `dot11Ssid` 真实广播值，句柄/枚举失败返回 Err 交下一级兜底，接口均未连接返回 Ok(None)。
- 免定位兜底链调整为：**WlanQueryInterface 直调 → WLAN 事件日志（最近 8001 事件的真 SSID）→ NLA COM（实时，但值是连接名）**。事件日志 8001 记录的是 dot11Ssid 真值（本机实测 "Realme GT 8 Pro"），代价是最近事件推断而非实时；NLA 名可能带实例序号后缀，从原第二位降到殿后。netsh 正常的机器不受影响。

**验证**：桌面 `cargo test` 全绿（714 passed / 0 failed）、安卓 aarch64 交叉 check 通过；本机真机实测取证——`WlanQueryInterface` 在位置服务关闭时同样返回 ERROR_ACCESS_DENIED（qrc=5，与 WlanConnect 的扫描豁免不同族，自动降级到事件日志），NLA 报 "Realme GT 8 Pro 105" 而事件日志 8001 报 "Realme GT 8 Pro"。
