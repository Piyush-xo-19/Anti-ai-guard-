$ErrorActionPreference = 'Stop'
$out = [Collections.Generic.List[string]]::new()
$clock = [Diagnostics.Stopwatch]::StartNew()
$long = 'koboldcpp-nocuda.exe'
try {
    Add-Type -AssemblyName System.Management
    $session = [Diagnostics.Process]::GetCurrentProcess().SessionId
    $who = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    $out.Add("session $session admin $($who.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))")

    $info = [Diagnostics.ProcessStartInfo]::new("$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe")
    $script = [IO.File]::ReadAllText((Resolve-Path 'src/runtime/wmi-source.ps1'))
    $info.Arguments = '-NoLogo -NoProfile -NonInteractive -Command "' + $script.Replace('"', '\"') + '"'
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.EnvironmentVariables['GUARD_WMI_SECONDS'] = '40'
    $info.EnvironmentVariables['GUARD_WMI_NAMES'] = "codex.exe|$long|ollama app.exe"
    $helper = [Diagnostics.Process]::Start($info)
    $line = $helper.StandardOutput.ReadLineAsync()

    $scope = [System.Management.ManagementScope]::new('\\.\root\cimv2'); $scope.Connect()
    $queries = [ordered]@{
        'start all'     = 'SELECT * FROM Win32_ProcessStartTrace'
        'stop all'      = 'SELECT * FROM Win32_ProcessStopTrace'
        'start session' = "SELECT * FROM Win32_ProcessStartTrace WHERE SessionID = $session"
        'start name'    = "SELECT * FROM Win32_ProcessStartTrace WHERE ProcessName = '$long'"
        'stop name'     = "SELECT * FROM Win32_ProcessStopTrace WHERE ProcessName = '$long'"
        'stop name14'   = "SELECT * FROM Win32_ProcessStopTrace WHERE ProcessName = '$($long.Substring(0, 14))'"
    }
    $watchers = [ordered]@{}
    foreach ($name in $queries.Keys) {
        $options = [System.Management.EventWatcherOptions]::new()
        $options.BlockSize = 1; $options.Timeout = [TimeSpan]::FromMilliseconds(20)
        $watchers[$name] = [System.Management.ManagementEventWatcher]::new($scope, [System.Management.EventQuery]::new($queries[$name]), $options)
    }
    $child = $null; $seen = @{}
    while ($clock.Elapsed.TotalSeconds -lt 40) {
        if ($line.IsCompleted) {
            if ($null -eq $line.Result) { break }
            $out.Add("helper +$($clock.ElapsedMilliseconds) $($line.Result)")
            $line = $helper.StandardOutput.ReadLineAsync()
        }
        foreach ($name in @($watchers.Keys)) {
            if ($seen[$name]) { continue }
            try {
                $item = $watchers[$name].WaitForNextEvent()
                if ($child -and [uint32]$item['ProcessID'] -eq $child.Id) {
                    $out.Add("$name +$($clock.ElapsedMilliseconds) '$($item['ProcessName'])' session $($item['SessionID'])")
                    $seen[$name] = $true
                }
            } catch [System.Management.ManagementException] {
                if ($_.Exception.ErrorCode -ne [System.Management.ManagementStatus]::Timedout) {
                    $out.Add("$name $($_.Exception.ErrorCode)"); $seen[$name] = $true
                }
            }
        }
        if (-not $child -and $clock.Elapsed.TotalSeconds -gt 14 -and $env:CI) {
            $copy = Join-Path $env:RUNNER_TEMP $long
            Copy-Item "$env:SystemRoot\System32\ping.exe" $copy
            $child = Start-Process $copy '-n 4 127.0.0.1' -PassThru -NoNewWindow
            $out.Add("child +$($clock.ElapsedMilliseconds) pid $($child.Id) session $($child.SessionId)")
        }
    }
    $helper.StandardInput.Close()
    if (-not $helper.WaitForExit(8000)) { $out.Add('helper did not stop') } else { $out.Add("helper exit $($helper.ExitCode)") }
} catch { $out.Add("failed line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)") }
$out
if ($env:GITHUB_OUTPUT) {
    $short = @($out | ForEach-Object { $_.Substring(0, [Math]::Min(100, $_.Length)) })
    [IO.File]::AppendAllText($env:GITHUB_OUTPUT, 'lines=' + (ConvertTo-Json -InputObject $short -Compress) + "`n")
}
