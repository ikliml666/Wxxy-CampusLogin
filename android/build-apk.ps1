# 安卓端一键打包 —— 与 make-release.ps1（Windows 发布资产）完全分开，互不调用。
# 用法: pwsh android/build-apk.ps1 [-SkipFrontend]
# 流程: 校验 JAVA_HOME → (缺 node_modules 才 npm install) → npx vite build → 删旧 APK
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

# 编译缓存统一入口：Cargo/Gradle/npm/临时目录全部落仓库 target-tmp；与受控模板同源。
. (Join-Path $root "..\scripts\project-build-cache.ps1")
Use-ProjectBuildCache -Target android
Use-ProjectMSVC

<#
.SYNOPSIS
  把 tauri build 重写过的 Android 侧生成文件还原成版本控制里的形态。
.DESCRIPTION
  tauri 以绝对路径重写 gen/android/tauri.settings.gradle，并把 app/tauri.build.gradle.kts
  截成当次已解析的插件子集——两者都随仓库提交（用相对路径）。不还原会让 git 工作区
  长期脏、并可能把不完整清单带进下次提交。仅还原「已跟踪」的这两个文件。
#>
function Restore-TauriAndroidGeneratedFiles {
    $tracked = @(
        "android/src-tauri/gen/android/tauri.settings.gradle",
        "android/src-tauri/gen/android/app/tauri.build.gradle.kts"
    )
    # git 路径相对仓库根解析：$root 是 android/ 子目录，先回到仓库根再查，
    # 否则 ls-files 查的是 android/android/... 而永远匹配不到，还原被静默跳过。
    Push-Location (Join-Path $root "..")
    try {
        foreach ($rel in $tracked) {
            & git ls-files --error-unmatch $rel *> $null
            if ($LASTEXITCODE -eq 0) {
                & git checkout -- $rel
                if ($LASTEXITCODE -ne 0) {
                    Write-Host "    还原 $rel 失败（git exit $LASTEXITCODE）" -ForegroundColor Yellow
                }
            }
        }
    } finally { Pop-Location }
}

# JAVA_HOME：优先用环境变量；未设置时按「Android Studio 内嵌 JDK → SDK 目录下常见 JDK」
# 探测，不写死任何本机绝对路径（脚本入库后换机器/CI 也能跑）。
if (-not $env:JAVA_HOME) {
    $candidates = @()
    $studioPaths = @(
        (Join-Path $env:LOCALAPPDATA "Programs\Android\Android Studio\jbr"),
        (Join-Path $env:ProgramFiles "Android\Android Studio\jbr")
    )
    $candidates += $studioPaths
    $sdkJdkRoot = Join-Path $env:LOCALAPPDATA "Android\jdk"
    if (Test-Path -LiteralPath $sdkJdkRoot) {
        $candidates += Get-ChildItem -LiteralPath $sdkJdkRoot -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending | ForEach-Object { $_.FullName }
    }
    $detected = $candidates | Where-Object { Test-Path -LiteralPath (Join-Path $_ "bin\java.exe") } | Select-Object -First 1
    if ($detected) { $env:JAVA_HOME = $detected }
}
if (-not (Test-Path (Join-Path $env:JAVA_HOME "bin\java.exe"))) {
    throw "JAVA_HOME 无效：$env:JAVA_HOME（需要 JDK 17，或先设置 JAVA_HOME 环境变量）"
}
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"

if (-not $SkipFrontend) {
    # 只有首次构建或依赖变化后才需要；node_modules 在就跳过，避免每次打包都装一遍
    if (-not (Test-Path (Join-Path $frontendDir "node_modules"))) {
        Write-Host "==> 安装前端依赖 (npm install)" -ForegroundColor Cyan
        Push-Location $frontendDir
        try { npm install; $code = $LASTEXITCODE } finally { Pop-Location }
        if ($code -ne 0) { throw "npm install 失败（exit $code）" }
    }

    # tauri CLI 不会执行 frontend 的构建，每次打包都必须先构建，否则打进 APK 的是旧页面
    Write-Host "==> 构建前端 (npx vite build)" -ForegroundColor Cyan
    Push-Location $frontendDir
    try { npx vite build; $code = $LASTEXITCODE } finally { Pop-Location }
    if ($code -ne 0) { throw "vite build 失败（exit $code）" }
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
# tauri build 会把 gen 下的 tauri.settings.gradle 等重写成本机绝对路径（并把依赖
# 列表截成当次已解析的子集）。它们已纳入版本控制且用相对路径，构建后立即从 git
# 还原，保证工作区干净、且下次直接跑 gradlew（不经 tauri）也不会缺文件。
Restore-TauriAndroidGeneratedFiles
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
