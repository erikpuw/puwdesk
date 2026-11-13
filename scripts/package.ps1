param([string]$OutputDirectory = 'dist')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    & rtk cargo test --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    & rtk cargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $binary = "$root/target/x86_64-pc-windows-msvc/release/puwdesk.exe"
    & "$PSScriptRoot/verify-portable.ps1" -Binary $binary
    $output = [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    $package = Join-Path $output ('puwdesk-win-x64-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    New-Item -ItemType Directory -Path $package | Out-Null
    Copy-Item -LiteralPath $binary -Destination (Join-Path $package 'puwdesk.exe')
    Copy-Item -LiteralPath "$root/README.md" -Destination $package
    $notices = Join-Path $root 'THIRD_PARTY_NOTICES.md'
    if (-not (Test-Path -LiteralPath $notices)) { throw 'Third-party notices are required before packaging' }
    Copy-Item -LiteralPath $notices -Destination $package
    Copy-Item -LiteralPath "$root/licenses" -Destination $package -Recurse
    $copy = Join-Path $package 'puwdesk.exe'
    if ((Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash) { throw 'Packaged executable differs from verified executable' }
    # Registry license files may have Unix-epoch timestamps, outside ZIP's date range.
    Get-ChildItem -LiteralPath $package -Recurse -File | Where-Object {
        $_.LastWriteTime.Year -lt 1980 -or $_.LastWriteTime.Year -gt 2107
    } | ForEach-Object { $_.LastWriteTime = [datetime]'2000-01-01' }
    Compress-Archive -LiteralPath $package -DestinationPath "$package.zip"
    Get-FileHash -LiteralPath "$package.zip" -Algorithm SHA256
    Write-Output "Package: $package.zip"
    Write-Output 'Static imports verified. Clean-Windows runtime smoke test is a separate release gate.'
} finally { Pop-Location }
