---
title: 构建与部署配置（build_deployment_configuration）
type: module
source_files:
  - version.json
  - tauri-app/frontend/package.json
  - tauri-app/frontend/tsconfig.json
  - tauri-app/frontend/tsconfig.node.json
  - tauri-app/frontend/vite.config.ts
  - tauri-app/frontend/vitest.config.ts
  - tauri-app/package.json
  - tauri-app/src-tauri/Cargo.toml
  - tauri-app/src-tauri/build.rs
  - tauri-app/frontend/vite.mock.config.ts
  - android/frontend/package.json
  - android/frontend/tsconfig.json
  - android/frontend/vite.config.ts
  - android/plugins/foreground-service/Cargo.toml
  - android/plugins/foreground-service/android/build.gradle.kts
  - android/plugins/foreground-service/build.rs
  - android/plugins/keystore/Cargo.toml
  - android/plugins/keystore/android/build.gradle.kts
  - android/plugins/keystore/build.rs
  - android/plugins/network-bind/Cargo.toml
  - android/plugins/network-bind/android/build.gradle.kts
  - android/plugins/network-bind/build.rs
  - android/src-tauri/Cargo.toml
  - android/src-tauri/build.rs
  - android/src-tauri/gen/android/app/build.gradle.kts
  - android/src-tauri/gen/android/build.gradle.kts
  - android/src-tauri/gen/android/buildSrc/build.gradle.kts
  - android/src-tauri/gen/android/settings.gradle
  - android/frontend/vite.mock.config.ts
  - tauri-app/src-tauri/src/account/crypto.rs
  - tauri-app/src-tauri/src/account/mod.rs
  - tauri-app/src-tauri/src/app/heartbeat.rs
  - tauri-app/src-tauri/src/app/lightweight.rs
  - tauri-app/src-tauri/src/app/mod.rs
  - tauri-app/src-tauri/src/app/shortcut.rs
  - tauri-app/src-tauri/src/app/shutdown.rs
  - tauri-app/src-tauri/src/app/startup.rs
  - tauri-app/src-tauri/src/app/tray.rs
  - tauri-app/src-tauri/src/app/webview_recovery.rs
  - tauri-app/src-tauri/src/app/window.rs
  - tauri-app/src-tauri/src/config/mod.rs
  - tauri-app/src-tauri/src/config/model.rs
  - tauri-app/src-tauri/src/config/night_switch.rs
  - tauri-app/src-tauri/src/config/outbound_switch.rs
  - tauri-app/src-tauri/src/config/persist.rs
  - tauri-app/src-tauri/src/config/schedule.rs
  - tauri-app/src-tauri/src/config/scheduled_tick.rs
  - tauri-app/src-tauri/src/config/validate.rs
  - tauri-app/src-tauri/src/infra/state/exit.rs
  - tauri-app/src-tauri/src/infra/state/mod.rs
  - tauri-app/src-tauri/src/infra/state/network.rs
  - tauri-app/src-tauri/src/infra/state/store.rs
  - tauri-app/src-tauri/src/lib.rs
  - tauri-app/src-tauri/src/main.rs
  - tauri-app/src-tauri/src/update/mod.rs
  - tauri-app/src-tauri/src/update/updater.rs
  - tauri-app/src-tauri/src/account/identity.rs
  - tauri-app/src-tauri/src/config/wifi_curfew.rs
  - tauri-app/src-tauri/src/version.rs
  - tauri-app/src-tauri/src/config/check_window.rs
  - scripts/cargo-pcore.ps1
  - .github/workflows/quality.yml
  - scripts/project-build-cache.ps1
  - tauri-app/src-tauri/src/app/entry.rs
  - android/src-tauri/gen/android/tauri.settings.gradle
tags: []
generated_by: fsoft-native
fsoft_page: build_deployment_configuration.md
---
# 构建与部署配置（build_deployment_configuration）

## 模块目的与范围

