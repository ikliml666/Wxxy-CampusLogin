### 引导卡堆改为「等大卡 + 等步长」几何，层次改由 CSS 按层号连续压暗（双端）（2026-12-10，分支 feat/onboarding-deck-stack）

**为什么**：桌面向导在 2026-11 扩到 5 步（新增「选择网卡」），但卡堆层位姿仍是硬编码的 4 档 `STACK_LAYERS`，取层时写 `STACK_LAYERS[Math.min(pos, 3)]`——第 4、5 张卡拿到完全相同的 `y=-30 / scale=0.97`，两层完全重合，用户实际只看到 4 层卡堆。同时 scale 递减（1.05→0.99→0.98→0.97）让首层比其他层多露约 6% 的边，与「露出等高卡边」的目标相反。桌面 5 步、安卓 4 步，两端的层次档位也各写一套。

**改动**：

- **层位姿**（两端 `*/frontend/src/settings/OnboardingWizard.tsx`）：改为按 `STEP_COUNT` 生成的等步长数组——`STACK_STEP_Y = 10`，`y = (STEP_COUNT-1)*10/2 - i*10`，卡尺寸统一（transform 的 scale 恒 1）。层数随步骤数自适应，不再需要手工维护档位。
- **容器高度**：`卡高 × 1.05 + 64` → `卡高 + (STEP_COUNT-1)*10 + 64`，不再为已被去掉的 1.05 缩放预留溢出空间。
- **层次**（两端 `*/frontend/src/index.css`）：`.onboarding-deck-card--behind::before` 从三档固定值改为按真实层号连续压暗——亮色 `rgba(15,23,42, calc(0.03 + var(--deck-depth,1) * 0.025))`、深色 `rgba(0,0,0, calc(0.12 + var(--deck-depth,1) * 0.08))`；组件把真实层号写进 `--deck-depth`（`data-depth` 同步改为真实层号）。任意层数都有明度台阶，不再靠 scale 表达前后。
- 保留既有「卡高只增不减（取历史最大值）」的测量策略与入场/出场动画时序，未改。

**验证**：

- 新增几何用例 `tauri-app/frontend/src/settings/OnboardingWizard.deckStack.test.tsx`（2 例）：5 张卡的 y 互不相同且等于 `[-20,-10,0,10,20]`、`data-depth` 覆盖 0..4、容器高度含 `40px`（4×10）。
- **先红后绿**：把 y 公式临时改成 4 档（`Math.min(i,3)`）→ 1 failed（y 出现重复）；还原 → 2 passed。
- 桌面 `npx vitest run`：**28 files / 192 passed**（本次新增 2 例）；双端 `npx tsc --noEmit --incremental` exit 0；双端 `npx vite build` 通过（安卓仅既有的大 chunk 提示）。
- 未做：真机/浏览器逐屏视觉确认（明度台阶的具体观感需要肉眼定，几何与层数已被用例钉住）。

### 检测间隔改为「成功才省电、失败立即重试」+ 面板显示实际生效间隔；补 WebVPN/CAS 请求超时与安卓旁路代理鉴权（2026-12-10，分支 feat/monitor-interval-hardening）

**为什么**：用户实测「检测间隔设 60s，实际却是 120s」。根因是 `monitor/dynamic_interval.rs` 把**失败**当作退避对象：未登录从基础间隔起 ×2 指数退避，设置值只是起点；同时面板只显示设置值，真实节奏完全不可见。方向本身是反的——失败意味着刚刚掉线，正是最需要尽快确认恢复的时刻；要省电应该省在「一直很健康」上。

同一批还有两类「设置值不生效」：已登录被强制 60s（用户设更大值无效）、轻量化把未登录基准抬到 300s——前者被本次重设计一并取消，后者作为显式省电模式保留但会标注来源。另外两侧长期缺上界：

- `vpn/session.rs` 与 `vpn/cas.rs` 的 `reqwest::Client::builder()` 只设 UA/cookie，没有 `.timeout`：网关/CAS 不回包时登录与探活命令会一直挂起。
- 安卓旁路代理（127.0.0.1 随机端口）无任何鉴权、读请求头无超时、转发无总量上限：本机任意进程都能借道物理网卡出网，慢连接可长期占任务。

**改动**：

- **间隔状态机重写**（`tauri-app/src-tauri/src/monitor/dynamic_interval.rs`）：空转周期 = 用户设置值；只有**连续成功**才拉长（第 4 拍起 ×2，封顶 5 分钟，`SUCCESS_BACKOFF_AFTER=3`/`BACKOFF_CAP_MS=300_000`），任何失败（未在线、门户不可达）立即回到基准且不累计，`Skipped` 沿用上一拍；基准间隔变化（用户改设置或轻量化进/出）时清零成功拍数，避免把用户调小的间隔按旧倍数继续拉长。新增 `IntervalReason`（base/successBackoff/skipped/lightweight）与 code 往返。删除 `ONLINE_INTERVAL_MS`/`FAST_INTERVAL_MS` 的强制覆盖。
- **状态透出**：`infra/state/mod.rs` 的 `CheckSession` 增 `set_background_interval`/`background_interval`；`monitor/background_task.rs` 每拍写入实际毫秒与来源并打日志；`commands/background.rs` 的 status 增 `effectiveInterval`/`intervalReason`。
- **双端面板**：桌面与安卓 `MonitorPanel` 在「实际 ≠ 设置」时显示「实际间隔 X 秒 · 原因」，i18n 中英各 4 条；安卓 Rust `core/monitor.rs::status_snapshot` 同步 `interval`/`effectiveInterval`/`intervalReason`（安卓无成功退避，恒 `base`，契约为双端对齐）。
- **请求超时**：`vpn/session.rs`、`vpn/cas.rs` 各加 `.timeout(15s)` + `.connect_timeout(5s)`，构造抽成 `build_manual_client`/`build_client` 以便注入超时；新增「无响应服务端按时超时」用例（外层 5s 兜底，回归时测试变红而不是挂死）。
- **旁路代理加固**（`tauri-app/src-tauri/src/network/bound_socket.rs`）：监听路由改 `BypassRoute{addr, token}`，32 字节随机数 hex token（随机源不可用则拒绝启动代理），`proxy_one` 校验 `Proxy-Authorization: Basic portal:<token>`（失败回 407）、转发前剔除该头（不泄给上游）、读头 1s / 上游连接 10s / 转发 120s 超时、响应上限 16MB；`network/client.rs` 的旁路 `Proxy` 带 `.basic_auth("portal", token)`。

**独立评审后的修复（同分支追加）**：

