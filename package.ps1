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
& (Join-Path $PSScriptRoot 'build\install_tools.ps1') -BuildDir $buildDir -Destination $packageDir
$descriptions = @{
    'gongxudao.exe' = '共序岛 · 序仔桌面伙伴'
    'gxd.exe' = '共序岛 · 命令行工具'
}
foreach ($leaf in $descriptions.Keys) {
    $metadata = [Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $packageDir $leaf))
    if ($metadata.ProductName -ne '共序岛' -or $metadata.OriginalFilename -ne $leaf -or
        $metadata.FileDescription -ne $descriptions[$leaf] -or $metadata.ProductVersion -ne $version) {
        throw "Unexpected application identity or version for $leaf."
    }
}
& (Join-Path $PSScriptRoot 'build\verify_app_icon.ps1') -Program $program

@'
共序岛 Windows x64 便携版

解压整个文件夹后，双击 gongxudao.exe 运行。无需 Rust 或外部图片文件。
程序内嵌小狐灵头像。请从项目发布页下载，使用同一版本的 SHA-256 校验文件核对压缩包。
项目与反馈 https://github.com/NingYuanLee/gongxudao
许可条款见 LICENSE.txt。
主岛最左边是序仔的小窝。双击门框、门帘或洞里的序仔可以横向收放信息，拖动门框移动主岛。收起后计时继续，到点时番茄会在小窝旁跳动提醒。
主岛农历左边显示当前节气或当日传统节日图标。单击图标或农历可查看 24 个节气和 13 个传统节日的专属图案与小贴士，单击时间可打开番茄时钟。开始后自动收起，时间右边显示动态番茄和彩色倒计时。点时间、番茄或倒计时可重新打开。到点后双击番茄或序仔即可关闭持续提醒。
右键主岛或序仔可以直接选择「跟随鼠标」「消息通知」「情景演绎」「桌面蹴鞠」。
拖动序仔，向屏幕边缘的木拱或角落的扇形洞口甩出即可蹴鞠。沿途小草逐簇淡出，碰墙时弹出本球碰撞序号。进球时洞口飘出质量、得分和碰撞次数，小土包沿桌面匀速拱回主岛，抵达后序仔掀帘探头。双击滚去卖萌、再次双击回家和右键钻回时，滚动也会带出随速度变化的残影和逐簇淡出的草印。积分和进球记录在「设置 → 蹴鞠积分」。
松手沿出手方向立即滑行，停住再放手可原地放下。开挂档背向洞口时按原方向直滚，每次撞墙后重新判断，朝洞口的一侧才引导转弯。力度不足会中途停下。挑战档只在开局抽风向，中央风标指向吹去的方向。挑战风力在动画与互动中的阻尼系数旁设置。
在「跟随鼠标」下选择自动表情或固定的八种表情之一，12 项微动作可分别开关。
单击是喜，快速掠过是惊，迅速靠近是恐。短暂回应后恢复原来的表情选择。
情景演绎分为日常、居家、兴趣与专注、运动、心情五组，每组八个姿态。手动点播一遍后恢复跟随。
鼠标停在自由活动的序仔身上会浮出五个分类和一个对话图标。移入分类后，点情景图标播放第一段，点右上角的「②」播放第二段。
双击洞外的序仔，它会快速滚到随机位置卖萌一次。滚动、卖萌期间或卖萌结束后 6 秒内再双击，它会先低头搓一搓前爪，再慢慢滚回小窝。右键选「钻回主岛」可以直接回家。按住序仔拖到左端洞口时，它会一边转身缩小一边抬爪，拉开帘子等你。按住拖走会反向恢复，留在洞口松手才爬进去。帘子合上再打开，序仔弹出头和前爪。在洞外长按序仔会吸气、鼓肚子、轻拍肚皮，松手后从嘴边放气并快速回弹。点「对话」或用右键菜单在手绘信笺里输入要求。按 Enter 发送，Shift + Enter 换行。可在对话中点击「停止」。序仔捧信回复，完整内容在对话框和消息中。
「设置 → 代理与任务」可选择本机命令行代理。共序岛的工具直接执行，不另弹确认框。查看主屏或操作电脑时，主屏截图会交给所选代理。只使用可信代理和本机客户端。提问和任务可能联网并消耗账号额度。
五条初始任务均未开启，启用后才会自动运行。可按每天、间隔、仅下一次或鼠标静止设置时间，自定义提示词和每条任务可用的工具。默认保持鼠标跟随，需要时可启用「让序仔活起来」。
gxd.exe 与主程序放在一起。命令行和 MCP 的详细用法见「共序岛工具说明.md」。
在「设置 → 动画与互动」可调整拖拽参数、点播动作或设置倍速。托盘菜单可完全退出。
设置保存在当前用户的 %LOCALAPPDATA%\Gongxudao 中，不携带制作者的配置。
在「设置 → 消息通知」可按来源查看授权状态。Windows 系统通知需要授权后才能接收。
新消息优先。序仔会收好当前道具，举喇叭用文字提醒，结束后恢复跟随。点开消息详情即标记该条已读，不会清除来源里的消息。
剪贴板历史默认开启，文字和图片保存在本机。需要时可在「设置 → 剪贴板」关闭记录或清空历史。
剪贴板的图片页每行四张。悬停看大图、原始像素尺寸和 PNG 大小，移到另一格时原位换图，点击图片复制，右上角的 × 可删除该张图片。
'@ | Set-Content -LiteralPath (Join-Path $packageDir '使用说明.txt') -Encoding utf8
$archive = Join-Path $distribution "gongxudao-$version-windows-x64.zip"
$license = Join-Path $packageDir 'LICENSE.txt'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE') -Destination $license -Force
$contents = @($program, (Join-Path $packageDir '使用说明.txt'), (Join-Path $packageDir 'gxd.exe'), (Join-Path $packageDir '共序岛工具说明.md'), $license)
Compress-Archive -LiteralPath $contents -DestinationPath $archive -Force
$checksum = "$archive.sha256"
$digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText($checksum, "$digest  $([IO.Path]::GetFileName($archive))`n", [Text.Encoding]::ASCII)
Get-Item -LiteralPath $program,$archive,$checksum | Select-Object FullName,Length
