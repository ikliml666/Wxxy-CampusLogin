### P1/P2 架构深化：同源 DTO、共享前端边界、巡检状态收口与无 Tauri core（2026-12-05，分支 feat/sess-session-87ec7b99-2178-47ce-a379-329726a1--p0-architecture-baseline）

**为什么**：P0 已建立契约与持续验证基线，但双端配置/账号类型仍靠人工复制，前端纯规则与同构状态继续漂移，巡检会话状态散落，core 仍携带桌面 GUI 依赖，且保存失败与安卓新建账号存在真实契约缺陷。本次按垂直切片推进，不做大爆炸重写，也不恢复单实现 trait。

**架构改进**：

- 新增零依赖 `scripts/config-dto.mjs` 与 fixtures：分别以桌面 Rust `Config`、安卓 Rust `Settings` 和两端 `AccountResult` 为源生成 TypeScript DTO，`--check` 接入 CI；serde 默认值、迁移、完整 JSON 相等与 round-trip 锁定真实契约，保留平台字段差异。
- 共享零平台依赖的 `checkWindow`、`cn`、日志 transport 与 `useAsyncLock` / `usePageIdle`；语义稳定的双端 `useConfigStore` 收敛为单一实现，各端 DTO、IPC、日志和主题适配经端内别名注入。原两端重复测试迁入共享测试并由双端各自执行，不是删测或放宽断言。
- 巡检三个进程级会话静态迁入 `CheckSession`，原启动/停止/退出路径保持原子一次性；纯判定提取到 `check_decision.rs`，组合测试锁定刷新/退出行为。没有借清单强上大状态机。
- `main.rs` 收敛为启动入口，helper 早退、RTSS、WebView2 环境变量与 runtime 顺序保持不变；bin 不再重复声明和运行整套 lib 测试。
- `campus-login` 默认 `desktop-app` feature 隔离 Tauri/GUI，core bin 以 `--no-default-features` 构建时正常依赖树无 `tauri`，`tauri-build` 只作为 build-dependency；安卓 UI 进程仍走默认 feature并复用 `EventBus`/日志共享面（仅按 feature 门控，不按 `desktop` cfg）。自启凭据与计划任务适配拆分 `AppHandle` 和 core 路径，ProgramData 解析语义保持系统 API → 环境变量 → 固定路径。
- 编译缓存全部收进仓库 `target-tmp`：新增 `scripts/project-build-cache.ps1` 统一设置 Cargo target/home、Gradle、npm 与编译 TEMP；`.cargo/config.toml` 的 `target-dir` 改为项目内相对路径，受控安卓入口同时显式导入 MSVC 环境。废弃「target 移出工作区规避 Low 完整性标签」旧决策——ACL 诊断证明当前工作区无该标签，真实失败是 MSVC 环境缺失与目标路径过长。
- helper `set_metric` 编码/解码单点化并覆盖互逆与非法输入。

**缺陷修复**：

- 双端 `create_account` 成功只返回 `success: true`，不切账号、不把默认配置当当前配置应用；安卓 `AccountResult.config` 改强类型 `Settings` 并继续掩码密码/VPN 密文。真实浏览器验证账号列表 3→4 后当前账号仍为“主账号/24385214”。
- `save_config` 结构化错误统一 `{ code, message }`；前端 API/store 立即解包，`success: false` 或 IPC 拒绝不再被当成保存成功清除 dirty，保留后端错误码与消息。

**验证**：P0 契约 10/10、DTO 生成器 9/9 及两份 `--check` exit 0；桌面 25 文件 181/181、安卓 6 文件 68/68，双端 tsc 与生产构建通过；双端真实浏览器新建账号不覆盖当前配置。桌面 Rust 全量最终编辑后 746 passed / 0 failed / 6 ignored、bin 目标 0 测试，9 个集成套件全过，core 依赖边界 9/9；安卓 aarch64 `--all-targets` exit 0。隔离 worktree 路径达 143 字符，cc-rs/link.exe 在 260 字符上限处失败，验证在仓库内浅路径缓存副本上完成，最终缓存已移回 `target-tmp`；正式 checkout 路径短，不触发该上限。真机视觉、生物识别与 GitHub Actions 实际触发未验证。

### P0 跨端契约与持续验证基线：自动契约门禁、安卓解环与质量页、双端可信构建（2026-12-04，分支 feat/sess-session-87ec7b99-2178-47ce-a379-329726a1--p0-architecture-baseline）

**为什么**：架构审查确认主要差距在工程化底座而非业务协议核心：双端命令/事件靠人工同步，仓库没有 CI，安卓前端没有测试入口，身份适配器存在 eager cycle，手机质量胶囊可进入没有渲染分支的空白页，且打包入口可绕过 TypeScript 检查。本次只落地 P0 可信基线，不提前展开 P1/P2 重构。

**改了什么**：

- 新增 `scripts/check-contract.mjs` 与 `contracts/tauri-contract.json`：从两端 `generate_handler!`、前端 invoke/listen 和后端 emit 自动提取快照；未注册命令、非白名单未发射事件和陈旧快照直接失败。两条静态扫描例外显式记录原因。解析回归覆盖同文件多宏、`emit_to` 第二参、Rust 生命周期与字符字面量、注释/字符串伪调用、偶数反斜杠及原型链事件名，避免误采和漏采。
- 新增 `.github/workflows/quality.yml`（Node 22 / Windows）：契约自测与快照校验、双端 `npm ci → npm run build → npm test`、桌面 `cargo test`；构建脚本内含类型检查，不重复执行，也不运行基线失败的 Android host cargo。
- 安卓身份编排迁到 `auth/identityVerification.ts`，低层 `tauriApi` 不再依赖应用 store，解除 `tauriApi → faceVerifyStore → useConfigStore → tauriApi`；删除未注册的 `verify_windows_identity` 死 IPC，保留系统生物识别、设备凭据、2D 人脸回退及 `verify_biometric_identity` 真实结果上报。新增 8 项公开入口编排测试。
- 新增手机页签单一 registry，底栏、恢复白名单和渲染工厂同源，`Record<MobileTab, ...>` 强制穷尽；补上真实 `QualityPanel`。真实 App + jsdom 回归先复现空白，再验证胶囊进入质量明细、底栏各页非空和非法页签回落；另以删除 quality 工厂触发 TS2741 验证编译期门禁。
- 桌面 `dock-lens` 两项失败的根因是测试用 `Object.keys(Map)` 读取几何数据，改为 `Array.from(geometry.keys())`；未改产品代码、断言或跳过测试。
- 双端构建统一先类型检查再 Vite；新增受控 `android/build-frontend.ps1` 和 `build-apk.template.ps1`，本机未跟踪 `build-apk.ps1` 逐字节未动。锁文件统一使用 npmjs.org 源，在既有 semver 内补丁升级 Vite/Vitest 等依赖，并修正 `nwsapi` 版本与官方 tarball/integrity 不一致的锁元数据。

**验证**：契约 `node:test` 10/10、真实快照 `--check` exit 0（桌面 79 命令 / 18 emit / 19 listen，安卓 69 / 10 / 10，共同命令 44）；桌面 `npm ci`、`npm audit`（0）、`tsc`、23 文件 135 项测试和生产构建（2203 modules）全绿；安卓真实 `pwsh android/build-frontend.ps1` exit 0（2215 modules）、`tsc`、2 文件 13 项测试与 `npm audit`（0）全绿；桌面 `cargo test` exit 0（lib 714 passed / 6 ignored，集成套件全过）。移动页签采用真实 App DOM 渲染验证，未宣称真机视觉或生物识别实测。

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
