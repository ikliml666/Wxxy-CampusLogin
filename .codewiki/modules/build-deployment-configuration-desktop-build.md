---
title: 桌面端前端构建配置
type: module
source_files:
  - tauri-app/frontend/package.json
  - tauri-app/frontend/tsconfig.json
  - tauri-app/frontend/tsconfig.node.json
  - tauri-app/frontend/vite.config.ts
  - tauri-app/frontend/vitest.config.ts
  - tauri-app/package.json
  - tauri-app/frontend/vite.mock.config.ts
  - .github/workflows/quality.yml
tags: []
generated_by: fsoft-native
fsoft_page: build_deployment_configuration/build_deployment_configuration_desktop_build.md
---
# 桌面端前端构建配置

## 简介

本模块描述 `tauri-app/frontend/` 目录下桌面端 Web 前端的整套构建配置：依赖清单（`package.json`）、TypeScript 编译配置（`tsconfig.json` / `tsconfig.node.json`）、Vite 开发与生产构建配置（`vite.config.ts`）、Vitest 单元测试配置（`vitest.config.ts`），以及 Tauri 应用根目录的 `tauri-app/package.json`（Tauri CLI 集成脚本）和浏览器联调用的 `vite.mock.config.ts`。它是桌面端（Windows）从源码到可运行前端产物的唯一入口层，最终与 Rust 后端一起打包成 NSIS 安装包（见 [版本与发布配置](build-deployment-configuration-release.md) 与 [构建部署总览](build-deployment-configuration.md)）。

前端源码本身的组织（组件、hooks、命令封装）不在本模块展开，而是分散在各业务模块中：例如 [桌面端 hooks](desktop-frontend-hooks.md)、[桌面端网络管理](desktop-frontend-network-management.md)、[桌面端账号管理](desktop-frontend-account-management.md)、[桌面端入口与 mock](desktop-frontend-entrypoint-mocks.md) 等。

## 配置文件一览

| 文件 | 作用 | 关键点 |
| --- | --- | --- |
| `tauri-app/frontend/package.json` | 前端依赖与脚本入口 | `dev` / `build` / `preview` / `test` / `test:watch` / `clean` 脚本 |
| `tauri-app/frontend/tsconfig.json` | 浏览器侧 TS 编译选项 | `strict`、`noUnusedLocals`、`@/*` 路径别名、引用 `tsconfig.node.json` |
| `tauri-app/frontend/tsconfig.node.json` | Vite 配置文件自身的编译 | `composite: true`，仅包含 `vite.config.ts` |
| `tauri-app/frontend/vite.config.ts` | 开发服务器与生产打包规则 | 端口 5173、`manualChunks` 分包、ES2021 目标 |
| `tauri-app/frontend/vitest.config.ts` | 单元测试运行器 | jsdom 环境、`src/test-setup.ts`、全局 API |
| `tauri-app/frontend/vite.mock.config.ts` | 浏览器直开调试配置（非 git 跟踪） | 注入 `/tauri-mock.js`、端口 5175、cacheDir 外移 |
| `tauri-app/package.json` | Tauri 应用根清单 | `tauri` 脚本、重复声明的依赖快照 |
| `tauri-app/src-tauri/tauri.conf.json` | Tauri 原生侧配置（本模块相关部分） | `beforeDevCommand`、`beforeBuildCommand`、`frontendDist` |
| `.github/workflows/quality.yml` | 合入前的 CI 质量门禁（本模块相关部分） | `paths-ignore` 跳过纯文档提交、`concurrency` 取消旧运行、`target-tmp` 缓存、三个 job 的构建与校验步骤 |

## 架构总览

