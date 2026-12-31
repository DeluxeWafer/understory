# Lets the ground lab make all places on all slopes, for `baker ground`. Needs Chrome.
#
# powershell -ExecutionPolicy Bypass -File tools/ground_lab/export.ps1 [-To <folder>] [-Places 6,7]
param([string]$To = "$PSScriptRoot/../../assets/experiments/ground_lab", [int]$AtOnce = 6, [int[]]$Places = 0..9)
$ErrorActionPreference = 'Stop'

$chrome = @("$env:ProgramFiles", "${env:ProgramFiles(x86)}", "$env:LOCALAPPDATA") |
    ForEach-Object { "$_/Google/Chrome/Application/chrome.exe" } |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $chrome) { throw 'Chrome is not installed.' }
New-Item -ItemType Directory -Force $To | Out-Null
$To = (Resolve-Path $To).Path
$page = 'file:///' + ((Resolve-Path "$PSScriptRoot/index.html").Path -replace '\\', '/')
$work = Join-Path ([IO.Path]::GetTempPath()) ("ground_lab_" + [guid]::NewGuid())
New-Item -ItemType Directory $work | Out-Null

$running = @()
$failed = 0
# Takes the page that a browser has written, once it is done.
function Save-Export($job) {
    $job.Process.WaitForExit()
    # Parts of the browser can hold the file for a moment longer.
    foreach ($try in 1..50) {
        try { $text = [IO.File]::ReadAllText($job.Page); break } catch { Start-Sleep -Milliseconds 200 }
    }
    $from = $text.IndexOf('&lt;&lt;')
    $end = $text.IndexOf('&gt;&gt;')
    if ($from -lt 0 -or $end -lt $from) { Write-Host "$($job.Name): the lab gave no answer"; $script:failed++; return }
    $bytes = [Convert]::FromBase64String($text.Substring($from + 8, $end - $from - 8))
    [IO.File]::WriteAllBytes((Join-Path $To "$($job.Name).ground"), $bytes)
    $facts = [regex]::Match($text.Substring(0, 400), 'data-pairs="([^"]*)"').Groups[1].Value
    Write-Host "$($job.Name): pairs that overlap, still falling, sticks and triangles on 1 m2: $facts"
}
try {
    # After the seven places come loose leaves, bark and cones, which the game strews over them.
    foreach ($place in $Places) {
        # The game has fine red debris, the ground under broad leaves and loose pieces only as they are on level ground.
        foreach ($slope in $(if ($place -ge 5) { 0 } else { 0..2 })) {
            if ($running.Count -ge $AtOnce) { Save-Export $running[0]; $running = @($running | Select-Object -Skip 1) }
            $name = "$place-$slope"
            $arguments = @('--headless', '--disable-gpu', '--no-first-run', "--user-data-dir=`"$work\$name`"",
                '--virtual-time-budget=1000', '--dump-dom', "`"$page#export=$place,$slope`"")
            $process = Start-Process $chrome $arguments -PassThru -WindowStyle Hidden `
                -RedirectStandardOutput "$work\$name.html" -RedirectStandardError "$work\$name.txt"
            $running += @{ Process = $process; Page = "$work\$name.html"; Name = $name }
        }
    }
    foreach ($job in $running) { Save-Export $job }
} finally {
    Start-Sleep -Milliseconds 500
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($failed) { throw "$failed are missing" }
