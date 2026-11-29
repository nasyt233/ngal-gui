<#
.SYNOPSIS
    ngal-gui Windows 一键安装脚本
.DESCRIPTION
    从 GitHub / GitCode Release 下载最新版 ngal-gui.exe 到用户目录，并可选加入 PATH。
.EXAMPLE
    irm https://raw.githubusercontent.com/nasyt233/ngal-gui/main/install.ps1 | iex
#>

$ErrorActionPreference = 'Stop'

$AppName = 'ngal-gui'
$GitHubRepo = 'nasyt233/ngal-gui'
$GitcodeRepo = 'nasyt/ngal-gui'
$GitHubApi = "https://api.github.com/repos/$GitHubRepo/releases/latest"
$GitcodeApi = "https://api.gitcode.com/api/v5/repos/$GitcodeRepo/releases/latest"
$GitHubDl = "https://github.com/$GitHubRepo/releases/download"
$GitcodeDl = "https://gitcode.com/$GitcodeRepo/releases/download"
$TagPrefix = "$AppName-"

function Write-Info($msg) { Write-Host "[$AppName] $msg" -ForegroundColor Cyan }
function Write-Ok($msg)   { Write-Host "[$AppName] $msg" -ForegroundColor Green }
function Write-Warn2($msg) { Write-Host "[$AppName] $msg" -ForegroundColor Yellow }

# 架构检测
$arch = switch ($env:PROCESSOR_ARCHITECTURE) {
    'AMD64' { 'amd64' }
    'ARM64' { 'arm64' }
    'x86'   { 'amd64' }  # 32 位系统也能跑 x64 程序（WOW64）时尝试 amd64
    default {
        if ($env:PROCESSOR_ARCHITEW6432 -eq 'ARM64') { 'arm64' } else { 'amd64' }
    }
}
Write-Info "检测到平台: win-$arch.exe"

# 安装目录：用户本地程序目录
$installDir = Join-Path $env:LOCALAPPDATA "$AppName\bin"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$target = Join-Path $installDir "$AppName.exe"

# 获取最新版本
Write-Info "正在获取最新版本信息..."
$tag = $null
foreach ($api in @($GitHubApi, $GitcodeApi)) {
    try {
        $release = Invoke-RestMethod -Uri $api -TimeoutSec 20
        if ($release.tag_name) { $tag = $release.tag_name; break }
    } catch {
        Write-Warn2 "源不可用: $api"
    }
}
if (-not $tag) { throw "获取版本信息失败，请手动下载: https://github.com/$GitHubRepo/releases" }

$version = $tag -replace "^$TagPrefix", ''
$binName = "$AppName-$version-win-$arch.exe"
Write-Info "最新版本: $tag"

# 下载
$tmp = Join-Path $env:TEMP "$AppName-$([guid]::NewGuid().ToString('N')).exe"
$downloaded = $false
foreach ($base in @($GitHubDl, $GitcodeDl)) {
    $url = "$base/$tag/$binName"
    Write-Info "下载: $url"
    try {
        Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing -TimeoutSec 300
        $downloaded = $true
        break
    } catch {
        Write-Warn2 "源失败，尝试下一个"
    }
}
if (-not $downloaded) { throw "所有下载源均失败，请手动下载: https://github.com/$GitHubRepo/releases" }
if (-not (Test-Path $tmp) -or (Get-Item $tmp).Length -eq 0) { throw "下载文件为空" }

Move-Item -Force $tmp $target
Write-Ok "已安装: $target (v$version)"

# 加入用户 PATH
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not $userPath) { $userPath = '' }
$segments = $userPath.Split(';', [StringSplitOptions]::RemoveEmptyEntries)
if ($segments -notcontains $installDir) {
    $newPath = if ($userPath.TrimEnd(';')) { "$($userPath.TrimEnd(';'));$installDir" } else { $installDir }
    [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    Write-Warn2 "已将 $installDir 加入用户 PATH，重新打开终端后生效"
}

# 让当前会话立即可用
$env:Path = "$env:Path;$installDir"
Write-Info "运行 '$AppName' 启动（或直接双击 $target）"