- **改基准时连上一拍节奏一起作废**：原先只清零成功拍数、保留 `last`，若改设置后的第一拍恰好是 `Skipped`（抢锁失败 / 取适配器失败 / 出站切换态），会沿用旧基准算出的退避值——用户把 60s 改成 30s，实际仍按 240s 跑。改为基准变化时同时清 `last`，并补「退避中改基准后跳过不沿用旧间隔」用例。
- **静默期裁剪同步标注来源**：裁剪把下一拍提前到静默期结束时，来源一并标为 `Skipped`，否则面板会出现「网络稳定已自动延长 · 实际 1 秒」的自相矛盾组合；i18n 文案从「静默期跳过」改为「本拍跳过，沿用上一拍」（两端中英各一处）。
- **状态打包成单原子**：实际间隔与来源从两个原子改成一个 `AtomicU64`（低 48 位毫秒 + 高 16 位来源），消除「新毫秒 + 旧来源」的撕裂窗口。
- **前端比较基准按后端 clamp 口径对齐**（桌面 10s / 安卓 5s）：避免用户填 `5` 时显示「实际 10 秒 · 按设置间隔」的矛盾组合。
- 代理补「重复 `Proxy-Authorization` 头只认首个」用例。

**验证**：

- 桌面 `cargo test --lib`：**765 passed / 0 failed / 7 ignored**（本次新增 15 例：间隔状态机 11、请求超时 1、代理鉴权/过滤 3）。
- 先红后绿：把 `build_manual_client` 的超时临时改成 30s，`手动客户端对无响应服务端按时超时` 以 5.00s FAILED（panic「请求必须有时限，不能永久挂起」）；恢复 200ms 后 0.21s ok。
- 状态机用例覆盖：连续失败 10 拍恒为设置值（60s 就是 60s）、成功 3 拍后 120/240/300 封顶、一次失败立即回 base 并清空成功拍数、门户不可达与未在线同属失败、Skipped 沿用且不计成功、用户基准大于封顶不被压缩、从 300s 改回 60s 立即按 60s 走。
- 代理用例：鉴权头名大小写不敏感、错误/缺失 token 拒绝、转发头剔除 `Proxy-Authorization` 且保留 `Host`/`User-Agent`。
- 桌面前端 `npx vitest run`：**27 files / 190 passed**（新增 `MonitorPanel.effectiveInterval.test.tsx` 4 例；先红后绿——把显示块关掉后 2 failed，恢复后 4 passed）。
- 双端前端 `npx tsc --noEmit --incremental` 均 exit 0。
- 安卓端未加同构渲染用例：`android/frontend` 未安装 `@testing-library/react`（测试基建与桌面不同），功能代码仍双端同步。
- 安卓 `cargo check --target aarch64-linux-android --all-targets` 通过（仅既有 dead_code 警告）。

**未验证**：安卓真机上的旁路代理鉴权链路（需真机 VPN 接管理场景）、面板新文案的实机视觉。

### 前端按 Apple HIG 收敛设计令牌、字号与交互反馈（双端）（2026-12-08，分支 feat/apple-hig-refine）

**为什么**：用户要求"使用苹果设计规范对整个项目前端进行优化"。按 HIG 的五个视角（可达性 / 平台约定 / 视觉工艺 / 交互 / 文案）逐项实测后，最实质的缺陷集中在可达性，且全部可以量化：

- 次要文字 `--muted-foreground` 原值 `220 10% 50%` 在白卡上 **4.25:1**、在主区 `#f0f4f8` 上 **3.85:1**，低于 HIG 正文 4.5:1 门槛（`accessibility.md › Vision`）。全项目又在它之上叠一层 `text-muted-foreground/50·60·70`，实际掉到 **2.4:1 左右**——这是全项目最普遍的缺陷。
- 状态色前景更差：白字在 `--success` 36% 明度上 **3.33:1**、`--info` 48% 上 **2.86:1**、`--destructive` 60% 上 **3.3:1**；`--warning` 是黄色，配白字只有 **2.13:1**，靠调明度到不了 4.5:1。
- 表单边界 `--input` 只有 **1.56:1**（WCAG 对控件边界的要求是 3:1，否则输入区与卡面糊成一片）。
- 9px / 10px 文字 135 处（桌面 67、安卓 68）：低于 macOS 最小 10pt，中文小字在 100% 缩放下已难辨认。
- 字体栈首位写着 `Inter`，但项目没有加载任何 Inter 字体文件——既没拿到品牌字体，也没显式声明系统字体，等于把字形交给随机的回退链。
- hover 缩放/位移 6 处（按钮 1.03、卡片上浮 2px、列表项横移 4px、日志行横移 6px、胶囊 1.05、窗口按钮 1.1）：指针下的元素自己在动，点击目标随之偏移，`motion.md` 要求的"动效服务目的"不成立。
- 外观只有"浅色/深色"开关，选过就永久锁死：系统切到深色时应用不跟随（`dark-mode.md`：不要用 app 专属外观设置覆盖系统选择）。

**改动**：

- **令牌**（`tauri-app/frontend/src/index.css` 与 `android/frontend/src/index.css`，两端同一套数值）
  - 新增 `--tertiary-foreground`（HIG tertiary label 语义层）：浅色 `220 10% 45%`（白卡 5.06:1 / 主区 4.58:1），深色 `220 9% 56%`（4.78:1 / 5.66:1）。
  - `--muted-foreground` 浅色 `220 12% 42%`（5.70 / 5.15），深色 `220 10% 58%`（5.09 / 6.03）。
  - `--input` 浅色 `220 13% 82%` → `220 12% 60%`（3.01:1），深色 `220 15% 18%` → `220 12% 45%`（3.19:1）。
  - `--destructive 0 72% 50%`（白字 4.90）、`--success 142 76% 30%`（4.61）、`--info 199 89% 36%`（4.76）；`--warning-foreground` 改深色 `33 80% 12%`（7.12）——黄色底配深字是警示语义的常规做法，白字在黄底上无解。
  - 深色 `--primary`/`--ring` `239 80% 68%` → `64%`（白字 4.11 → 5.01）；深色 `--border` 22% → 26%。
  - `force-light-dialog` 作用域同步新值：关于对话框是固定亮色皮肤，不同步会退回旧对比度。
