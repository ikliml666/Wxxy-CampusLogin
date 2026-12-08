---
title: Android 前端共享 UI 组件
type: module
source_files:
  - android/frontend/src/components/mobile/MobileQuickActions.tsx
  - android/frontend/src/components/ui/animated-card.tsx
  - android/frontend/src/components/ui/badge.tsx
  - android/frontend/src/components/ui/button.tsx
  - android/frontend/src/components/ui/card.tsx
  - android/frontend/src/components/ui/input.tsx
  - android/frontend/src/components/layout/BottomNav.tsx
  - android/frontend/src/components/layout/DockNav.tsx
  - android/frontend/src/components/layout/RightPanel.tsx
  - android/frontend/src/components/layout/TitleBar.tsx
  - android/frontend/src/components/mobile/MobileDashboard.tsx
  - android/frontend/src/components/mobile/MobileMore.tsx
  - android/frontend/src/components/tablet/TabletShell.tsx
  - android/frontend/src/components/ui/dialog.tsx
  - android/frontend/src/components/ui/empty-state.tsx
  - android/frontend/src/components/ui/label.tsx
  - android/frontend/src/components/ui/select.tsx
  - android/frontend/src/components/ui/separator.tsx
  - android/frontend/src/components/ui/switch.tsx
  - android/frontend/src/components/ui/tooltip.tsx
  - android/frontend/src/components/mobile/GlassTabChip.tsx
tags: []
generated_by: fsoft-native
fsoft_page: android_frontend_shared_ui_components.md
---
# Android 前端共享 UI 组件

## 模块简介

本模块（`android/frontend/src/components/`）是 Android 端 WebView 界面的**基础 UI 组件库**，为整个安卓前端提供可复用的视觉原语（按钮、徽章、输入框、卡片、动画卡片、下拉与开关等 Radix 封装）、布局外壳件（`TitleBar` / `RightPanel` / `DockNav` / `BottomNav`）、移动总览与平板外壳（`MobileDashboard` / `TabletShell`），以及一个面向移动端的悬浮快捷操作条。

