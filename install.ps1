$ErrorActionPreference = 'Stop'

$cargo = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
$buildDir = Join-Path $env:LOCALAPPDATA 'Gongxudao\Build'
$appDir = Join-Path $env:LOCALAPPDATA 'Programs\Gongxudao'

$buildMessages = & $cargo build --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml') --release --locked --target-dir $buildDir --message-format=json-render-diagnostics
if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed.' }
# Use the exact ICO embedded in this build and used by the taskbar. Cargo emits
# build-script-executed for fresh builds too; do not pick an arbitrary old cache.
$iconOutputs = @($buildMessages | ForEach-Object {
    $message = $_ | ConvertFrom-Json -ErrorAction SilentlyContinue
    if ($message.reason -eq 'build-script-executed' -and $message.out_dir) {
        $candidate = Join-Path $message.out_dir 'gongxudao.ico'
        if (Test-Path -LiteralPath $candidate) { $candidate }
    }
})
if ($iconOutputs.Count -ne 1) { throw 'Cannot identify the application icon for this build.' }

New-Item -ItemType Directory -Path $appDir -Force | Out-Null
& (Join-Path $PSScriptRoot 'build\install_tools.ps1') -BuildDir $buildDir -Destination $appDir
$program = Join-Path $appDir 'gongxudao.exe'
$builtProgram = Join-Path $buildDir 'release\gongxudao.exe'
if (-not (Test-Path -LiteralPath $program) -or (Get-FileHash -LiteralPath $program).Hash -ne (Get-FileHash -LiteralPath $builtProgram).Hash) {
    Copy-Item -LiteralPath $builtProgram -Destination $program -Force
}
$iconDir = Join-Path $appDir 'Icons'
New-Item -ItemType Directory -Path $iconDir -Force | Out-Null
$iconHash = (Get-FileHash -LiteralPath $iconOutputs[0] -Algorithm SHA256).Hash.ToLowerInvariant()
$iconPath = Join-Path $iconDir ("gongxudao-$iconHash.ico")
if (-not (Test-Path -LiteralPath $iconPath) -or (Get-FileHash -LiteralPath $iconPath).Hash.ToLowerInvariant() -ne $iconHash) {
    Copy-Item -LiteralPath $iconOutputs[0] -Destination $iconPath -Force
}
# Invalidate only this executable's stale Shell entry, including an unchanged
# binary whose previous icon was cached before the resource was embedded.
[IO.File]::SetLastWriteTimeUtc($program, [DateTime]::UtcNow)

# Keep the installed executable under the user's normal integrity level.
# 根目录快捷方式若已存在（例如开发时指向本地 debug 构建），只同步图标引用，
# 不改写原有启动目标；只有快捷方式不存在时才创建指向安装版的快捷方式。
$shell = New-Object -ComObject WScript.Shell
$shortcutPath = Join-Path $PSScriptRoot '共序岛.lnk'
$shortcut = $shell.CreateShortcut($shortcutPath)
if (-not (Test-Path -LiteralPath $shortcutPath)) {
    $shortcut.TargetPath = $program
    $shortcut.Arguments = ''
    $shortcut.WorkingDirectory = $appDir
}
$shortcut.IconLocation = "$iconPath,0"
$shortcut.Save()
# Notify Explorer about this icon resource update without clearing unrelated
# icon caches or restarting the shell.
if (-not ('GongxudaoShellIcons' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class GongxudaoShellIcons {
    [DllImport("shell32.dll", CharSet=CharSet.Unicode)]
    public static extern void SHChangeNotify(uint change, uint flags, string path, IntPtr unused);
}
'@
}
[GongxudaoShellIcons]::SHChangeNotify(0x2000, 5, $program, [IntPtr]::Zero)
[GongxudaoShellIcons]::SHChangeNotify(0x2000, 5, $iconPath, [IntPtr]::Zero)
[GongxudaoShellIcons]::SHChangeNotify(0x2000, 5, (Join-Path $PSScriptRoot '共序岛.lnk'), [IntPtr]::Zero)
[GongxudaoShellIcons]::SHChangeNotify(0x1000, 5, $PSScriptRoot, [IntPtr]::Zero)
Write-Output $program
