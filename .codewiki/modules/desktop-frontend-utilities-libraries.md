---
title: 桌面端前端工具库（desktop_frontend_utilities_libraries）
type: module
source_files:
  - tauri-app/frontend/src/lib/animations.ts
  - tauri-app/frontend/src/lib/color.ts
  - tauri-app/frontend/src/lib/dock-lens.ts
  - tauri-app/frontend/src/lib/dock-spring.ts
  - tauri-app/frontend/src/lib/easing-config.ts
  - tauri-app/frontend/src/lib/glass-dock.tsx
  - tauri-app/frontend/src/lib/latency.test.ts
  - tauri-app/frontend/src/lib/latency.ts
  - tauri-app/frontend/src/lib/renderLiveness.ts
  - tauri-app/frontend/src/lib/utils.ts
  - tauri-app/frontend/src/lib/vendor/hyalite.d.ts
  - tauri-app/frontend/src/lib/vendor/hyalite.js
  - tauri-app/frontend/postcss.config.js
  - tauri-app/frontend/src/App.tsx
  - tauri-app/frontend/src/auth/AboutDialog.smoke.test.tsx
  - tauri-app/frontend/src/auth/AboutDialog.tsx
  - tauri-app/frontend/src/auth/DashboardPanel.selfCards.test.tsx
  - tauri-app/frontend/src/auth/DashboardPanel.tsx
  - tauri-app/frontend/src/auth/index.ts
  - tauri-app/frontend/src/auth/types.ts
  - tauri-app/frontend/src/auth/useAuth.ts
  - tauri-app/frontend/src/components/layout/DockNav.tsx
  - tauri-app/frontend/src/components/layout/RightPanel.tsx
  - tauri-app/frontend/src/components/layout/TitleBar.tsx
  - tauri-app/frontend/src/components/ui/animated-card.tsx
  - tauri-app/frontend/src/components/ui/badge.tsx
  - tauri-app/frontend/src/components/ui/button.test.tsx
  - tauri-app/frontend/src/components/ui/button.tsx
  - tauri-app/frontend/src/components/ui/card.tsx
  - tauri-app/frontend/src/components/ui/dialog.tsx
  - tauri-app/frontend/src/components/ui/input.tsx
  - tauri-app/frontend/src/components/ui/label.tsx
  - tauri-app/frontend/src/components/ui/select.tsx
  - tauri-app/frontend/src/components/ui/separator.tsx
  - tauri-app/frontend/src/components/ui/setting-row.tsx
  - tauri-app/frontend/src/components/ui/switch.tsx
  - tauri-app/frontend/src/components/ui/tooltip.tsx
  - tauri-app/frontend/src/hooks/tauriApi.ts
  - tauri-app/frontend/src/hooks/useAdapterStore.ts
  - tauri-app/frontend/src/hooks/useAnimationProfile.ts
  - tauri-app/frontend/src/hooks/useAppInit.ts
  - tauri-app/frontend/src/hooks/useAppStore.ts
  - tauri-app/frontend/src/hooks/useAsyncLock.ts
  - tauri-app/frontend/src/hooks/useAuthStore.ts
  - tauri-app/frontend/src/hooks/useBreatheAnimation.ts
  - tauri-app/frontend/src/hooks/useConfigStore.ts
  - tauri-app/frontend/src/hooks/useEventListeners.notify.test.tsx
  - tauri-app/frontend/src/hooks/useEventListeners.ts
  - tauri-app/frontend/src/hooks/useGlobalShortcut.ts
  - tauri-app/frontend/src/hooks/useGlowAnimation.ts
  - tauri-app/frontend/src/hooks/useHeartbeat.ts
  - tauri-app/frontend/src/hooks/useInitialDataLoad.ts
  - tauri-app/frontend/src/hooks/useLogToastStore.test.ts
  - tauri-app/frontend/src/hooks/useLogToastStore.ts
  - tauri-app/frontend/src/hooks/usePageIdle.ts
  - tauri-app/frontend/src/hooks/usePulseAnimation.ts
  - tauri-app/frontend/src/hooks/useQualityStore.ts
  - tauri-app/frontend/src/hooks/useReducedMotion.ts
  - tauri-app/frontend/src/hooks/useStartupBoost.ts
  - tauri-app/frontend/src/hooks/useThemeStore.ts
  - tauri-app/frontend/src/i18n/index.ts
  - tauri-app/frontend/src/lib/color.test.ts
  - tauri-app/frontend/src/lib/dock-lens.actionButton.test.tsx
  - tauri-app/frontend/src/lib/dock-lens.travel.test.tsx
  - tauri-app/frontend/src/main.tsx
  - tauri-app/frontend/src/monitor/LatencyComponents.tsx
  - tauri-app/frontend/src/monitor/LatencyTimeline.tsx
  - tauri-app/frontend/src/monitor/MonitorPanel.tsx
  - tauri-app/frontend/src/monitor/NetworkQualityCapsule.tsx
  - tauri-app/frontend/src/monitor/QualityPanel.tsx
  - tauri-app/frontend/src/monitor/StatusBar.anchor.test.tsx
  - tauri-app/frontend/src/monitor/StatusBar.onlineOperator.test.tsx
  - tauri-app/frontend/src/monitor/StatusBar.tsx
  - tauri-app/frontend/src/monitor/index.ts
  - tauri-app/frontend/src/monitor/types.ts
  - tauri-app/frontend/src/monitor/useMonitor.ts
  - tauri-app/frontend/src/network/AdapterSelect.tsx
  - tauri-app/frontend/src/network/DnsAdapterCard.tsx
  - tauri-app/frontend/src/network/NetworkPanel.tsx
  - tauri-app/frontend/src/network/adapters.test.ts
  - tauri-app/frontend/src/network/adapters.ts
  - tauri-app/frontend/src/network/constants.ts
  - tauri-app/frontend/src/network/index.ts
  - tauri-app/frontend/src/network/types.ts
  - tauri-app/frontend/src/network/useDnsSetup.ts
  - tauri-app/frontend/src/network/useNetwork.test.ts
  - tauri-app/frontend/src/network/useNetwork.ts
  - tauri-app/frontend/src/network/useOutboundManual.ts
  - tauri-app/frontend/src/settings/OnboardingWizard.autoOperator.test.tsx
  - tauri-app/frontend/src/settings/OnboardingWizard.tsx
  - tauri-app/frontend/src/settings/SettingsPanel.tsx
  - tauri-app/frontend/src/settings/ThemeDialog.tsx
  - tauri-app/frontend/src/settings/constants.ts
  - tauri-app/frontend/src/settings/index.ts
  - tauri-app/frontend/src/settings/types.ts
  - tauri-app/frontend/src/settings/useSettings.ts
  - tauri-app/frontend/src/test-setup.ts
  - tauri-app/frontend/src/vite-env.d.ts
  - tauri-app/frontend/tailwind.config.js
  - tauri-app/frontend/tauri-mock.js
  - tauri-app/frontend/vite.config.ts
  - tauri-app/frontend/vite.mock.config.ts
  - tauri-app/frontend/vitest.config.ts
  - tauri-app/frontend/src/lib/campus.ts
  - tauri-app/frontend/src/network/AdapterSettingsDialog.tsx
  - tauri-app/frontend/src/network/ProbeSettingsDialog.tsx
  - tauri-app/frontend/src/network/useAdapterTraffic.ts
  - tauri-app/frontend/src/network/useInternetStatus.ts
  - tauri-app/frontend/src/monitor/OperatorMismatchDialog.tsx
  - tauri-app/frontend/src/lib/checkWindow.ts
  - tauri-app/frontend/src/monitor/CheckWindowDialog.tsx
  - tauri-app/frontend/src/monitor/CheckWindowDialog.test.tsx
  - tauri-app/frontend/src/hooks/useConfigStore.snapshot.test.ts
  - tauri-app/frontend/src/lib/shared-primitives.test.ts
  - tauri-app/frontend/src/settings/defaults.contract.test.ts
  - tauri-app/frontend/src/hooks/useThemeStore.test.ts
  - tauri-app/frontend/src/monitor/MonitorPanel.effectiveInterval.test.tsx