- **语义色注册**（两端 `tailwind.config.js`）：新增 `tertiary.foreground`，`text-tertiary-foreground` 才生成得出来。
- **字体栈**：`sans` 改为系统字体优先（`system-ui` → `-apple-system`/SF → `Segoe UI Variable Text` → 中文 `PingFang SC`/`Microsoft YaHei`/`Noto Sans SC`），`Inter` 从首位移除——它从未被加载。
- **文字层级收敛**：`text-muted-foreground/40|50|60|70` 全部改为 `text-tertiary-foreground`（桌面 55 处、安卓 33 处），`/80` 归回 `text-muted-foreground`。层级从此由语义令牌表达，不再靠透明度叠加。
- **字号下限**：`text-[9px]`/`text-[10px]` → `text-[11px]`（桌面 67 处、安卓 68 处）。
- **语义色文字**：`text-{emerald|rose|amber|sky|blue|violet|green|red|...}-{500|600}` → `-700` + `dark:-400`（两端合计 198 处），亮色 2.28–3.96:1 提到 4.6:1 以上，暗色仍保留明亮档；`hover:` 等变体前缀原样保留，带 `dark:` 的不动。渐变按钮改 `from-violet-600/to-purple-600`（白字 5.70/5.38）与 `from-emerald-700/to-green-700`（5.48/5.02）——原 `emerald-500/green-500` 只有 2.54/2.28。
- **动效克制**：`btn-physical`/`btn-press`/`animated-card-interactive`/`log-entry-hover`/`capsule-hover-wrap`/`list-item-interactive` 去掉 hover 缩放与位移，`titlebar-icon-btn` 只保留图标旋转、`titlebar-win-btn` 去掉放大；`:active` 按压（0.92–0.98）保留——按压反馈是 HIG 认可的，hover 位移不是。列表项 hover 改由左缘指示条 + 轻底色表达。
- **外观三档（行为调整）**：`useThemeStore` 增加 `themeMode: 'light'|'dark'|'system'`，`system` 档监听 `matchMedia('(prefers-color-scheme: light)')` 的 change 事件实时切换；`persistMode` 把模式写进 `campus-theme-mode`，并把 `campus-light-mode` 写成 `1`/`0`/`system`，`index.html` 首帧脚本据此（含 `system` 分支）在第一帧定下底色，跟随系统的用户不会在启动时闪一下另一侧。`ThemeDialog` 的开关换成"浅色 / 深色 / 跟随系统"三档分段控件（与玻璃档位同一套控件语言），标题栏的一键明暗反转仍保留、但会显式落成 light/dark（即退出跟随系统）。`useSettings` 增加 `handleSetThemeMode`，安卓 `App.tsx`/`TabletShell.tsx` 同构改造。
- **开关尺寸**：默认档 `h-5 w-9` → `h-6 w-11`（24×44），满足控件目标下限（`accessibility.md › Mobility`）；`sm`/`lg` 同步顺移。
- **双端同步**：以上均为通用改进，桌面与安卓在同一次提交内各改一份；平台专属控件各端自理。

**独立评审后的修复（同分支追加）**：

- `main.tsx` 的明暗判定改为直接取 store 初始状态：原来它只看 `campus-light-mode === '1'`，而首帧脚本已支持 `'system'`，两边判据不同会让 system 档出现「首帧浅色 → 入口按深色覆盖 → store 却认为浅色」的 DOM/状态分裂。
- 新增 `inferModeFromLightStorage()`：老用户只存过 `campus-light-mode` 时沿用其偏好，不再被 `cfg.themeMode` 的默认 `'dark'` 覆盖（否则浅色用户一升级就变深色）。
- 删除 `setIsLightMode`：它只改派生布尔、不改权威 `themeMode`，与状态模型冲突（`useSettings` 里的解构同步移除）。
- 批量替换去重 30 处 `dark:text-*-400 dark:text-*-400`；`hover:dark:text-*-400` 规范为 `dark:hover:text-*-300`——原写法在深色下悬停与静态同色，等于零反馈；`hover:text-*-700` 提到 `-800` 保持「悬停变深」的方向。

**验证**：

- 对比度全部按 WCAG 相对亮度公式脚本实算（`hsl → rgb → 相对亮度 → 比值`），上表数字即脚本输出，没有"目测还行"的估计值。
- 桌面：`npx tsc --noEmit --incremental` exit 0；`npx vitest run` 25 files / 181 passed（含新增 `src/hooks/useThemeStore.test.ts` 4 例）；`npx vite build` 成功。
- 安卓：`npx tsc --noEmit --incremental` exit 0；`npx vitest run` 7 files / 72 passed（含同构外观测试）；`npx vite build` 成功（仅既有的 `human.esm` 大 chunk 提示）。
- **先红后绿**：把 `useThemeStore` 里 `system` 档的 change 处理临时改成直接 return，`useThemeStore.test.ts` 立刻 1 failed（"跟随系统时随系统外观切换"）；还原后 4 passed。新测试不是恒真断言。
- 浏览器实测（`vite --config vite.mock.config.ts` + 隔离浏览器标签，`?panel=...&nomotion=1`）：浅色与深色两套主题下逐屏截图核对账号页、设置页、主题对话框——三档外观控件渲染正常、"深色"选中即切 class 并摘掉 `data-light`、次要文字可读、开关尺寸变化后无溢出。
- 评审修复后复跑：桌面 `tsc` 0 错 / 186 passed / `vite build` 成功；安卓 `tsc` 0 错 / 73 passed / `vite build` 成功（新增「只存过旧版 campus-light-mode=1 时沿用浅色」回归用例）。
- 跟随系统首帧实测：浏览器里选「跟随系统」后整页刷新，外观按钮仍报「切换到深色模式」（store 判浅色），界面渲染为浅色——首帧脚本与 store 的结论一致，不再分裂。
- 未做：真实 Tauri 窗口内复测（本机有正在运行的用户实例，单实例守卫会拦截）；安卓真机触摸手感未复测（尺寸按 HIG 下限推导，未上机）。

### 主窗口默认尺寸按显示器工作区等比收缩（2026-12-08，分支 feat/window-fit-to-workarea）

**为什么**：默认窗口 1368×889 逻辑是按大屏定的。在 1366×768 这类小屏（工作区逻辑高约 768）上，窗口会伸出屏幕底部、顶栏跑到屏幕外，界面里没有任何入口能把内容拉回来。

**改动**：

- `tauri-app/src-tauri/src/app/lightweight.rs`：新增纯函数 `fitted_window_size`（物理像素等比收缩，下限取最小窗口尺寸）与 `fit_default_window`（取当前显示器工作区，收缩后在工作区内居中）。
- 只在「回落到配置默认尺寸」的路径调用（`startup.rs` 与 `window.rs` 的「无几何记忆 / 几何离屏失效」两处）：用户自己拖出来的几何照旧恢复，绝不被这条规则改写。
- 收缩走 Win32 `MoveWindow` 而不是 `WebviewWindow::set_size`：窗口尚未 show 时后者只生效宽度、高度被忽略（实测传入 1997×1528 读回 1997×1571，顶栏仍在屏幕外 28px）。
- 新增 3 条单测；`默认主窗口_收敛为1368x889且居中` 增补 minWidth/minHeight 与常量的一致性断言，防止下限漂移。

**验证**：

- `cargo test --lib app::lightweight` 19 passed。
- 真机端到端：临时把 identifier 改为 `com.campus.login.sizetest`、conf 高度改 1200 复现「窗口比工作区高」的场景（与正在运行的用户实例并存，互不干扰）。日志为「默认窗口 2052x1570 超出工作区 2560x1528，等比收缩为 1997x1528」；DPI 感知实测窗口外框 1997×1528 @ (281,0)，完全落在工作区内、水平居中，比例与默认尺寸一致。验证后已还原 conf 并删除测试数据目录。
- 未在小屏真机上复测（本机 2560×1600）；收缩逻辑与屏幕无关，按工作区计算。

### 桌面窗口定为 1368×889 + 引导卡堆明度分层 + 第 3 步运营商横排（2026-12-06，分支 feat/window-compact-onboarding-stack）

