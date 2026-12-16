#!/usr/bin/env pwsh
# 一键自检：格式、编译、测试、Python 脚本语法与文档引用。
# 任何一步失败都会立刻中止并返回非零退出码。
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    }

    function Invoke-Step {
        param([string]$Name, [scriptblock]$Body)
        Write-Host "==> $Name" -ForegroundColor Cyan
        & $Body
        if ($LASTEXITCODE -ne 0) {
            throw "$Name 失败（退出码 $LASTEXITCODE）"
        }
    }

    Invoke-Step '格式检查' { cargo fmt --all -- --check }
    Invoke-Step '编译检查' { cargo check --all-targets --locked }
    Invoke-Step '单元测试' { cargo test --locked }

    if (Get-Command python -ErrorAction SilentlyContinue) {
        Invoke-Step 'Python 脚本语法' {
            python -c "import pathlib, py_compile; [py_compile.compile(str(p), doraise=True) for p in sorted(pathlib.Path('tools').glob('*.py'))]"
        }
    } else {
        Write-Host '==> 跳过 Python 脚本语法检查（未找到 python）' -ForegroundColor Yellow
    }

    Invoke-Step '文档引用' { & (Join-Path $PSScriptRoot 'check-docs.ps1') }
    Write-Host '全部检查通过' -ForegroundColor Green
} finally {
    Pop-Location
}
