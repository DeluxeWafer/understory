<#
Drives the real game window and checks that it survives. Windows only.

    cargo build -p game
    powershell -ExecutionPolicy Bypass -File tools/harness/window_test.ps1

Takes about a minute. On each backend it checks that the window opens inside
the usable screen area, shows the frame graph in the top-left corner and one
even colour elsewhere, survives resizing, minimising
and maximising, idles while minimised, and exits cleanly. Messages go only to
the window it starts. Exits with code 1 if any check fails.
#>
param(
    [string]$Exe = "$PSScriptRoot/../../target/debug/game.exe",
    [string[]]$Backends = @("vulkan", "dx12"),
    # Must match BACKGROUND in crates/game/src/main.rs. Pass "" to accept any
    # colour, for when the game draws more than a plain background.
    [string]$Colour = "103819"
)
$ErrorActionPreference = "Stop"

Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

public static class GameWindow {
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr target, uint flags);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr window, int x, int y, int width, int height, bool repaint);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();

    public static bool InsideUsableArea(IntPtr window) {
        Rect r; GetWindowRect(window, out r);
        return Screen.FromHandle(window).WorkingArea.Contains(Rectangle.FromLTRB(r.Left, r.Top, r.Right, r.Bottom));
    }

    // The colours at the centre, near the bottom-right corner and near the
    // top-left corner, as "rrggbb rrggbb rrggbb".
    public static string Colours(IntPtr window) {
        Rect r; GetClientRect(window, out r);
        if (r.Right < 4 || r.Bottom < 4) return "nothing to read";
        using (var image = new Bitmap(r.Right, r.Bottom)) {
            using (var graphics = Graphics.FromImage(image)) {
                var target = graphics.GetHdc();
                PrintWindow(window, target, 3); // 3 = drawing area only, including GPU content
                graphics.ReleaseHdc(target);
            }
            return image.GetPixel(r.Right / 2, r.Bottom / 2).Name.Substring(2) + " "
                + image.GetPixel(r.Right - 3, r.Bottom - 3).Name.Substring(2) + " "
                + image.GetPixel(3, 3).Name.Substring(2);
        }
    }
}
'@
[void][GameWindow]::SetProcessDPIAware()

$script:failures = 0
function Assert-That($Name, $Passed, $Detail) {
    if ($Passed) { Write-Output "  ok    $Name" }
    else { $script:failures++; Write-Output "  FAIL  $Name ($Detail)" }
}
function Assert-Drawing($Name) {
    $game.Refresh()
    if ($game.HasExited) { Assert-That $Name $false "the game has exited"; return }
    $seen = [GameWindow]::Colours($window)
    if ($seen -eq "nothing to read") { Assert-That $Name $false $seen; return }
    $centre, $corner, $graph = $seen -split " "
    $expected = if ($Colour) { "$Colour $Colour" } else { "$centre $corner" }
    Assert-That $Name ("$centre $corner" -eq $expected) "saw $centre $corner"
    Assert-That "$Name, with the frame graph" ($graph -ne $centre) "the top-left corner is $graph, like the rest"
}

$minimise = 6; $maximise = 3; $restore = 9
$log = [IO.Path]::GetTempFileName()
$oldBackend = $env:WGPU_BACKEND
$runs = foreach ($backend in $Backends) { foreach ($exit in "Escape", "close button") { , @($backend, $exit) } }
try {
    foreach ($run in $runs) {
        $backend, $exit = $run
        Write-Output "$backend, exiting with $exit"
        $env:WGPU_BACKEND = $backend
        $game = Start-Process $Exe -PassThru -RedirectStandardError $log
        $null = $game.Handle # Without this, ExitCode stays empty.
        try {
            for ($i = 0; $i -lt 50 -and !$game.HasExited -and $game.MainWindowHandle -eq 0; $i++) {
                Start-Sleep -Milliseconds 200; $game.Refresh()
            }
            if ($game.HasExited -or $game.MainWindowHandle -eq 0) {
                Assert-That "opens a window" $false "exited: $($game.HasExited), code: $($game.ExitCode)"
                Get-Content $log | ForEach-Object { "  log   $_" }
                continue
            }
            $window = $game.MainWindowHandle
            Start-Sleep 1
            Assert-That "opens inside the usable screen area" ([GameWindow]::InsideUsableArea($window)) "part of it is out of reach"
            Assert-Drawing "draws after opening"

            foreach ($i in 1..60) {
                [void][GameWindow]::MoveWindow($window, 50, 50, 300 + $i * 17, 200 + ($i * 37) % 700, $true)
                Start-Sleep -Milliseconds 15
            }
            Start-Sleep -Milliseconds 500
            Assert-Drawing "draws after 60 quick resizes"

            [void][GameWindow]::MoveWindow($window, 50, 50, 1, 1, $true) # No drawing area left.
            Start-Sleep -Milliseconds 300
            [void][GameWindow]::MoveWindow($window, 50, 50, 900, 600, $true)
            foreach ($i in 1..5) {
                [void][GameWindow]::ShowWindow($window, $minimise); Start-Sleep -Milliseconds 100
                [void][GameWindow]::ShowWindow($window, $restore); Start-Sleep -Milliseconds 100
            }
            [void][GameWindow]::ShowWindow($window, $minimise)
            Start-Sleep -Milliseconds 500
            $game.Refresh(); $before = $game.TotalProcessorTime
            Start-Sleep 1
            $game.Refresh(); $used = ($game.TotalProcessorTime - $before).TotalMilliseconds
            Assert-That "idles while minimised" (!$game.HasExited -and $used -lt 100) "$used ms of CPU in 1 s, exited: $($game.HasExited)"

            [void][GameWindow]::ShowWindow($window, $maximise); Start-Sleep -Milliseconds 700
            Assert-Drawing "draws when maximised"
            [void][GameWindow]::ShowWindow($window, $restore); Start-Sleep -Milliseconds 700
            Assert-Drawing "draws when restored"

            if ($exit -eq "Escape") { [void][GameWindow]::PostMessage($window, 0x100, [IntPtr]27, [IntPtr]0x10001) }
            else { [void][GameWindow]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
            $exited = $game.WaitForExit(5000)
            Assert-That "exits cleanly" ($exited -and $game.ExitCode -eq 0) "exited: $exited, code: $($game.ExitCode)"
        }
        finally {
            if (!$game.HasExited) { $game.Kill(); $game.WaitForExit() }
        }
        Get-Content $log | Where-Object { $_ -match "GPU:|ERROR|Error:|panicked" } | ForEach-Object { "  log   $_" }
    }
}
finally {
    $env:WGPU_BACKEND = $oldBackend
    Remove-Item $log -ErrorAction SilentlyContinue
}
if ($script:failures) { Write-Output "$($script:failures) check(s) failed"; exit 1 }
Write-Output "All checks passed"
