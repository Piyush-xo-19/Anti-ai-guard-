#requires -Version 5.1
[CmdletBinding()]
param(
    [switch]$Consent,
    [string]$OutputPath = 'reports/validation/windows-fixtures.json'
)

function Get-ValidationSource {
    param($Revision, $Status)
    $head = $null
    if ($Revision.Code -eq 0 -and $Revision.Out.Trim() -cmatch '^[a-f0-9]{40}$') {
        $head = $Revision.Out.Trim()
    }
    $dirty = $Status.Code -ne 0 -or -not [string]::IsNullOrWhiteSpace($Status.Out)
    [pscustomobject]@{ Head = $head; Dirty = $dirty; Exact = $null -ne $head -and -not $dirty }
}

function Test-ValidationExample {
    param([string]$Actual, [string]$Expected)
    [string]::Equals($Actual.Replace("`r`n", "`n"), $Expected.Replace("`r`n", "`n"), [StringComparison]::Ordinal)
}

function Get-ValidationPlatform {
    param([string]$Json)
    # ConvertFrom-Json can unwrap a one-element array. Require a root object.
    if (-not $Json.TrimStart().StartsWith('{')) { return $null }
    try {
        $report = ConvertFrom-Json -InputObject $Json -ErrorAction Stop
    } catch {
        # Parser errors can contain raw input. Treat them as a failed contract.
        return $null
    }
    $keys = $report.PSObject.Properties.Name
    if ($keys -cnotcontains 'schema_version' -or $keys -cnotcontains 'eligibility' -or
        $keys -cnotcontains 'platform' -or
        ($report.schema_version -isnot [int] -and $report.schema_version -isnot [long]) -or
        $report.schema_version -ne 2 -or $report.eligibility -isnot [string] -or
        -not [string]::Equals($report.eligibility, 'NotIssued', [StringComparison]::Ordinal)) {
        return $null
    }

    # Rebuild the v2 projection from approved scalar values. Never forward the
    # whole platform object, even if the producer adds fields in the future.
    $platform = $report.platform
    if ($platform -isnot [pscustomobject]) { return $null }
    foreach ($field in 'os', 'build', 'architecture', 'architecture_basis', 'inspection_mode') {
        if ($platform.PSObject.Properties.Name -cnotcontains $field) { return $null }
    }
    if ($platform.os -isnot [string] -or $platform.os -cnotmatch '\A(Windows10|Windows11|WindowsServer|Unknown)\z' -or
        $platform.architecture -isnot [string] -or $platform.architecture -cnotmatch '\A(X64|Arm64|X86|Unknown)\z' -or
        $platform.architecture_basis -isnot [string] -or $platform.architecture_basis -cnotmatch '\Acompiled-target\z' -or
        $platform.inspection_mode -isnot [string] -or $platform.inspection_mode -cnotmatch '\A(StandardUser|ElevatedDiagnostic|Unknown)\z' -or
        ($null -ne $platform.build -and ($platform.build -isnot [string] -or $platform.build -cnotmatch '\A[0-9]{1,20}\z'))) {
        return $null
    }
    [pscustomobject]@{
        os = $platform.os
        build = $platform.build
        architecture = $platform.architecture
        architecture_basis = $platform.architecture_basis
        inspection_mode = $platform.inspection_mode
    }
}

function Invoke-ValidationRuntime {
    param($Build, [scriptblock]$Run)
    $check = [pscustomobject]@{ name = 'runtime-json-contract'; status = 'SKIPPED'; exit_code = $null }
    $platform = $null
    # A failed build may leave a runnable binary from a different revision.
    if ($Build.Code -eq 0) {
        $runtime = & $Run
        $check.exit_code = $runtime.Code
        $check.status = 'FAIL'
        if ($runtime.Code -in @(0, 3)) {
            $platform = Get-ValidationPlatform $runtime.Out
            if ($null -ne $platform) { $check.status = 'PASS' }
        }
    }
    [pscustomobject]@{ Check = $check; Platform = $platform }
}

