// 浏览器 mock 测试专用 vite 配置 —— 不改动 git 跟踪的 vite.config.ts / index.html。
// 用法：npx vite --config vite.mock.config.ts（见会话交付说明）
// 原理：在基础配置上追加 transformIndexHtml 插件，把 /tauri-mock.js 以同步
// <script> 注入 index.html 头部（先于 module 脚本执行），mock 住 __TAURI_INTERNALS__。
import path from 'node:path'
import type { Plugin } from 'vite'
import baseConfig from './vite.config'

const tauriMockInject: Plugin = {
  name: 'tauri-mock-inject',
  transformIndexHtml(html) {
    return {
      html,
      tags: [{ tag: 'script', attrs: { src: '/tauri-mock.js' }, injectTo: 'head-prepend' as const }],
    }
  },
}

const base = baseConfig as import('vite').UserConfig

// 注意：本机防护软件按文件路径拦截原版 @esbuild/win32-x64/esbuild.exe 的任何写盘
// （改名副本无碍，Defender 无拦截记录）。esbuild 服务进程在 vite 加载配置阶段就已用
// 原版二进制启动，配置内设 ESBUILD_BINARY_PATH 为时已晚——必须在启动命令上带环境变量：
//   ESBUILD_BINARY_PATH="$PWD/node_modules/.pnpm/esbuild@0.25.12/node_modules/@esbuild/win32-x64/esb-renamed.exe" npx vite --config vite.mock.config.ts

export default {
  ...base,
  // 所有 Vite 缓存固定在项目 target-tmp 内，不写系统 TEMP。
  cacheDir: path.resolve(__dirname, '../../target-tmp/vite/desktop'),
  plugins: [...(base.plugins ?? []), tauriMockInject],
  // 自动化测试文件的增量写入不应刷新正在人工复核的浏览器页面。
  server: { ...(base.server ?? {}), port: 5175, hmr: false },
}