**为什么**：用户要求 Windows 版主窗口"适当缩小高度同时窗口居中显示"；新手引导第 3 步运营商选择由竖排改横排，以给收缩后的窗口腾出纵向空间（明确要求安卓端不同步）；引导卡堆叠时四张白卡之间没有任何过渡，看起来"叠在一起就是一片白"。

**改动**：

- `tauri-app/src-tauri/tauri.conf.json`：主窗口默认 1360×768 → **1368×889**（逻辑像素，等于 150% 缩放下用户实测的 2052×1333 物理尺寸；`center: true` 原本就有）。只改配置不够——`window_geometry.json` 会恢复上次几何，老用户被锁在旧尺寸/旧位置上，新默认一次都不生效。
- `tauri-app/src-tauri/src/app/lightweight.rs`：`WindowGeometry` 增加 `layout` 布局代次（`GEOMETRY_LAYOUT_GENERATION = 3`），`load_geometry` 丢弃非当前代次的落盘几何、回落到配置默认（居中）。以后改默认窗口尺寸时同步 +1，只作废一次，之后继续记忆用户自己的拖拽。
- `tauri-app/frontend/src/settings/OnboardingWizard.tsx`：第 3 步运营商三块由竖排改为三等宽横排（名称在上、绑定状态在下、选中角标在右上角），窗口收缩后表单与主操作仍能一屏放下。
- `tauri-app/frontend/src/index.css` 与 `android/frontend/src/index.css`（同一套数值）：叠卡层次改由**明度**表达，阴影全部取消——依据 HIG `color.md`「Primary / Secondary / Tertiary 用于表达层级」与 `dark-mode.md`「base 更暗让背景层后退、elevated 更亮让前景层前进」，以及 `materials.md`「内容层不需要材质/深度效果」。`::before` 按 `data-depth` 给被盖住的卡逐级压暗（浅色 3% / 5.5% / 8%，深色 12% / 20% / 28%，半透明覆盖所以任何主题的 `--card` 都自动跟随），两端 `OnboardingWizard.tsx` 输出 `data-depth={Math.min(pos, 3)}`。露出的卡边从「一片白」变成白→浅灰→灰的台阶；卡面外投影一并去掉，只留 1px 顶部高光，卡片边界靠遮罩底色与圆角界定。

**验证**：

- 桌面端：`npx tsc --noEmit --incremental` 0 错；`npx vitest run src/settings` 7 passed。
- 安卓端：`npx tsc --noEmit --incremental` 0 错；`npx vitest run` 68 passed；vite mock（412×915 手机视口）+ CDP 从设置页「打开新手指引」进入，被盖住的卡都带上 `--behind` 与对应 `data-depth`，明度台阶已出图。
- `cargo test --lib app::lightweight` 16 passed，含新增的 `旧布局代次几何不参与恢复` 与 `默认主窗口_收敛为1368x889且居中`（后者直接解析 `tauri.conf.json` 断言宽高与居中）。
- vite mock + headless Chrome（CDP，1368×889 视口）：dashboard / account / settings / monitor 四页 `documentElement.scrollHeight == clientHeight == 720`，无横向溢出；引导第 3 步三列横排生效；叠卡明度台阶（`data-depth` 0/1/2/3 四级）浅色与深色分别出图核对。
- 未在真实 Tauri 窗口里复测尺寸与居中：本机有正在运行的应用实例（单实例守卫会拦截新实例），需重启应用后确认实际观感。

安卓端：运营商横排按用户要求不同步（安卓仍是竖排三行）；卡堆明度分层属通用视觉改进，按 AGENTS.md「通用改进双端同步」在本次一并同步，两端同一套数值与 `data-depth` 契约。

### 明确「断开连接绝不删除已保存网络」并加约束测试（2026-12-06，分支 feat/sess-session-6f77--wifi-curfew-multinet-wal）

**约束来源**：用户明确要求"不要通过删除 WiFi、忘记密码的方式断开连接"。

**核对结果（实现本身已合规，无行为改动）**：

- 安卓：`WifiCurfewRunner` 走 `WifiManager.disableNetwork(netId, pkg)`（标记不自动连接，配置与密码原样保留）+ `disconnect(pkg)`（只断当前这条），出窗用 `enableNetwork(id, disableOthers=false)` 原路恢复。
- 桌面：`set_connection_mode(ssid, "manual")` 把 profile 的连接模式改成手动，快照原模式后出窗还原；全仓无 `WlanDeleteProfile` 调用。

**本次改动**：

- 修正 `android/src-tauri/src/core/monitor.rs` 里与实现矛盾的过时注释（原文写「动作走 Kotlin(cmd wifi forget/add-network)」，会让读代码的人以为用了 forget），改为 disableNetwork/disconnect 并写明"绝不删除已存配置"。
- `WifiCurfewRunner.kt` 中两处日志标记 `forgetDeleted(...)` 改名为 `dropMissingConfig(...)`：它只是把系统里已不存在的 netId 从恢复记录（WAL）中剔除，与删网络无关，原名字纯属误导。
- 新增双端约束测试锁死这条规则，避免以后重构又引入删除路径：
  - `disconnecting_never_deletes_saved_networks_or_passwords`（android/core-logic）：扫描 `WifiCurfewRunner.kt`/`WifiServiceOps.kt`/`CurfewShell.kt`，出现 `forget-network`/`forgetNetwork(`/`removeNetwork(`/`deleteNetwork(` 即失败。
  - `disconnecting_never_deletes_wlan_profiles_or_passwords`（tauri-app）：扫描 `monitor/wifi_curfew.rs`，出现 `WlanDeleteProfile`/`DeleteProfile`/`delete_profile`/`remove_profile` 即失败。

**验证**：android/core-logic `cargo test --lib` 29 passed / 0 failed（含两条新测试）；桌面端约束测试在仓库根运行（worktree 深层路径下 link.exe 会因临时文件路径超长报 `LNK1104`，与 AIDL 同一根因）。

### 修复就寝守则状态行在准备阶段永远显示「窗口外，不动作」（2026-12-06，分支 feat/sess-session-6f77--wifi-curfew-multinet-wal）

**为什么**：安卓端的「试运行」probe 单独拼了一份 payload，漏掉 `prepareLead`。Kotlin 侧 `cfg.optInt("prepareLead", 0)` 拿到 0 后 `inPrepareWindow` 直接返回 false，于是准备窗口（默认 22:00–23:00）内阶段判定恒为 `OUTSIDE`——卡片右侧永远显示「窗口外，不动作」，真实阶段与「到点会做什么」全部被藏起来；只有点「立即执行」（它带了 `prepareLead`）才能看出差别。

**缺陷修复**：

- 新增 `buildCurfewPayload()`，试运行与立即执行共用同一份配置构造，彻底消除字段各自漂移；probe 改为 `buildCurfewPayload({ dryRun: true })`，两处 `useCallback` 依赖收敛到 builder。
- 新增回归测试 `curfew_probe_payload_carries_prepare_lead`（`android/core-logic/src/wifi_curfew.rs`）：断言共享 builder 存在且含 `prepareLead`，并禁止再各自 `JSON.stringify({...enabled:...})` 拼 payload——修复前因找不到 builder 直接 panic（红）。

