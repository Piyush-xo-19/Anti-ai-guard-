#requires -Version 5.1
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../src/runtime/wmi-source.ps1')

function New-TestWatcher([bool]$stopFailure, [bool]$disposeFailure) {
    $watcher = [pscustomobject]@{
        Stops = 0
        Disposals = 0
        StopFailure = $stopFailure
        DisposeFailure = $disposeFailure
    }
    $watcher | Add-Member ScriptMethod Stop {
        $this.Stops++
        if ($this.StopFailure) { throw 'Synthetic stop failure' }
    }
    $watcher | Add-Member ScriptMethod Dispose {
        $this.Disposals++
        if ($this.DisposeFailure) { throw 'Synthetic dispose failure' }
    }
    return $watcher
}

foreach ($failStop in $true, $false) {
    foreach ($failDispose in $true, $false) {
        $first = New-TestWatcher $failStop $failDispose
        $second = New-TestWatcher $false $false
        $clean = Close-GuardWatchers @($first, $second)
        if ($clean -ne (-not ($failStop -or $failDispose))) { throw 'Incorrect cleanup outcome' }
        foreach ($watcher in $first, $second) {
            if ($watcher.Stops -ne 1 -or $watcher.Disposals -ne 1) { throw 'Incomplete cleanup' }
        }
    }
}
Write-Host 'Synthetic watcher cleanup checks passed'
