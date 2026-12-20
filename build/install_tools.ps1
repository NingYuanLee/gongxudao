# 生成与同批 gxd.exe 完全一致的工具手册，不连接正在运行的主岛。
param(
    [Parameter(Mandatory)][string]$BuildDir,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
$source = Join-Path $BuildDir 'release\gxd.exe'
$binary = Join-Path $Destination 'gxd.exe'
$manual = Join-Path $Destination '共序岛工具说明.md'
$info = [Diagnostics.ProcessStartInfo]::new()
$info.FileName = $source
$info.Arguments = 'guide'
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true
$info.StandardOutputEncoding = [Text.UTF8Encoding]::new($false)
$p = [Diagnostics.Process]::Start($info)
try {
    $guide = $p.StandardOutput.ReadToEnd()
    $p.WaitForExit()
    if ($p.ExitCode -ne 0 -or !$guide.Contains('共序岛') -or !$guide.Contains('pet_wander') -or !$guide.Contains('task_save')) {
        throw 'The gxd tool guide was not generated.'
    }
} finally {
    $p.Dispose()
}
if (!(Test-Path -LiteralPath $binary) -or (Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $binary).Hash) {
    Copy-Item -LiteralPath $source -Destination $binary -Force
}
[IO.File]::WriteAllText($manual, $guide, [Text.UTF8Encoding]::new($false))