tags: []
generated_by: fsoft-native
fsoft_page: desktop_frontend_utilities_libraries.md
---
# 桌面端前端工具库（desktop_frontend_utilities_libraries）

## 简介

本模块是桌面端 Tauri WebView 前端（`tauri-app/frontend`）的**共享底层工具库**，主体位于 `src/lib/` 目录，为上层各业务模块提供七类无业务耦合的基础能力：

1. **UI 动效体系**：弹簧物理仿真、缓动配置、framer-motion 动画变体工厂
2. **视觉渲染特效**：悬浮导航栏（dock）的「镜头放大 + 玻璃折射」系统
3. **网络质量工具**：延迟分级、配色映射、质量增量数据合并
4. **通用辅助函数**：类名合并、错误提取、安全存储
5. **渲染链健康监测**：检测 GPU/合成器渲染循环是否停滞
6. **样式基座**：`tailwind.config.js` 的语义色令牌（含 `tertiary-foreground`）与系统字体优先的字族栈
7. **主题模式解析与持久化**：`useThemeStore` 中 `light` / `dark` / `system` 三档的存储键协作、系统外观解析与首帧同步

此外，本模块还收录 `monitor/types.ts::BackgroundStatus` 与 `monitor/MonitorPanel.tsx` 中「巡检间隔如实呈现」的展示口径（详见下文专节）。

`src/lib/` 部分是该模块的零状态核心：不依赖任何 zustand store、不感知 Tauri 后端命令，只被 [hooks](desktop-frontend-hooks.md)、[monitor](desktop-frontend-monitoring.md)、[shared_ui_components](desktop-frontend-shared-ui-components.md) 等上层模块消费。样式基座（`tailwind.config.js`）与主题模式基座（`useThemeStore` 的 `ThemeMode` 解析/持久化、`main.tsx::initTheme` 的首帧落定）虽不属于 `src/lib/`，但同为无业务语义、被全体上层模块消费的底层设施，故一并收录在本页。`monitor/MonitorPanel.tsx` 与 `monitor/types.ts::BackgroundStatus` 同样收录在本页，用于说明「巡检实际生效间隔」的展示口径。

---

## 模块架构总览