```mermaid
flowchart TD
    subgraph SRC["前端源码层（src/）"]
        UI["页面与组件<br/>React 19 + TSX"]
        HOOKS["hooks / store<br/>zustand + framer-motion"]
        LIB["lib 工具库<br/>动画 / 色彩 / 延迟"]
    end

    subgraph TOOLCHAIN["构建工具链"]
        PKG["package.json<br/>npm 脚本与依赖"]
        TSC["tsconfig.json<br/>严格模式 + 路径别名"]
        VITE["vite.config.ts<br/>dev server / rollup 打包"]
        VITEST["vitest.config.ts<br/>jsdom 测试"]
        MOCK["vite.mock.config.ts<br/>浏览器联调副本"]
    end

    subgraph OUT["产物"]
        DIST["frontend/dist<br/>静态资源（frontendDist）"]
        DEV["http://localhost:5173<br/>HMR 开发服务器"]
        TESTS["vitest run<br/>测试结果"]
    end

    TAURI["Tauri CLI（根 package.json 的 tauri 脚本）<br/>tauri.conf.json 编排"]

    UI --> TSC
    HOOKS --> TSC
    LIB --> TSC
    PKG --> VITE
    TSC --> VITE
    VITE --> DEV
    VITE --> DIST
    PKG --> VITEST
    TSC --> VITEST
    VITEST --> TESTS
    VITE -.派生.-> MOCK
    MOCK -.注入.-> TAURI_MOCK["tauri-mock.js<br/>__TAURI_INTERNALS__ 桩"]
    TAURI -->|beforeDevCommand| DEV
    TAURI -->|beforeBuildCommand| DIST
    DIST --> BUNDLE["Rust 侧 campus-login 二进制 + WebView2<br/>最终 NSIS 安装包"]
```

## 依赖与脚本（frontend/package.json）

`tauri-app/frontend/package.json` 名为 `campus-login-frontend`，版本与应用整体保持 `2.4.4`（私有包，`type: module`）。

### 脚本入口

| 脚本 | 命令 | 用途 |
| --- | --- | --- |
| `dev` | `vite` | 启动开发服务器（端口由 `vite.config.ts` 固定为 5173） |
| `build` | `vite build` | 生产打包到 `dist/`（空目录即清空） |
| `preview` | `vite preview` | 本地预览生产产物 |
| `test` | `vitest run` | 一次性跑全部单元测试（CI 用） |
| `test:watch` | `vitest` | 监听模式跑测试（开发用） |
| `clean` | 内联 `node -e` | 删除 `dist/` 与 `node_modules/.vite` 缓存 |

### 关键依赖分组

- **运行时 UI 栈**：`react` / `react-dom` 19、`@radix-ui/*` 无头组件、`lucide-react` 图标、`clsx` + `tailwind-merge` + `class-variance-authority` 类名工具。
- **动画层**：`framer-motion`（页面/面板过渡）、`gsap`（弹簧与 dock 动效，见 [桌面端工具库](desktop-frontend-utilities-libraries.md)）。
- **状态管理**：`zustand`（各 store，见 [桌面端 hooks](desktop-frontend-hooks.md)）。
- **i18n**：`i18next`、`react-i18next`、`i18next-browser-languagedetector`。
- **Tauri 桥接**：`@tauri-apps/api` ^2、`@tauri-apps/plugin-shell` ^2（与 Rust 命令通信，详见 [桌面端命令层](desktop-backend-commands.md) 对应的前端封装）。
- **开发依赖**：Vite 6、TypeScript 5.5、Vitest 4、Tailwind 3.4、PostCSS、autoprefixer、jsdom、`@testing-library/react` 与 `@testing-library/jest-dom`。

> 注意：`tauri-app/package.json` 内还保留了一份略有出入的依赖快照（多出 `@tauri-apps/plugin-autostart` / `plugin-global-shortcut` 等 Tauri 插件声明，缺少 `gsap`、`i18next` 等），实际安装以 `frontend/` 子目录为准——根清单主要承担 Tauri CLI 入口角色。

## TypeScript 配置

### tsconfig.json（浏览器侧）

- 编译目标 `ES2020`、模块 `ESNext`、`moduleResolution: bundler`，与 Vite 的 ESM 解析对齐。
- `strict: true`，并额外开启 `noUnusedLocals` / `noUnusedParameters` / `noFallthroughCasesInSwitch`——未使用的变量与参数在 `tsc -b`（根 `package.json` 的 `build` 脚本）阶段即报错。
- `noEmit: true`：类型检查由 Vite/Rollup 的 esbuild 转译承担，TS 只负责检查。
- 路径别名 `@/* → ./src/*`，与 `vite.config.ts`、`vitest.config.ts` 中的 `resolve.alias` 保持一致。
- `jsx: react-jsx`（无需手动 `import React`）；`types: ["vite/client"]` 引入 Vite 环境类型。
- `references` 指向 `./tsconfig.node.json`，构成项目引用（project references）。

### tsconfig.node.json（构建脚本侧）

- `composite: true` 使其可被 `tsconfig.json` 引用、可被 `tsc -b` 构建。
- 仅 `include: ["vite.config.ts"]`，`types: ["node"]`，让 Vite 配置文件自身获得 Node 类型且与浏览器侧类型隔离。

