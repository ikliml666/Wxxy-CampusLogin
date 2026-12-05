import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import path from 'path';

export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test-setup.ts'],
  },
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
      '@shared': path.resolve(__dirname, '../../shared/frontend'),
      // 与 vite.config 一致：共享 utils 的裸导入指向本端依赖
      clsx: path.resolve(__dirname, 'node_modules/clsx'),
      'tailwind-merge': path.resolve(__dirname, 'node_modules/tailwind-merge'),
      zustand: path.resolve(__dirname, 'node_modules/zustand'),
      i18next: path.resolve(__dirname, 'node_modules/i18next'),
    },
  },
});