```mermaid
flowchart TB
    subgraph LIB["src/lib/ 工具库（本模块）"]
        direction TB
        ANIM["animations.ts<br/>framer-motion 变体工厂"]
        EASE["easing-config.ts<br/>60Hz/120Hz 缓动配置"]
        COLOR["color.ts<br/>hexToHsl"]
        UTILS["utils.ts<br/>cn / extractErrorMessage / safeStorage"]
        LAT["latency.ts<br/>延迟分级与质量合并"]
        LIVE["renderLiveness.ts<br/>rAF 存活探测"]
        SPRING["dock-spring.ts<br/>Motion 弹簧仿真内核"]
        LENS["dock-lens.ts<br/>useDockLens 镜头系统"]
        GLASS["glass-dock.tsx<br/>useGlassRefraction 折射玻璃"]
        VENDOR["vendor/hyalite.js<br/>第三方折射引擎 (UMD)"]
    end

    subgraph BASE["样式与主题基座（同属本模块）"]
        direction TB
        TW["tailwind.config.js<br/>tertiary 语义令牌 / 系统字体栈"]
        TMODE["useThemeStore<br/>ThemeMode 解析与持久化"]
        ENTRY_T["main.tsx::initTheme<br/>首帧明暗落定"]
    end

    subgraph MONVIEW["监控展示口径（同属本模块）"]
        direction TB
        MP["monitor/MonitorPanel.tsx<br/>实际生效间隔展示"]
        BST["monitor/types.ts::BackgroundStatus<br/>effectiveInterval / intervalReason"]
    end

    EASE --> ANIM
    SPRING --> LENS
    LENS --> GLASS
    VENDOR --> GLASS
    TMODE --> ENTRY_T
    BST --> MP

    HOOKS["desktop_frontend_hooks<br/>useHeartbeat / useBreatheAnimation 等"]
    MON["desktop_frontend_monitoring<br/>useMonitor / StatusBar"]
    UI["desktop_frontend_shared_ui_components<br/>AnimatedCard / Button"]
    SHARED["desktop_frontend_shared_components_types<br/>AnimatedNumber 等"]
    NET["desktop_frontend_network_management<br/>QUALITY_CONFIG 引用"]

    ANIM --> HOOKS
    EASE --> HOOKS
    COLOR --> HOOKS
    UTILS --> UI
    UTILS --> SHARED
    LAT --> MON
    LAT --> NET
    LIVE --> HOOKS
    LENS --> UI
    GLASS --> UI
    MP --> MON
```

---

## 核心组件详解

### 一、动效体系（animations.ts / easing-config.ts / dock-spring.ts）

#### 1.1 缓动配置 `easing-config.ts`

- **零依赖设计**：文件首行注释明确「独立缓动配置模块 — 零依赖，不存在循环依赖风险」
- **双刷新率档位**：`getEasingConfig(refreshRate)` 根据显示器刷新率返回 `EASING_120HZ` 或 `EASING_60HZ`
- **五档缓动语义**：
  - `enter`：面板转场（戏剧性 expo-out）
  - `exit`：干脆 ease-in 退场
  - `smooth`：卡片/列表平滑
  - `snappy`：日志/徽章等微交互
  - `overshoot`：弹性效果

#### 1.2 动画变体工厂 `animations.ts`

- `createLogEntryVariants(easing)`：日志条目进入/退出的 framer-motion Variants（进入 `x: 20→0`，退出 `x: -16`）
- `createPanelAppleVariants(easing)`：Apple HIG 风格面板变体（spring `stiffness: 320, damping: 24, mass: 0.7`，退出仅 0.04s 降低等待税）。**转场只走 transform（仅 `y`），不做 `opacity` / `scale`**（`initial: { y: 8 }`、`animate: { y: 0 }`、`exit: { y: -4 }`）——与安卓端同步；`opacity < 1` 会把整个面板子树变成离屏合成层（每帧重新合成所有卡片的阴影/圆角/半透明底），安卓真机实测这是切页 janky 的主要来源之一，桌面端 GPU 更强但同一套代码，行为与语义保持一致。

#### 1.3 弹簧物理仿真 `dock-spring.ts`

这是悬浮栏镜头系统的**物理内核**，用半隐式欧拉积分驱动，替代 CSS transition：

| 概念 | 实现 | 目的 |
|------|------|------|
| `Motion` 类 | 标量运动曲线（value/target/velocity） | 拖动时目标每帧改写，保留速度与位置连续 |
| `Motion.constructor(initial, onFrame)` | `this.value = this.target = initial`，并记下每帧回调 `onFrame` | 构造即「已在初始值停稳」，不必再补一次归位 |
| `springOfDuration(durationMs, bounce)` | 由「稳定时长 + 回弹量」反解刚度/阻尼 | 观感标定 |
| `springOfRatio(stiffness, ratio)` | 由「刚度 + 阻尼比」构造 | Flutter `withDampingRatio` 对应物 |
| `loop()` | 共享 rAF，全部静止后自动停表 | 省电 |
| `rubberBand(overshoot, limit)` | 越界指数衰减橡皮筋 | iOS 手感 |
| `saturate(value)` | tanh 型饱和函数 | 速度/加速度归一化 |

**构造契约 `Motion(initial, onFrame)`**（`dock-spring.ts` 第 84–88 行）：

- 两个参数：`initial` 是曲线的起始标量值，`onFrame: (value: number) => void` 是每帧收到当前值的回调（渲染层写 style 的唯一入口）。
- 构造只做三件事：`value`、`target` 双双取 `initial`，保存 `onFrame`。**不会**把自己加入 `active` 集合，也不申请 rAF——因此 `new Motion(...)` 本身零开销，只有第一次调用 `to()` 才启动共享循环。
- `velocity` 保持字段默认值 `0`，`spec` 保持默认 `springOfDuration(300)`；这两项都不从构造参数读取，要换手感得靠 `to(target, spec)` 传入。
- 因为 `target === value`，构造出来的曲线天然是静止态，不需要再调 `jump()` 归位；`dock-lens.ts` 的六条曲线正是按此约定创建：`lens` 以当前 `selected` 为初值（避免首帧从第 0 项滑入），`lift`/`stretch`/`jelly`/`glow`/`glowSpread` 全部以 `0` 为初值。

