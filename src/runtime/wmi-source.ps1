function Close-GuardWatchers($items) {
    $clean = $true
    foreach ($item in $items) {
        try { [void]$item.Stop() } catch { $clean = $false }
        try { [void]$item.Dispose() } catch { $clean = $false }
    }
    return $clean
}
# Dot-sourcing loads just the cleanup routine for synthetic tests.
if ($MyInvocation.InvocationName -eq '.') { return }
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Management
if (-not $env:GUARD_WMI_NAMES) { exit 2 }
# Windows shortens the name of a stopped program to 14 characters.
$names = $env:GUARD_WMI_NAMES.Split('|') | ForEach-Object { $_; if ($_.Length -gt 14) { $_.Substring(0, 14) } }
$names = ($names | ForEach-Object { "ProcessName = '$_'" }) -join ' OR '
$seconds = 0
if (-not [int]::TryParse($env:GUARD_WMI_SECONDS, [ref]$seconds) -or $seconds -lt 1 -or $seconds -gt 3600) { exit 2 }
$session = [Diagnostics.Process]::GetCurrentProcess().SessionId
$scope = [System.Management.ManagementScope]::new('\\.\root\cimv2')
$watchers = [Collections.Generic.List[System.Management.ManagementEventWatcher]]::new()
$startup = [Collections.Generic.List[string]]::new()
$clock = [Diagnostics.Stopwatch]::StartNew()
$control = [IO.StreamReader]::new([Console]::OpenStandardInput())
$stop = $control.ReadLineAsync()
function Read-One($watcher, $tag) {
    try {
        $item = $watcher.WaitForNextEvent()
        try {
            if ([uint32]$item['SessionID'] -ne $session) { throw 'Source scope mismatch' }
            $pidValue = [uint32]$item['ProcessID']
            $stamp = [uint64]$item['TIME_CREATED']
            return "$tag $pidValue $stamp"
        } finally { $item.Dispose() }
    } catch [System.Management.ManagementException] {
        if ($_.Exception.ErrorCode -eq [System.Management.ManagementStatus]::Timedout) { return $null }
        throw
    }
}
try {
    $scope.Connect()
    foreach ($class in @('Win32_ProcessStartTrace', 'Win32_ProcessStopTrace')) {
        $query = "SELECT ProcessID, SessionID, TIME_CREATED FROM $class WHERE SessionID = $session AND ($names)"
        $options = [System.Management.EventWatcherOptions]::new()
        $options.BlockSize = 1
        $options.Timeout = [TimeSpan]::FromMilliseconds(100)
        $watcher = [System.Management.ManagementEventWatcher]::new($scope, [System.Management.EventQuery]::new($query), $options)
        $watchers.Add($watcher)
        $tag = if ($class -eq 'Win32_ProcessStartTrace') { 'START' } else { 'STOP' }
        $initial = Read-One $watcher $tag
        if ($initial) { $startup.Add($initial) }
    }
    [Console]::Out.WriteLine('READY')
    foreach ($line in $startup) { [Console]::Out.WriteLine($line) }
    while (-not $stop.IsCompleted -and $clock.Elapsed.TotalSeconds -lt $seconds) {
        for ($i = 0; $i -lt $watchers.Count; $i++) {
            if ($stop.IsCompleted) { break }
            $tag = if ($i -eq 0) { 'START' } else { 'STOP' }
            $line = Read-One $watchers[$i] $tag
            if ($line) { [Console]::Out.WriteLine($line) }
        }
    }
} catch {
    if ($_.Exception -is [UnauthorizedAccessException] -or
        ($_.Exception -is [System.Management.ManagementException] -and
         $_.Exception.ErrorCode -eq [System.Management.ManagementStatus]::AccessDenied) -or
        $_.Exception.InnerException -is [UnauthorizedAccessException] -or
        ($_.Exception.InnerException -is [System.Management.ManagementException] -and
         $_.Exception.InnerException.ErrorCode -eq [System.Management.ManagementStatus]::AccessDenied)) {
        [Console]::Out.WriteLine('ERROR AccessDenied')
    } else { [Console]::Out.WriteLine('ERROR Failed') }
} finally {
    $clean = Close-GuardWatchers $watchers
    [Console]::Out.WriteLine('END')
    if (-not $clean) { exit 3 }
}