本模块集中描述「校园网登录助手」全栈工程的**构建、打包与部署配置**——即仓库中所有不属于业务运行时逻辑的声明式配置文件与构建脚本。它回答三个问题：

1. **一次完整的发布物是怎么从源码编译出来的？**——覆盖前端（Vite/TypeScript）、Rust 后端（Cargo/Tauri）、Android Gradle 构建链三条流水线，以及它们之间的耦合点。
2. **版本号、发布内容、签名与产物命名是如何统一治理的？**——包括 `version.json`（应用内更新流的版本权威源）、双端 `tauri.conf.json` 的打包参数、Android release 签名方案与 APK 命名等。
3. **这些构建产物在合入前如何被自动验证？**——由 `.github/workflows/quality.yml` 的三个 job 覆盖契约与前端快照、桌面 Rust 单测与无头 core 依赖边界、安卓 aarch64 交叉编译检查（详见下文「CI 质量门禁」）。

本模块不重复描述业务代码本身：前端组件、Hooks、后端命令、插件业务逻辑分别在各业务模块文档中说明（见文末「相关模块」）。

---

## 架构总览：三端构建拓扑

仓库是一个**双应用单共享协议核**的 Tauri 2 工程：桌面端（Windows）与安卓端共享同一份 Rust 协议/探测代码（路径依赖），各自拥有独立的前端工程壳与原生壳工程。

```mermaid
flowchart TD
    subgraph VER["版本治理层"]
        VJ["version.json<br/>应用内更新版本权威源"]
        TC["tauri.conf.json<br/>桌面版本权威源（2.4.3）"]
        TP["tauri.properties<br/>Android versionCode/versionName"]
    end

    subgraph DESK["桌面端（tauri-app/）"]
        DFE["frontend/package.json + vite.config.ts<br/>React 19 + Vite 6 + Vitest"]
        DTS["src-tauri/Cargo.toml<br/>crate campus-login<br/>bin: campus-login + campus-login-core"]
        DBUILD["src-tauri/build.rs<br/>版本注入 APP_VERSION + externalBin 占位"]
        DFE -->|npm run build| DIST["frontend/dist"]
        DIST -->|frontendDist| BUNDLE["NSIS 安装包<br/>Windows 桌面安装程序"]
        DTS -->|cargo build --release| BUNDLE
        DBUILD -.->|beforeBundleCommand 构建无头核心| BUNDLE
    end

    subgraph AND["安卓端（android/）"]
        AFE["frontend/package.json + vite.config.ts<br/>React 19 + Vite 6（:5174）"]
        ATS["src-tauri/Cargo.toml<br/>crate campus-login-android<br/>workspace 根：profile.release 在此生效"]
        AG["gen/android/*.gradle.kts<br/>AGP 8.11 + release 签名 + APK 命名"]
        TSG["gen/android/tauri.settings.gradle<br/>CLI 生成的 include/projectDir<br/>相对路径 + git 还原"]
        AFE -->|tsc --noEmit && vite build| ADIST["frontend/dist"]
        ADIST -->|assets| AAPK["Wxxy-CampusLogin_&lt;version&gt;.apk<br/>minSdk 29 / targetSdk 36"]
        ATS -->|cargo apk / gradle rust task| AAPK
        AG --> AAPK
        TSG --> AG
    end

    subgraph PLUGINS["安卓手写插件（android/plugins/）"]
        P1["foreground-service<br/>保活 + 开机自启"]
        P2["keystore<br/>AES-GCM 凭据加密"]
        P3["network-bind<br/>WLAN 进程绑定"]
    end

    CAMPUS["共享协议核<br/>tauri-app/src-tauri 的 Rust lib"]
    ATS -->|path 依赖 campus-login| CAMPUS
    P1 -->|links + COMMANDS 声明| AG
    P2 --> AG
    P3 --> AG

    PCORE["scripts/cargo-pcore.ps1<br/>cargo 绑定 P 核 + 限制 jobs"]
    PCORE -.->|包装 cargo 命令| DTS
    PCORE -.->|包装 cargo 命令| ATS

    TC -.->|读 version 行| DBUILD
    VJ -.->|检查更新弹窗| DESK
    VJ -.->|检查更新弹窗| AND
    TP -.->|版本号回读| AG

    CI[".github/workflows/quality.yml<br/>contract-and-frontend / desktop-rust / android-rust-cross"]
    CI -.->|cargo test + 无头 core 构建| DTS
    CI -.->|aarch64-linux-android 交叉编译检查| ATS
    CI -.->|npm run build + npm test| DFE
    CI -.->|npm run build + npm test| AFE
```

