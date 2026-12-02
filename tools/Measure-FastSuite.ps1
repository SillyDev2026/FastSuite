param(
    [Parameter(Mandatory=$true)][int]$RootProcessId,
    [ValidateRange(10,600)][int]$Seconds = 60,
    [ValidateRange(1,10)][int]$IntervalSeconds = 2
)
$ErrorActionPreference = 'Stop'
$root = Get-Process -Id $RootProcessId
$rootStart = $root.StartTime
$logical = [Environment]::ProcessorCount
$previous = @{}
$rows = [Collections.Generic.List[object]]::new()
$timer = [Diagnostics.Stopwatch]::StartNew()
$last = 0.0
while ($timer.Elapsed.TotalSeconds -lt $Seconds) {
    $check = Get-Process -Id $RootProcessId -ErrorAction SilentlyContinue
    if (!$check -or $check.StartTime -ne $rootStart) { break }
    $tree = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId
    $ids = [Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($RootProcessId)
    do {
        $changed = $false
        foreach ($entry in $tree) {
            if ($ids.Contains([int]$entry.ParentProcessId) -and $ids.Add([int]$entry.ProcessId)) { $changed = $true }
        }
    } while ($changed)
    $current = @{}; $cpu = 0.0; $private = 0.0; $working = 0.0
    foreach ($proc in (Get-Process -Id @($ids) -ErrorAction SilentlyContinue)) {
        try {
            $key = "$($proc.Id):$($proc.StartTime.Ticks)"
            $current[$key] = [double]$proc.CPU
            if ($previous.ContainsKey($key)) { $cpu += [Math]::Max(0, $current[$key]-$previous[$key]) }
            $private += $proc.PrivateMemorySize64
            $working += $proc.WorkingSet64
        } catch { continue }
    }
    $now = $timer.Elapsed.TotalSeconds
    if ($previous.Count -gt 0 -and $now -gt $last) {
        $rows.Add([pscustomobject]@{ElapsedSeconds=[Math]::Round($now,2);CPUPercent=[Math]::Round(100*$cpu/($now-$last)/$logical,3);PrivateMiB=[Math]::Round($private/1MB,2);WorkingSetMiB=[Math]::Round($working/1MB,2);Processes=$current.Count})
    }
    $previous = $current; $last = $now
    Start-Sleep -Seconds $IntervalSeconds
}
if ($rows.Count -eq 0) { throw 'No valid sample pairs captured.' }
$rows | Format-Table -AutoSize
foreach ($metric in 'CPUPercent','PrivateMiB','WorkingSetMiB') {
    $stats = $rows | Measure-Object -Property $metric -Average -Maximum
    '{0}: mean {1:N3}; peak {2:N3}' -f $metric,$stats.Average,$stats.Maximum
}
'CPU includes surviving sampled processes only; short-lived workers may be missed. PrivateMiB is private committed memory, not resident RAM. Working sets can double-count shared pages. Shared WebView processes outside this tree are not included. Use Windows Performance Recorder for complete tracing.'
