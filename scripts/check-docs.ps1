#!/usr/bin/env pwsh
# 文档自检：Markdown 相对链接必须可达，反引号里引用的仓库内文件必须存在。
# 路径含通配符或格式串（例如 tools/*.py、rig-face-{i}.png）时跳过。
# 构建产物与隐藏目录（含临时工作树）不参与检查。
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$failures = [System.Collections.Generic.List[string]]::new()

$skip = '(^|[\\/])(target|dist)[\\/]|(^|[\\/])\.'

$docs = Get-ChildItem -Path $root -Recurse -Filter *.md -File |
    Where-Object { $_.FullName.Substring($root.Length + 1) -notmatch $skip }

$known = @{}
Get-ChildItem -Path $root -Recurse -File |
    Where-Object { $_.FullName.Substring($root.Length + 1) -notmatch $skip } |
    ForEach-Object {
        $rel = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
        $known[$rel] = $true
        $known[$_.Name] = $true
    }

foreach ($doc in $docs) {
    $text = Get-Content -LiteralPath $doc.FullName -Raw -Encoding utf8
    $rel = $doc.FullName.Substring($root.Length + 1).Replace('\', '/')

    foreach ($m in [regex]::Matches($text, '\[[^\]]*\]\(([^)\s]+)\)')) {
        $target = $m.Groups[1].Value
        if ($target -match '^(https?:|mailto:|#)') { continue }
        # 动画审稿链接的查询参数和锚点由浏览器处理，只检查实际文件路径。
        $path = ($target -split '[?#]', 2)[0]
        if ([string]::IsNullOrWhiteSpace($path)) { continue }
        if (-not (Test-Path -LiteralPath (Join-Path $doc.DirectoryName $path))) {
            $failures.Add("$rel -> 链接目标不存在：$target")
        }
    }

    $pattern = '`([A-Za-z\u4e00-\u9fa5][^`\s]*\.(rs|py|ps1|md|toml|yml|yaml|png|webp|manifest|lnk))`'
    foreach ($m in [regex]::Matches($text, $pattern)) {
        $path = $m.Groups[1].Value
        if ($path -match '[{}*<>]') { continue }
        if ($known.ContainsKey($path)) { continue }
        $failures.Add("$rel -> 引用的文件不存在：$path")
    }
}

if ($failures.Count -gt 0) {
    $failures | ForEach-Object { Write-Host "✗ $_" -ForegroundColor Red }
    throw "文档自检失败：$($failures.Count) 处引用无效"
}
Write-Host "文档自检通过（$($docs.Count) 个 Markdown 文件）" -ForegroundColor Green