### 关键架构决策

| 决策 | 体现位置 | 原因 |
| --- | --- | --- |
| 版本号多处但单一权威 | `tauri.conf.json` 的 `version` 字段 | `build.rs` 行解析后通过 `cargo:rustc-env=APP_VERSION` 注入 Rust；`Cargo.toml` 仅保留 cargo 强制要求的字段，保持一致 |
| 无头登录核心为独立 bin | `Cargo.toml` 的 `[[bin]] campus-login-core` + `default-run` | SYSTEM 计划任务在 Windows 未登录桌面时拉起，复用 lib 的纯函数，不依赖 Tauri 运行时；`tauri.conf.json` 的 `beforeBundleCommand` 编译它并拷入 `binaries/` 占位路径 |
| 安卓 release 档在 workspace 根声明 | `android/src-tauri/Cargo.toml` 的 `[profile.release]`（fat LTO、codegen-units=1、strip） | path 依赖不会继承桌面 crate 的 profile；不声明则 `.so` 体积近两倍 |
| 手写插件 include 持久化 | `android/src-tauri/gen/android/settings.gradle` | Tauri CLI 每次重生成 `tauri.settings.gradle` 且会漏掉 path 依赖插件，曾导致 `ClassNotFoundException` |
| 生成文件也纳入版本控制 | `android/src-tauri/gen/android/tauri.settings.gradle` | CLI 会把 `projectDir` 写成开发机绝对路径、并把依赖截成当次已解析的子集；此文件把路径改写为相对本文件目录（`../../../plugins/*/android` 与 `../../../../target-tmp/cargo-home/registry/src/index.crates.io-1949cf8c6b5b557f/<crate>-<ver>/android` 等 registry 路径），使新克隆与 CI 可用；`android/build-apk.ps1` 在构建结束（含失败）后从 git 还原本文件（连同 `app/tauri.build.gradle.kts`），工作区保持干净 |
| release 包即用 debug.keystore 签名 | `gen/android/app/build.gradle.kts` 的 `signingConfigs` | 个人分发；构建产出即发布物，免去 zipalign/apksigner 后处理 |
| 编译期绑定 P 核 | `scripts/cargo-pcore.ps1` | 混合架构（P 核 + E 核）CPU 上调度器会把 rustc 线程派到 E 核；包装脚本设 affinity + `CARGO_BUILD_JOBS`，无需在每个 crate 目录放 `.cargo/config.toml` |
| 安卓 Rust 侧由 CI 交叉编译兜底 | `.github/workflows/quality.yml` 的 `android-rust-cross` job | `cargo check --target aarch64-linux-android --all-targets` 在 Windows runner 上借助 NDK 27.0.12077973（API 29）完成编译期验证，不依赖本地装好 Android 工具链，也不跑 Gradle 打包 |

---

## 子模块划分

本模块按构建链横向切分为五个子模块（每个含详细文档页）；此外仓库的 CI 流水线 `.github/workflows/quality.yml` 也归属本模块，单独在「CI 质量门禁」一节说明：

