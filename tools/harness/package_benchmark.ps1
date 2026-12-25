<#
Makes four zips with the benchmark, for a Windows PC without Rust or anything
else installed.

    powershell -ExecutionPolicy Bypass -File tools/harness/package_benchmark.ps1

The zips go to ../understory-builds, outside the repository. One holds the game,
"Run benchmark.bat" and a README. The other, whose name has "single" in it, has
no .bat, for PCs where Windows blocks those: its program starts the benchmark by
itself, because it has "benchmark" in its name. The one with "tree" in its name
is like that too, and measures ways to draw a forest instead of the ground.
The one with "shadow" in its name has "Run shadow benchmark.bat" and a folder
"data" with the forest floor and a tree from the lab, which are not in the
repository: the baker has to make them first. -OnlyShadows makes just that zip.
Commit first: the log names the commit, and with uncommitted changes that would
point to the wrong code. To try things out anyway, add -AllowUncommitted. The
first build takes about a minute.
#>
param(
    [string]$Output = "$PSScriptRoot/../../../understory-builds",
    [switch]$AllowUncommitted,
    [switch]$OnlyShadows
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path

$changes = git -C $root status --porcelain
if ($LASTEXITCODE) { throw "git doesn't work here" }
if ($changes -and !$AllowUncommitted) { throw "There are uncommitted changes. Commit them first." }
# Not in the repository, so a missing one should show before the long build.
$data = "floor.trees", "fir.branches" | ForEach-Object { "$root\assets\experiments\$_" }
foreach ($file in $data) {
    if (!(Test-Path $file)) { throw "$file is missing: see docs/GROUND.md and docs/TREES.md" }
}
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

$bat = @'
@echo off
cd /d "%~dp0"
echo Leave the computer alone until the window closes. Escape cancels.
"%~dp0understory.exe" OPTION
if errorlevel 1 echo Something went wrong. Please send the benchmark log if there is one.
echo.
pause
'@
$readme = @'
understory benchmark, version COMMIT

Measures how fast this PC draws WHAT.
Needs 64-bit Windows 10 or 11 and a graphics card with DirectX 12 or Vulkan.
There is nothing to install.

1. Unzip the whole folder. Don't run it from inside the zip.
2. Close other programs. A laptop may run on battery, with more than half left.
3. Double-click "START". Windows may warn about an unknown
   publisher, because the program isn't signed: choose "More info", then
   "Run anyway".
4. Leave the computer alone for up to five minutes. Don't cover or
   minimise the picture. It closes by itself. Escape cancels.
5. Send back the new text file in this folder. Its name starts with
   "KIND" and has the date and time in it. If it isn't there, the text
   window says where it was saved.

If Windows blocks the program: delete the unzipped folder, right-click the zip,
choose Properties, tick "Unblock" if it is there, press OK and unzip it again.

The file says which processor, graphics card and driver this PC has, whether it
was plugged in, and how long things took. It has no names of people or
computers and no folder names. The program sends nothing over the network.
'@
# Set-Content would use the PC's own encoding, and Git may have changed the line
# ends in this script.
function Write-Text($File, $Text) {
    $text = ($Text -replace "`r", "") -replace "`n", "`r`n"
    [IO.File]::WriteAllText($File, "$text`r`n", [Text.Encoding]::ASCII)
}

[void](New-Item -ItemType Directory -Force $Output)
# Named files, so that logs from trying it out never get into a zip.
function New-Zip($Folder, $ZipName, $Names) {
    $zip = Join-Path (Resolve-Path $Output).Path "$ZipName.zip"
    Compress-Archive ($Names | ForEach-Object { "$Folder\$_" }) $zip -Force
    Write-Output "Made $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
}
$version = $name -replace "understory-benchmark-", ""
$readme = $readme -replace "COMMIT", $version
function Get-Readme($Start, $Kind, $What) {
    $readme -creplace "START", $Start -creplace "KIND", $Kind -creplace "WHAT", $What
}
$hills = "a forest world that is still only bare hills"

$folder = "$target\$name-shadow"
[void](New-Item -ItemType Directory -Force "$folder\data")
Copy-Item $exe "$folder\understory.exe" -Force
Copy-Item $data "$folder\data" -Force
Write-Text "$folder\Run shadow benchmark.bat" ($bat -creplace "OPTION", "--shadow-benchmark")
$what = "a forest with four kinds of shadows"
Write-Text "$folder\README.txt" (Get-Readme "Run shadow benchmark.bat" "shadow-benchmark" $what)
$names = "understory.exe", "Run shadow benchmark.bat", "README.txt", "data"
New-Zip $folder "understory-shadow-benchmark-$version" $names
if ($OnlyShadows) { return }

$folder = "$target\$name"
[void](New-Item -ItemType Directory -Force $folder)
Copy-Item $exe "$folder\understory.exe" -Force
Write-Text "$folder\Run benchmark.bat" ($bat -creplace "OPTION", "--benchmark")
Write-Text "$folder\README.txt" (Get-Readme "Run benchmark.bat" "benchmark" $hills)
New-Zip $folder $name @("understory.exe", "Run benchmark.bat", "README.txt")

$folder = "$target\$name-single"
[void](New-Item -ItemType Directory -Force $folder)
Copy-Item $exe "$folder\understory-benchmark.exe" -Force
Write-Text "$folder\README.txt" (Get-Readme "understory-benchmark.exe" "benchmark" $hills)
New-Zip $folder "understory-benchmark-single-$version" @("understory-benchmark.exe", "README.txt")

$folder = "$target\$name-tree"
[void](New-Item -ItemType Directory -Force $folder)
Copy-Item $exe "$folder\understory-tree-benchmark.exe" -Force
$what = "200,000 trees, in six different ways"
Write-Text "$folder\README.txt" (Get-Readme "understory-tree-benchmark.exe" "tree-benchmark" $what)
New-Zip $folder "understory-tree-benchmark-$version" @("understory-tree-benchmark.exe", "README.txt")
