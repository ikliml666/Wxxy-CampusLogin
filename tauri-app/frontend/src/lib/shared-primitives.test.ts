// @vitest-environment jsdom
// 共享原语测试转发入口：共享用例在仓库根 shared/frontend/lib 与 shared/frontend/hooks，
// Vitest root 在端内，直接 include root 外的 .test.ts 会按 /@fs/ 虚拟路径加载失败；
// 用端内入口 import 共享测试，使同一份用例在两端真实执行环境各跑一遍。
// hooks 用例需要 DOM（document/window/body class），两端统一用 jsdom：
// 安卓端 vitest 默认 node 环境，必须在此显式声明，不能靠平台偶然差异。
import '../../../../shared/frontend/lib/utils.test'
import '../../../../shared/frontend/lib/commandResult.test'
import '../../../../shared/frontend/lib/checkWindow.test'
import '../../../../shared/frontend/hooks/useAsyncLock.test'
import '../../../../shared/frontend/hooks/usePageIdle.test'
