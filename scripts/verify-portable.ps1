param([Parameter(Mandatory = $true)][string]$Binary)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$binaryPath = (Resolve-Path -LiteralPath $Binary).Path
$version = [Diagnostics.FileVersionInfo]::GetVersionInfo($binaryPath)
if ($version.FileDescription -cne 'puwdesk' -or $version.ProductName -cne 'puwdesk') {
    throw "Unexpected application name: $($version.FileDescription) / $($version.ProductName)"
}
Write-Output 'PASS: executable description and product name are puwdesk'
Push-Location $root
try {
    $targetRoot = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    if ([string]::IsNullOrWhiteSpace($targetRoot)) { $targetRoot = Join-Path $root 'target' }
    & rtk cargo build --release --locked --target x86_64-pc-windows-msvc --bin portable-check
    if ($LASTEXITCODE -ne 0) { throw 'Cannot build portable verifier' }
    & rtk proxy (Join-Path $targetRoot 'x86_64-pc-windows-msvc\release\portable-check.exe') $binaryPath
    if ($LASTEXITCODE -ne 0) { throw 'Portable import verification failed' }
} finally { Pop-Location }
