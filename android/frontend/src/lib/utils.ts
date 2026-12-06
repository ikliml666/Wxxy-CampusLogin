// 共享原语单点：实现位于仓库根 shared/frontend/lib/utils.ts（双端同构），
// 端内保留同名模块只为兼容既有 `@/lib/utils` 调用点（约 50 处）。
export * from '@shared/lib/utils'
