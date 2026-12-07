param([string]$OutputDirectory = 'dist')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    $meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    $targetRoot = $meta.target_directory
    if ([string]::IsNullOrWhiteSpace($targetRoot)) { $targetRoot = Join-Path $root 'target' }
    $pkgVersion = ($meta.packages | Where-Object { $_.name -eq 'puwdesk' } | Select-Object -First 1).version
    if ([string]::IsNullOrWhiteSpace($pkgVersion)) { throw 'Cannot determine puwdesk version from Cargo.toml' }
    & rtk cargo test --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    & rtk cargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $binary = Join-Path $targetRoot 'x86_64-pc-windows-msvc\release\puwdesk.exe'
    & "$PSScriptRoot/verify-portable.ps1" -Binary $binary
    $output = [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    $exeOut = Join-Path $output "puwdesk-v$pkgVersion-x64.exe"
    Copy-Item -LiteralPath $binary -Destination $exeOut -Force
    if ((Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $exeOut -Algorithm SHA256).Hash) { throw 'Packaged executable differs from verified executable' }
    $env:PUWDESK_PAYLOAD = $binary
    try {
        & rtk cargo test --locked -p puwdesk_setup --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Installer tests failed' }
        & rtk cargo build --release --locked -p puwdesk_setup --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
    } finally { Remove-Item Env:PUWDESK_PAYLOAD }
    $setup = Join-Path $targetRoot 'x86_64-pc-windows-msvc\release\puwdesk_setup.exe'
    & rtk proxy (Join-Path $targetRoot 'x86_64-pc-windows-msvc\release\portable-check.exe') $setup
    if ($LASTEXITCODE -ne 0) { throw 'Installer import verification failed' }
    $setupOut = Join-Path $output "puwdesk-setup-v$pkgVersion-x64.exe"
    Copy-Item -LiteralPath $setup -Destination $setupOut -Force
    Get-FileHash -LiteralPath $exeOut, $setupOut -Algorithm SHA256
    Write-Output "Package: $exeOut"
    Write-Output "Installer: $setupOut"
    Write-Output 'Static imports verified. Clean-Windows runtime smoke test is a separate release gate.'
} finally { Pop-Location }