**关键设计约束**（源码注释）：FlClash 原实现是 GPL-3.0，代码不可带入本项目，因此数值只按观感重标定，不逐值照抄。

---

### 二、悬浮栏特效系统（dock-lens.ts / glass-dock.tsx / vendor/hyalite.js）

这是本模块**技术含量最高**的部分，把 iOS / FlClash 的 tab bar 「镜头放大 + 玻璃折射」语言搬进 DOM。

#### 2.1 镜头系统 `useDockLens`

```mermaid
flowchart LR
    subgraph 输入
        A["PointerEvent<br/>pointerdown/move/up"]
    end
    subgraph 弹簧曲线
        B["lens 镜头位置<br/>follow/travel/travelFar"]
        C["lift 抬起高度<br/>LIFT_SNAP=0.975"]
        D["jelly 果冻形变<br/>由 lens.speed/accel 驱动"]
        E["stretch 越界拉伸<br/>rubberBand"]
        F["glow 光斑<br/>二次曲线衰减"]
    end
    subgraph 输出渲染
        G["lensEl 正圆镜片<br/>直径取栏高 + translate3d + width/height"]
        H["magEl 放大层<br/>clip-path 抠形 + scale"]
        I["stripEl 项容器<br/>clip-path 挖洞 path(evenodd)"]
        J["CSS 变量<br/>--dock-stretch / --dock-glow-*"]
    end

    A --> B
    A --> C
    A --> E
    A --> F
    B --> D
    B --> G
    C --> H
    D --> G
    H --> I
    E --> J
    F --> J
```

**核心机制**：
- **镜片是正圆、不是药丸**：旧实现宽度跟着项宽（`widthAt` 按项宽插值 +4），项宽随文字长短/项数变化时会退化成被图标挤扁的胶囊；现改为直径取栏高（`size = barH + LENS_GROWTH * 2 * lf`，`w = size * (1 + jelly)`、`h = size * (1 - jelly * JELLY_ASPECT)`），边缘曲率恒定、折射/高光各方向一致，天然盖住比栏高更窄的项（手机 336px / 6 项 ≈ 56px < 64px 栏高）而不露出原图标。果冻拉伸仍让它短暂变椭圆——那是弹性语言，不是形变缺陷。
- **DOM 副本方案**：DOM 没有 Flutter 的图层复用，等价物是「第二排副本」——调用方在 `[data-dock-magnify]` 里渲染同一批项（`aria-hidden`），被 `clip-path` 裁成药丸、绕镜头中心放大
- **每帧只写 style，零 React re-render**：这是能在 60fps 下同时跑十余条曲线的原因
- **节点契约**：调用方需提供 `[data-dock-item]`、`[data-dock-lens]`、`[data-dock-magnify]`、`[data-dock-magnify-inner]`、`[data-dock-strip]`
- **镜片节点样式归属**：调用方 `DockNav.tsx` 里的 `[data-dock-lens]` 镜片底只保留 `pointer-events-none absolute left-0 top-0 rounded-full` 等定位类，静态观感（`background: hsl(var(--primary) / 0.12)`、`will-change: transform, width, height, opacity`）改由 `.dock-lens-bead` 类统一承载，不再内联写在该节点的 `style` 上；位置、宽度、高度与 `opacity` 仍由 `useDockLens` 每帧写入。这类静态样式下沉不影响镜头系统的节点契约与逐帧渲染逻辑。
- **手势处理**：`setPointerCapture` 保证拖出栏外仍收到 `pointermove`；`pointercancel`/`blur` 主动收尾避免镜头卡住抬起态；`flingTarget` 用松手速度投影落点
- **落下判定**：必须「抬起到位（lift ≥ LIFT_SNAP）」且「镜头到目标（|goal - value| ≤ LIFT_RELEASE）」才落下，两条曲线回调互查防漏判

#### 2.2 折射玻璃 `useGlassRefraction`

把第三方库 **Hyalite**（vendored，MIT）包成 React hook：

```mermaid
sequenceDiagram
    participant Effect as useGlassRefraction effect
    participant Hyalite as window.Hyalite
    participant CSS as CSS 样式层

    Note over Effect: effect 顶层声明 liveRaf / pollRaf / waitRaf 三条链与 disposed 标志
    loop waitForHyalite 按帧等 Hyalite 挂载（最多 WAIT_HYALITE_FRAMES≈1s）
        Effect->>Effect: 检查 window.Hyalite 是否已出现
    end
    alt 超时仍无 window.Hyalite
        Effect->>CSS: 置 data-glass-ready，退回实底可见
    else Hyalite 就绪，进入 run()
        opt off / standard / 引擎不支持
            Effect->>Effect: remove() 后不挂滤镜，直接置 data-glass-ready 并返回
            Note over CSS: standard 用纯 CSS（blur(8px) + saturate(2.08) + tint 54%）呈现，观感与折射版一致
        end
        opt ultra 档
            Effect->>Hyalite: attach(el, GLASS_DOCK_OPTS[level])
            Note over Effect,CSS: ① 立即挂滤镜（此时整条 opacity:0 不可见）
            loop rAF 轮询 backdropReady 直到就绪或 GIVE_UP_MS
                Effect->>Effect: backdropReady()?<br/>(祖先链 opacity=1 且无 transform/will-change)
                Effect->>CSS: 等满 MAX_WAIT_MS=2500ms 仍不就绪则置 data-glass-ready 兜底可见，但轮询继续
            end
            Effect->>Effect: goLive(): 删除 data-glass-ready，等 LIVE_FRAMES=2 帧
            Effect->>CSS: 置 data-glass-live
            Note over CSS: ② 放开半透明：实底淡成玻璃，真玻璃就绪后不再被实底钉住
            Note over CSS: ③ GIVE_UP_MS 绝对上限：污染常驻时停轮询，保持实底可见
        end
    end
    Note over Effect: cleanup 置 disposed=true 并取消三条 rAF 链，删除 data-glass-live / data-glass-ready
```

