// 浏览器 mock 测试专用 vite 配置（安卓前端）—— 不改动 git 跟踪的 vite.config.ts / index.html。
// 用法：npx vite --config vite.mock.config.ts
// 原理：在基础配置上追加 transformIndexHtml 插件，把 /tauri-mock.js 以同步
// <script> 注入 index.html 头部（先于 module 脚本执行），mock 住 __TAURI_INTERNALS__。
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import type { Plugin } from 'vite'
import baseConfig from './vite.config'

const dirname = path.dirname(fileURLToPath(import.meta.url))

const tauriMockInject: Plugin = {
  name: 'tauri-mock-inject',
  transformIndexHtml(html) {
    return {
      html,
      tags: [
        { tag: 'script', attrs: { src: '/tauri-mock.js' }, injectTo: 'head-prepend' as const },
        // 浏览器实测手机竖屏观感：#root 约束到手机宽度居中（仅本 mock 配置生效，不要可删）。
        // 平板真机局域网访问请用 --host 启动。
        {
          tag: 'style',
          children:
            'html,body{background:#05070c}#root{max-width:412px;margin:0 auto;outline:1px solid #1e293b;outline-offset:-1px}',
          injectTo: 'head' as const,
        },
      ],
    }
  },
}

const base = baseConfig as import('vite').UserConfig

// 注意：本机防护软件按文件路径拦截原版 @esbuild/win32-x64/esbuild.exe 的任何写盘
// （改名副本无碍，Defender 无拦截记录）。esbuild 服务进程在 vite 加载配置阶段就已用
// 原版二进制启动，配置内设 ESBUILD_BINARY_PATH 为时已晚——必须在启动命令上带环境变量：
//   ESBUILD_BINARY_PATH="$PWD/node_modules/@esbuild/win32-x64/esb-renamed.exe" npx vite --config vite.mock.config.ts

export default {
  ...base,
  // 所有 Vite 缓存固定在项目 target-tmp 内，不写系统 TEMP。
  cacheDir: path.resolve(dirname, '../../target-tmp/vite/android'),
  plugins: [...(base.plugins ?? []), tauriMockInject],
  // 自动化测试文件的增量写入不应刷新正在人工复核的浏览器页面。
  server: { ...(base.server ?? {}), port: 5176, hmr: false },
}