# Dot-sourcing without consent loads only the helpers for synthetic tests.
if ($MyInvocation.InvocationName -eq '.' -and -not $Consent) { return }
$ErrorActionPreference = 'Stop'
if (-not $Consent) { throw 'Explicit -Consent is required for controlled fixtures and current-session metadata.' }
if ($env:OS -ne 'Windows_NT') { throw 'Windows fixture validation requires Windows.' }
$validationRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$validationReports = [IO.Path]::GetFullPath((Join-Path $validationRoot 'reports'))
$validationOutput = if ([IO.Path]::IsPathRooted($OutputPath)) { [IO.Path]::GetFullPath($OutputPath) } else { [IO.Path]::GetFullPath((Join-Path $validationRoot $OutputPath)) }
if (-not $validationOutput.StartsWith($validationReports + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetExtension($validationOutput) -ne '.json') {
    throw 'Validation output must be a JSON file below this repository reports directory.'
}
# Refuse report-directory reparse points; never redirect evidence writes through them.
$validationDirectory = [IO.DirectoryInfo]([IO.Path]::GetDirectoryName($validationOutput))
while ($validationDirectory -and $validationDirectory.FullName.StartsWith($validationReports, [StringComparison]::OrdinalIgnoreCase)) {
    if ($validationDirectory.Exists -and ($validationDirectory.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Report reparse points are not allowed.' }
    $validationDirectory = $validationDirectory.Parent
}
$validationChecks = New-Object 'System.Collections.Generic.List[object]'
$validationStarted = [DateTime]::UtcNow
$validationPlatform = $null
$validationSource = [pscustomobject]@{ Head = $null; Dirty = $true; Exact = $false }
$validationRust = $null
$validationCargo = $null
$validationFatal = $false
$validationPhase = 'setup'

function Invoke-ValidationProgram {
    param([string]$Executable, [string[]]$ProgramArguments)
    # All arguments are fixed tokens selected below, never user-controlled shell text.
    $programInfo = New-Object Diagnostics.ProcessStartInfo
    $programInfo.FileName = $Executable
    $programInfo.Arguments = [string]::Join(' ', $ProgramArguments)
    $programInfo.WorkingDirectory = $validationRoot
    $programInfo.UseShellExecute = $false
    $programInfo.CreateNoWindow = $true
    $programInfo.RedirectStandardOutput = $true
    $programInfo.RedirectStandardError = $true
    $programInfo.EnvironmentVariables['CARGO_TARGET_DIR'] = Join-Path $validationRoot 'target'
    $programInfo.EnvironmentVariables['RUSTDOCFLAGS'] = '-D warnings'
    $program = New-Object Diagnostics.Process
    $program.StartInfo = $programInfo
    try {
        [void]$program.Start()
        $programOut = $program.StandardOutput.ReadToEndAsync()
        $programErr = $program.StandardError.ReadToEndAsync()
        if (-not $program.WaitForExit(180000)) {
            # Timeout cleanup targets ONLY this harness-owned verification tree,
            # never an observed participant process. No collector uses this API.
            $cleanup = New-Object Diagnostics.ProcessStartInfo
            $cleanup.FileName = Join-Path ([Environment]::GetFolderPath('System')) 'taskkill.exe'
            $cleanup.Arguments = '/PID ' + $program.Id + ' /T /F'
            $cleanup.UseShellExecute = $false
            $cleanup.CreateNoWindow = $true
            $cleanup.RedirectStandardOutput = $true
            $cleanup.RedirectStandardError = $true
            $cleanupProcess = [Diagnostics.Process]::Start($cleanup)
            [void]$cleanupProcess.WaitForExit(10000)
            $cleanupProcess.Dispose()
            return [pscustomobject]@{ Code = 124; Out = ''; Err = ''; TimedOut = $true }
        }
        return [pscustomobject]@{ Code = $program.ExitCode; Out = $programOut.GetAwaiter().GetResult(); Err = $programErr.GetAwaiter().GetResult(); TimedOut = $false }
    } finally { $program.Dispose() }
}

function Invoke-ValidationCheck {
    param([string]$Name, [string]$Executable, [string[]]$ProgramArguments)
    $script:validationPhase = $Name
    $checkWatch = [Diagnostics.Stopwatch]::StartNew()
    $checkResult = Invoke-ValidationProgram $Executable $ProgramArguments
    [IO.File]::WriteAllText("$env:RUNNER_TEMP\raw-$Name.txt", $checkResult.Out + "`n" + $checkResult.Err)
    $summaries = [regex]::Matches(($checkResult.Out + "`n" + $checkResult.Err), 'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;')
    $passed = 0; $failed = 0; $ignored = 0
    $failedTests = @([regex]::Matches(($checkResult.Out + "`n" + $checkResult.Err), '(?m)^test ([A-Za-z0-9_:]+) \.\.\. FAILED\r?$') | ForEach-Object { $_.Groups[1].Value })
    $safeDiagnostics = @([regex]::Matches(($checkResult.Out + "`n" + $checkResult.Err), '(?m)^NATIVE_FIXTURE_DIAGNOSTIC state=[A-Za-z]+ gaps=\[[A-Za-z, ]*\]\r?$') | ForEach-Object { $_.Value.Trim() })
    foreach ($summary in $summaries) { $passed += [int]$summary.Groups[1].Value; $failed += [int]$summary.Groups[2].Value; $ignored += [int]$summary.Groups[3].Value }
    $record = [pscustomobject]@{ name = $Name; status = $(if ($checkResult.Code -eq 0) { 'PASS' } else { 'FAIL' }); exit_code = $checkResult.Code; duration_ms = $checkWatch.ElapsedMilliseconds; passed = $passed; failed = $failed; ignored = $ignored; failed_tests = $failedTests; diagnostic_codes = $safeDiagnostics; timed_out = $checkResult.TimedOut }
    $validationChecks.Add($record)
    Write-Host ($Name + ': ' + $record.status + ' (exit ' + $record.exit_code + ')')
    # Raw stdout/stderr is never copied into an evidence artifact or printed.
    return $checkResult
}

try {
    $cargoProgram = (Get-Command cargo -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $rustProgram = (Get-Command rustc -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $gitProgram = (Get-Command git -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $rustResult = Invoke-ValidationProgram $rustProgram @('--version')
    $cargoResult = Invoke-ValidationProgram $cargoProgram @('--version')
    if ($rustResult.Out.Trim() -match '^rustc [0-9.]+ \([a-f0-9]+ [0-9-]+\)$') { $validationRust = $rustResult.Out.Trim() }
    if ($cargoResult.Out.Trim() -match '^cargo [0-9.]+ \([a-f0-9]+ [0-9-]+\)$') { $validationCargo = $cargoResult.Out.Trim() }
    $validationPhase = 'source-git-head'
    $revision = Invoke-ValidationProgram $gitProgram @('rev-parse', 'HEAD')
    $dirty = Invoke-ValidationProgram $gitProgram @('status', '--porcelain', '--untracked-files=normal')
    $validationSource = Get-ValidationSource $revision $dirty
    [void](Invoke-ValidationCheck 'format' $cargoProgram @('fmt', '--all', '--', '--check'))
    [void](Invoke-ValidationCheck 'clippy' $cargoProgram @('clippy', '--locked', '--offline', '--all-targets', '--', '-D', 'warnings'))
    [void](Invoke-ValidationCheck 'documentation' $cargoProgram @('doc', '--no-deps', '--locked', '--offline'))
    $build = Invoke-ValidationCheck 'build' $cargoProgram @('build', '--locked', '--offline')
    [void](Invoke-ValidationCheck 'tests' $cargoProgram @('test', '--locked', '--offline'))
    [void](Invoke-ValidationCheck 'm22-synthetic-example' $cargoProgram @('run', '--locked', '--offline', '--example', 'diagnostic'))
    $exampleJson = Invoke-ValidationCheck 'm25-synthetic-json' $cargoProgram @('run', '--locked', '--offline', '--example', 'report_fixture', '--', '--json')
    $exampleText = Invoke-ValidationCheck 'm25-synthetic-text' $cargoProgram @('run', '--locked', '--offline', '--example', 'report_fixture')
    if ($exampleJson.Code -eq 0 -and $exampleText.Code -eq 0) {
        $expectedJson = [IO.File]::ReadAllText((Join-Path $validationRoot 'docs/examples/diagnostic.synthetic.json'))
        $expectedText = [IO.File]::ReadAllText((Join-Path $validationRoot 'docs/examples/diagnostic.synthetic.txt'))
        $agree = (Test-ValidationExample $exampleJson.Out $expectedJson) -and (Test-ValidationExample $exampleText.Out $expectedText)
        $validationChecks.Add([pscustomobject]@{ name = 'published-example-agreement'; status = $(if ($agree) { 'PASS' } else { 'FAIL' }); exit_code = $(if ($agree) { 0 } else { 1 }) })
    }
    $validationPhase = 'runtime-json-contract'
    $runtimeResult = Invoke-ValidationRuntime $build {
        Invoke-ValidationProgram (Join-Path $validationRoot 'target/debug/anti-ai-guard.exe') @('processes', '--consent', '--json')
    }
    $validationPlatform = $runtimeResult.Platform
    $validationChecks.Add($runtimeResult.Check)
} catch {
    $validationFatal = $true
    $validationChecks.Add([pscustomobject]@{ name = 'harness-setup-or-execution'; status = 'FAIL'; exit_code = 1 })
    $innerType = if ($_.Exception.InnerException) { $_.Exception.InnerException.GetType().FullName } else { 'none' }
    Write-Host ('Validation failed in ' + $validationPhase + ' at script line ' + $_.InvocationInfo.ScriptLineNumber + ' (' + $_.Exception.GetType().FullName + ', inner ' + $innerType + '); raw error details omitted.')
}

$validationPassed = -not $validationFatal -and @($validationChecks | Where-Object { $_.status -ne 'PASS' }).Count -eq 0
$validationRecord = [ordered]@{
    schema_version = 1
    suite = 'synthetic-windows-fixtures'
    recorded_at_utc = [DateTime]::UtcNow.ToString('o')
    git_head = $validationSource.Head
    working_tree_dirty = $validationSource.Dirty
    git_head_identifies_exact_source = $validationSource.Exact
    toolchain = @{ rustc = $validationRust; cargo = $validationCargo }
    platform = $validationPlatform
    fixture_status = $(if ($validationPassed) { 'PASS' } else { 'FAIL' })
    checks = @($validationChecks.ToArray())
    duration_ms = [int64]([DateTime]::UtcNow - $validationStarted).TotalMilliseconds
    real_tool_desktop_cases = 'NOT RUN'
    desktop_matrix_validated = $false
    m2_exit_gate = 'INCOMPLETE'
    blockers = @('Windows 11 full pinned-tool desktop lab not executed; separate partial lab records exist', 'Artifact identity limited to reviewed native pins; full variant validation incomplete', 'Boot restart/Fast Startup/restore validation pending', 'Required full lab/variant acceptance remains incomplete')
}
[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($validationOutput))
[IO.File]::WriteAllText($validationOutput, ($validationRecord | ConvertTo-Json -Depth 10) + "`n", (New-Object Text.UTF8Encoding($false)))
Write-Host ('Fixture validation: ' + $validationRecord.fixture_status + '; M2 desktop acceptance: INCOMPLETE.')
Write-Host ('Sanitized evidence: ' + ($validationRecord | ConvertTo-Json -Depth 10 -Compress))
if ($validationPassed) { exit 0 } else { exit 1 }