**为什么用 Hyalite 而非 `backdrop-filter: blur()`**：纯模糊只能把背板糊成色块，而玻璃是**弯折**光——边缘把背后世界向内拉扯。Hyalite 按元素真实尺寸与圆角算位移图（R/G=偏移、B=带符号边缘明暗），喂给 SVG 滤镜。

**只有 `ultra` 档挂折射滤镜**（源码注释中的实测结论）：`off` / `standard` 档以及引擎不支持时，`remove()` 后直接置 `data-glass-ready` 返回，不进入挂滤镜与 rAF 等待分支——此时 CSS 本就不藏悬浮栏，这条赋值是防止「引擎不支持但 `data-glass` 仍是 standard/ultra」把悬浮栏永久藏住。`standard` 档不挂 Hyalite 的理由是：1280×800 mock 截图（高对比条纹 backdrop）下 standard 与 ultra 像素差均值仅 4.70、差值 >8 仅 0.2%，折射在 standard 上几乎不可见；砍掉整条 SVG 滤镜链（21 图元 × DPR 3.25，安卓真机 6ms/帧）后，纯 CSS `blur(8px)` + `saturate(2.08)` + tint 54% 的观感与折射版一致，边缘光/阴影完全保留。

**启动期等待与实底兜底（源码注释中的实测结论）**：
- **先等 Hyalite 挂到 window**：`vendor/hyalite.js` 是 UMD 副作用导入，它把 API 挂到 `window.Hyalite` 的时机与 React effect 之间没有顺序保证。真机（Android 15 / RMX3300 / dpr 4）实测 effect 里 `window.Hyalite` 还是 undefined，原先的 `if (!el || !hyalite) return` 会让滤镜从未 attach、`data-glass-live` 从未补上，ultra 档永久停在实底。现由 `waitForHyalite(WAIT_HYALITE_FRAMES)` 按帧等它出现，最多约 1s；仍等不到才退实底可见。
- **兜底不停止轮询**：`backdropReady()` 等不到祖先链落干净时，等满 `MAX_WAIT_MS=2500ms` 就置 `data-glass-ready` 让实底出现，但**不 return**，继续轮询——祖先链的入场补间/转场 transform 是暂时的，落干净后必须升级成真玻璃；此前一旦超时就直接 return，真机上整条会永久停在实底。轮询另设 `GIVE_UP_MS` 绝对上限，污染真常驻时停链避免每帧空转。
- **真玻璃就绪即撤实底**：`goLive()`（以及换档位的快速分支）会先 `delete el.dataset.glassReady`，避免真玻璃仍被 `--glass-tint 100%` 钉在实底；三条 rAF 链句柄（liveRaf/pollRaf/waitRaf）与 `disposed` 标志都在 effect 顶层声明，cleanup 统一取消并清除兜底标记。

**硬约束（源码注释中的实测结论）**：
- `rim: 0`：Hyalite 自带 Fresnel 亮边会与 CSS 伪元素亮环叠加成「白色外框」
- `bevel: 12 < border-radius 18`：bevel 逼近 radius 会出现「两道同心弧」
- **档位差只做在 `blur` 上**（standard=8 糊成色块 / ultra=1.6 透出轮廓），不做在 thickness/slope/dispersion/shade 上
- ultra 档 `shade: 0.2` 需反向补偿膜厚差（标准档 215.9 → 极致档旧值 0.45 仅 200.8）
- **backdrop root 陷阱**：祖先链任一 `opacity<1` / `transform` / `translate`/`scale`/`rotate` / `will-change` 都会让 Chromium 把这一层当 backdrop root，导致 `backdrop-filter` 采样不到页面内容而填成黑色（「整条发黑」根因）

#### 2.3 Hyalite 类型声明 `vendor/hyalite.d.ts`

定义 `HyaliteAPI`（`watch`/`unwatch`/`attach`/`detach`/`refresh`/`setOpts`/`info`/`supported`/`force`）与 `HyaliteOptions`，并声明全局 `Window.Hyalite`。`hyalite.js` 是 UMD 单文件，通过副作用导入注册到 `window.Hyalite`。

---

### 三、网络质量工具（latency.ts）

```mermaid
flowchart TB
    NQ["NetworkQuality<br/>来自 useMonitor / 后端事件"]
    subgraph latency_ts
        ML["mergeNetworkQuality(old, incoming)<br/>disabled: 保留旧值<br/>busy: 合并 details 但不采纳等级<br/>normal: 合并 details + 兜底 metrics"]
        EG["extractGatewayLatency(nq)<br/>gatewayLatency → details.gateway.latency"]
        EX["extractExternalLatency(nq)<br/>averageExternalLatency → externalLatency<br/>→ 外部 details 中位数"]
        RQD["resolveQualityDisplay(nq)<br/>displayLatency = 外部 ?? 网关<br/>unknown/busy 时按延迟反推等级"]
        GLC["getLatencyColor(latency)<br/>6 档映射到 QUALITY_CONFIG 颜色"]
    end
    NQ --> ML
    ML --> EG
    ML --> EX
    EG --> RQD
    EX --> RQD
    RQD --> GLC
```

**延迟分级阈值**：

