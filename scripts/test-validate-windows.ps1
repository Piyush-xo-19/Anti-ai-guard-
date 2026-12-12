#requires -Version 5.1
# Run the evidence checks entirely in memory. No compiler, collector or report files.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'validate-windows.ps1')

$failed = Invoke-ValidationRuntime @{ Code = 101 } { throw 'Attempted to run stale binary' }
if ($failed.Check.status -cne 'SKIPPED' -or $null -ne $failed.Check.exit_code -or $null -ne $failed.Platform) {
    throw 'Failed builds must skip the runtime check and supply no platform'
}

$sample = '{"schema_version":2,"eligibility":"NotIssued","platform":{"os":"Windows11","architecture":"X64","architecture_basis":"compiled-target","build":"26000","inspection_mode":"StandardUser","extra":"synthetic-marker"}}'
foreach ($code in 0, 3) {
    $result = Invoke-ValidationRuntime @{ Code = 0 } { @{ Code = $code; Out = $sample } }
    if ($result.Check.status -cne 'PASS' -or $result.Platform.os -cne 'Windows11' -or
        ($result | ConvertTo-Json -Depth 5) -match 'synthetic-marker') {
        throw 'Valid report did not project the expected platform fields'
    }
}
$invalid = @(
    'invalid'
    "[$sample]"
    $sample.Replace('NotIssued', 'notissued')
    $sample.Replace(':2,', ':1,')
    $sample.Replace(':2,', ':"2",')
    $sample.Replace('Windows11', 'synthetic-marker')
    $sample.Replace('"26000"', '26000')
    $sample.Replace('"X64"', '["X64"]')
    $sample.Replace('inspection_mode', 'other')
)
foreach ($json in $invalid) {
    $result = Invoke-ValidationRuntime @{ Code = 0 } { @{ Code = 3; Out = $json } }
    if ($result.Check.status -cne 'FAIL' -or $null -ne $result.Platform) {
        throw 'Invalid runtime evidence must fail without exporting a platform'
    }
}
$badExit = Invoke-ValidationRuntime @{ Code = 0 } { @{ Code = 1; Out = $sample } }
if ($badExit.Check.status -cne 'FAIL' -or $null -ne $badExit.Platform) { throw 'Unexpected exit accepted' }
if ((Test-ValidationExample 'NotIssued' 'notissued') -or -not (Test-ValidationExample "abc`r`n" "abc`n")) {
    throw 'Golden comparisons must preserve case and normalize line endings'
}
$head = @{ Code = 0; Out = ('a' * 40) }
$clean = @{ Code = 0; Out = '' }
if (-not (Get-ValidationSource $head $clean).Exact) { throw 'Clean source missing' }
foreach ($bad in @(@{ Code = 128; Out = '' }, @{ Code = 0; Out = 'unknown' })) {
    if ((Get-ValidationSource $bad $clean).Exact -or (Get-ValidationSource $head $bad).Exact) {
        throw 'Unknown or dirty source marked exact'
    }
}
Write-Host 'Synthetic Windows evidence checks passed'