### 1. 版本与发布治理（[build_deployment_configuration_release.md](build-deployment-configuration-release.md)）
- `version.json`：应用内更新流的版本号（`v2.4.4`）与面向用户的 release notes 文案，同时供桌面与安卓端的检查更新命令读取；其 `sha256_checksum` 字段被安卓端用于 APK 下载完整性校验（见 android_backend_update 的 `VersionFile`）。
- `tauri.conf.json`（桌面）：版本权威源、NSIS 打包目标、WebView2 bootstrapper 下载模式、CSP 策略、`beforeBundleCommand` 无头核心打包钩子。
- Android `tauri.properties` → `versionCode`/`versionName` → APK 输出文件命名 `Wxxy-CampusLogin_<版本>.apk`。

### 2. 桌面端构建链（[build_deployment_configuration_desktop_build.md](build-deployment-configuration-desktop-build.md)）
- `tauri-app/frontend/`：`package.json` 脚本（dev/build/preview/test/test:watch/clean）、双 `tsconfig`（app + node 工程）、`vite.config.ts`（端口 5173、HMR 外网穿透、`manualChunks` 分包策略、`.tmpdir` watch 忽略）、`vitest.config.ts`（jsdom + `src/test-setup.ts`）。
- `tauri-app/package.json`：Tauri CLI 入口与桌面专属插件依赖（autostart / global-shortcut / single-instance / shell）。
- `tauri-app/src-tauri/`：`Cargo.toml`（target 门控依赖矩阵：桌面插件、Windows API、Android 物理网卡旁路编译声明）、`build.rs`（externalBin 空占位、`APP_VERSION` 注入）。
- `vite.mock.config.ts`：浏览器里跑前端的 mock 配置（`transformIndexHtml` 注入 `/tauri-mock.js`、端口 5175、`cacheDir` 外移到 TEMP 绕开杀软写盘拦截）。

### 3. 安卓端构建链（[build_deployment_configuration_android_build.md](build-deployment-configuration-android-build.md)）
- `android/frontend/`：`package.json`（`build` = `tsc --noEmit && vite build`，比桌面多一道类型门禁；含 `@vladmandic/human` 人脸推理依赖）、`vite.config.ts`（端口 5174）、`vite.mock.config.ts`（端口 5176 + 竖屏居中样式注入）。
- `android/src-tauri/`：workspace 根 `Cargo.toml`（path 依赖共享核、三个手写插件、biometric/opener 官方插件、fat LTO）、极简 `build.rs`。
- `gen/android/` Gradle 体系：根 `build.gradle.kts`（AGP 8.11.0 + Kotlin 1.9.25 classpath）、`buildSrc` 的 `rust` 插件、`app/build.gradle.kts`（namespace `com.campuslogin.client`、minSdk 29、release minify + 签名、产物命名）、`settings.gradle` 插件 include 清单，以及 CLI 生成但纳入版本控制的 `tauri.settings.gradle`（include `:tauri-android`、官方 biometric/notification/opener 与三个手写插件；`projectDir` 改为相对路径，构建后由 `build-apk.ps1` 从 git 还原）。

### 4. 安卓手写插件工程（[build_deployment_configuration_android_plugins.md](build-deployment-configuration-android-plugins.md)）
- 三个插件（`foreground-service` / `keystore` / `network-bind`）的统一脚手架模式：`Cargo.toml`（`links` + `tauri-plugin` build 依赖）、`build.rs`（`COMMANDS` 常量 + `tauri_plugin::Builder`）、`android/build.gradle.kts`（AGP library、compileSdk 36、minSdk 24、依赖 `project(":tauri-android")`）。
- `foreground-service` 的 `android/build.gradle.kts` 额外声明 `testImplementation("junit:junit:4.13.2")`，为插件 Kotlin 侧提供本地 JVM 单测依赖（仅测试配置，不进 APK 运行时）。
- 插件之间唯一的 Gradle 模块依赖：`network-bind` 的 `android/build.gradle.kts` 追加 `implementation(project(":tauri-plugin-campus-monitor-service"))`，复用 monitor-service 的 `CurfewShell`（Shizuku/root）shell 通道写 `Settings.Global`，与守则共用同一个 `UserService` 连接；Cargo 侧无对应依赖。
- 各插件暴露的命令清单与 `settings.gradle` include 的对应关系。