| 等级 | 延迟区间 (ms) | 语义 |
|------|--------------|------|
| `excellent` | ≤ 20 | 极佳 |
| `great` | 21–50 | 很好 |
| `good` | 51–100 | 良好 |
| `fair` | 101–200 | 一般 |
| `poor` | 201–400 | 较差 |
| `bad` | > 400 或 < 0 | 不可用 |

**关键设计细节**（源码注释）：
- `mergeNetworkQuality` 的 `busy` 分支：后端增量推送期间等级不采纳——慢网络下终态迟迟不到，采纳 busy 会让胶囊永远显示「检测中」
- `resolveQualityDisplay`：展示门槛一律用 `displayLatency >= 0`，等级在 `unknown`/`busy` 时按延迟推断（首页卡与质量页共用，胶囊另有 dns 延迟源故不用此函数）

测试文件 `latency.test.ts` 用 `makeNq` 工厂覆盖了所有分级边界、合并语义与回退路径。

---

### 四、通用辅助函数（utils.ts / color.ts）

| 函数 | 位置 | 功能 |
|------|------|------|
| `cn(...inputs)` | `utils.ts` | `twMerge(clsx(inputs))` 合并 Tailwind 类名 |
| `extractErrorMessage(e)` | `utils.ts` | 兼容 string / Error / Tauri 插件 reject 的普通对象（取 `message` 字段，避免 `[object Object]`） |
| `safeStorage.get/set` | `utils.ts` | `localStorage` 失败时回退到模块级 `Map`（隐私模式/WebView 禁用存储场景） |
| `hexToHsl(hex)` | `color.ts` | HEX → `{h, s, l}`，非法输入回退默认 `{230, 70, 55}` |

---

### 五、渲染链健康监测（renderLiveness.ts）

```mermaid
flowchart TB
    CALL["调用方（main.tsx / useHeartbeat）"]
    VIS{"document.hidden?"}
    ALIVE["isRenderLoopAlive()"]
    PROBE{"距上次探测 > 4000ms?"}
    OPEN["startProbe():<br/>开 2 帧 rAF 窗口刷新时间戳<br/>500ms 兜底复位"]
    THRESH{"停滞 > 10000ms?"}
    RET["返回 boolean"]

    CALL --> ALIVE
    ALIVE --> VIS
    VIS -- "是（隐藏态）" --> RET
    VIS -- "否" --> PROBE
    PROBE -- "是" --> OPEN
    PROBE -- "否" --> THRESH
    OPEN --> THRESH
    THRESH -- "是" --> RET
    THRESH -- "否" --> RET
```

**为什么存在**：GPU/合成器崩溃时 `rAF` 停止但 `setInterval` 仍正常跳动，纯 interval 心跳检测不到渲染停滞。原实现是模块级常驻 rAF 无限循环（导入即启动、永不停止），导致 Chromium 合成器按刷新率持续派发 BeginFrame、永不休眠——是前台静态功耗主因。现改为「按需短探测」：距上次探测超过 `PROBE_REFRESH_MS=4000ms` 才开 2 帧窗口，判定语义（10s 停滞阈值）不变。

**调用契约**：窗口隐藏时 rAF 被浏览器节流属正常暂停，调用方须先做可见性短路再调用（本模块对隐藏态直接返回 `true`，避免误判触发整页重载）。

---

### 六、样式基座（tailwind.config.js）

`tauri-app/frontend/tailwind.config.js` 定义全局语义色令牌与字族栈，属于本模块中非 `src/lib/` 的成员之一，但同样是「零业务状态、被所有上层模块消费」的底层基座。

**`tertiary-foreground` 语义层**（`colors.tertiary.foreground = hsl(var(--tertiary-foreground))`）：HIG 的 tertiary label 语义——比 `secondary`（`muted-foreground`）弱一档，但仍是实色、对比度仍达 4.5:1。源码注释明确了动机：文字层级改由语义令牌表达，**不再靠 `text-*/50` 的透明度叠加制造**，因为透明度会把文字一路压到 2.4:1。存量组件里大量 `text-muted-foreground/50`、`/60`、`/70` 之类的写法已按此统一改为 `text-tertiary-foreground`（见 [desktop_frontend_network_management](desktop-frontend-network-management.md)、[desktop_frontend_monitoring](desktop-frontend-monitoring.md)、[desktop_frontend_auth](desktop-frontend-auth.md) 等消费方）。

**系统字体优先的字族栈**（`fontFamily.sans`）：顺序为 `system-ui` → `-apple-system` → `BlinkMacSystemFont` → `"Segoe UI Variable Text"` → `"Segoe UI"` → `Roboto` → `"Helvetica Neue"` → `"PingFang SC"` → `"Microsoft YaHei"` → `"Noto Sans SC"` → `sans-serif`。源码注释记录了两点：一是 `typography.md` 要求优先使用平台系统字体、自定义字体只用于品牌表达；二是原栈把 `Inter` 放在首位，但项目并未加载 Inter 字体文件，实际一直靠回退渲染。显式回退链让 Windows 用 Segoe UI Variable、macOS 用 SF、中文落到雅黑/思源，各平台都拿到系统为该语种调校过的字形与字重。`fontFamily.mono` 不变（`JetBrains Mono` / `Fira Code` / `Consolas`）。

---

### 七、主题模式解析与持久化（useThemeStore / main.tsx::initTheme）

外观从「浅色/深色」二值升级为三档 `ThemeMode = 'light' | 'dark' | 'system'`（`system` = 跟随操作系统），权威状态与派生状态分离：

