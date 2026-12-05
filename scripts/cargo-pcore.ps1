<#
.SYNOPSIS
在混合架构（P 核 + E 核）Windows 上，把 cargo 编译限制在 P 核。

.DESCRIPTION
1. 用 GetLogicalProcessorInformationEx 枚举物理核，以 LTP_PC_SMT 标志识别 P 核；
2. 将 P 核对应的逻辑处理器掩码设为当前进程的 affinity，cargo 及其 rustc 子进程继承该掩码，
   因此所有编译线程都只能跑在 P 核上；
3. 同时把 CARGO_BUILD_JOBS 设为 min(P 核逻辑线程数, 14)，避免 jobs 超过 P 核容量或用户指定上限
   （对没有 .cargo/config.toml 的 crate 目录也生效）；
4. 转发全部参数给 cargo，退出码原样透传。

同构 CPU（无 SMT/E 核区分）时不修改 affinity，仅按逻辑处理器数设置 jobs。

用法（在目标 crate 目录下执行）：
    pwsh scripts/cargo-pcore.ps1 check --all-targets
    pwsh scripts/cargo-pcore.ps1 build --release
#>
$ErrorActionPreference = 'Stop'
# native 命令失败应走 $LASTEXITCODE 透传，而不是被 ErrorActionPreference 升级成终止异常
$PSNativeCommandUseErrorActionPreference = $false
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
# GROUP_AFFINITY 的 Mask 在 x64 为 8 字节、结构步长 16 字节，32 位 pwsh 布局不同
if ([IntPtr]::Size -ne 8) { throw 'cargo-pcore.ps1 需要 64 位 PowerShell' }

# 不声明 param：让所有参数（含 --release / --lib 这类）原样进入 $args，
# 避免 PowerShell 把 cargo 参数误解析成脚本的命名参数。
$cargoArgs = @($args)
if ($cargoArgs.Count -gt 0 -and $cargoArgs[0] -eq '--') {
    $cargoArgs = @($cargoArgs | Select-Object -Skip 1)
}

$src = @'
using System;
using System.Runtime.InteropServices;
public static class PCoreTopology {
    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetLogicalProcessorInformationEx(int relationship, IntPtr buffer, ref uint length);

    // 返回 [P 核亲和掩码, P 核逻辑线程数, 全部逻辑线程数]
    public static long[] Detect() {
        uint len = 0;
        GetLogicalProcessorInformationEx(0, IntPtr.Zero, ref len);
        IntPtr buf = Marshal.AllocHGlobal((int)len);
        try {
            if (!GetLogicalProcessorInformationEx(0, buf, ref len))
                throw new InvalidOperationException("GetLogicalProcessorInformationEx failed: " + Marshal.GetLastWin32Error());
            ulong pAffinity = 0;
            int pLogical = 0;
            int totalLogical = 0;
            int multiGroup = 0;
            int off = 0;
            while (off < len) {
                IntPtr p = IntPtr.Add(buf, off);
                int size = Marshal.ReadInt32(p, 4);
                byte flags = Marshal.ReadByte(p, 8); // LTP_PC_SMT = 0x1
                ushort groupCount = (ushort)Marshal.ReadInt16(p, 30);
                for (int g = 0; g < groupCount; g++) {
                    IntPtr ga = IntPtr.Add(p, 32 + g * 16);
                    ulong mask = (ulong)Marshal.ReadInt64(ga, 0);
                    ushort groupId = (ushort)Marshal.ReadInt16(ga, 8);
                    if (groupId != 0) multiGroup = 1;
                    totalLogical += CountBits(mask);
                    if ((flags & 0x1) != 0) {
                        pAffinity |= mask;
                        pLogical += CountBits(mask);
                    }
                }
                off += size;
            }
            return new long[] { (long)pAffinity, pLogical, totalLogical, multiGroup };
        } finally {
            Marshal.FreeHGlobal(buf);
        }
    }

    private static int CountBits(ulong v) {
        int count = 0;
        while (v != 0) { v &= v - 1; count++; }
        return count;
    }
}
'@

if (-not ('PCoreTopology' -as [type])) {
    Add-Type -TypeDefinition $src -ErrorAction Stop
}

$t = [PCoreTopology]::Detect()
[uint64] $pAffinity = [uint64] $t[0]
[int] $pLogical = [int] $t[1]
[int] $totalLogical = [int] $t[2]
[int] $multiGroup = [int] $t[3]

# 用户指定的本机编译并行上限：14（P 核 16 线程中留 2 线程给系统/交互）
$jobsCap = 14
$available = if ($pLogical -gt 0) { $pLogical } else { $totalLogical }
$jobs = [Math]::Min($available, $jobsCap)
$env:CARGO_BUILD_JOBS = "$jobs"

if ($multiGroup -ne 0) {
    Write-Host "cargo-pcore: 检测到多个 processor group，跳过 affinity 设置，仅限制 jobs=$jobs"
} elseif ($pAffinity -ne 0 -and $pLogical -lt $totalLogical) {
    [System.Diagnostics.Process]::GetCurrentProcess().ProcessorAffinity = [IntPtr] $pAffinity
    Write-Host "cargo-pcore: P核 $pLogical 线程 / 全部 $totalLogical 线程，affinity=0x$($pAffinity.ToString('X'))，jobs=$jobs"
} else {
    Write-Host "cargo-pcore: 同构 CPU，共 $totalLogical 线程，jobs=$jobs（不修改 affinity）"
}

& cargo @cargoArgs
exit $LASTEXITCODE
