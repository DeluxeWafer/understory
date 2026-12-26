<#
Compares fixed views in every setting with the best one: see docs/PARITY.md. It takes
about four minutes, plus the build, and opens a window that has to stay visible.

    powershell -ExecutionPolicy Bypass -File tools/harness/parity_test.ps1

The exit code is 0 if every setting passes. The log and its pictures are beside the
program. The test needs two files from the baker, which are not in the repository.
#>
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path
cargo run --release -p game --manifest-path "$root\Cargo.toml" -- --parity-test
exit $LASTEXITCODE
