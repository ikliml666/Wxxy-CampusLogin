---
title: cargo 编译工具链（P 核约束）
type: module
source_files:
  - scripts/cargo-pcore.ps1
  - scripts/project-build-cache.ps1
tags: []
generated_by: fsoft-native
fsoft_page: build_deployment_configuration/build_deployment_configuration_cargo_tooling.md
---
# cargo 编译工具链（P 核约束）

本页描述 `build_deployment_configuration` 下的 **cargo 编译工具链** 子模块，其核心是脚本 `scripts/cargo-pcore.ps1`，同目录的 `scripts/project-build-cache.ps1` 提供配套的「构建缓存单点」。前者是仓库中唯一一个直接干预 Cargo 调度行为的本地工具：它在混合架构（P 核 + E 核）Windows 机器上把 `cargo` 及其 `rustc` 子进程的 CPU 亲和性收敛到 P 核，并把 `CARGO_BUILD_JOBS` 设为「P 核逻辑线程数」与上限 8 中的较小值，从而避免编译线程被调度到能效核而显著拖慢 Rust 编译。

两个脚本都不是打包脚本，也不产出任何制品；它们的定位是「编译加速与构建稳定性」基础设施，供开发者与本地发布流程在 crate 目录下手工调用或 dot-source。

## 模块定位与边界

| 维度 | 说明 |
| --- | --- |
| 输入 | 任意 Cargo 子命令及其参数（如 `check --all-targets`、`build --release`、`test`） |
| 输出 | 与直接执行 `cargo` 完全一致的 stdout/stderr 与退出码（`exit $LASTEXITCODE`） |
| 副作用 | 仅影响**当前进程及其子进程**：设置 `CARGO_BUILD_JOBS` 环境变量（取 P 核逻辑线程数与上限 8 的较小值）、设置当前进程的 ProcessorAffinity |
| 不做什么 | 不修改系统全局配置、不写入 `.cargo/config.toml`、不持久化任何状态、不改变 `CARGO_TARGET_DIR` |
| 运行前提 | 64 位 PowerShell（`[IntPtr]::Size -eq 8`），Windows 平台 |

与相邻构建能力的分工：

- 桌面端完整发布构建（前端 + Tauri 打包 + 产物归集 + SHA256 校验文件）由 `tauri-app/build.ps1` 负责，见 [桌面端构建](build-deployment-configuration-desktop-build.md)。
- Android 端 APK 打包与 Gradle/Kotlin 交叉编译由 `android/build-apk.ps1`（模板 `android/build-apk.template.ps1`）与 `android/build-frontend.ps1` 负责，见 [Android 构建](build-deployment-configuration-android-build.md) 与 [Android 插件](build-deployment-configuration-android-plugins.md)。
- 发布版本号、`[profile.release]` 与打包配置的权威来源见 [发布配置](build-deployment-configuration-release.md)。
- 缓存位置与 MSVC 环境由同模块的 `scripts/project-build-cache.ps1`（`Use-ProjectBuildCache` / `Use-ProjectMSVC`）统一到仓库内 `target-tmp`，各构建入口在编译前 dot-source 它；本脚本不改变缓存位置，两者可叠加使用。
- CI 中 Rust 侧的校验（`cargo test`）由 `.github/workflows/quality.yml` 的 `desktop-rust` job 执行，**不经过**本脚本；安卓 Rust 工程的 `aarch64-linux-android` 交叉编译检查（`cargo check --all-targets`）由同一工作流的 `android-rust-cross` job 承担，同样不经过本脚本。

## 架构与调用位置

脚本位于仓库根 `scripts/` 目录，是一个「进程级包装器」：上层是开发者或发布脚本，下层是 Cargo 构建图。同目录的 `scripts/project-build-cache.ps1` 是配套的「构建缓存单点」，只决定中间产物写到哪里，与作业数/亲和性无关（详见下文第 6 节）。