**真机验证（RMX3300 / Android 15）**：

| 阶段 | 系统时间（`cmd alarm set-time` 注入） | 观察结果 |
| --- | --- | --- |
| 准备 | 周日 22:40–22:44（窗口 22:00–23:00） | 手机连断开名单网络 i-wxxy，整段**保持连接未被断开**，符合「准备阶段有连接不打断」 |
| 执行 | 周日 23:06 | 自动断开 i-wxxy 并连上放行网络 kiku-5G，同时把 kiku-5G 写进已保存网络（新增 netId 7） |
| 恢复 | 次日 08:01–08:03（出窗口） | `cmd wifi connect-network i-wxxy open` 可再次连上，证明执行阶段的禁用在出窗口后被解除 |

时间注入用的是 `cmd alarm set-time`（`date` 需要 root，本机 adb shell 无 su），测完已恢复真实时间并把 `auto_time` 置回 1、删掉测试期间自动保存的 kiku-5G。

**验证**：安卓 `cargo test --lib`（android/core-logic）28 passed / 0 failed；`npx tsc --noEmit --incremental` 无输出。

### 安卓构建资产入库：Gradle 生成文件与本机构建脚本（2026-12-06，分支 feat/sess-session-6f77--wifi-curfew-multinet-wal）

**为什么**：`android/src-tauri/gen/android/tauri.settings.gradle` 与 `gen/android/app/tauri.build.gradle.kts` 被 gitignore，而 tauri 以「`gen/android` 目录是否存在」判断工程是否已初始化——目录在、这两个文件不在，新克隆与 worktree 里直接解析失败（`Could not read script 'tauri.settings.gradle' as it does not exist`）。同理 `android/build-apk.ps1` 因硬编码本机 JDK 路径被排除在版本控制外，导致新环境没有构建入口。

**行为调整**：

- `tauri.settings.gradle` 与 `app/tauri.build.gradle.kts` 纳入版本控制；前者的 `projectDir` 由 tauri 生成的绝对路径改为相对路径（基准为本文件所在目录，仓库内插件用 `../../../plugins/<插件>/android`，cargo registry 依赖用 `../../../../target-tmp/cargo-home/...`，registry hash 目录由 registry URL 决定、可移植）。
- `android/build-apk.ps1` 纳入版本控制：JAVA_HOME 从「硬编码本机 JDK」改为「环境变量 → Android Studio 内嵌 jbr → `%LOCALAPPDATA%\Android\jdk` 下最新 JDK」探测；新增 `Restore-TauriAndroidGeneratedFiles`，在 `tauri android build` 结束（**含失败**）后从 git 还原被 tauri 重写的生成文件，保证工作区干净且不会把「依赖截断的子集」带进提交。
- 仓库根 `.gitignore` 与 `gen/android(/app)/.gitignore` 移除上述三处忽略规则，并写明原因防止被 tauri 重新初始化覆盖回去。

**验证**：`tauri android build` 结束后两文件哈希不再变化（还原生效）、Local `pwsh android/build-apk.ps1` 构建成功并输出 `签名校验通过` + 22.83 MB APK、构建后 `git status` 干净；相对路径版 `./gradlew projects` 正确识别全部 8 个 Gradle 工程。

**已知限制**：worktree 深层路径（`.agents/worktrees/feat/sess-session-<id>/`）下 AIDL 编译会失败——`aidl.exe` 对 `-o`/`-d` 参数路径不遵守长路径 API，超出 260 字符即报 `AidlCompile$AidlCompileRunnable ... ProcessException`（本机已启用 `LongPathsEnabled=1` 与 `core.longpaths=true`，仍不生效）。因此 worktree 只承担代码改动与不依赖 AIDL 的验证，**APK 构建统一在仓库根（Local）执行**（路径短，一次成功）；不引入短路径映射后，这条路被明确保留为唯一构建入口。

### WiFi 就寝守则准备/执行阶段职责分层（2026-12-06，分支 feat/sess-session-6f77--wifi-curfew-multinet-wal）

**为什么**：此前「准备窗口」（切换时刻前 N 分钟）与正式执行只是或进同一分支，准备阶段就已经在禁用断开名单、断开当前连接、切换放行网络——等于把「23:00 断网」提前到了准备开始那一刻（默认 22:00），准备名不副实，两阶段没有职责分层。

**行为调整**：引入「阶段→动作权限」模型，两端对称实现（安卓 `WifiCurfewPolicy.kt` 的 `Phase`/`phase`/`destructiveAllowed`/`prepareConnectAllowed`，桌面 `config/wifi_curfew.rs` 的 `CurfewPhase`/`curfew_phase`/`destructive_allowed`/`prepare_connect_allowed`）：

- **准备窗口**只做非破坏预备：已连放行网络→保持；当前有其它连接（含断开名单，用户仍在合法用网）→预检待命，不断开、不禁用；完全未连接→提前补位连上放行网络，让到点切换零成本。安卓返回可识别的 `prepare` 动作，前端试运行显示「准备中，到点才断开」。
- **正式窗口**（到点起，inWindow 优先于 preparing）才执行禁用断开名单→断开当前被禁连接→重连放行网络（分钟重试）。
- 崩溃恢复（收回 `enableNetwork` 连带禁用）不限阶段保留；准备阶段的判定不污染正式窗口，每拍仍以实际状态重新决策。
- 独立审核补捉的隐蔽缺口：准备窗口无连接补位时，`enableSavedNetwork` 固定 `disableOthers=true` 会连带禁用断开名单网络，而切换后恢复此前硬编码 `keepBlocked=true` 会保留它们到次日——准备阶段从未主动禁用名单，没理由保留。已把切换后恢复的 `keepBlocked` 改为按 `destructiveAllowed(phase)` 传递（准备=false 立即收回、正式=true 保持），并补 `prepare_side_connection_does_not_keep_blocked_networks_disabled` 结构断言（修复前红：实际为 keepBlocked = true）；崩溃恢复入口保持 keepBlocked=true 原状以保留既有禁用状态。同模式测试硬化：core-logic 两个源码断言的「读不到文件就静默 return」改为 `expect`，缺文件即红。
- 安卓巡检门控 `active = in_window || preparing` 原本就覆盖准备窗口，无需改门控，仅同步注释语义。

**验证**：先红后绿——Kotlin `WifiCurfewPolicyTest` 新增 2 项阶段权限用例（红：Unresolved reference Phase/phase/destructiveAllowed/prepareConnectAllowed），core-logic 新增结构断言 `prepare_phase_is_structurally_non_destructive`（红：准备窗口缺少「有连接不打断」的早退判定；锁定准备早退必须先于禁用名单、且禁用受 destructiveAllowed 门控），桌面 `config::wifi_curfew` 新增 2 项同语义用例（红：E0425）。转绿：Windows lib 752 passed/0 failed/7 ignored（含新增 2）、core-logic 26/26、Kotlin 6/6、安卓前端 68/68 与 tsc exit 0、`cargo check --target aarch64-linux-android --all-targets` exit 0。准备窗口因切换时刻固定 23:00、白天无法真机落入，其行为由纯函数与结构断言覆盖；正式窗口链路走真机复验。