| 成员 | 角色 |
|------|------|
| `themeMode: ThemeMode` | **权威状态**：用户选的是浅色、深色还是跟随系统 |
| `isLightMode: boolean` | **派生状态**：当前实际是否浅色；存量组件只关心这个布尔值 |
| `setThemeMode(mode)` | 取代旧有的 `setIsLightMode(v)`，写 store 后由 store 统一持久化与落 DOM |
| `readStoredMode()` | 读 `campus-theme-mode`，只接受 `light` / `dark` / `system`，其余返回 `null` |
| `inferModeFromLightStorage()` | 旧版 `campus-light-mode` 键的迁移读法：`'system'` → `system`、`'1'` → `light`、`'0'` → `dark`、其它 → `null` |
| `resolveLight(mode)` | `light` → `true`、`dark` → `false`、`system` → `systemPrefersLight()`（读 `matchMedia` 的 `matches`，查询对象缺失时返回 `false`） |
| `persistMode(mode, isLightMode)` | 同时写两个键：`campus-theme-mode` 存三档原值；`campus-light-mode` 在 `system` 档写 `'system'`，否则写 `'1'` / `'0'` |

```mermaid
flowchart TB
    STORE["useThemeStore 初始状态"]
    R1["readStoredMode()<br/>campus-theme-mode"]
    R2["inferModeFromLightStorage()<br/>旧版 campus-light-mode"]
    R3["Config.themeMode<br/>（存储缺失时回落）"]
    RESOLVE["resolveLight(mode)<br/>system → systemPrefersLight()"]
    DERIVED["isLightMode（派生）"]
    PERSIST["persistMode()<br/>写 campus-theme-mode + campus-light-mode"]
    INIT["main.tsx::initTheme()<br/>直接读 store 的 isLightMode"]

    STORE --> R1
    R1 -- "命中" --> RESOLVE
    R1 -- "未命中" --> R2
    R2 -- "命中" --> RESOLVE
    R2 -- "未命中" --> R3
    R3 --> RESOLVE
    RESOLVE --> DERIVED
    DERIVED --> PERSIST
    DERIVED --> INIT
```

**首帧与运行时必须同源**：`main.tsx::initTheme()` 不再自写判据（原先只看 `campus-light-mode === '1'`），改为直接读 `useThemeStore.getState().isLightMode`。store 的初始状态已按 `campus-theme-mode` → 旧版 `campus-light-mode` → 配置的优先级算出结果，并解析了 `system` 的真实值；入口若另写一套判据，`system` 档上的首帧与运行时就会拆开（首帧按深色渲染、运行时却按系统浅色切换，闪一下）。

**系统外观变化订阅**：`system` 档下 `matchMedia('(prefers-color-scheme: light)')` 的 `change` 事件会推动派生 `isLightMode` 更新，`useThemeStore.test.ts` 里的 `emitSystemChange(light)` 辅助函数正是用来在测试中模拟这一事件（改写模块级 `systemLight` 并逐个回调 `changeListeners`）。

**与设置层的分工**：`useSettings.handleSetThemeMode(mode)` 是唯一的写入口——写 store（即时生效）+ 写 `Config.themeMode`（持久化，走 500ms debounce 落盘），存储键的协作交给 `persistMode`。标题栏的一键明暗反转 `handleToggleLightMode()` 基于 `isLightMode` 取反后调 `handleSetThemeMode(next ? 'light' : 'dark')`，因此**会显式退出「跟随系统」**。详见 [desktop_frontend_settings](desktop-frontend-settings.md)。

---

### 八、巡检间隔的展示口径（monitor/MonitorPanel.tsx / monitor/types.ts::BackgroundStatus）

本模块收录的 `tauri-app/frontend/src/monitor/MonitorPanel.tsx` 与 `monitor/types.ts` 里的 `BackgroundStatus` 共同承担「巡检节奏如实呈现」的职责。后端会因成功退避与轻量化而改变真实巡检节奏，只显示设置值会让用户设 60s、实际却按 120s/300s 运行时完全无从解释，因此状态结构新增两个可选字段：

| 字段 | 类型 | 语义 |
|------|------|------|
| `effectiveInterval` | `number?`（毫秒） | 巡检实际生效间隔：含成功退避与轻量化；未运行时缺省或等于设置值 |
| `intervalReason` | `string?` | 实际间隔的来源：`base` / `successBackoff` / `lightweight` / `skipped` |

`MonitorPanel` 的展示规则：

- 仅当巡检正在运行（`isRunning`）、`effectiveInterval` 为数字且与设置值不一致时，才在控制条下方追加一行「实际 N 秒 · <来源>」；未运行或两者相同时保持只显示设置值，不制造信息噪音。
- 比较基准必须与后端同口径：后端会把间隔夹到 `[10s, 1h]`，故面板以 `Math.max(10000, backgroundCheckInterval || 60000)` 作为对照值；否则用户填 5s 时会出现「实际 10 秒 · 按设置间隔」这种自相矛盾的组合。
- 秒数按 `Math.round(ms / 100) / 10` 保留一位小数；`intervalReason` 缺省按 `base` 处理，来源文案取 i18n 键 `monitor.intervalReason.<reason>`。

---

## 依赖与被依赖关系

### 内部依赖（本模块文件之间）