```mermaid
flowchart TB
    subgraph callers["调用方"]
        DEV["开发者手工调用<br/>pwsh scripts/cargo-pcore.ps1 ..."]
        REL["本地发布流程<br/>tauri-app/build.ps1 等"]
    end

    subgraph tooling["scripts/cargo-pcore.ps1"]
        ARGS["参数归一<br/>剥除前导 --"]
        TOPO["PCoreTopology.Detect()<br/>GetLogicalProcessorInformationEx"]
        DECIDE{"拓扑判定"}
        AFF["ProcessorAffinity 赋值"]
        JOBS["CARGO_BUILD_JOBS 赋值"]
        EXEC["& cargo @cargoArgs<br/>exit $LASTEXITCODE"]
    end

    subgraph cargo["Cargo 构建"]
        CARGO["cargo"]
        RUSTC["rustc 编译线程"]
        SUB["子进程继承 affinity 与环境变量"]
    end

    DEV --> ARGS
    REL --> ARGS
    ARGS --> TOPO
    TOPO --> DECIDE
    DECIDE -->|"多 processor group"| JOBS
    DECIDE -->|"P 核少于全部逻辑核"| AFF
    DECIDE -->|"同构 CPU"| JOBS
    AFF --> EXEC
    JOBS --> EXEC
    EXEC --> CARGO
    CARGO --> RUSTC
    RUSTC --> SUB
```

`tauri-app/build.ps1` 采用的是粗粒度策略：`$env:CARGO_BUILD_JOBS = [Environment]::ProcessorCount`（逻辑处理器总数）并固定 `CARGO_TARGET_DIR`；本脚本则进一步区分 P 核与 E 核。二者互不依赖，可组合使用（例如先用本脚本验证 P 核亲和性，再执行完整打包）。

## 核心实现解析

### 1. 脚本头部约定

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
if ([IntPtr]::Size -ne 8) { throw 'cargo-pcore.ps1 需要 64 位 PowerShell' }
```

- `$ErrorActionPreference = 'Stop'` 让脚本自身的托管异常立即失败；
- `$PSNativeCommandUseErrorActionPreference = $false` 保证 `cargo` 失败时**不**被升级为终止异常，而是通过 `$LASTEXITCODE` 原样透传，这是包装器保持「行为与直接调用 cargo 一致」的关键；
- 显式设置 UTF-8 输出编码，避免中文提示在 `chcp 936` 终端下乱码；
- 强制 64 位：内联 C# 以 `Marshal.ReadInt64` 读取 `GROUP_AFFINITY.Mask`，该结构在 x64 上为 8 字节掩码、16 字节步长，32 位布局不同，无法复用。

### 2. 参数透传（不声明 param）

脚本刻意**不声明 `param` 块**，让 `--release`、`--lib`、`--all-targets` 等全部原样落入 `$args`：

```powershell
$cargoArgs = @($args)
if ($cargoArgs.Count -gt 0 -and $cargoArgs[0] -eq '--') {
    $cargoArgs = @($cargoArgs | Select-Object -Skip 1)
}
```

若声明了 `param`，PowerShell 会把 cargo 的命名参数误解析为脚本参数并报错。前导 `--` 会被剥除，使得 `pwsh scripts/cargo-pcore.ps1 -- build --release` 与 `pwsh scripts/cargo-pcore.ps1 build --release` 等价。

### 3. 拓扑探测：`PCoreTopology.Detect()`

脚本通过 `Add-Type` 内联一段 C#（仅在类型尚未加载时编译，同一 PowerShell 会话内复用），P/Invoke 调用 `kernel32!GetLogicalProcessorInformationEx`，以 `relationship = 0`（`RelationProcessorCore`）枚举**物理核**，再逐条读取其处理器组信息：

| 结构字段 | 偏移 | 用途 |
| --- | --- | --- |
| `Relationship` | 0 | 关系类型（此处恒为物理核） |
| `Size` | 4 | 当前条目总长度，用于步进遍历 |
| `Flags` | 8 | `LTP_PC_SMT = 0x1` 即该物理核启用超线程，据此判定 P 核 |
| `GroupCount` | 30 | 该核涉及的 processor group 数量 |
| `GROUP_AFFINITY[]` | 32 起，步长 16 | `Mask`（8 字节，偏移 0）为组内逻辑处理器掩码；`GroupId`（2 字节，偏移 8）为组号 |

返回值是一个四元组 `long[]`：

```text
[0] pAffinity    P 核逻辑处理器掩码（按位或聚合，仅 group 0 有效）
[1] pLogical     P 核逻辑线程数
[2] totalLogical 全部逻辑线程数
[3] multiGroup   是否检测到 GroupId != 0 的第二个处理器组（0/1）
```

`CountBits` 以 `v &= v - 1` 逐位清零统计掩码中置位的逻辑处理器数。

> 判定依据说明：Windows 上 E 核不报告 `LTP_PC_SMT`，而 P 核因超线程会置位该标志。因此「带 SMT 标志的物理核 = P 核」在 Intel 12 代及之后的混合架构上成立；对 AMD 全大核或早期 Intel 同构 CPU，所有物理核都带该标志，`pLogical == totalLogical`，脚本自然退化为「不设亲和性」。

### 4. 决策与生效

```mermaid
flowchart TD
    START["Detect() 返回 4 元组"] --> JOBS["jobs = min(pLogical > 0 ? pLogical : totalLogical, 8)<br/>写入 env:CARGO_BUILD_JOBS"]
    JOBS --> MG{"multiGroup != 0?"}
    MG -->|"是"| SKIP["跳过 affinity<br/>提示仅限制 jobs"]
    MG -->|"否"| SMT{"pAffinity != 0 且<br/>pLogical < totalLogical?"}
    SMT -->|"是（混合架构）"| SET["GetCurrentProcess().ProcessorAffinity = pAffinity<br/>提示 P核/全部 线程数与掩码"]
    SMT -->|"否（同构 CPU）"| HOMO["不修改 affinity<br/>提示同构 CPU 与 jobs"]
    SKIP --> RUN["& cargo @cargoArgs"]
    SET --> RUN
    HOMO --> RUN
    RUN --> EXIT["exit $LASTEXITCODE"]
