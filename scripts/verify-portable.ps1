param([Parameter(Mandatory = $true)][string]$Binary)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$binaryPath = (Resolve-Path -LiteralPath $Binary).Path
Push-Location $root
try {
    & rtk cargo build --release --locked --target x86_64-pc-windows-msvc --bin portable-check
    if ($LASTEXITCODE -ne 0) { throw 'Cannot build portable verifier' }
    & rtk proxy "$root/target/x86_64-pc-windows-msvc/release/portable-check.exe" $binaryPath
    if ($LASTEXITCODE -ne 0) { throw 'Portable import verification failed' }
} finally { Pop-Location }