### 5. Cargo 编译工具链（[build_deployment_configuration_cargo_tooling.md](build-deployment-configuration-cargo-tooling.md)）
- `scripts/cargo-pcore.ps1`：混合架构（P 核 + E 核）Windows 上的 cargo 包装脚本——用 `GetLogicalProcessorInformationEx` 枚举物理核并以 `LTP_PC_SMT` 标志识别 P 核，把 P 核逻辑处理器掩码设为当前进程的 affinity（`cargo` 及 `rustc` 子进程继承），同时把 `CARGO_BUILD_JOBS` 设为 `min(P 核逻辑线程数, 8)`（8 为本机并行上限，等于 P 核物理核数，每核 1 个任务）；参数原样转发给 `cargo`、退出码透传。同构 CPU 或多 processor group 时只限制 jobs、不改 affinity。
- 仅支持 64 位 PowerShell（`GROUP_AFFINITY` 结构布局与位数相关）；不声明 `param`，保证 `--release`、`--lib` 等 cargo 参数不被误解析；`$PSNativeCommandUseErrorActionPreference = $false` 让 native 命令失败走 `$LASTEXITCODE` 透传。
- `scripts/project-build-cache.ps1`：配套的「构建缓存单点」——`Use-ProjectBuildCache -Target desktop|android` 把 `CARGO_TARGET_DIR`、`CARGO_HOME`、`GRADLE_USER_HOME`、npm 缓存与 `TEMP`/`TMP` 统一指向仓库内 `target-tmp`（`RUSTUP_HOME`/`ANDROID_HOME`/`JAVA_HOME` 等工具链变量不动），`Use-ProjectMSVC` 通过 `vcvars64.bat` 把 MSVC 环境导入当前进程；它不修改 `CARGO_BUILD_JOBS`、也不设 affinity。
- 用法：在目标 crate 目录下执行 `pwsh scripts/cargo-pcore.ps1 check --all-targets`、`pwsh scripts/cargo-pcore.ps1 build --release`。

---

## 构建数据流

```mermaid
sequenceDiagram
    participant Dev as 开发者
    participant NPM as npm 脚本
    participant Vite as Vite
    participant Cargo as Cargo
    participant TG as Tauri CLI
    participant Gradle as Gradle（Android）

    Note over Dev,Gradle: 桌面端开发/打包（tauri-app/）
    Dev->>NPM: npm run tauri dev
    NPM->>Vite: beforeDevCommand → cd frontend && npm run dev（:5173）
    TG->>Cargo: tauri_build::build() + 注入 APP_VERSION
    TG->>Cargo: cargo build（dev 档）
    Note over TG: 打包时 beforeBundleCommand：<br/>cargo build --release --bin campus-login-core<br/>并拷贝到 binaries/ 占位路径
    Note over Cargo: 本机可改用 pwsh scripts/cargo-pcore.ps1 包装 cargo<br/>（混合架构 CPU 上限定 P 核与 CARGO_BUILD_JOBS）

    Note over Dev,Gradle: 安卓端打包（android/）
    Dev->>NPM: cd android/frontend && npm run build
    NPM->>Vite: tsc --noEmit && vite build（:5174 端口仅供 dev）
    Dev->>Gradle: 构建 app assembleRelease
    Gradle->>Cargo: rust 插件 → cargo build（fat LTO / strip）
    Gradle->>Gradle: 合入前端 dist + 三个手写插件 AAR
    Gradle-->>Dev: Wxxy-CampusLogin_2.4.3.apk（debug.keystore 签名）
    Note over Gradle: tauri android build 会重写 gen/android/tauri.settings.gradle<br/>android/build-apk.ps1 结束后从 git 还原为相对路径版本
```

