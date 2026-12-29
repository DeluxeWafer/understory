<#
Makes benchmarks for a Windows PC without Rust or anything else installed. Each is one
program that holds its data files and starts by itself with a double-click:

    powershell -ExecutionPolicy Bypass -File tools/harness/package_benchmark.ps1 branch

Without a name it makes "all": one program that runs every benchmark in a row, about half
an hour, and leaves one log. The others are ground, tree, shadow, branch and quality,
and "game" makes the game itself. They go to
../understory-builds, outside the repository, each also as a smaller zip to send. The
ones but for ground need files from the baker, which are not in the repository.
Commit first: the log names the commit, and with uncommitted changes that would
point to the wrong code. To try things out anyway, add -AllowUncommitted. The
first build takes about a minute.
#>
param(
    [ValidateSet("all", "ground", "tree", "shadow", "branch", "quality", "game")]
    [string[]]$Benchmarks = @("all"),
    [string]$Output = "$PSScriptRoot/../../../understory-builds",
    [switch]$AllowUncommitted
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path

$changes = git -C $root status --porcelain
if ($LASTEXITCODE) { throw "git doesn't work here" }
if ($changes -and !$AllowUncommitted) { throw "There are uncommitted changes. Commit them first." }
$commit = git -C $root rev-parse --short=12 HEAD
$version = $commit
if ($changes) { $version += "-uncommitted" }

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

[void](New-Item -ItemType Directory -Force $Output)
$Output = (Resolve-Path $Output).Path
foreach ($benchmark in $Benchmarks) {
    $option = switch ($benchmark) {
        "all" { "--laptop-test" }
        "game" { "--game" }
        "ground" { "--benchmark" }
        default { "--$benchmark-benchmark" }
    }
    $name = switch ($benchmark) {
        "all" { "laptop-test" }
        "game" { "game" }
        default { "$benchmark-benchmark" }
    }
    $package = "$Output\understory-$name-$version"
    # The program attaches the files and the option to a copy of itself: see package.rs.
    & $exe --pack $option "$package.exe"
    if ($LASTEXITCODE) { throw "packing the $benchmark benchmark failed" }
    Compress-Archive "$package.exe" "$package.zip" -Force
    foreach ($file in "$package.exe", "$package.zip") {
        Write-Output "Made $file ($([math]::Round((Get-Item $file).Length / 1MB, 1)) MB)"
    }
}
