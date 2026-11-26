param(
    [string]$Version = "1.0.0"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

& (Join-Path $PSScriptRoot "build.ps1")

$asi = Join-Path $RepoRoot "dist\menu_hook_core\menu_hook_core.asi"
$stage = Join-Path $RepoRoot "dist\stage_release"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }

New-Item -ItemType Directory -Force -Path (Join-Path $stage "For-SLAM\SLAM\menu_hook_core") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $stage "For-Standalone\scripts\menu_hook_core") | Out-Null

Copy-Item $asi (Join-Path $stage "For-SLAM\SLAM\menu_hook_core\menu_hook_core.asi")
Copy-Item $asi (Join-Path $stage "For-Standalone\scripts\menu_hook_core\menu_hook_core.asi")
Copy-Item (Join-Path $RepoRoot "README.md") $stage
Copy-Item (Join-Path $RepoRoot "SDK.md") $stage
Copy-Item (Join-Path $RepoRoot "CHANGELOG.md") $stage
Copy-Item (Join-Path $RepoRoot "LICENSE") (Join-Path $stage "LICENSE.md")

$zipPath = Join-Path $RepoRoot "dist\UI-Extensions-v$Version.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zipPath

Write-Host "Packaged: $zipPath" -ForegroundColor Green