---

## 测试与 Mock 链路

- **桌面单元测试**：`vitest.config.ts` 以 jsdom 环境 + globals + `setupFiles: ./src/test-setup.ts` 运行 `*.test.ts(x)`；脚本入口 `npm test` / `npm run test:watch`。测试用例见各业务模块（如 [desktop_frontend_hooks](desktop-frontend-hooks.md) 的 `useAsyncLock.test.tsx`、[desktop_frontend_monitoring](desktop-frontend-monitoring.md) 的 `StatusBar.*.test.tsx`）。
- **浏览器 mock 预览**：两套 `vite.mock.config.ts` 通过 `transformIndexHtml` 在 `index.html` 头部同步注入 `/tauri-mock.js`（mock `__TAURI_INTERNALS__` 的 `invoke`/`emitEvent`），使纯浏览器可以打开前端；桌面版端口 5175，安卓版端口 5176 并附带竖屏居中样式。Mock 实现见 [desktop_frontend_entrypoint_mocks](desktop-frontend-entrypoint-mocks.md) 与 [android_frontend_entrypoint_mocks](android-frontend-entrypoint-mocks.md)。
- **环境约束**：mock 配置注释中记录了本机防护软件按路径拦截 esbuild 写盘的问题，需以 `ESBUILD_BINARY_PATH` 指向改名副本启动、并把 vite cacheDir 外移到系统 TEMP。

---

## CI 质量门禁（.github/workflows/quality.yml）

仓库的持续集成由单个 GitHub Actions 工作流 `.github/workflows/quality.yml` 承载：触发条件为 `push` / `pull_request` / `workflow_dispatch`（其中 `push` 与 `pull_request` 均带 `paths-ignore`，跳过 `.codewiki/**`、`CodeWiki.md`、`changelogs/**`、`AGENTS.md`、`README.md`、`LICENSE-ASSETS.md`、`THIRD-PARTY-NOTICES.md`、`dsh-git-worktree-issues.md` 等纯文档与 CodeWiki 编译产物提交），同一分支的新推送通过 `concurrency` 取消仍在运行的旧运行；缓存统一落在仓库内 `target-tmp`（`npm_config_cache`、`target-tmp/cargo/desktop`、`target-tmp/cargo/android`、`target-tmp/cargo-home/registry`、`target-tmp/cargo-home/git`），与本地 `scripts/project-build-cache.ps1` 的口径一致。工作流包含三个 job，均运行在 `windows-latest`：

| Job | 覆盖内容 |
| --- | --- |
| `contract-and-frontend` | Node 22；契约 CLI 与 Config DTO 生成器自测（`node --test scripts/test/check-contract.test.mjs`、`node --test scripts/test/config-dto.test.mjs`）、`node scripts/config-dto.mjs --check shared/frontend/dto` 与 `node scripts/check-contract.mjs --check contracts/tauri-contract.json` 快照校验；随后 `tauri-app/frontend` 与 `android/frontend` 依次 `npm ci` → `npm run build`（内含类型检查）→ `npm test` |
| `desktop-rust` | 在 `tauri-app/src-tauri` 下 dot-source `scripts/project-build-cache.ps1`（`Use-ProjectBuildCache -Target desktop` + `Use-ProjectMSVC`）后执行 `cargo test`、`cargo build --no-default-features --bin campus-login-core`（断言无头 core 不解析 Tauri）、`cargo test --test core_dependency_boundary`（含 `cargo tree` 的依赖边界断言） |
| `android-rust-cross` | 安卓 `aarch64-linux-android` 交叉编译检查（`cargo check --all-targets`），覆盖安卓 Rust 工程的编译期正确性，详见下文 |

### android-rust-cross（安卓交叉编译检查）