## Vite 开发与生产构建（vite.config.ts）

```mermaid
flowchart LR
    CFG["vite.config.ts"] --> ALIAS["别名 @ → ./src"]
    CFG --> BASE["base: './'<br/>相对路径打包"]
    CFG --> SRV["dev server 规则"]
    CFG --> BLD["build 规则"]

    SRV --> PORT["port 5173#59 strictPort"]
    SRV --> HOST["TAURI_DEV_HOST 环境变量<br/>外部设备联调时 host + HMR 5174"]
    SRV --> WATCH["watch.ignored:<br/>src-tauri/**、.*.tmpdir/**"]

    BLD --> OUT["outDir: dist#59 emptyOutDir"]
    BLD --> MIN["minify: esbuild#59 target: es2021"]
    BLD --> CSS["cssMinify + cssCodeSplit"]
    BLD --> CHUNKS["manualChunks 分包"]
    BLD --> PRE["modulePreload.polyfill: false"]

    CHUNKS --> C1["vendor-react#59 react + react-dom"]
    CHUNKS --> C2["vendor-motion#59 framer-motion"]
    CHUNKS --> C3["vendor-gsap#59 gsap"]
    CHUNKS --> C4["vendor-radix#59 @radix-ui/*"]
    CHUNKS --> C5["vendor-tauri#59 @tauri-apps/*"]
    CHUNKS --> C6["vendor-i18n#59 i18next / react-i18next / languagedetector"]
    CHUNKS --> C7["vendor-misc#59 lucide-react / tailwind-merge / zustand"]
```

### 开发服务器

- 端口 **5173** 且 `strictPort: true`：端口被占用直接报错退出，避免与 Tauri 编排的 `devUrl`（`tauri.conf.json` 中 `http://localhost:5173`）漂移。
- 当设置了环境变量 `TAURI_DEV_HOST`（如移动端/远程设备开发）时，服务器绑定该 host，并为 HMR 单独开放 **5174** 端口（`ws` 协议）。
- `watch.ignored` 排除 `src-tauri/**`（Rust 改动不触发前端重载）以及 Windows 编辑器自动保存生成的 `.*.tmpdir` 临时目录（否则 `fs.watch` 会因 EBUSY 使 Vite 崩溃）。

### 生产构建

- `base: './'`：产物按相对路径引用资源，使 `frontend/dist` 可由 Tauri 的 `frontendDist` 直接嵌入 WebView。
- `sourcemap: false`、`reportCompressedSize: false`（加速打包），压缩使用 esbuild，CSS 单独拆分。
- `manualChunks` 把体积最大的几个库单独成包，利于浏览器/WebView 侧缓存：
  - `vendor-react`：`react`、`react-dom`
  - `vendor-motion`：`framer-motion`
  - `vendor-gsap`：`gsap`
  - `vendor-radix`：`@radix-ui/*` 全家桶
  - `vendor-tauri`：`@tauri-apps/*`
  - `vendor-i18n`：`i18next`、`react-i18next`、`i18next-browser-languagedetector`
  - `vendor-misc`：`lucide-react`、`tailwind-merge`、`zustand`、`use-sync-external-store`
  - 后三个分桶源于主包曾超过 500kB 警告线：此前这些 vendor（实测 `@tauri-apps` 约 107kB、i18next 系约 102kB、`tailwind-merge` 约 70kB、lucide 约 40kB）全部内联进 `index`。按依赖分桶让应用代码独占 `index`——Tauri 本地加载总量不变，缓存粒度更稳。
- `modulePreload.polyfill: false`：Tauri WebView2 原生支持原生 ESM，无需额外 polyfill。

## 单元测试（vitest.config.ts）

- 环境为 **jsdom**（`environment: 'jsdom'`），`globals: true` 放开 `describe/it/expect` 全局 API。
- `setupFiles: ['./src/test-setup.ts']`，该文件仅做一件事：`import '@testing-library/jest-dom'`，使组件断言可用 `toBeInTheDocument()` 等匹配器。
- 复用 `@` 别名与 `@vitejs/plugin-react`，与生产配置保持同一解析行为。
- 测试文件命名遵循 `*.test.ts(x)` 约定，散落在各业务目录（如 `account/AccountPanel.helloGate.test.tsx`、`hooks/useAsyncLock.test.tsx`、`network/adapters.test.ts`），对应文档见 [桌面端账号管理](desktop-frontend-account-management.md)、[桌面端 hooks](desktop-frontend-hooks.md)、[桌面端网络管理](desktop-frontend-network-management.md) 等。