```

三个分支的取舍：

1. **多 processor group**：单次 `ProcessorAffinity` 赋值只能作用于一个组，跨组聚合的掩码无意义，因此只保留 `jobs` 限制（这也是 Windows 上 >64 逻辑处理器机器的必要条件）；
2. **混合架构**：设亲和性后，`cargo` 启动的 `rustc` 及其所有子进程自动继承掩码，无需逐个进程设置；
3. **同构 CPU**：掩码等于全集，设与不设等价，明确跳过以减少误解。

作业数另有固定上限：脚本把 `jobsCap` 硬编码为 **8**（等于 P 核物理核数，每核 1 个任务），最终 `jobs = [Math]::Min($available, $jobsCap)`，其中 `$available` 为 P 核逻辑线程数（`pLogical` 为 0 时回退为全部逻辑线程数）。因此即使机器有更多 P 核逻辑线程，实际写入的 `CARGO_BUILD_JOBS` 也不会超过 8；三个分支的提示行输出的 `jobs=` 均是该封顶后的值。

`CARGO_BUILD_JOBS` 与环境变量形式的 `build.jobs` 优先级高于 `.cargo/config.toml`。仓库根目录当前**不存在** `.cargo/config.toml`，因此本脚本与 `tauri-app/build.ps1` 是仅有的两处作业数控制点——脚本注释也说明了这一点：通过本脚本启动的 `cargo` 一律受该上限约束，不受所在目录配置的影响。

### 5. 执行与退出码

```powershell
& cargo @cargoArgs
exit $LASTEXITCODE
```

使用调用运算符 `&` 直通执行（不重定向、不管道），保留 cargo 的进度条与颜色输出；退出码原样返回，使 `pwsh scripts/cargo-pcore.ps1 test` 可直接嵌入 `if ($LASTEXITCODE -ne 0) { throw ... }` 这类上层脚本的判断链。

### 6. 构建缓存单点：`scripts/project-build-cache.ps1`

同目录的另一个脚本与本脚本职责正交——它只管「缓存与工具链环境放在哪里」，不碰作业数与亲和性。发布、APK 与前端构建入口在编译前 dot-source 它：

- `Use-ProjectBuildCache -Target desktop|android`：以 `$PSScriptRoot/..` 为仓库根，把 `CARGO_TARGET_DIR` 设为 `target-tmp/cargo/<Target>`（桌面与安卓按端隔离，避免 host build-script 并发争用）、`CARGO_HOME` 设为 `target-tmp/cargo-home`、`GRADLE_USER_HOME` 设为 `target-tmp/gradle-home`、`npm_config_cache` 与 `NPM_CONFIG_CACHE` 设为 `target-tmp/npm-cache`，并把 `TEMP`/`TMP` 一并指向 `target-tmp/tmp`，避免 cl/cc-rs/Gradle 的响应文件与临时对象回落到系统 TEMP；随后逐个 `New-Item -Force` 建目录。
- `RUSTUP_HOME`、`ANDROID_HOME`、`JAVA_HOME` 属于工具链而非构建缓存，脚本刻意不改动，保持用户现有配置。
- `Use-ProjectMSVC`：仅在 Windows 且当前进程尚无 `INCLUDE`/`LIB` 时生效——用 `vswhere` 定位 Visual Studio，校验 `VC\Auxiliary\Build\vcvars64.bat` 存在后，通过 `cmd.exe /d /c "...vcvars64.bat && set"` 把环境变量导入**当前进程**（`Process` 作用域），不打印 `set` 输出、不修改全局环境；缺失 `vswhere`/`vcvars64.bat` 或导入后 `INCLUDE`/`LIB` 仍为空即 `throw`。
- 只有真正编译 Rust/C/C++ 的入口才调用 `Use-ProjectMSVC`；纯前端入口不依赖 Visual Studio。

因此 `cargo-pcore.ps1` 与 `project-build-cache.ps1` 可组合使用：前者决定「并行多少、跑在哪些核」，后者决定「中间产物写到哪里」，两者都只作用于当前进程及其子进程。

## 交互时序

```mermaid
sequenceDiagram
    participant U as 开发者/发布脚本
    participant P as cargo-pcore.ps1
    participant W as kernel32
    participant C as cargo
    participant R as rustc

    U->>P: pwsh scripts/cargo-pcore.ps1 build --release
    P->>P: 校验 64 位 PowerShell
    P->>P: 归一 $args，剥除前导 --
    P->>W: GetLogicalProcessorInformationEx(RelationProcessorCore)
    W-->>P: 物理核条目缓冲
    P->>P: 遍历条目，聚合 LTP_PC_SMT 掩码与计数
    P->>P: env:CARGO_BUILD_JOBS = min(P 核逻辑线程数, 8)
    P->>P: 必要时设置当前进程 ProcessorAffinity
    P->>C: cargo build --release（继承环境与亲和性）
    C->>R: 派生 rustc（继承同一掩码）
    R-->>C: 编译结果
    C-->>P: 退出码
    P-->>U: exit $LASTEXITCODE