该 job 是 CI 中唯一覆盖安卓 Rust 工程的环节，只做编译检查、不跑 Gradle 打包，因此 APK 组装、签名与产物命名仍由本地/发布流程验证。

```mermaid
flowchart LR
    A["checkout + rust-toolchain（targets: aarch64-linux-android）"] --> B["setup-java temurin 17 + setup-android"]
    B --> C["sdkmanager 安装 NDK 27.0.12077973"]
    C --> D["恢复 target-tmp 下的安卓 Cargo 缓存"]
    D --> E["写入 NDK 工具链环境变量（API 29）"]
    E --> F["android/src-tauri 下 cargo check --target aarch64-linux-android --all-targets"]
```

- **工具链固定**：`dtolnay/rust-toolchain@stable` 预装 `aarch64-linux-android` target；Java 用 `temurin` 17；NDK 通过 `sdkmanager "ndk;27.0.12077973"` 安装，版本与本机验证基线保持一致。
- **NDK 工具链接线**：`ANDROID_NDK_HOME` 指向 `$ANDROID_HOME\ndk\27.0.12077973`；`CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER`、`CC_aarch64_linux_android`、`CXX_aarch64_linux_android` 分别指向 `aarch64-linux-android29-clang.cmd` 与 `...clang++.cmd`，`AR_aarch64_linux_android` 指向 `llvm-ar.exe`，bin 目录追加进 `GITHUB_PATH`。API 级别取 29，与 `app/build.gradle.kts` 的 `minSdk 29` 对齐；AR 必须用 `.exe`（`.cmd` 不能直接作为 `AR` 执行），clang 包装器则只能用 `.cmd`。脚本先断言 NDK 目录、`llvm-ar.exe` 与 clang 包装器存在，缺失即 `throw`，避免把工具链缺失伪装成编译错误。
- **编译步骤**：在 `android/src-tauri` 下 dot-source `../../scripts/project-build-cache.ps1`，执行 `Use-ProjectBuildCache -Target android` 与 `Use-ProjectMSVC` 后运行 `cargo check --target aarch64-linux-android --all-targets`，即对 `campus-login-android` 及其 path 依赖（共享协议核与三个手写插件 crate）做全目标检查。本地加速编译仍用 [cargo 编译工具链](build-deployment-configuration-cargo-tooling.md) 的 `scripts/cargo-pcore.ps1`，CI 不经过它。

---

## 相关模块

业务侧（按构建产物归属）：

- 桌面前端：[desktop_frontend_hooks](desktop-frontend-hooks.md)、[desktop_frontend_account_management](desktop-frontend-account-management.md)、[desktop_frontend_auth](desktop-frontend-auth.md)、[desktop_frontend_settings](desktop-frontend-settings.md)、[desktop_frontend_monitoring](desktop-frontend-monitoring.md)、[desktop_frontend_network_management](desktop-frontend-network-management.md)、[desktop_frontend_shared_ui_components](desktop-frontend-shared-ui-components.md)、[desktop_frontend_utilities_libraries](desktop-frontend-utilities-libraries.md)
- 桌面后端：[desktop_backend_commands](desktop-backend-commands.md)（含 `campus-login-core` 无头 bin 的 `main`）、[desktop_backend_app_lifecycle](desktop-backend-app-lifecycle.md)、[desktop_backend_configuration](desktop-backend-configuration.md)、[desktop_backend_update](desktop-backend-update.md)
- 安卓前端：[android_frontend_hooks](android-frontend-hooks.md)、[android_frontend_settings](android-frontend-settings.md)、[android_frontend_face_verification](android-frontend-face-verification.md)
- 安卓后端/插件：[android_backend_tauri](android-backend-tauri.md)、[android_plugins_foreground_service](android-plugins-foreground-service.md)、[android_plugins_keystore](android-plugins-keystore.md)、[android_plugins_network_bind](android-plugins-network-bind.md)