## Tauri 集成（tauri-app/package.json 与 tauri.conf.json）

```mermaid
sequenceDiagram
    autonumber
    participant Dev as 开发者
    participant Root as tauri-app/package.json (根)
    participant CLI as Tauri CLI
    participant FE as frontend/package.json
    participant Vite as Vite dev server
    participant Webview as Windows WebView2

    Dev->>Root: npm run tauri dev
    Root->>CLI: tauri dev
    CLI->>FE: beforeDevCommand#59 cd frontend && npm run dev
    FE->>Vite: vite (port 5173)
    Vite-->>CLI: devUrl http://localhost:5173
    CLI->>Webview: 启动窗口并加载 devUrl
    Note over Vite,Webview: 保存源码即 HMR 热更新
```

- 根 `tauri-app/package.json` 的 `build` 脚本为 `tsc -b && vite build`——先按项目引用做类型检查，再执行 Vite 打包（与纯前端子目录的 `vite build` 相比多了一道类型门禁）。
- `tauri` 脚本直接转发 `tauri` CLI；实际编排逻辑在 `tauri-app/src-tauri/tauri.conf.json`：
  - `beforeDevCommand`: `cd frontend && npm run dev`、`devUrl`: `http://localhost:5173`
  - `beforeBuildCommand`: `cd frontend && npm run build`
  - `frontendDist`: `../frontend/dist`
- 打包产物与 Rust 侧的衔接（`beforeBundleCommand` 构建无头核心 `campus-login-core`、NSIS 目标）见 [版本与发布配置](build-deployment-configuration-release.md)；Rust 编译脚本如何注入 `APP_VERSION` 见 [桌面端基础设施](desktop-backend-infrastructure.md) 与该发布页。

## 浏览器 Mock 联调（vite.mock.config.ts）

该配置是**非 git 跟踪的本地调试副本**，用途：不经过 Tauri/WebView，直接在普通浏览器里打开前端，借助 `tauri-mock.js` 桩住 `__TAURI_INTERNALS__`（详见 [桌面端入口与 mock](desktop-frontend-entrypoint-mocks.md)）。

- 实现方式：`import baseConfig from './vite.config'` 后派生，追加自定义插件 `tauri-mock-inject`，其 `transformIndexHtml` 在 `index.html` 头部（`head-prepend`）以同步 `<script src="/tauri-mock.js">` 标签注入，保证桩代码先于任何 module 脚本执行。
- 端口改为 **5175**，避免与正式 dev server 的 5173 冲突。
- 因本机防护软件会按路径拦截 `node_modules/.vite` 下 esbuild 子进程写盘，`cacheDir` 被外移到系统临时目录（`os.tmpdir()/wxxy-vite-desktop`）；同时文档注释提示需通过 `ESBUILD_BINARY_PATH` 指向改名后的 esbuild 二进制来绕过拦截。

## 常见开发命令

```bash
# 在 tauri-app/frontend 目录下
npm install
npm run dev          # 纯前端开发（5173）
npm run test         # 跑单元测试
npm run build        # 生产打包到 dist/
npm run clean        # 清理 dist 与 vite 缓存

# 在 tauri-app 目录下（Tauri 全栈）
npm run tauri dev    # 启动 Rust + 前端联调
npm run tauri build  # 类型检查 + 前端打包 + Rust 编译 + NSIS 打包

# 浏览器直开调试（本地，需按文件内注释设置 ESBUILD_BINARY_PATH）
npx vite --config vite.mock.config.ts
```

## CI 质量门禁（.github/workflows/quality.yml）

本页描述的构建配置在合入前由 `.github/workflows/quality.yml` 自动验证：触发条件为 `push` / `pull_request` / `workflow_dispatch`，其中 `push` 与 `pull_request` 均配置了 `paths-ignore`——`.codewiki/**`、`CodeWiki.md`、`changelogs/**`、`AGENTS.md`、`README.md`、`LICENSE-ASSETS.md`、`THIRD-PARTY-NOTICES.md`、`dsh-git-worktree-issues.md` 这类 CodeWiki 自动编译产物与纯文档提交不触发整套测试（脚本、workflow、源码或 `package-lock` 变化不在忽略列表里，仍会正常触发）；同一分支的新推送通过 `concurrency`（组 `quality-${{ github.ref }}`，`cancel-in-progress: true`）取消仍在运行的旧运行。所有依赖与构建缓存统一落在仓库内 `target-tmp`——工作流级 `env.npm_config_cache` 指向 `target-tmp/npm-cache`，各 job 再用 `actions/cache` 恢复对应目录——与本地 `scripts/project-build-cache.ps1` 的口径一致。

