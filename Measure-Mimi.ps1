#requires -Version 5.1
param([ValidateRange(1, 300)][int]$Samples = 10)

$ErrorActionPreference = 'Stop'
$apps = @('mimi-native', 'Mimi')
$session = (Get-Process -Id $PID).SessionId
$history = @{}
foreach ($app in $apps) { $history[$app] = @() }

function Format-MedianMiB([double[]]$Values) {
    if (!$Values.Count) { return 'unavailable' }
    $sorted = @($Values | Sort-Object)
    $hi = [math]::Floor($sorted.Count / 2)
    $lo = [math]::Floor(($sorted.Count - 1) / 2)
    return '{0:N1} MiB' -f (($sorted[$lo] + $sorted[$hi]) / 2 / 1MB)
}

Write-Host "Checking running players in this Windows session ($Samples samples, about 1 per second)."
Write-Host 'For a fair comparison, use the same files and player state. Let waveforms finish first.'
Write-Host 'Each sample sums all matching processes, including same-name Electron children.'

for ($i = 0; $i -lt $Samples; $i++) {
    if ($i) { Start-Sleep -Seconds 1 }
    $players = @(Get-Process -Name $apps -ErrorAction SilentlyContinue |
        Where-Object { $_.SessionId -eq $session })
    if (!$players.Count) {
        Write-Host 'No running mimi-native.exe or Mimi.exe found. Start a player and try again.'
        break
    }

    # Join on PID since the performance counter instance names can change.
    $filter = ($players | ForEach-Object { "IDProcess = $($_.Id)" }) -join ' OR '
    $byId = @{}
    try {
        Get-CimInstance -ClassName Win32_PerfFormattedData_PerfProc_Process -Filter $filter |
            ForEach-Object { $byId[[int]$_.IDProcess] = $_ }
    } catch {
        Write-Host 'Windows process performance counters are unavailable. No comparison was made.'
        exit 1
    }

    foreach ($app in $apps) {
        $group = @($players | Where-Object { $_.ProcessName -eq $app })
        if (!$group.Count) { continue }
        $rows = @($group | ForEach-Object { $byId[$_.Id] } | Where-Object { $null -ne $_ })
        # Skip partial snapshots if a process exited before its counters arrived.
        if ($rows.Count -ne $group.Count) { continue }
        $history[$app] += [pscustomobject]@{
            Resident = if ($rows.WorkingSetPrivate.Count -eq $group.Count) {
                ($rows | Measure-Object WorkingSetPrivate -Sum).Sum
            }
            Committed = if ($rows.PrivateBytes.Count -eq $group.Count) {
                ($rows | Measure-Object PrivateBytes -Sum).Sum
            }
        }
    }
    Write-Host '.' -NoNewline
}

Write-Host ''
foreach ($app in $apps) {
    $data = $history[$app]
    if (!$data.Count) {
        Write-Host "${app}.exe   No complete samples."
        continue
    }
    $resident = @($data.Resident | Where-Object { $null -ne $_ })
    $committed = @($data.Committed | Where-Object { $null -ne $_ })
    Write-Host "${app}.exe"
    Write-Host "  Median private working set   $(Format-MedianMiB $resident)   ($($resident.Count)/$Samples)"
    Write-Host "  Median private bytes         $(Format-MedianMiB $committed)   ($($committed.Count)/$Samples)"
}
Write-Host 'Private working set = resident private RAM. Private bytes = private commit, which may be paged out.'
Write-Host 'Shared pages, GPU memory and external browser processes are excluded. Results vary with system load.'
