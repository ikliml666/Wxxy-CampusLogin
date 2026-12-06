import path from 'path'
import { defineConfig, searchForWorkspaceRoot } from 'vite'
import react from '@vitejs/plugin-react'

const host = process.env.TAURI_DEV_HOST
// 共享原语单点目录（仓库根 shared/frontend）：两端同构实现只在这里维护
const sharedDir = path.resolve(__dirname, '../../shared/frontend')

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: [
      { find: '@', replacement: path.resolve(__dirname, './src') },
      { find: '@shared', replacement: sharedDir },
      // 共享文件在仓库根，裸导入显式指向本端依赖；Zustand/i18next
      // 必须命中 ESM 文件，目录映射会退到无 create 命名导出的 CJS。
      { find: 'clsx', replacement: path.resolve(__dirname, 'node_modules/clsx') },
      { find: 'tailwind-merge', replacement: path.resolve(__dirname, 'node_modules/tailwind-merge') },
      { find: /^zustand$/, replacement: path.resolve(__dirname, 'node_modules/zustand/esm/index.mjs') },
      { find: /^i18next$/, replacement: path.resolve(__dirname, 'node_modules/i18next/dist/esm/i18next.js') },
    ],
  },
  base: './',
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    // 显式放行仓库根共享目录：两端 lockfile 在各自 frontend 下，
    // Vite 默认 workspace root 会停在 frontend，dev 读共享目录否则 403
    fs: {
      allow: [searchForWorkspaceRoot(process.cwd()), sharedDir],
    },
    hmr: host ? {
      protocol: 'ws',
      host,
      port: 5174,
    } : undefined,
    watch: {
      ignored: [
        '**/src-tauri/**',
        // IDE/工具原子保存会生成 .*.tmpdir 临时目录，Windows 上 fs.watch 盯到它即 EBUSY 闪退
        '**/.*.tmpdir/**',
        '**/.*.tmpdir',
      ],
    },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    sourcemap: false,
    minify: 'esbuild',
    cssMinify: true,
    cssCodeSplit: true,
    reportCompressedSize: false,
    target: 'es2021',
    modulePreload: {
      polyfill: false,
    },
    rollupOptions: {
      maxParallelFileOps: 8,
      output: {
        manualChunks(id) {
          if (id.includes('node_modules/react/') || id.includes('node_modules/react-dom/')) return 'vendor-react'
          if (id.includes('node_modules/framer-motion/')) return 'vendor-motion'
          if (id.includes('node_modules/gsap/')) return 'vendor-gsap'
          if (id.includes('node_modules/@radix-ui/')) return 'vendor-radix'
          // 主包曾因此超 500kB 警告线：这些 vendor 此前全部内联进 index（实测 @tauri-apps
          // 107kB + i18next 系 102kB + tailwind-merge 70kB + lucide 40kB）。按依赖分桶
          // 让应用代码独占 index——Tauri 本地加载总量不变，缓存粒度更稳
          if (id.includes('node_modules/@tauri-apps/')) return 'vendor-tauri'
          if (id.includes('node_modules/i18next/') || id.includes('node_modules/react-i18next/') || id.includes('node_modules/i18next-browser-languagedetector/')) return 'vendor-i18n'
          if (id.includes('node_modules/lucide-react/') || id.includes('node_modules/tailwind-merge/') || id.includes('node_modules/zustand/') || id.includes('node_modules/use-sync-external-store/')) return 'vendor-misc'
        },
      },
    },
  },
})