这些组件是所有业务面板的地基：登录面板、自助服务面板、设置面板等都建立在这些组件之上。它们遵循统一的设计语言——通过 [Tailwind CSS](https://tailwindcss.com/) 主题变量（`bg-card`、`text-primary`、`border-input`、`text-tertiary-foreground` 等）适配亮/暗主题，并用 `class-variance-authority`（CVA）集中管理变体与尺寸。

## 架构概览

```mermaid
flowchart TD
    subgraph 业务消费方
        A1["android_frontend_auth<br/>DashboardPanel"]
        A2["android_frontend_account_management<br/>SelfServicePanel / LoginInfoDialog"]
        A3["android_frontend_settings<br/>设置面板"]
        A4["android_frontend_entrypoint_mocks<br/>App 外壳 / TabletShell"]
    end

    subgraph 本模块 components/
        direction TB
        subgraph ui["ui/ — 基础组件"]
            B1["button.tsx<br/>Button + buttonVariants"]
            B2["badge.tsx<br/>Badge + badgeVariants"]
            B3["input.tsx<br/>Input + InputProps"]
            B4["card.tsx<br/>CardHeader / CardTitle<br/>CardDescription / CardContent / CardIcon"]
            B5["animated-card.tsx<br/>AnimatedCard + AnimatedCardProps"]
            B6["select.tsx / switch.tsx / dialog.tsx<br/>tooltip.tsx / label.tsx / separator.tsx<br/>Radix 封装"]
            B7["empty-state.tsx<br/>EmptyState 空态基元"]
        end
        subgraph layout["layout/ — 布局外壳件"]
            E1["TitleBar.tsx<br/>标题栏 + 版本/更新/主题/语言入口"]
            E2["RightPanel.tsx<br/>运行日志栏"]
            E3["DockNav.tsx<br/>平板悬浮 Dock"]
            E4["BottomNav.tsx<br/>手机底部导航胶囊"]
        end
        subgraph mobile["mobile/ — 移动端专属"]
            C1["MobileQuickActions.tsx<br/>快捷登录/注销悬浮胶囊"]
            C2["MobileDashboard.tsx<br/>移动总览（状态卡 + 监控摘要卡）"]
            C3["MobileMore.tsx / GlassTabChip.tsx<br/>更多页签与玻璃 chip"]
        end
        subgraph tablet["tablet/ — 平板外壳"]
            F1["TabletShell.tsx<br/>平板整体外壳"]
        end
    end

    subgraph 外部依赖
        D1["lib/utils.ts<br/>cn 类名合并"]
        D2["hooks/useAnimationProfile.ts<br/>动画参数画像"]
        D3["hooks/useAuthStore.ts<br/>登录状态与动作"]
        D4["hooks/tauriApi.ts<br/>bindToWifi 等命令"]
        D5["index.css<br/>.glass / .btn-tonal-glass<br/>.btn-press / .card-enter 材质"]
        D6["lib/glass-dock.tsx / lib/dock-lens.ts<br/>折射玻璃与镜头系统"]
    end

    A1 --> B1 & B2 & B3 & B4 & B5 & B7
    A2 --> B1 & B3 & B4 & B6 & B7
    A3 --> B1 & B4 & B6 & B7
    A4 --> E1 & E2 & E3 & E4 & F1
    F1 --> E1 & E2 & E3 & C2
    E2 --> B5 & B1
    C1 --> D3 & D4
    C2 --> B5 & B6 & B4
    B1 & B2 & B3 & B4 & B5 --> D1
    B5 --> D2
    B1 -.-> D5
    C1 -.-> D5
    B5 -.-> D5
    E3 & E4 --> D6
```

## 核心功能

### 1. 基础 UI 组件（`ui/`）

| 组件 | 文件 | 职责 |
|------|------|------|
| `Button` | `ui/button.tsx` | 8 种视觉变体（default / destructive / outline / secondary / ghost / link / glass / soft）× 6 种尺寸；支持 `asChild`（Radix Slot）、`isLoading` 旋转指示、悬停光斑（`--mouse-x/--mouse-y` CSS 变量） |
| `Badge` | `ui/badge.tsx` | 状态标签：default / secondary / destructive / outline / success / warning / info / ghost；尺寸 default / sm / lg |
| `Input` | `ui/input.tsx` | 带可选前置图标与 `error` 错误提示行的文本输入框；用 `bg-card` 填底保证亮暗下边界可辨 |
| `CardHeader / CardTitle / CardDescription / CardContent / CardIcon` | `ui/card.tsx` | 卡片骨架原语；`CardIcon` 为主色 10% 底的圆角图标容器 |
| `AnimatedCard` | `ui/animated-card.tsx` | 带 GSAP 3D 倾斜（tilt）、入场错峰动画与 reduced-motion 降级的卡片容器 |
| `EmptyState` | `ui/empty-state.tsx` | 统一空态基元：tonal 圆底图标 + 标题 + 描述（`text-tertiary-foreground`）+ 可选动作；`compact` 档用于卡内嵌入 |
| `Select` 系列 | `ui/select.tsx` | Radix Select 封装（`Select` / `SelectValue` / `SelectTrigger` / `SelectContent` / `SelectItem` / `SelectSeparator`）；触发器与 `Input` 同为 `bg-card + border-input` 白底细边，前置图标槽用 `text-tertiary-foreground` |
| `Switch` | `ui/switch.tsx` | Radix Switch 封装，三档尺寸（`default` / `sm` / `lg`），见下「尺寸与触控目标」 |
| `Dialog` 系列 | `ui/dialog.tsx` | Radix Dialog 封装（`Dialog` / `DialogContent` / `DialogHeader` / `DialogTitle` / `DialogDescription`），`showClose` 控制右上角关闭按钮 |
| `Tooltip` 系列 | `ui/tooltip.tsx` | Radix Tooltip 封装（`TooltipProvider` / `Tooltip` / `TooltipTrigger` / `TooltipContent`），内容走 `bg-popover` |
| `Label` / `Separator` | `ui/label.tsx` / `ui/separator.tsx` | Radix Label（`required` 时追加 `*` 号）与 Separator（`orientation` / `decorative`）的最小封装，供表单与分节复用 |

#### 尺寸与触控目标（`ui/switch.tsx`）

`Switch` 的轨道与滑块尺寸按「桌面与触摸都能点」重新定档：默认档轨道 `h-6 w-11`（24×44）、滑块 `h-5 w-5`（选中位移 `translate-x-5`）；`sm` 为 `h-5 w-9`（20×36）+ `h-4 w-4`；`lg` 为 `h-7 w-12`（28×48）+ `h-6 w-6`（选中位移 `translate-x-5`）。原默认档 20×36 在触屏上明显偏小，现按 `accessibility.md` 记录的控制目标（iOS 44×44pt、macOS 28×28pt）抬高默认档，小档退化为 `sm`、大档退化为 `lg`，调用方无需改代码。

### 2. 布局外壳件（`layout/`）

| 组件 | 文件 | 职责 |
|------|------|------|
| `TitleBar` | `layout/TitleBar.tsx` | 标题栏：应用图标 + 名称 + 版本徽标（有更新时附红点与新版胶囊）+ 右侧圆形图标按钮组（亮暗切换 / 语言 / 通知 / 主题 / 赞助 / 关于 / 最小化 / 最大化 / 关闭）；`showWindowControls=false` 时隐藏窗口三键并禁用拖动与双击最大化（安卓平板用）。版本徽标与更新胶囊的字号为 `text-[11px]` |
| `RightPanel` | `layout/RightPanel.tsx` | 运行日志栏（`w-72`）：`AnimatedCard` 内滚动日志列表，按 `info` / `success` / `error` / `warning` 着色，条目带左侧色条与计数徽标（`text-[11px]`）；日志超 50 条时前段降级为普通 `div`、仅最近 30 条保留 `m.div` 进出场动画（FP-4）；清空动作用 GSAP 逐条删除 + `setTimeout` 兜底，空态图标走呼吸动画 |
| `DockNav` | `layout/DockNav.tsx` | 平板/横屏悬浮 Dock：`NAV_ITEMS` 页签 + 分隔条 + 注销（描边）/ 登录（渐变主色）两个 `ActionButton`；激活项为图标在上、标签在下的全圆角药丸；挂 `useGlassRefraction` 折射玻璃与 `useDockLens` 镜头系统（economy 档或 reduced-motion 时关闭），宽度按 `calc(100vw - var(--right-panel-width, 288px))` 居中 |
| `BottomNav` | `layout/BottomNav.tsx` | 手机底部导航：单条磨砂玻璃圆角胶囊（`.glass-nav`），承载 `BOTTOM_NAV_TABS` 页签（图标 + 短标签常显），按五项/六项两套 `DOCK_METRICS` 用 `clamp()` 等比收缩；同样挂折射玻璃与镜头系统，底部避让 `env(safe-area-inset-bottom)` |

### 3. 移动端专属组件（`mobile/`）

| 组件 | 文件 | 职责 |
|------|------|------|
| `MobileQuickActions` | `mobile/MobileQuickActions.tsx` | 快捷登录/注销悬浮双胶囊，见后文第 5 节 |
| `MobileDashboard` | `mobile/MobileDashboard.tsx` | 移动总览页：把状态卡（`MobileStatusCard`）与监控摘要卡（`MobileMonitorCard`）作为 `extraCards` 注入 `DashboardPanel`，并 `excludeCards: ['quickActions']`（DHCP 续租是 Windows 专属）；两卡均为 `AnimatedCard` + `CardHeader/CardContent` 标准结构，状态灯按 `online` / `offline` / `loading` / `error` 取色并带 `animate-ping` 呼吸圈；手机形态额外在状态卡内展示在线运营商（平板由 `StatusBar` 承担）；监控卡用 `Switch` 替换手写开关 |
| `MobileMore` / `GlassTabChip` | `mobile/MobileMore.tsx` / `mobile/GlassTabChip.tsx` | 「更多」页的玻璃 chip 页签（质量 / 设置 / 日志）与对应面板挂载 |

### 4. 平板外壳（`tablet/TabletShell.tsx`）

`TabletShell` 是平板形态的整体外壳：顶部两栏复用桌面同源的 `TitleBar`（`showWindowControls=false`）与 `StatusBar` 并整体 `zoom: 1.3` 放大触控目标；主区按 `activePanel` 渲染安卓裁剪版面板（总览 = `MobileDashboard`，账号 / 自助服务 / 监控 / 质量 / 设置 / 日志），面板切换用 `AnimatePresence mode="wait"` + 懒加载骨架；横屏时右侧挂 `RightPanel`，竖屏隐藏并把 `--right-panel-width` 置 0 让主区与 `DockNav` 占满全宽；主题对话框经 `useSettings` 的 `handleSetTheme` / `handleSetThemeMode` 驱动，首次启动无账号时弹出 `OnboardingWizard`。

### 5. 移动端悬浮快捷操作条（`mobile/MobileQuickActions.tsx`）

针对竖屏手机导航栏设计的**紧凑双胶囊**（登录 = 实心主色、注销 = 磨砂 tonal 玻璃），固定悬浮于底导航栏上方右缘、不随内容滚动。登录前先调用 `bindToWifi` 绑定 WLAN，再复用 [android_frontend_hooks](android-frontend-hooks.md) 中 `useAuthStore` 的 `doLogin` 走与桌面端同款的登录流。

## 关键设计要点

### 变体与尺寸集中管理（CVA）

`Button` 与 `Badge` 使用 `class-variance-authority` 定义变体矩阵，调用方只需传 `variant` / `size`：

```tsx
<Button variant="destructive" size="sm">删除</Button>
<Badge variant="success">已联网</Badge>
```

同时导出原始的 `buttonVariants` / `badgeVariants`，供无法直接使用组件的场景（如 Radix 触发器）复用样式。

### 动画与可访问性降级

- `AnimatedCard` 通过 `prefers-reduced-motion` 媒体查询（模块级缓存 `MediaQueryList`）自动关闭入场动画；
- 提供 `noHover` / `noAnimation` / `noEnterAnimation` / `enableTilt` 开关逐项降级；
- 动效参数来自 `useAnimationProfile`（依据 `QualityStore.refreshRate` 选择对应刷新率的缓动曲线），详见 [android_frontend_hooks](android-frontend-hooks.md) 与 [android_frontend_utilities_libraries](android-frontend-utilities-libraries.md)。

### 移动端安全区适配

`MobileQuickActions` 以 `calc(env(safe-area-inset-bottom) + 100px)` 定位，避开手势导航条与底部导航栏；按钮 `active:scale-[0.97]` 的按压微缩在 `motion-reduce` 下被禁用。

### 亮/暗成对的语义色与 `tertiary` 层级

本模块的着色一律**成对写亮/暗两档**，不再依赖 `text-*/500` 单档或 `text-muted-foreground/50` 这类透明度叠加：

- 状态色：`TitleBar` 的更新胶囊与亮暗切换图标、`MobileDashboard` 的状态灯文字、`RightPanel` 的日志色（info / success / warning）均改为 `text-emerald-700 dark:text-emerald-400` / `text-amber-700 dark:text-amber-400` / `text-sky-700 dark:text-sky-400` / `text-red-700 dark:text-red-400` 成对写法；赞助图标悬停色同样成对为 `hover:text-rose-800 dark:hover:text-rose-300`。
- 弱化文字：`RightPanel` 的日志时间戳与空态提示、`EmptyState` 的描述、`SelectTrigger` 的前置图标槽统一改用 `text-tertiary-foreground`（HIG tertiary label 语义令牌），替换原来的 `text-muted-foreground/50`、`text-muted-foreground/40`、`text-muted-foreground/70`。
- 辅助字号下限：日志计数徽标与标题栏版本/更新胶囊从 `text-[9px]` / `text-[10px]` 抬到 `text-[11px]`。

透明度叠加会把文字对比度一路压到不可读区间（约 2.4:1），层级差异改由语义令牌表达，对比度回到 4.5:1。

## 依赖与被依赖关系

```mermaid
flowchart LR
    subgraph 上游
        Auth["android_frontend_auth"]
        Acct["android_frontend_account_management"]
        Set["android_frontend_settings"]
        Entry["android_frontend_entrypoint_mocks<br/>(App 外壳)"]
        Hooks["android_frontend_hooks<br/>(useAuthStore / tauriApi)"]
        Lib["android_frontend_utilities_libraries<br/>(cn / animations / glass-dock / dock-lens)"]
    end

    UI["android_frontend_shared_ui_components<br/>Button / Badge / Input / Card / AnimatedCard<br/>Select / Switch / Dialog / Tooltip / EmptyState"]
    Shell["布局外壳件<br/>TitleBar / RightPanel / DockNav / BottomNav<br/>MobileDashboard / TabletShell"]
    MQA["MobileQuickActions"]

    Auth --> UI
    Acct --> UI
    Set --> UI
    Entry --> Shell
    Shell --> UI
    UI --> Lib
    MQA --> UI
    MQA --> Hooks
```

- **上游消费方**：本模块的组件被登录面板（[android_frontend_auth](android-frontend-auth.md)）、账号/自助服务面板（[android_frontend_account_management](android-frontend-account-management.md)）与设置面板（[android_frontend_settings](android-frontend-settings.md)）组合使用；`TitleBar` / `RightPanel` / `DockNav` / `BottomNav` / `TabletShell` 由 App 外壳（[android_frontend_entrypoint_mocks](android-frontend-entrypoint-mocks.md)）与平板外壳装配。
- **底层依赖**：类名合并工具 `cn`、动画变体与缓动配置、`glass-dock` 折射玻璃与 `dock-lens` 镜头系统位于 [android_frontend_utilities_libraries](android-frontend-utilities-libraries.md)；登录状态与 Tauri 命令封装位于 [android_frontend_hooks](android-frontend-hooks.md)。
- **桌面端对照**：桌面前端的共享 UI 组件（`tauri-app/frontend/src/components/ui/`）与本模块并行存在、API 基本对齐，见 [desktop_frontend_shared_ui_components](desktop-frontend-shared-ui-components.md)。

## 参考文件清单

| 文件路径 | 关键导出 |
|----------|----------|
| `android/frontend/src/components/ui/button.tsx` | `Button`, `ButtonProps`, `buttonVariants` |
| `android/frontend/src/components/ui/badge.tsx` | `Badge`, `badgeVariants` |
| `android/frontend/src/components/ui/input.tsx` | `Input`, `InputProps` |
| `android/frontend/src/components/ui/card.tsx` | `CardIcon`, `CardHeader`, `CardTitle`, `CardDescription`, `CardContent` |
| `android/frontend/src/components/ui/animated-card.tsx` | `AnimatedCard`, `AnimatedCardProps` |
| `android/frontend/src/components/ui/empty-state.tsx` | `EmptyState` |
| `android/frontend/src/components/ui/select.tsx` | `Select`, `SelectValue`, `SelectTrigger`, `SelectContent`, `SelectItem`, `SelectSeparator` |
| `android/frontend/src/components/ui/switch.tsx` | `Switch`（`size`: `default` / `sm` / `lg`） |
| `android/frontend/src/components/ui/dialog.tsx` | `Dialog`, `DialogContent`, `DialogHeader`, `DialogTitle`, `DialogDescription` |
| `android/frontend/src/components/ui/tooltip.tsx` | `Tooltip`, `TooltipTrigger`, `TooltipContent`, `TooltipProvider` |
| `android/frontend/src/components/ui/label.tsx` / `ui/separator.tsx` | `Label` / `Separator` |
| `android/frontend/src/components/layout/TitleBar.tsx` | `TitleBar` |
| `android/frontend/src/components/layout/RightPanel.tsx` | `RightPanel` |
| `android/frontend/src/components/layout/DockNav.tsx` | `DockNav` |
| `android/frontend/src/components/layout/BottomNav.tsx` | `BottomNav` |
| `android/frontend/src/components/mobile/MobileQuickActions.tsx` | `MobileQuickActions` |
| `android/frontend/src/components/mobile/MobileDashboard.tsx` | `MobileDashboard` |
| `android/frontend/src/components/mobile/MobileMore.tsx` / `mobile/GlassTabChip.tsx` | `MobileMore`, `MoreTab`, `MobileMoreProps` / `GlassTabChip` |
| `android/frontend/src/components/tablet/TabletShell.tsx` | `TabletShell` |