| 调用方 | 被调用方 | 用途 |
|--------|----------|------|
| `animations.ts` | `easing-config.ts` | 消费 `EasingConfig` |
| `dock-lens.ts` | `dock-spring.ts` | `Motion` / `rubberBand` / `saturate` / `springOf*` |
| `glass-dock.tsx` | `vendor/hyalite.js` + `hyalite.d.ts` | 折射引擎 |
| `latency.ts` | `@/monitor`（类型）+ `@/network/constants`（`QUALITY_CONFIG`） | 跨模块类型引用 |
| `useThemeStore` | `utils.ts::safeStorage` | 主题模式与玻璃档位的本地持久化 |
| `main.tsx::initTheme` | `useThemeStore`（`isLightMode`） | 首帧明暗直接取 store 的初始状态，不再自写判据 |
| `monitor/MonitorPanel.tsx` | `monitor/types.ts::BackgroundStatus` | 读取 `effectiveInterval` / `intervalReason`，与实际设置值对比后决定是否展示「实际生效间隔」 |

### 外部依赖（npm）

来自 `tauri-app/frontend/package.json`：
- `framer-motion` ^12.38.0 — `animations.ts` 的 Variants 类型
- `clsx` ^2.1.1 + `tailwind-merge` ^2.5.0 — `utils.ts` 的 `cn()`
- `gsap` ^3.15.0 — 在 `glass-dock.tsx` 注释中作为「祖先层建 backdrop root」的来源被处理（非直接调用）
- `zustand` — `useThemeStore` 的 store 实现

### 被哪些模块消费

| 上层模块 | 消费内容 |
|----------|----------|
| [desktop_frontend_hooks](desktop-frontend-hooks.md) | `animations.ts` / `easing-config.ts`（动画 hooks）、`renderLiveness.ts`（useHeartbeat）、`color.ts`；`useThemeStore` 的 `ThemeMode` / `setThemeMode` 契约 |
| [desktop_frontend_monitoring](desktop-frontend-monitoring.md) | `latency.ts`（StatusBar / useMonitor 展示延迟胶囊）、`tertiary-foreground` 令牌 |
| [desktop_frontend_shared_ui_components](desktop-frontend-shared-ui-components.md) | `utils.ts::cn`（所有 UI 组件类名合并）、`dock-lens.ts` / `glass-dock.tsx`（悬浮导航栏）、`tailwind.config.js` 的语义色令牌 |
| [desktop_frontend_shared_components_types](desktop-frontend-shared-components-types.md) | `utils.ts::cn`（AnimatedNumber 等） |
| [desktop_frontend_network_management](desktop-frontend-network-management.md) | 反向提供 `QUALITY_CONFIG` 给 `latency.ts`；消费 `tertiary-foreground` 与暗色档配色令牌 |
| [desktop_frontend_settings](desktop-frontend-settings.md) | `ThemeMode` 类型与 `setThemeMode`（`handleSetThemeMode` 的唯一写入口）、`persistMode` 的存储键协作 |
| [desktop_frontend_entrypoint_mocks](desktop-frontend-entrypoint-mocks.md) | `main.tsx::initTheme` 改为读 `useThemeStore` 的 `isLightMode` |

---

## 构建与测试配置

### 别名解析

`tauri-app/frontend/vite.config.ts` 与 `vitest.config.ts` 均配置：

```ts
resolve: { alias: { '@': path.resolve(__dirname, './src') } }
```

因此 `latency.ts` 中的 `@/monitor`、`@/network/constants` 与源码内 `./xxx` 相对导入混用。

### 代码分包

`vite.config.ts` 的 `manualChunks` 将依赖较大的库按依赖分桶，使应用代码独占 `index`：
- `vendor-motion`：`framer-motion`
- `vendor-gsap`：`gsap`
- `vendor-react` / `vendor-radix`
- `vendor-tauri`：`@tauri-apps/*`
- `vendor-i18n`：`i18next` / `react-i18next` / `i18next-browser-languagedetector`
- `vendor-misc`：`lucide-react` / `tailwind-merge` / `zustand` / `use-sync-external-store`

后三个分桶源于主包曾超过 500kB 警告线——此前这些 vendor（实测 `@tauri-apps` 约 107kB、i18next 系约 102kB、`tailwind-merge` 约 70kB、lucide 约 40kB）全部内联进 `index`。按依赖分桶让应用代码独占 `index`——Tauri 本地加载总量不变，缓存粒度更稳。

本模块的动效体系因此以独立 chunk 加载。

### 测试

`tauri-app/frontend/vitest.config.ts`：
- `environment: 'jsdom'`
- `globals: true`
- `setupFiles: ['./src/test-setup.ts']`

本模块的测试文件有 `latency.test.ts`（`makeNq` 工厂覆盖分级边界）与 `useThemeStore.test.ts`（覆盖 `system` 档与旧键迁移，含 `emitSystemChange` 辅助函数模拟系统外观变化），均通过 `npm test`（`vitest run`）执行。

---

## 与 Android 端工具库的对应关系

Android 端存在结构高度对应的 [android_frontend_utilities_libraries](android-frontend-utilities-libraries.md)，共享 `animations.ts`、`color.ts`、`dock-lens.ts`、`dock-spring.ts`、`glass-dock.tsx`、`vendor/hyalite.*`、`utils.ts` 等同名文件。两端差异：

- 桌面端多 `easing-config.ts`（按刷新率分档）、`renderLiveness.ts`（rAF 存活探测）、`latency.ts::mergeNetworkQuality`（增量合并）
- Android 端 `dock-spring.ts` 不含 `Motion.jump`/`loop` 等部分成员，`latency.ts` 不含 `mergeNetworkQuality`
- 两端 `hooks/useThemeStore.ts` 同步引入 `ThemeMode = 'light' | 'dark' | 'system'` 三档外观，`system` 档由各自的 `matchMedia` 查询解析

维护时两端同步演进，但桌面端承担更复杂的功耗与渲染健康职责。
