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

    # Theme packs first: pack-theme also refreshes the hit masks the app embeds.
    & rtk cargo test --locked --release -p puwdesk_pack --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Theme pack tests failed' }
    & rtk cargo run --locked --release -p puwdesk_pack --target x86_64-pc-windows-msvc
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
    # Portable: puwdesk.exe and its themes folder, ready to unzip anywhere.
    $stage = Join-Path $release "portable-$pkgVersion"
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Path (Join-Path $stage 'themes') -Force | Out-Null
    Copy-Item -LiteralPath $binary -Destination $stage
    Copy-Item -Path (Join-Path $themes '*') -Include '*.pdtheme', '*.png' -Destination (Join-Path $stage 'themes')
    $zipOut = Join-Path $output "puwdesk-v$pkgVersion-x64.zip"
    Remove-Item -LiteralPath $zipOut -Force -ErrorAction SilentlyContinue
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zipOut
    if ((Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath (Join-Path $stage 'puwdesk.exe') -Algorithm SHA256).Hash) { throw 'Packaged executable differs from verified executable' }

    $env:PUWDESK_PAYLOAD = $binary
    $env:PUWDESK_THEMES = $themes
    try {
        & rtk cargo test --locked -p puwdesk_setup --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Installer tests failed' }
        & rtk cargo build --release --locked -p puwdesk_setup --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
    } finally { Remove-Item Env:PUWDESK_PAYLOAD, Env:PUWDESK_THEMES }
    $setup = Join-Path $release 'puwdesk_setup.exe'
    & rtk proxy (Join-Path $release 'portable-check.exe') $setup
    if ($LASTEXITCODE -ne 0) { throw 'Installer import verification failed' }
    $setupOut = Join-Path $output "puwdesk-setup-v$pkgVersion-x64.exe"
    Copy-Item -LiteralPath $setup -Destination $setupOut -Force
    Get-FileHash -LiteralPath $zipOut, $setupOut -Algorithm SHA256
    Write-Output "Portable: $zipOut"
    Write-Output "Installer: $setupOut"
    Write-Output 'Static imports verified. Clean-Windows runtime smoke test is a separate release gate.'
} finally { Pop-Location }
