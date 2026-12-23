<#
Makes a zip with the benchmark, for a Windows PC without Rust or anything else
installed.

    powershell -ExecutionPolicy Bypass -File tools/harness/package_benchmark.ps1

The zip goes to ../understory-builds, outside the repository. It holds the game,
"Run benchmark.bat" and a README. Commit first: the log names the commit, and
with uncommitted changes that would point to the wrong code. To try things out
anyway, add -AllowUncommitted. The first build takes about a minute.
#>
param(
    [string]$Output = "$PSScriptRoot/../../../understory-builds",
    [switch]$AllowUncommitted
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path

$changes = git -C $root status --porcelain
if ($LASTEXITCODE) { throw "git doesn't work here" }
if ($changes -and !$AllowUncommitted) { throw "There are uncommitted changes. Commit them first." }
$commit = git -C $root rev-parse --short=12 HEAD
$name = "understory-benchmark-$commit"
if ($changes) { $name += "-uncommitted" }

# "crt-static" builds the Visual C++ runtime into the program. The others keep
# folder names, which contain the user's name, out of it.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$env:USERPROFILE\.rustup" }
$flags = "-Ctarget-feature=+crt-static", "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$rustupHome=rustup", "--remap-path-prefix=$root=understory"
$target = "$root\target\package"
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    # Separated by an invisible character, because folder names can have spaces.
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F
    cargo build --release --locked -p game --manifest-path "$root\Cargo.toml" --target-dir $target
    if ($LASTEXITCODE) { throw "the build failed" }
}
finally { $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags }

$exe = "$target\release\game.exe"
$contents = [Text.Encoding]::GetEncoding("iso-8859-1").GetString([IO.File]::ReadAllBytes($exe))
if ($contents -match "(?i)(vcruntime|msvcp|ucrtbase|api-ms-win-crt)[\w-]*\.dll") {
    throw "the program needs $($Matches[0]), which other PCs may not have"
}
if ($contents -match ("(?i)users[\\/]" + [regex]::Escape($env:USERNAME))) {
    throw "the program contains a folder name with the user's name in it"
}

$folder = "$target\$name"
[void](New-Item -ItemType Directory -Force $folder)
Copy-Item $exe "$folder\understory.exe" -Force
$bat = @'
@echo off
cd /d "%~dp0"
echo Leave the computer alone until the window closes. Escape cancels.
"%~dp0understory.exe" --benchmark
if errorlevel 1 echo Something went wrong. Please send the benchmark log if there is one.
echo.
pause
'@
$readme = @'
understory benchmark, version COMMIT

Measures how fast this PC draws a forest world that is still only bare hills.
Needs 64-bit Windows 10 or 11 and a graphics card with DirectX 12 or Vulkan.
There is nothing to install.

1. Unzip the whole folder. Don't run it from inside the zip.
2. On a laptop, plug in the charger. Close other programs.
3. Double-click "Run benchmark.bat". Windows may warn about an unknown
   publisher, because the program isn't signed: choose "More info", then
   "Run anyway".
4. Leave the computer alone for about a minute and a half. Don't cover or
   minimise the window. It closes by itself. Escape cancels.
5. Send back the new text file in this folder. Its name starts with
   "benchmark" and has the date and time in it.

The file says which processor, graphics card and driver this PC has, whether it
was plugged in, and how long things took. It has no names of people or
computers and no folder names. The program sends nothing over the network.
'@
# Set-Content would use the PC's own encoding, and Git may have changed the line
# ends in this script.
function Write-Text($File, $Text) {
    $text = ($Text -replace "`r", "") -replace "`n", "`r`n"
    [IO.File]::WriteAllText("$folder\$File", "$text`r`n", [Text.Encoding]::ASCII)
}
Write-Text "Run benchmark.bat" $bat
Write-Text "README.txt" ($readme -replace "COMMIT", ($name -replace "understory-benchmark-", ""))

[void](New-Item -ItemType Directory -Force $Output)
$zip = Join-Path (Resolve-Path $Output).Path "$name.zip"
# Named files, so that logs from trying it out never get into the zip.
$files = "understory.exe", "Run benchmark.bat", "README.txt" | ForEach-Object { "$folder\$_" }
Compress-Archive $files $zip -Force
Write-Output "Made $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
