param(
    [switch]$DebugBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

# Locate Visual Studio x86 toolchain via vswhere if cl.exe is not already on PATH
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        $vsDevCmd = Join-Path $vsPath "Common7\Tools\VsDevCmd.bat"
        if (Test-Path $vsDevCmd) {
            $envLines = cmd /c "`"$vsDevCmd`" -no_logo -arch=x86 -host_arch=x64 && set"
            foreach ($line in $envLines) {
                if ($line -match "^([^=]+)=(.*)$") {
                    [Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
                }
            }
        }
    }
}

Push-Location $RepoRoot
try {
    $profileFlag = if ($DebugBuild) { @() } else { @("--release") }
    $profileDir  = if ($DebugBuild) { "debug" } else { "release" }

    Write-Host "Building nba-menu-hook-core & nba-menu-hook-sdk ($profileDir, i686-pc-windows-msvc)..." -ForegroundColor Cyan
    & cargo build @profileFlag -p nba-menu-hook-core -p nba-menu-hook-sdk
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $dll = Join-Path $RepoRoot "target\i686-pc-windows-msvc\$profileDir\menu_hook_core.dll"
    $outDir = Join-Path $RepoRoot "dist\menu_hook_core"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    Copy-Item $dll (Join-Path $outDir "menu_hook_core.asi") -Force

    Write-Host "Built: $outDir\menu_hook_core.asi" -ForegroundColor Green
} finally {
    Pop-Location
}
