param([string]$Binary = '', [ValidateRange(2, 600)][int]$Seconds = 5)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    $targetRoot = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    if ([string]::IsNullOrWhiteSpace($targetRoot)) { $targetRoot = Join-Path $root 'target' }
} finally { Pop-Location }
$candidateBinary = if ([string]::IsNullOrWhiteSpace($Binary)) {
    Join-Path $targetRoot 'x86_64-pc-windows-msvc\release\puwdesk.exe'
} elseif ([IO.Path]::IsPathRooted($Binary)) {
    $Binary
} else {
    Join-Path $root $Binary
}
$binaryPath = (Resolve-Path -LiteralPath $candidateBinary).Path
New-Item -ItemType Directory -Force -Path $targetRoot | Out-Null
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$log = Join-Path $targetRoot "smoke-$stamp.log"
$out = Join-Path $targetRoot "smoke-$stamp.out"
$clock = [Diagnostics.Stopwatch]::StartNew()
$process = New-Object Diagnostics.Process
$process.StartInfo.FileName = $binaryPath
$process.StartInfo.Arguments = "--seconds $Seconds"
$process.StartInfo.UseShellExecute = $false
$process.StartInfo.CreateNoWindow = $true
$process.StartInfo.WindowStyle = [Diagnostics.ProcessWindowStyle]::Normal
$process.StartInfo.RedirectStandardError = $true
$process.StartInfo.RedirectStandardOutput = $true
if (-not $process.Start()) { throw 'Cannot start PuwDesk smoke process' }
$lines = New-Object 'Collections.Generic.List[string]'
$pendingLine = $process.StandardError.ReadLineAsync()
$stdout = $process.StandardOutput.ReadToEndAsync()
$firstPaintMs = $null
$peakPrivate = 0L
$peakWorkingSet = 0L
$cpuSeconds = 0.0
while (-not $process.HasExited) {
    $process.Refresh()
    if (-not $process.HasExited) {
        $peakPrivate = [Math]::Max($peakPrivate, $process.PrivateMemorySize64)
        $peakWorkingSet = [Math]::Max($peakWorkingSet, $process.WorkingSet64)
        $cpuSeconds = $process.TotalProcessorTime.TotalSeconds
    }
    while ($null -ne $pendingLine -and $pendingLine.IsCompleted) {
        $line = $pendingLine.GetAwaiter().GetResult()
        if ($null -eq $line) { $pendingLine = $null; break }
        $lines.Add($line)
        if ($null -eq $firstPaintMs -and $line -match 'Initial paint: [1-9]') { $firstPaintMs = $clock.ElapsedMilliseconds }
        $pendingLine = $process.StandardError.ReadLineAsync()
    }
    if ($clock.Elapsed.TotalSeconds -gt $Seconds + 30) { throw "Smoke process did not exit on time: PID $($process.Id)" }
    Start-Sleep -Milliseconds 100
}
$process.WaitForExit()
$remaining = ''
if ($null -ne $pendingLine) { $remaining = $pendingLine.GetAwaiter().GetResult() }
$content = ($lines -join "`n") + "`n" + $remaining + "`n" + $process.StandardError.ReadToEnd()
[IO.File]::WriteAllText($log, $content)
[IO.File]::WriteAllText($out, $stdout.GetAwaiter().GetResult())
if ($process.ExitCode -ne 0) { throw "PuwDesk failed: $content" }
if ($content -notmatch 'Initial paint: [1-9]') { throw "Initial desktop frame was never presented: $content" }
[pscustomobject]@{
    Binary = $binaryPath
    FirstPaintMs = $firstPaintMs
    PeakPrivateMiB = [Math]::Round($peakPrivate / 1MB, 2)
    PeakWorkingSetMiB = [Math]::Round($peakWorkingSet / 1MB, 2)
    CpuSeconds = [Math]::Round($cpuSeconds, 3)
    Log = $log
} | Format-List
Get-Content -LiteralPath $log
