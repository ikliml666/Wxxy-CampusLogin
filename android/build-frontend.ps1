# 安卓前端构建入口（受版本控制）——供打包脚本调用，也可单独执行。
# 用法: pwsh android/build-frontend.ps1
# 流程: 每次 npm ci（确保锁文件依赖新鲜）→ npm run build
# 关键: 统一走 npm run build（脚本内先 tsc --noEmit 再 vite build），禁止绕过类型检查直调 vite。
# 纯前端构建，不依赖 JDK/Android SDK；仅打包阶段才需要那些环境。

$ErrorActionPreference = "Stop"

# 子进程（vite/tsc）输出 UTF-8；chcp 936 终端下按 GBK 解码会把 ✓ 显示成 ?
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8

$root = $PSScriptRoot
$frontendDir = Join-Path $root "frontend"
. (Join-Path $root "..\scripts\project-build-cache.ps1")
Use-ProjectBuildCache -Target android

# 每次入口执行都 npm ci：只用 node_modules 是否存在判断会留下旧锁依赖（约 20s，可接受）
Write-Host "==> 安装前端依赖 (npm ci)" -ForegroundColor Cyan
Push-Location $frontendDir
try { npm ci; $code = $LASTEXITCODE } finally { Pop-Location }
if ($code -ne 0) { throw "npm ci 失败（exit $code）" }

Write-Host "==> 构建前端 (npm run build)" -ForegroundColor Cyan
Push-Location $frontendDir
try { npm run build; $code = $LASTEXITCODE } finally { Pop-Location }
if ($code -ne 0) { throw "npm run build 失败（exit $code）" }