| Job | 覆盖内容 |
| --- | --- |
| `contract-and-frontend` | Node 22；先恢复 `target-tmp/npm-cache`（key 取 `hashFiles('**/package-lock.json')`，并以 `restore-keys` 前缀兜底），再跑契约 CLI 与 Config DTO 生成器自测、`--check` 快照校验，最后在 `tauri-app/frontend` 与 `android/frontend` 依次 `npm ci` → `npm run build`（内含类型检查）→ `npm test` |
| `desktop-rust` | 桌面 Rust 单测、无头 core 构建与依赖边界断言（见下） |
| `android-rust-cross` | 安卓 `aarch64-linux-android` 交叉编译检查（`cargo check --all-targets`），不涉及本页的前端构建，细节见 [Android 端前端构建](build-deployment-configuration-android-build.md) |

`desktop-rust` 的每个 Rust 步骤都改用 `shell: pwsh`，先 dot-source `../../scripts/project-build-cache.ps1` 并执行 `Use-ProjectBuildCache -Target desktop`（把 `CARGO_TARGET_DIR` 指向 `target-tmp/cargo/desktop`、`CARGO_HOME` 指向 `target-tmp/cargo-home`）与 `Use-ProjectMSVC`（导入 `vcvars64.bat` 的编译环境），再执行具体命令：

```mermaid
flowchart LR
    A["checkout + dtolnay/rust-toolchain@stable"] --> B["恢复 target-tmp 下的桌面 Cargo 缓存"]
    B --> C["dot-source scripts/project-build-cache.ps1<br/>Use-ProjectBuildCache -Target desktop + Use-ProjectMSVC"]
    C --> D["cargo test<br/>桌面 Rust 单测"]
    C --> E["cargo build --no-default-features<br/>--bin campus-login-core"]
    C --> F["cargo test --test core_dependency_boundary<br/>含 cargo tree 的依赖边界断言"]
```

- 缓存路径为 `target-tmp/cargo/desktop`、`target-tmp/cargo-home/registry`、`target-tmp/cargo-home/git`，key 取 `hashFiles('**/Cargo.lock')`，并以 `restore-keys` 前缀兜底。
- `cargo build --no-default-features --bin campus-login-core` 断言无头核心在关闭默认特性时仍可构建，即**不得解析 Tauri** 运行时。
- `cargo test --test core_dependency_boundary` 是依赖边界断言（内部含 `cargo tree`），防止桌面专属依赖渗入共享协议核。
- CI **不经过** `scripts/cargo-pcore.ps1`：Runner 上以 `project-build-cache.ps1` 统一缓存位置即可，P 核亲和性只服务于本地开发（见 [Cargo 编译工具链](build-deployment-configuration-cargo-tooling.md)）。

## 与其他模块的关系

- 上游编排：[构建部署总览](build-deployment-configuration.md)、[版本与发布配置](build-deployment-configuration-release.md)。
- 并列平台：[Android 端前端构建](build-deployment-configuration-android-build.md)（同一套 Vite/TS 思路的 Android 变体）。
- 编译加速：[Cargo 编译工具链](build-deployment-configuration-cargo-tooling.md)（`scripts/cargo-pcore.ps1` 把 cargo 编译限制在 P 核；CI 与发布入口则用 `scripts/project-build-cache.ps1` 把 Cargo/npm 缓存收敛到仓库内 `target-tmp`）。
- 前端业务实现：[桌面端入口与 mock](desktop-frontend-entrypoint-mocks.md)（`main.tsx` 与 `tauri-mock.js`）、[桌面端 hooks](desktop-frontend-hooks.md)、[桌面端账号管理](desktop-frontend-account-management.md)、[桌面端网络管理](desktop-frontend-network-management.md)、[桌面端监控](desktop-frontend-monitoring.md)、[桌面端设置](desktop-frontend-settings.md)、[桌面端共享 UI 组件](desktop-frontend-shared-ui-components.md)、[桌面端工具库](desktop-frontend-utilities-libraries.md)。
- 后端协作：前端产物通过 `frontendDist` 嵌入 Tauri WebView，与 [桌面端命令层](desktop-backend-commands.md)、[桌面端应用生命周期](desktop-backend-app-lifecycle.md) 通信。