### 安卓 WiFi 守则新增「立即执行」调试按钮（2026-12-06，分支 feat/sess-session-6f77--wifi-curfew-multinet-wal）

**为什么**：真机验证断开→重连放行网络需要跳过就寝时段判定，此前只有不产生副作用的「试运行」，没有真实执行的界面入口。

**前端交互**：`android/frontend/src/network/NetworkPanel.tsx` 在守则卡片底部新增「立即执行」按钮，复用既有 `ipc.testWifiCurfew(payload, true)`（force=true 跳过时段），执行后回填试运行状态并显示动作结果；执行中禁止重复点击。文案沿用已存在的 i18n key，无新增翻译。

**验证**：安卓前端 `npx tsc --noEmit --incremental` exit 0、`npm test` 6 文件 68/68 通过；`pwsh android/build-apk.ps1` 构建签名 APK 成功（22.83 MB）。

**真机验证（RMX3300 / Android 15 / root 通道，2026-12-06）**：

- 起点：手动连到断开名单中的 `i-wxxy`（netId 6），点击「立即执行」后 `cmd wifi status` 显示自动切到放行网络的 `Realme GT 8 Pro`（netId 5，已连接、拿到 IP）；UI 回报 `{"action":"connect","channel":"root","currentSsid":"i-wxxy","target":"Realme GT 8 Pro","tried":["disableNetwork(6)=>ok","disconnect => ok"]}`（logcat `testCurfew 结果` 原样确认，完整 `tried` 即此两条；`currentSsid` 是断连前捕获的切换前快照），放行 chip 同步高亮。
- 再次切回 `i-wxxy` 并点「立即执行」，自动切到第二个放行网络 `kiku-5G`，证明放行名单按 cursor 轮转、非固定第一个。
- 上轮审核修复（多配置恢复）的真机证据：`dumpsys wifi` 显示第一次切换时 `i-wxxy` 被 `NETWORK_SELECTION_DISABLED_BY_WIFI_MANAGER` 永久禁用（断开名单生效），随后 `CMCC-2Psu_5G` / `CMCC-kiku_5G` / `DESKTOP-UQP0PUB 0967` / `H3CIE` / `REDMI K80 Ultra` / `Realme GT 8 Pro` / `kiku-5G` 逐条回到 `NETWORK_SELECTION_ENABLED`。说明：此次 `tried` 未出现 `switchRecover` 条目，是因为 `KEY_SWITCH_DISABLED`（disableOthers 的 WAL）此刻为空、`enableNetwork(id, true)` 未产生新的连带禁用，无需收回（WAL 幂等的预期行为）；「连带禁用已被及时收回」由上述系统配置逐条 ENABLED 的状态直接证实。全程 WiFi 开关保持开启，没有回落关整片 WiFi。测试结束时设备停在放行网络 `kiku-5G`，状态正常。

### 双端 WiFi 就寝管控：分钟重连、自动连接禁用与崩溃恢复（2026-12-05，分支 fix/wifi-curfew-reconnect-restore）

**为什么**：桌面端此前只枚举已保存 profile，不刷新附近网络；放行候选一旦连接失败就被记为本窗口永久失败，整夜不再尝试。快照又在 profile 改成手动之后才落盘，崩溃会留下无恢复依据的手动配置。安卓端此前先尝试放行网络，全部失败后可关闭整片 WiFi；切换失败目标永久抑制重试，且 `enableNetwork(netId, true)` 对其他已存网络的持久禁用没有及时收回。冷启动白天会跳过 Kotlin 恢复，出窗恢复失败后下一拍也会早退。

**缺陷修复**：

- Windows 在窗口内以 30 秒巡检拍为底座、每分钟执行一次真实 `WlanScan + WlanGetAvailableNetworkList`，只连接“当前可见 ∩ 已保存 ∩ 放行名单”的候选；失败目标只冷却 60 秒，下一分钟重新进入候选。扫描受位置权限拒绝时明确通知并持续重试，同时用不受扫描位置管控的 `WlanConnect(profile)` 按分钟尝试已保存放行网络；当前连接的是中立网络也不会绕过放行目标。
- 断开名单中的已保存 profile 逐条取消自动连接：先同步持久化原连接模式，再改手动；保存失败绝不改系统。已有恢复快照也会幂等校正被用户或崩溃遗留的自动模式。出窗、关闭功能及重启后的首轮巡检都按快照恢复，每成功一条立即收缩磁盘记录，失败项持续保留重试。
- 安卓只断开命中名单的当前连接，不再回落关闭整片 WiFi；放行候选按 60 秒节奏轮转重试，墙钟回拨不抑制重试。所有系统网络修改前先同步写恢复日志，连接确认后立即用 `disableOthers=false` 收回连带禁用，断开名单在窗口内保持禁用、出窗统一恢复。
- 安卓冷启动首拍强制对账持久化网络状态；出窗 `restore-failed`、JNI/任务失败或异常返回都会保留跨拍重试标记，弱信号结果不再覆盖恢复失败。系统已删除的陈旧 netId 只有在成功读取 `list-networks` 后才从日志清除，避免无效 ID 让恢复永久失败；列表读取失败时绝不误清 WAL。Shizuku binder 异常后继续回落 root。
- 前端新增 `restore-failed` 的可识别状态与英文提示，不再把恢复失败显示成未知动作。
- 审核追加修复：同 SSID 多 netId 逐个尝试时，只有 `awaitSsid(target)` 确认连接后才从 WAL 移除目标，防止后续 `enableNetwork(true)` 把前一个已移出日志的配置永久禁用。损坏的非整数/负 netId 只清除无效日志项，不再让出窗恢复永久自锁；有效数字 ID 仍必须等系统列表读取成功才能按已删除处理。

**验证**：新增测试先红后绿——Windows 缺少可见候选/分钟重试/WAL 函数时 `E0425`，安卓 `staleNetIds` / `invalidNetIds` 红测为 `Unresolved reference`；多 netId 的 `switch_target_leaves_wal_only_after_connection_confirmation` 修复前按源码顺序断言失败、移动 WAL 收缩到连接确认后通过。最终桌面 `cargo test`：lib 750 passed / 0 failed / 7 ignored，10 项依赖边界与其余集成断言通过；WiFi 专项 10 passed / 2 ignored。安卓 core host 25/25、Kotlin `WifiCurfewPolicyTest` 4/4、插件完整 `testDebugUnitTest` BUILD SUCCESSFUL；`cargo check --target aarch64-linux-android --all-targets` exit 0。双端 tsc 通过，安卓前端 68/68。本机真实 `WlanScan` 与 `WlanGetAvailableNetworkList` 均返回 5（位置权限拒绝），验证了可观察的失败原因，但没有伪称扫描成功；安卓系统 API 的断开→重连、放行轮转与连带禁用收回已在 RMX3300/Android 15 真机验收通过（见上文「安卓 WiFi 守则新增『立即执行』调试按钮」条目的真机验证记录）。

