# Builds the package that organizers hand out: the program, both guides and the licenses. Then
# starts the program from an unpacked copy. On Windows it is a zip, and CI builds it with
# Visual C++. On Linux, where this needs PowerShell too, it is a .tar.gz, and CI builds it on
# the oldest supported Ubuntu: a program may not start on an older system than the one that
# built it. This publishes nothing.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root

cargo build --release --locked --offline
if ($LASTEXITCODE -ne 0) { throw 'the build failed' }
$system, $file = if ($IsLinux) { 'linux', 'anti-ai-guard' } else { 'windows', 'anti-ai-guard.exe' }
$program = Join-Path $root "target/release/$file"

# A laptop without developer tools has only the libraries that belong to its system.
$foreign = if ($IsLinux) {
    $needed = [regex]::Matches((readelf --dynamic $program | Out-String), '\(NEEDED\).*\[(.+)\]')
    if (-not $needed) { throw 'could not list the libraries that the program needs' }
    # From the packages libc6 and libgcc-s1, which every Ubuntu has.
    $own = 'libc.so.6', 'libm.so.6', 'libgcc_s.so.1', 'ld-linux-x86-64.so.2'
    $needed | ForEach-Object { $_.Groups[1].Value } | Where-Object { $_ -notin $own }
} else {
    $content = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($program))
    if ($content -match '(vcruntime|msvcp|libgcc|libstdc|libwinpthread)[\w+-]*\.dll') { $Matches[0] }
}
if ($foreign) { throw "the program needs $foreign, which does not belong to the system" }

$version = ((& $program --version) -split ' ')[-1]
$output = Join-Path $root 'target/package'
$folder = Join-Path $output "anti-ai-guard-$version-$system"
Remove-Item $output -Recurse -Force -ErrorAction Ignore
New-Item -ItemType Directory $folder | Out-Null
Copy-Item $program $folder
Copy-Item docs/guide-organizer.md "$folder/Guide for organizers.txt"
Copy-Item docs/guide-participant.md "$folder/Guide for participants.txt"
Copy-Item LICENSE "$folder/LICENSE.txt"

# The license of every library in the program. A library without a license file stops this,
# so that someone looks.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$tree = cargo tree --locked --offline --edges 'normal,no-proc-macro' --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { throw 'could not list the libraries' }
$libraries = $tree | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
$licenses = foreach ($library in $libraries -notlike 'anti-ai-guard *') {
    $name, $number = $library -split ' v'
    $source = Get-Item "$cargoHome/registry/src/*/$name-$number" | Select-Object -First 1
    $files = Get-ChildItem "$source/*" -File -Include LICENSE*, COPYING*, COPYRIGHT*, NOTICE*, UNLICENSE*
    if (-not $files) { throw "$library has no license file" }
    foreach ($license in $files) {
        "======== $name $number, $($license.Name) ========"
        Get-Content $license -Raw -Encoding utf8
    }
}
Set-Content "$folder/LICENSES of libraries.txt" $licenses -Encoding utf8
$rust = rustc --print sysroot
Copy-Item "$rust/share/doc/rust/COPYRIGHT-library.html" "$folder/LICENSES of the Rust library.html"

$unpacked = New-Item -ItemType Directory "$output/unpacked"
if ($IsLinux) {
    $package = "$folder.tar.gz"
    # Without the number of the account that built it. On a laptop, that is someone else.
    tar -czf $package --owner=0 --group=0 --numeric-owner -C $output (Split-Path $folder -Leaf)
    if ($LASTEXITCODE -ne 0) { throw 'could not make the package' }
    tar -xzf $package -C $unpacked
} else {
    $package = "$folder.zip"
    Compress-Archive "$folder/*" $package
    Expand-Archive $package $unpacked
}
$copy = Get-ChildItem $unpacked -Recurse -File -Filter $file
& $copy.FullName --version
if ($LASTEXITCODE -ne 0) { throw 'the packaged program does not start' }
Get-ChildItem $copy.DirectoryName | Format-Table Name, Length
"$($libraries.Count - 1) libraries. SHA-256 of the package: $((Get-FileHash $package).Hash)"
