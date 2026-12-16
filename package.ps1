$ErrorActionPreference = 'Stop'
$cargo = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
$buildDir = Join-Path $env:LOCALAPPDATA 'Gongxudao\Build'
& $cargo build --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml') --release --locked --target-dir $buildDir
if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed.' }

$versionLine = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') |
    Where-Object { $_ -match '^version\s*=\s*"([^"]+)"' } | Select-Object -First 1
if ($versionLine -notmatch '^version\s*=\s*"([^"]+)"') { throw 'Missing package version.' }
$version = $Matches[1]
$distribution = Join-Path $PSScriptRoot 'dist'
$packageDir = Join-Path $distribution "gongxudao-$version-windows-x64"
New-Item -ItemType Directory -Path $packageDir -Force | Out-Null
$program = Join-Path $packageDir 'gongxudao.exe'
Copy-Item -LiteralPath (Join-Path $buildDir 'release\gongxudao.exe') -Destination $program -Force
$metadata = [Diagnostics.FileVersionInfo]::GetVersionInfo($program)
if ($metadata.ProductName -ne '共序岛') { throw 'Missing embedded application identity.' }
& (Join-Path $PSScriptRoot 'build\verify_app_icon.ps1') -Program $program

@'
共序岛 Windows x64 便携版

解压整个文件夹后，双击 gongxudao.exe 运行。无需 Rust 或外部图片文件。
程序文件自身内嵌小狐灵完整头像，与任务栏、设置窗口和托盘一致。
右键共序岛可打开设置；托盘菜单可完全退出。
设置保存在当前用户的 %LOCALAPPDATA%\Gongxudao 中，不携带制作者的配置。
屏幕助手功能需要另行安装并登录 Codex CLI。
消息通知：在「设置 → 消息通知」按来源逐行查看，左侧是来源名称，右侧是授权开关；Windows 系统通知需要授权后才能接收。
新消息由序仔举喇叭和文字提醒；未读按共序岛中的阅读状态统计，标记已读不会清除来源里的消息。
'@ | Set-Content -LiteralPath (Join-Path $packageDir '使用说明.txt') -Encoding utf8
$archive = Join-Path $distribution "gongxudao-$version-windows-x64.zip"
Compress-Archive -LiteralPath $program,(Join-Path $packageDir '使用说明.txt') -DestinationPath $archive -Force
Get-Item -LiteralPath $program,$archive | Select-Object FullName,Length
