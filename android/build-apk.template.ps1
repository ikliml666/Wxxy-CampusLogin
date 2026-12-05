# 安卓端一键打包 —— 与 make-release.ps1（Windows 发布资产）完全分开，互不调用。
# 用法: pwsh android/build-apk.ps1 [-SkipFrontend]
# 流程: 校验 JAVA_HOME → 前端构建调用 build-frontend.ps1（npm ci + npm run build）→ 删旧 APK
#       → tauri android build --target aarch64 --apk → 确认产物已签名
# 产物: src-tauri/gen/android/app/build/outputs/apk/universal/release/Wxxy-CampusLogin_<版本>.apk
param([switch]$SkipFrontend)

$ErrorActionPreference = "Stop"

# 子进程（vite/gradle）输出 UTF-8；chcp 936 终端下按 GBK 解码会把 ✓ 显示成 ?
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8

$root = $PSScriptRoot
$frontendDir = Join-Path $root "frontend"
$outDir = Join-Path $root "src-tauri\gen\android\app\build\outputs\apk\universal\release"
. (Join-Path $root "..\scripts\project-build-cache.ps1")
Use-ProjectBuildCache -Target android
Use-ProjectMSVC

# JAVA_HOME：必须由使用者配置（需要 JDK 17），不内置任何个人机器路径
if (-not $env:JAVA_HOME) {
    throw "请先设置 JAVA_HOME 环境变量（指向 JDK 17）后再运行本打包脚本"
}
if (-not (Test-Path (Join-Path $env:JAVA_HOME "bin\java.exe"))) {
    throw "JAVA_HOME 无效：$env:JAVA_HOME（需要 JDK 17，请检查环境变量配置）"
}
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"

if (-not $SkipFrontend) {
    # 前端构建统一交给受控入口 build-frontend.ps1（每次 npm ci，再 npm run build 先 tsc 后 vite）
    Write-Host "==> 构建前端 (pwsh build-frontend.ps1)" -ForegroundColor Cyan
    & (Join-Path $PSScriptRoot "build-frontend.ps1")
    if ($LASTEXITCODE -ne 0) { throw "build-frontend.ps1 失败（exit $LASTEXITCODE）" }
}

Write-Host "==> 交叉编译 Rust + 打 APK（约 10 分钟）" -ForegroundColor Cyan
# 先删旧包：改过 Rust 代码时 gradle 可能判 up-to-date，保留旧 APK 会让人以为打包成功
if (Test-Path -LiteralPath $outDir) {
    Remove-Item "$outDir\*.apk" -Force -ErrorAction SilentlyContinue
}
Push-Location $root
try {
    node "..\tauri-app\node_modules\@tauri-apps\cli\tauri.js" android build --target aarch64 --apk
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($code -ne 0) { throw "tauri android build 失败（exit $code）" }

$apk = Get-ChildItem "$outDir\*.apk" -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $apk) { throw "未找到 APK：$outDir" }

# gradle 的 release buildType 已配置 signingConfig（~/.android/debug.keystore），产物一般已签名+对齐；
# 只有确实未签名（换了没有 signingConfig 的工程，或手上有 unsigned 包）时才补 zipalign + apksigner。
$apksigner = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Android\Sdk\build-tools") -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending |
    ForEach-Object { Join-Path $_.FullName "apksigner.bat" } |
    Where-Object { Test-Path -LiteralPath $_ } |
    Select-Object -First 1
$isSigned = $false
if ($apksigner) {
    & $apksigner verify --print-certs $apk.FullName 2>&1 | Out-Null
    $isSigned = ($LASTEXITCODE -eq 0)
}
if ($isSigned) {
    Write-Host "    签名校验通过（gradle release signingConfig）" -ForegroundColor Gray
} else {
    Write-Host "==> 产物未签名，执行 zipalign + apksigner" -ForegroundColor Yellow
    if (-not $apksigner) { throw "未找到 apksigner（需要 Android SDK build-tools）" }
    $keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
    if (-not (Test-Path -LiteralPath $keystore)) { throw "未找到签名 keystore：$keystore" }
    $buildTools = Split-Path $apksigner -Parent
    $aligned = [System.IO.Path]::ChangeExtension($apk.FullName, ".aligned.apk")
    & (Join-Path $buildTools "zipalign.exe") -f -p 4 $apk.FullName $aligned
    if ($LASTEXITCODE -ne 0) { throw "zipalign 失败" }
    & $apksigner sign --ks $keystore --ks-pass pass:android $aligned
    if ($LASTEXITCODE -ne 0) { throw "apksigner 签名失败" }
    Move-Item -LiteralPath $aligned -Destination $apk.FullName -Force
}

Write-Host ""
Write-Host ("APK: {0} ({1} MB)" -f $apk.FullName, [math]::Round($apk.Length / 1MB, 2)) -ForegroundColor Green
