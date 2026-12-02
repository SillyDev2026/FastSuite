# Measures executable launch to frontend-ready marker, not npm/cargo compilation.
param(
    [Parameter(Mandatory=$true)][string]$ExePath,
    [ValidateRange(1,20)][int]$Runs = 5,
    [ValidateRange(10,180)][int]$TimeoutSeconds = 60
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $ExePath).Path
if ([IO.Path]::GetExtension($exe) -ne '.exe') { throw 'Pass the built FastSuite executable, not the installer.' }
if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($exe)) -ErrorAction SilentlyContinue) { throw 'Close existing FastSuite windows first.' }
$markerDir = Join-Path $env:LOCALAPPDATA 'com.fastsuite.desktop\startup-measurements'
$rows = @()
$original = $env:FASTSUITE_STARTUP_TOKEN
try {
    for ($i=1; $i -le $Runs; $i++) {
        $env:FASTSUITE_STARTUP_TOKEN = [Guid]::NewGuid().ToString('N')
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $proc = Start-Process -FilePath $exe -PassThru
        $marker = Join-Path $markerDir "$($proc.Id)-$($env:FASTSUITE_STARTUP_TOKEN).txt"
        $nativeMs = 0L; $ready = $false
        while ($watch.Elapsed.TotalSeconds -lt $TimeoutSeconds) {
            $proc.Refresh()
            if ($proc.HasExited) { throw "FastSuite exited before readiness marker (run $i)." }
            if (Test-Path -LiteralPath $marker) {
                try { $value = Get-Content -LiteralPath $marker -Raw -ErrorAction Stop; if ([long]::TryParse($value.Trim(), [ref]$nativeMs)) { $ready=$true; break } } catch { }
            }
            Start-Sleep -Milliseconds 25
        }
        $observedMs = $watch.ElapsedMilliseconds
        if (!$ready) { throw "No frontend-ready marker in $TimeoutSeconds seconds. Check the open app; it has not been terminated." }
        $rows += [pscustomobject]@{Run=$i;LaunchToReadyMs=$observedMs;RustMainToReadyMs=$nativeMs}
        Remove-Item -LiteralPath $marker
        $proc.Refresh()
        if (!$proc.CloseMainWindow() -or !$proc.WaitForExit(15000)) { throw 'Close FastSuite manually. Benchmark stopped rather than forcibly terminating it.' }
        Start-Sleep -Milliseconds 1000
    }
} finally { $env:FASTSUITE_STARTUP_TOKEN = $original }
$rows | Format-Table -AutoSize
$stats = $rows | Measure-Object -Property LaunchToReadyMs -Average -Minimum -Maximum
'Launch-to-ready observed: average {0:N0} ms, min {1} ms, max {2} ms' -f $stats.Average,$stats.Minimum,$stats.Maximum
'Includes process creation, WebView2, UI initialization, two animation frames and marker/poll overhead. Run 1 is not guaranteed cold; subsequent runs may be warm. Use WPR/WPA for cold-start traces.'