```

## 使用方式

在目标 crate 目录（或任何需要编译的工作目录）下执行：

```powershell
# 静态检查，包含所有 target
pwsh scripts/cargo-pcore.ps1 check --all-targets

# release 构建
pwsh scripts/cargo-pcore.ps1 build --release

# 桌面端 Rust 单测（等价于 quality.yml 的 desktop-rust job 内容，但受 P 核约束）
cd tauri-app/src-tauri
pwsh ../../scripts/cargo-pcore.ps1 test

# 显式分隔符写法（等价）
pwsh scripts/cargo-pcore.ps1 -- build --release
```

典型输出（混合架构，P 核 16 线程但被上限封顶为 8）：

```text
cargo-pcore: P核 16 线程 / 全部 24 线程，affinity=0xFFFF，jobs=8
```

同构 CPU 下（逻辑线程数超过上限时同样封顶）：

```text
cargo-pcore: 同构 CPU，共 16 线程，jobs=8（不修改 affinity）
```

## 与仓库其他构建环节的关系

| 构建环节 | 文件 | 与 cargo 作业数/亲和性的关系 |
| --- | --- | --- |
| 桌面端一键打包 | `tauri-app/build.ps1` | 自行设置 `CARGO_BUILD_JOBS = ProcessorCount`，并把 `CARGO_TARGET_DIR` 固定到项目内 `target/`（或 `-TargetDir` 指定目录）；不调用本脚本 |
| 桌面端打包前钩子 | `tauri-app/src-tauri/tauri.conf.json` → `build.beforeBundleCommand` | 执行 `cargo build --release --bin campus-login-core` 并复制到 `binaries/`；该调用不经过本脚本，继承父进程环境 |
| 桌面端构建脚本 | `tauri-app/src-tauri/build.rs` | 注入 `APP_VERSION`、生成 `externalBin` 占位；与本脚本无耦合，但同样运行在受亲和性约束的编译进程中 |
| Android 交叉编译 | `android/build-apk.template.ps1` | 通过 `tauri android build --target aarch64 --apk` 触发 Rust 交叉编译；受 Cargo 作业数影响，但脚本未显式设置 |
| Android release 档 | `android/src-tauri/Cargo.toml` → `[profile.release]` | `lto = "fat"`、`codegen-units = 1`，本身即单 codegen unit，编译并行度主要来自 crate 级并行，故 `jobs` 设置收益明显 |
| 桌面 release 档 | `tauri-app/src-tauri/Cargo.toml` → `[profile.release]` | `lto = "thin"`、`codegen-units = 16`，单元内并行更充分，亲和性收益更大 |
| CI Rust 校验 | `.github/workflows/quality.yml` → `desktop-rust` | `cargo test` 直接执行，CI runner 为同构 vCPU，无需本脚本 |
| 构建缓存单点（本模块另一脚本） | `scripts/project-build-cache.ps1` | 由发布、APK 与前端构建入口 dot-source：`Use-ProjectBuildCache -Target desktop/android` 把 `CARGO_TARGET_DIR`、`CARGO_HOME`、`GRADLE_USER_HOME`、npm 缓存与 `TEMP`/`TMP` 全部指向仓库内 `target-tmp`，`Use-ProjectMSVC` 导入 `vcvars64.bat` 环境；**不修改** `CARGO_BUILD_JOBS`、也不设 affinity，与本脚本职责正交 |

由此可以得出一个实用结论：`CARGO_BUILD_JOBS` 与 `[profile.release]` 的 `codegen-units` 是相互作用的两个旋钮——`codegen-units = 1` 时作业数的作用主要体现为 crate 级并行，而在 `codegen-units = 16` 时单个大 crate 内部也会并行，此时若线程被调度到 E 核，编译时间劣化更明显。

## 限制与故障排查

| 现象 | 原因 | 处理 |
| --- | --- | --- |
| `cargo-pcore.ps1 需要 64 位 PowerShell` | 使用了 32 位 `powershell.exe` | 使用 `pwsh`（PowerShell 7 x64）或 64 位 Windows PowerShell |
| 提示「检测到多个 processor group，跳过 affinity」 | 逻辑处理器跨组（通常 >64 线程） | 属预期降级，仅保留 `jobs` 限制；可改用进程启动时的组亲和性工具 |
| 提示「同构 CPU」但机器确为混合架构 | 物理核未置 `LTP_PC_SMT`，或虚拟化层屏蔽了拓扑 | 在物理机执行；虚拟机中拓扑不可靠 |
| 编译仍然慢、CPU 占用不满 | `jobs` 被上限 8 封顶，或 P 核线程数偏少，crate 级并行不足 | 临时绕过上限：改用 `cargo build --jobs 24` 直接调用，或临时调大脚本内的 `$jobsCap`（脚本会无条件覆写 `CARGO_BUILD_JOBS`，预先设置的 `$env:CARGO_BUILD_JOBS` 不生效） |
| cargo 参数被误解析 | 误用 `param` 语法传参 | 参数一律放在脚本名之后原样传递，不要写成脚本命名参数 |
| 退出码未透传 | 外层使用管道或重定向包裹脚本 | 直接调用脚本；脚本自身已用 `exit $LASTEXITCODE` 透传 |

需要注意的边界：亲和性只影响**当前进程树**，不会影响已运行的 IDE 语言服务器（如 rust-analyzer）或其它终端的编译；若希望整套开发环境都受约束，需要在启动这些工具时同样经由本脚本或等价机制。

## 相关页面

- 上层模块总览：[build_deployment_configuration](build-deployment-configuration.md)
- 桌面端构建与前端打包：[桌面端构建](build-deployment-configuration-desktop-build.md)
- Android 构建（Gradle / 交叉编译）：[Android 构建](build-deployment-configuration-android-build.md)
- Android 原生插件构建脚本：[Android 插件](build-deployment-configuration-android-plugins.md)
- 版本号、release profile 与打包配置：[发布配置](build-deployment-configuration-release.md)
