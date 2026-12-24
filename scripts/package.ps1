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
    $release = Join-Path $targetRoot 'x86_64-pc-windows-msvc\release'

    # Theme packs first: pack-theme also refreshes the hit masks the app embeds. It is not in the repository.
    if (-not (Test-Path 'tools\pack-theme')) { throw 'tools\pack-theme is missing: it is kept off GitHub with the theme art' }
    & rtk cargo test --locked --release --manifest-path tools/pack-theme/Cargo.toml --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Theme pack tests failed' }
    & rtk cargo run --locked --release --manifest-path tools/pack-theme/Cargo.toml --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Theme packing failed' }
    $themes = Join-Path $release 'themes'

    & rtk cargo test --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    & rtk cargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $binary = Join-Path $release 'puwdesk.exe'
    & "$PSScriptRoot/verify-portable.ps1" -Binary $binary

    $output = [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    $env:PUWDESK_PAYLOAD = $binary
    $env:PUWDESK_THEMES = $themes
    $env:PUWDESK_PICTURE = Join-Path $root 'assets\pictures\Saigon.jpg'
    try {
        & rtk cargo test --locked -p puwdesk_setup --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Installer tests failed' }
        & rtk cargo build --release --locked -p puwdesk_setup --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
    } finally { Remove-Item Env:PUWDESK_PAYLOAD, Env:PUWDESK_THEMES, Env:PUWDESK_PICTURE }
    $setup = Join-Path $release 'puwdesk_setup.exe'
    & rtk proxy (Join-Path $release 'portable-check.exe') $setup
    if ($LASTEXITCODE -ne 0) { throw 'Installer import verification failed' }
    $setupOut = Join-Path $output "puwdesk-setup-v$pkgVersion-x64.exe"
    Copy-Item -LiteralPath $setup -Destination $setupOut -Force
    Get-FileHash -LiteralPath $setupOut -Algorithm SHA256
    Write-Output "Installer: $setupOut"
    Write-Output 'Static imports verified. Clean-Windows runtime smoke test is a separate release gate.'
} finally { Pop-Location }
