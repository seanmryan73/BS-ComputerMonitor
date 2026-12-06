<#
.SYNOPSIS
    Builds the release exe with no personal build paths in it, and checks that none got through.

.DESCRIPTION
    The Rust compiler records the folders it built from (the cargo registry and toolchain under the
    user profile, and this repo) in the exe and its .pdb: a plain `cargo build --release` puts the
    Windows user name in the exe hundreds of times. This script reads those folders from the
    environment and passes `--remap-path-prefix` for each, so the exe says `~` and `.` instead.

    CARGO_ENCODED_RUSTFLAGS replaces the rustflags in .cargo/config.toml, so the static-CRT flag is
    repeated here. The encoded form (fields split by 0x1F) keeps a path with spaces in one piece.

    After the build it searches the exe and .pdb for profile paths. It exits 1 if the exe has any;
    the .pdb count is only reported (see the comment above the check). Vault:
    Release-and-Distribution-Standards.md, security question 2.

.EXAMPLE
    pwsh -NoProfile -File scripts\build-release.ps1

.NOTES
    Author  : Sean Ryan
    Company : BagPipes
#>
$ErrorActionPreference = 'Stop'

$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$userProfile = $env:USERPROFILE
$userName = $env:USERNAME
if (-not $userProfile -or -not $userName) { throw 'USERPROFILE and USERNAME must be set' }

$flags = @(
    '-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$userProfile=~",
    "--remap-path-prefix=$repo=."
)
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F

Push-Location $repo
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

# Search for profile paths, not the bare user name: the name can be part of a public handle (the
# GitHub Issues link holds `seanmryan73`). The exe must be clean. The .pdb is only reported: the MSVC
# linker records its own inputs (the toolchain's .natvis files, the `windows` crate's import
# libraries, its temp file) under the profile, and remapping can't reach them.
$needles = @($userProfile, "\Users\$userName\")
$exeHits = 0
foreach ($file in 'bc-computer-monitor.exe', 'bc_computer_monitor.pdb') {
    $path = Join-Path $repo "target\release\$file"
    $text = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($path))
    $hits = 0
    foreach ($needle in $needles) {
        $hits += ([regex]::Matches($text, [regex]::Escape($needle), 'IgnoreCase')).Count
    }
    Write-Output "$file : $hits profile path(s)"
    if ($file -like '*.exe') { $exeHits = $hits }
}
if ($exeHits -gt 0) { Write-Output 'FAIL: the exe contains a profile path'; exit 1 }
Write-Output 'The exe is free of profile paths.'
