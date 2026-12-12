# 把 Copper 环境铺到用户目录（默认 %APPDATA%\Float\copper），并让命令行里的 `co` 立即可用。
#
#   .\install.ps1
#   .\install.ps1 -Dest "D:\Copper"
#   .\install.ps1 -Dest "D:\Copper" -NoPath
#   .\install.ps1 -Uninstall
#
# 说明：`co` 启动器在 bin\ 根目录，编译器在 bin\windows-x64\；
# 两个目录都会加进用户 PATH，所以装完重开终端敲 `co` 就能进 REPL。

param(
    [Alias("Home")]
    [string]$Dest = "",
    [switch]$NoPath,
    # 兼容旧文档里的写法；现在默认就会加 PATH
    [switch]$AddToPath,
    [switch]$SetHomeVar,
    # 安装器调用时用，少打点字
    [switch]$Quiet,
    # 卸载：只清 PATH / COPPER_HOME，不复制任何文件
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"

function Say([string]$text) {
    if (-not $Quiet) { Write-Host $text }
}

# 通知资源管理器「环境变量变了」：新开的 cmd / PowerShell 才会立刻读到新 PATH。
# 不做这一步，用户装完在已经开着的窗口里敲 co 永远找不到，看起来就像装失败了。
function Send-EnvironmentChange {
    try {
        if (-not ("Win32.NativeEnv" -as [type])) {
            Add-Type -Namespace Win32 -Name NativeEnv -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", SetLastError = true, CharSet = System.Runtime.InteropServices.CharSet.Auto)]
public static extern System.IntPtr SendMessageTimeout(System.IntPtr hWnd, uint Msg, System.UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out System.UIntPtr lpdwResult);
'@
        }
        $result = [UIntPtr]::Zero
        # HWND_BROADCAST / WM_SETTINGCHANGE / SMTO_ABORTIFHUNG
        [void][Win32.NativeEnv]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, "Environment", 2, 3000, [ref]$result)
    } catch {
        # 广播失败不影响安装，新登录的会话仍会读到新值
    }
}

# 判断某个 PATH 条目是不是 Copper 自己的目录。
# 除了这次要写入的两个目录，还要认这些历史路径，否则旧安装会一直排在前面抢 `co`：
#   ...\Float\copper\bin、...\Float\copper\bin\windows-x64、...\copper_env\bin
# 以及任何名字里带 copper、但目录已经不存在的僵尸条目。
function Test-CopperPathEntry([string]$entry, [string[]]$wanted) {
    $t = $entry.Trim().TrimEnd('\')
    if ($t -eq "") { return $true }
    foreach ($w in $wanted) {
        if ($t -ieq $w.TrimEnd('\')) { return $true }
    }
    if ($t -match '(?i)\\Float\\copper\\bin(\\(windows-x64|linux-x64|macos-arm64))?$') { return $true }
    if ($t -match '(?i)\\copper_env\\bin(\\(windows-x64|linux-x64|macos-arm64))?$') { return $true }
    if ($t -match '(?i)copper' -and -not (Test-Path -LiteralPath $t)) { return $true }
    return $false
}

function Get-CopperDirs([string]$copperHome) {
    $binRoot = Join-Path $copperHome "bin"
    $platDir = Join-Path $binRoot "windows-x64"
    if (-not (Test-Path -LiteralPath $platDir)) { $platDir = $binRoot }
    $dirs = @($binRoot)
    if ($platDir -ne $binRoot) { $dirs += $platDir }
    return $dirs
}

function Remove-CopperFromPath([string[]]$wanted) {
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($null -eq $userPath) { $userPath = "" }
    $parts = @($userPath -split ';' | Where-Object { $_.Trim() -ne "" })
    $kept = @($parts | Where-Object { -not (Test-CopperPathEntry $_ $wanted) })
    [Environment]::SetEnvironmentVariable("Path", ($kept -join ';'), "User")

    # 当前进程也清一遍，免得同一个安装流程里继续用旧路径
    $now = @($env:Path -split ';' | Where-Object { $_.Trim() -ne "" -and -not (Test-CopperPathEntry $_ $wanted) })
    $env:Path = ($now -join ';')
    return $kept
}

if ($Uninstall) {
    Say "从用户 PATH 里移除 Copper..."
    [void](Remove-CopperFromPath @())
    [Environment]::SetEnvironmentVariable("COPPER_HOME", $null, "User")
    Send-EnvironmentChange
    Say "已移除 PATH 与 COPPER_HOME。"
    exit 0
}

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$src = Join-Path $here "copper_env"
if (-not (Test-Path (Join-Path $src "copper.json"))) {
    # 允许直接在 copper_env 目录里跑这个脚本
    if (Test-Path (Join-Path $here "copper.json")) {
        $src = $here
    } else {
        throw "这个包里没找到 copper_env/copper.json，不是有效的 Copper 环境包。"
    }
}

if ([string]::IsNullOrWhiteSpace($Dest)) {
    $Dest = Join-Path $env:APPDATA "Float\copper"
}
Say "安装到：$Dest"
New-Item -ItemType Directory -Force -Path $Dest | Out-Null
$fullSrc = (Resolve-Path $src).Path.TrimEnd('\')
$fullDest = (Resolve-Path $Dest).Path.TrimEnd('\')
if ($fullSrc -ne $fullDest) {
    Copy-Item -Path (Join-Path $src "*") -Destination $Dest -Recurse -Force
} else {
    Say "已经在目标目录，跳过复制。"
}

$binRoot = Join-Path $Dest "bin"
$binDir = Join-Path $binRoot "windows-x64"
if (-not (Test-Path $binDir)) { $binDir = $binRoot }

# 版本号最大的那份 = 当前生效的编译器
$compiler = Get-ChildItem $binDir -Filter "colang *.exe" -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -notlike "colang-self*" } |
    Sort-Object { try { [version]((($_.BaseName -replace 'colang ', '') -replace '[^0-9.]', '')) } catch { [version]"0.0.0" } } -Descending |
    Select-Object -First 1
if ($null -eq $compiler) { throw "装完了但 bin 下没找到 colang x.x.xxx.exe。" }

Say "编译器：$($compiler.FullName)"

$dirs = Get-CopperDirs $Dest
if (-not $NoPath) {
    # 先把所有旧的 Copper 目录摘掉，再把这次的放到最前：
    # 机器上可能还留着仓库路径或旧安装路径，不能让它们抢先。
    $kept = Remove-CopperFromPath $dirs
    $newParts = @($dirs) + @($kept)
    [Environment]::SetEnvironmentVariable("Path", ($newParts -join ';'), "User")
    foreach ($d in $dirs) {
        $env:Path = $d + ";" + $env:Path.TrimStart(';')
    }
    Say "已把 Copper 的 bin 放到用户 PATH 最前："
    foreach ($d in $dirs) { Say "  $d" }
}

# 自定义目录必须设 COPPER_HOME，IDE 才找得到；默认目录也设上，换目录后不残留旧值
[Environment]::SetEnvironmentVariable("COPPER_HOME", $Dest, "User")
$env:COPPER_HOME = $Dest
Say "已设 COPPER_HOME=$Dest"

# 让新开的终端立刻读到（已经开着的窗口仍需重开，Windows 不会回填）
Send-EnvironmentChange

Say ""
Say "装好了。新开一个终端，验证："
Say "  co --version"
Say "  co          # 进交互模式（像 python 一样）"
Say "然后打开 Float IDE：设置 → Copper 环境，应显示「已找到」。"
