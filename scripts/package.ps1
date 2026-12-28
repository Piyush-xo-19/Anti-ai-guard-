# Builds the zip that organizers hand out: the program, both guides and the licenses. Then
# starts the program from an unpacked copy. CI runs this with Visual C++. It publishes
# nothing.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root

cargo build --release --locked --offline
if ($LASTEXITCODE -ne 0) { throw 'the build failed' }
$program = Join-Path $root 'target\release\anti-ai-guard.exe'

# A laptop without developer tools has only the libraries that belong to Windows.
$content = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($program))
if ($content -match '(vcruntime|msvcp|libgcc|libstdc|libwinpthread)[\w+-]*\.dll') {
    throw "the program needs $($Matches[0]), which does not belong to Windows"
}

$version = ((& $program --version) -split ' ')[-1]
$output = Join-Path $root 'target\package'
$folder = Join-Path $output 'files'
Remove-Item $output -Recurse -Force -ErrorAction Ignore
New-Item -ItemType Directory $folder | Out-Null
Copy-Item $program $folder
Copy-Item docs\guide-organizer.md "$folder\Guide for organizers.txt"
Copy-Item docs\guide-participant.md "$folder\Guide for participants.txt"
Copy-Item LICENSE "$folder\LICENSE.txt"

# The license of every library in the program. A library without a license file stops this,
# so that someone looks.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$tree = cargo tree --locked --offline --edges 'normal,no-proc-macro' --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { throw 'could not list the libraries' }
$libraries = $tree | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
$licenses = foreach ($library in $libraries -notlike 'anti-ai-guard *') {
    $name, $number = $library -split ' v'
    $source = Get-Item "$cargoHome\registry\src\*\$name-$number" | Select-Object -First 1
    $files = Get-ChildItem "$source\*" -File -Include LICENSE*, COPYING*, COPYRIGHT*, NOTICE*, UNLICENSE*
    if (-not $files) { throw "$library has no license file" }
    foreach ($file in $files) {
        "======== $name $number, $($file.Name) ========"
        Get-Content $file -Raw -Encoding utf8
    }
}
Set-Content "$folder\LICENSES of libraries.txt" $licenses -Encoding utf8
$rust = rustc --print sysroot
Copy-Item "$rust\share\doc\rust\COPYRIGHT-library.html" "$folder\LICENSES of the Rust library.html"

$zip = Join-Path $output "anti-ai-guard-$version-windows.zip"
Compress-Archive "$folder\*" $zip
Expand-Archive $zip "$output\unpacked"
& "$output\unpacked\anti-ai-guard.exe" --version
if ($LASTEXITCODE -ne 0) { throw 'the packaged program does not start' }
Get-ChildItem "$output\unpacked" | Format-Table Name, Length
"$($libraries.Count - 1) libraries. SHA-256 of the zip: $((Get-FileHash $zip).Hash)"