### 依赖边界集成测试补 CRLF 行尾归一化：与 DTO 生成器同源缺陷（2026-12-05，分支 feat/sess-session-87ec7b99-2178-47ce-a379-329726a1--p0-architecture-baseline）

**为什么**：三个真机测试修复后 CI 的 `desktop-rust` 走到后续 `core_dependency_boundary` 步骤，暴露 3/10 用例失败（`desktop_shell_modules_are_feature_gated_in_lib_rs`、`platform_core_autostart_stays_outside_the_gui_feature`、`android_shared_surface_uses_feature_only_gating`），本机全过。根因与之前的 `config-dto.mjs` 同源：Windows runner 按 `core.autocrlf=true` 把源码 checkout 成 CRLF，测试用 `include_str!` 读入后拿含 `\n` 的多行字面量断言匹配，遇到 `\r\n` 失配。

**缺陷修复**：`tauri-app/src-tauri/tests/core_dependency_boundary.rs` 新增 `lf(src)`（只把真实 `\r\n` 归一化为 `\n`），`manifest()` 与 4 处多行断言的 `include_str!`（lib.rs、platform/mod.rs、quality.rs、logger.rs）改走 `lf()`；断言原文与严格性不变。其余 5 处 `include_str!` 都是单行断言或按 `.lines()` 处理（`str::lines()` 自动剥 `\r`），无需改动。

**验证**：CRLF 模拟（把 4 个源文件转 CRLF）与 LF 恢复后各跑 `cargo test --test core_dependency_boundary`，均 10 passed / 0 failed / 0 ignored；修复前 CI 3 failed 的三处断言在 CRLF 下变绿。

### 桌面真机测试补齐环境守卫：CI runner 不再因缺少真实网卡/GBK 页假红（2026-12-05，分支 feat/sess-session-87ec7b99-2178-47ce-a379-329726a1--p0-architecture-baseline）

**为什么**：`quality` 新 run 47499614737 中 `desktop-rust` 的 `cargo test --lib` 743 passed / 3 failed / 6 ignored，三个失败都是本机通过、CI runner 假红的环境依赖测试，与 CRLF 修复无关：`真机当前出口双目标绑源探测` 在 `quality.rs:904` 的 `find(...).unwrap()` 上 panic（runner 无真实出口网卡）；`gbk_bytes_decode_to_expected_keyword` 在 `console_output.rs:92` 把 GBK 字节按英文 OEM 页解成乱码而非中文；`read_interface_metrics_smoke` 在 `metric.rs:82` 对虚拟网卡的空跃点表断言失败。

**缺陷修复**：按 `e3e8494b`「只读真机测试进默认套件、环境不满足则显式跳过而非失败」的既有决策补齐缺失的守卫，产品代码零改动：

- `network/quality.rs`：`current_outbound_v4()` / `get_adapters_cached()` / 出口网卡查找改 `let-else` 守卫，无真实出口即打印原因并返回；有出口时 `assert!(ok, "当前出口双目标绑源 HTTPS 均失败")` 原样保留。
- `platform/console_output.rs`：按 `GetOEMCP()` 判断，仅 GBK 族页（936/54936）断言还原为「配置文件」，其他 OEM 页只验证解码非空；GBK 还原能力由既有 `charset_gbk_forces_code_page_936`（硬编码 936、与系统页无关）无条件覆盖。
- `platform/metric.rs`：选择器由 `adapters.first()` 改为 `find(|a| !a.ip.is_empty())`（与 `ip_conflict.rs:77` 同口径，避免选到 Down/无 IP 网卡在本机也空转）；虚拟/未配置网卡的跃点表为空时打印原因并返回，非空时 `assert!(family ∈ {AF_INET, AF_INET6})` 原样保留。

**独立审查后修正**：`console_output.rs` 非 GBK 分支原 `assert!(!decoded.is_empty())` 对非空输入恒真，改为 `assert_ne!(decoded, "配置文件")`，可证伪「函数忽略系统 OEM 页硬编码 936」的回归。`metric.rs` 的 `rows.is_empty()` 守卫不收回为严格断言——`metric.rs:24` 已文档化「GUID 无匹配行时返回空表」是合法返回，虚拟网卡空表不是产品缺陷；本机仍由筛 IP 后的非空分支严格执行 family 断言。

**验证**：本机 `cargo test --lib -- --exact` 三测试 3 passed / 0 failed / 749 filtered out；全量 `cargo test --lib` 746 passed / 0 failed / 6 ignored，与历史基线一致。CI 上的三个 panic 点均被对应守卫覆盖。

### CI 首次云端运行修复：CRLF 行尾归一化与纯文档提交跳过（2026-12-05，分支 feat/sess-session-87ec7b99-2178-47ce-a379-329726a1--p0-architecture-baseline）

**为什么**：推送到 GitHub 后 `quality` workflow 首次真实触发，`contract-and-frontend` job 的 Config DTO 自测失败——Windows runner 按 `core.autocrlf=true` 把源码与生成物 checkout 成 CRLF，而 `scripts/config-dto.mjs` 的 `docFor` 正则 `(.*)$` 遇到尾部 `\r` 失配，把 doc comment 读成空；`--check` 逐字节比较更把纯行尾差异误判为字段漂移，5 份 DTO 全部假红。本地 `core.autocrlf=input` 一直掩盖了这个缺陷。触发本次 run 的 `3ec37b38` 还是 CodeWiki 自动编译产物的纯文档提交，本来就不该跑全套测试。

**缺陷修复**：

- 新增 2 条红测试先复现 CI 失败：`CRLF 行尾下 doc comment 与 LF 解析一致` 与 `CRLF 行尾的生成物不得被 --check 误判为字段漂移`，修复前 11 条中 2 条红、修复后 11/11 绿；字段真漂移仍能让 `--check` exit 1，门禁未被放宽。
- `config-dto.mjs` 在 `parseStruct`、`docFor` 与 `--check` 比较入口用 `toLf` 归一化行尾，生成物仍固定输出 LF，不归一化写入字节。CI 日志里的两个断言（`'' !== '用户名文档'`、`'' !== '验证总开关'`）对应的实际值已恢复。
- `.github/workflows/quality.yml` 的 `push` 与 `pull_request` 均加 `paths-ignore`：`.codewiki/**`、`CodeWiki.md`、`changelogs/**` 与根级纯文档（AGENTS/README/LICENSE/THIRD-PARTY/dsh-git-worktree-issues），`workflow_dispatch` 仍可手动全量跑。脚本、workflow 自身、源码或 lock 文件变化都不在忽略列表，照常触发。

**验证**：在仓库浅路径副本上把 672 个文本文件批量转成 CRLF 模拟 Windows runner checkout，四条门禁全部 exit 0（契约测试、DTO 测试 11/11、`--check` DTO、契约快照）；字段漂移红测 exit 1。PyYAML 解析 workflow 得 3 个 job 与两组 paths-ignore（各 8 条）。

