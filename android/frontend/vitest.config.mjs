import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.config'

// 继承真实 vite 配置（含 @ 别名与 react 插件），测试侧只补 Vitest 自己的选项。
// 真实 App 渲染回归（mobileTabs.test.tsx）用 jsdom 环境；identity 编排测试只 mock
// 系统 biometric/IPC 边界，两者都靠这里的统一配置加载。
export default mergeConfig(
  viteConfig,
  defineConfig({
    test: {
      globals: true,
      include: ['src/**/*.test.{ts,tsx}'],
    },
  }),
)
