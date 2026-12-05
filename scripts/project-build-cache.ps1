# 项目内构建缓存单点：发布、APK 与前端构建入口在编译前 dot-source 本文件。
# 只改变当前进程及其子进程的缓存位置，不改全局环境变量，也不移动工具链。
function Use-ProjectBuildCache {
    [CmdletBinding()]
    param(
        [ValidateSet("desktop", "android")]
        [string]$Target = "desktop"
    )

    $projectRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
    $cacheRoot = Join-Path $projectRoot "target-tmp"
    $tempDir = Join-Path $cacheRoot "tmp"

    # Cargo target 按端隔离，避免桌面与安卓的 host build-script 并发争用。
    $env:CARGO_TARGET_DIR = Join-Path $cacheRoot (Join-Path "cargo" $Target)
    # 依赖下载与编译中间缓存也留在项目内；RUSTUP_HOME / ANDROID_HOME / JAVA_HOME
    # 是工具链而非构建缓存，保持用户现有配置。
    $env:CARGO_HOME = Join-Path $cacheRoot "cargo-home"
    $env:GRADLE_USER_HOME = Join-Path $cacheRoot "gradle-home"
    $env:npm_config_cache = Join-Path $cacheRoot "npm-cache"
    $env:NPM_CONFIG_CACHE = $env:npm_config_cache
    # cl/cc-rs/Gradle 的响应文件与临时对象不得回落到系统 TEMP。
    $env:TEMP = $tempDir
    $env:TMP = $tempDir

    @(
        $env:CARGO_TARGET_DIR,
        $env:CARGO_HOME,
        $env:GRADLE_USER_HOME,
        $env:npm_config_cache,
        $tempDir
    ) | Select-Object -Unique | ForEach-Object {
        New-Item -ItemType Directory -Path $_ -Force | Out-Null
    }

    Write-Host "构建缓存：$cacheRoot（target=$Target）" -ForegroundColor DarkGray
}

# 只有真正编译 Rust/C/C++ 的入口调用；纯前端入口不依赖 Visual Studio。
function Use-ProjectMSVC {
    if (-not $IsWindows -or ($env:INCLUDE -and $env:LIB)) { return }

    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path -LiteralPath $vswhere)) {
        throw "未找到 vswhere，且当前进程没有 MSVC INCLUDE/LIB：$vswhere"
    }
    # 某些 BuildTools 安装的组件注册不完整；以实际 vcvars64.bat 为能力判据。
    $installation = & $vswhere -latest -products "*" -property installationPath
    $vswhereExit = $LASTEXITCODE
    if ($vswhereExit -ne 0 -or -not $installation) {
        throw "未找到 Visual Studio Build Tools（vswhere exit $vswhereExit）"
    }
    $vcvars = Join-Path $installation "VC\Auxiliary\Build\vcvars64.bat"
    if (-not (Test-Path -LiteralPath $vcvars)) { throw "未找到 vcvars64.bat：$vcvars" }

    # 只把 vcvars 的环境导入当前进程，不打印 set 输出，也不修改全局环境。
    $lines = & cmd.exe /d /c "`"$vcvars`" && set"
    if ($LASTEXITCODE -ne 0) { throw "vcvars64.bat 初始化失败（exit $LASTEXITCODE）" }
    foreach ($line in $lines) {
        if ($line -match '^([^=]+)=(.*)$') {
            [Environment]::SetEnvironmentVariable($Matches[1], $Matches[2], "Process")
        }
    }
    if (-not $env:INCLUDE -or -not $env:LIB) {
        throw "vcvars64.bat 已执行，但 MSVC INCLUDE/LIB 仍为空"
    }
}