### Rust 编译限制在 P 核：jobs 全局固定 8 并新增 affinity 包装脚本（2026-12-05，分支 feat/sess-session-6c8b875c-d965-486a-a277-30882583--cargo-pcore-jobs）
**为什么**：桌面 crate 的 `.cargo/config.toml` 原为 `jobs = -1`，即按逻辑处理器数启动 rustc。本机 i7-12800HX 是 8 P 核（16 线程）+ 8 E 核（8 线程）共 24 逻辑线程，cargo 默认起 24 个任务，其中 8 个落到 E 核；混合架构下 E 核成为整批编译的短板，线程数超过 P 核容量带来的调度与缓存压力反而拖慢编译。用户要求编译全部跑在 P 核，且不要因进程过多溢出到 E 核；随后明确要求把并行数进一步降至 8（等于 8 个 P 核物理核，每核 1 个任务），并设置为用户级全局生效，使本机所有 Rust 项目默认都受该上限约束。

**改了什么**：

- 新增用户级 `~/.cargo/config.toml` 的 `[build] jobs = 8`：本机所有 cargo 调用（任意目录、任意 Rust 项目）默认并行度不超过 8，这是「全局生效」的落点；该配置不在仓库内，随本机而不是随代码提交。
- `tauri-app/src-tauri/.cargo/config.toml`：`jobs = -1` → `jobs = 8`，与用户级保持一致（项目级配置优先于用户级），注释注明本机专用；原有 target-dir 沙箱说明保持不变。
- 新增 `scripts/cargo-pcore.ps1`：用 `GetLogicalProcessorInformationEx` 枚举物理核，按 `LTP_PC_SMT` 标志识别 P 核并得出亲和掩码（本机 0xFFFF，即逻辑处理器 0–15）；先把当前进程 affinity 设为该掩码再调用 cargo，rustc 子进程继承掩码，严格只使用 P 核；同时把 `CARGO_BUILD_JOBS` 设为 `min(P 核线程数, 8)`，使通过脚本启动的 cargo 不会起超过 8 个任务。同构 CPU 不修改 affinity，仅按逻辑处理器数设置 jobs；多 processor group 机器跳过 affinity 设置，仅限制 jobs，避免跨 group 掩码误用。显式关闭 `$PSNativeCommandUseErrorActionPreference` 保证退出码透传，拒绝 32 位 PowerShell（affinity 结构按 x64 解析），cargo 参数原样转发。用法：`pwsh scripts/cargo-pcore.ps1 check --all-targets`（在目标 crate 目录下执行）。
- 未改安卓端仓库内编译配置：用户级全局 `jobs=8` 对本机所有 crate（含安卓 `android/src-tauri`）的 cargo 调用同样生效；`android/build-apk.ps1` 可改用包装脚本获得 P 核 affinity。不属于需双端同步的前端 UI / IPC / 配置字段类通用改进。
- 范围边界：affinity 仍需显式调用包装脚本才生效——Cargo 配置只能控制 jobs 数，没有 affinity 配置项；已运行的终端 / IDE 会读取用户级配置（jobs），但不会自动获得脚本的 affinity。

**验证**：

- `cargo -Z unstable-options config get build.jobs` 在仓库根（无项目配置）与 `tauri-app/src-tauri` 下均输出 `build.jobs = 8`（需 nightly 通道覆盖变量读取）：前者证明用户级配置全局生效，后者证明项目级一致。
- 包装脚本在 `tauri-app/src-tauri` 下输出「P核 16 线程 / 全部 24 线程，affinity=0xFFFF，jobs=8」；`pwsh scripts/cargo-pcore.ps1 check --lib` exit 0，输出 `Finished dev profile ...`；`cargo --version` 参数转发正确（exit 0）。
- 20 crate 临时 workspace 实测：exit 0，采样到的 rustc affinity 全部为 `0xFFFF`（P 核），无 E 核任务；编译仅 0.50s，采样到的最大并发为 4，并行上限由全局 `build.jobs = 8` 与脚本 `jobs=8` 直接确认；独立审核先指出多 processor group 的掩码合并边界（本机不受影响），修复后重测以上数据。
### 持续验证：GitHub Actions 补齐无头 core 与安卓交叉编译门禁（2026-12-05，分支 feat/sess-session-87ec7b99-2178-47ce-a379-329726a1--p0-architecture-baseline）

**为什么**：现有 `quality.yml` 只覆盖契约、DTO、双端前端与桌面 `cargo test`。P1/P2 新增的无 Tauri core 边界、安卓 feature 门控与项目内缓存收口没有 CI 门禁，回归只能靠人工发现；本机还真实踩过 MSVC 环境缺失、NDK `llvm-ar` 后缀错误与 worktree 长路径触发 260 字符上限。

**架构改进**：

- 新增 `desktop-rust` 的 `cargo build --no-default-features --bin campus-login-core` 与 `cargo test --test core_dependency_boundary` 两步，分别验证 core 真能脱离 Tauri 构建、静态断言与 `cargo tree` 命令断言不被绕过；`core_dependency_boundary.rs` 另加 thin main 守卫，拦住把 `#[cfg(test)]` 或 `mod app;` 写回 `main.rs` 造成 bin harness 重复跑整套用例的回归（本条由独立审核指出）。
- 新增 `android-rust-cross` job：固定 NDK 27.0.12077973，按本机已验证的 Windows 布局设置 `AR=llvm-ar.exe`、clang/c++ 为 `.cmd` 包装；API 级别从默认 24 改为 29，与 `android/src-tauri/tauri.conf.json` 的 `minSdkVersion: 29` 对齐，避免 CI 假红（本条由独立审核指出）。`cargo check --target aarch64-linux-android --all-targets` 成为 P1/P2 安卓 feature 门控的回归门禁。
- 所有 Rust job 先 dot-source `scripts/project-build-cache.ps1` 并调用 `Use-ProjectBuildCache` / `Use-ProjectMSVC`，与发布、APK 入口同源；`actions/cache` 缓存 `target-tmp` 下的 Cargo 产物与 registry，npm 缓存也落项目内，不在 runner 的 C 盘临时目录堆积。
- 新增 `concurrency` 取消同一 ref 的旧运行，避免多次 push 互相占用额度。

**验证**：PyYAML 解析 workflow 得 3 个 job（13/6/8 步），16 个 `run` 块全部通过 PowerShell 语法解析；契约与 DTO 4 条门禁本地 exit 0（DTO 9/9）。无头 core 构建与安卓 aarch64 交叉编译在本仓库浅路径副本上实测 exit 0（分别是 39.45s、32.03s，后者用 API 29）；`core_dependency_boundary` 含新增 thin main 守卫共 10 passed / 0 failed。隔离 worktree 143 字符路径仍触发 260 上限的 `LNK1104`，GitHub checkout 路径远短于该阈值，不构成 CI 风险。GitHub Actions 实际云端触发未验证（未推送远端）。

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
