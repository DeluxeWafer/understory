<#
Drives the real game window and checks that it survives. Windows only.

    cargo build -p game
    powershell -ExecutionPolicy Bypass -File tools/harness/window_test.ps1

Takes about a minute and a half. On each backend it checks that the window opens inside
the usable screen area, shows the frame graph in the top-left corner with sky
and ground behind it, flies after a click, gives the mouse back on Escape
without closing, opens and closes the menu with F1, changes a colour and the
scene's resolution and jumps to another place from the menu, has a
minimum size, survives resizing, minimising and maximising, idles while
minimised, exits cleanly and reports plausible GPU timings. Messages go only to
the window it starts, but don't use the mouse meanwhile: the game holds it for a
second per run. Exits with code 1 if any check fails.
#>
param(
    [string]$Exe = "$PSScriptRoot/../../target/debug/game.exe",
    [string[]]$Backends = @("vulkan", "dx12"),
    # Must match BACKGROUND in crates/game/src/main.rs.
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
    struct MinMaxInfo { public int A, B, MaxWidth, MaxHeight, MaxX, MaxY, MinWidth, MinHeight, MaxDragWidth, MaxDragHeight; }
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, ref MinMaxInfo info);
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

    static Bitmap Capture(IntPtr window) {
        Rect r; GetClientRect(window, out r);
        if (r.Right < 4 || r.Bottom < 4) return null;
        var image = new Bitmap(r.Right, r.Bottom);
        using (var graphics = Graphics.FromImage(image)) {
            var target = graphics.GetHdc();
            PrintWindow(window, target, 3); // 3 = drawing area only, including GPU content
            graphics.ReleaseHdc(target);
        }
        return image;
    }

    // The smallest drawing area, in physical pixels, that dragging the border
    // allows. Windows asks the window the same question when a drag starts.
    // MoveWindow ignores this limit, so it can't be used to check it.
    public static int[] SmallestDrag(IntPtr window) {
        MinMaxInfo info = new MinMaxInfo();
        SendMessage(window, 0x24, IntPtr.Zero, ref info); // WM_GETMINMAXINFO
        Rect outer, inner; GetWindowRect(window, out outer); GetClientRect(window, out inner);
        return new[] {
            info.MinWidth - (outer.Right - outer.Left - inner.Right),
            info.MinHeight - (outer.Bottom - outer.Top - inner.Bottom)
        };
    }

    // How many of the pixels right of the frame graph, sampled every 4 pixels,
    // have the colour of an egui panel.
    public static int PanelPixels(IntPtr window) {
        using (var image = Capture(window)) {
            if (image == null) return -1;
            var panel = Color.FromArgb(0x1b, 0x1b, 0x1b);
            var count = 0;
            for (var y = 0; y < image.Height; y += 4)
                for (var x = 440; x < image.Width; x += 4)
                    if (image.GetPixel(x, y) == panel) count++;
            return count;
        }
    }

    // A number that changes when the lower half of the picture does. The frame
    // graph, which always changes, is in the upper half or left of this.
    public static int Ground(IntPtr window) {
        using (var image = Capture(window)) {
            if (image == null) return 0;
            var hash = 17;
            for (var y = image.Height / 2; y < image.Height; y += 4)
                for (var x = 440; x < image.Width; x += 4)
                    hash = unchecked(hash * 31 + image.GetPixel(x, y).ToArgb());
            return hash;
        }
    }

    // The colours near the top-right corner (sky), the bottom-right corner
    // (ground) and the top-left corner (graph), as "rrggbb rrggbb rrggbb".
    public static string Colours(IntPtr window) {
        using (var image = Capture(window)) {
            if (image == null) return "nothing to read";
            return image.GetPixel(image.Width - 3, 3).Name.Substring(2) + " "
                + image.GetPixel(image.Width - 3, image.Height - 3).Name.Substring(2) + " "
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
    $sky, $ground, $graph = $seen -split " "
    Assert-That $Name ($sky -eq $Colour) "the sky is $sky"
    Assert-That "$Name, with the ground" ($ground -ne $sky) "the bottom-right corner is $ground, like the sky"
    Assert-That "$Name, with the frame graph" ($graph -ne $sky) "the top-left corner is $graph, like the sky"
}

# Presses and releases a key. Scan codes above 0xFF are the "extended" keys.
function Send-Key($Key, $ScanCode, $Times = 1) {
    foreach ($i in 1..$Times) {
        $code = [long]$ScanCode * 0x10000 + 1
        [void][GameWindow]::PostMessage($window, 0x100, [IntPtr]$Key, [IntPtr]$code)
        [void][GameWindow]::PostMessage($window, 0x101, [IntPtr]$Key, [IntPtr]($code + 0xC0000000L))
        Start-Sleep -Milliseconds 40 # A few frames, so that each press counts.
    }
}
function Send-F1 { Send-Key 0x70 0x3B }
function Send-Escape { Send-Key 0x1B 0x01 }
# Presses the left mouse button. Where doesn't matter while no panel is open.
function Send-Click {
    [void][GameWindow]::PostMessage($window, 0x201, [IntPtr]1, [IntPtr]0)
    [void][GameWindow]::PostMessage($window, 0x202, [IntPtr]0, [IntPtr]0)
    Start-Sleep -Milliseconds 100
}
# Holds W for a moment. Returns whether the view of the ground changed.
function Test-Flying {
    $before = [GameWindow]::Ground($window)
    [void][GameWindow]::PostMessage($window, 0x100, [IntPtr]0x57, [IntPtr]0x110001)
    Start-Sleep -Milliseconds 200
    [void][GameWindow]::PostMessage($window, 0x101, [IntPtr]0x57, [IntPtr]0xC0110001L)
    Start-Sleep -Milliseconds 50
    [GameWindow]::Ground($window) -ne $before
}

$minimise = 6; $maximise = 3; $restore = 9
$log = [IO.Path]::GetTempFileName()
$oldBackend = $env:WGPU_BACKEND; $oldLog = $env:RUST_LOG
$env:RUST_LOG = "warn,platform=info,game=info,profiler=debug"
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
            $ready = 0
            for ($i = 0; $i -lt 50 -and !$ready; $i++) {
                Start-Sleep -Milliseconds 200
                $ready = @(Get-Content $log | Where-Object { $_ -match "ground ready" }).Count
            }
            Assert-That "makes the ground" ($ready -gt 0) "it isn't ready after 10 s"
            Start-Sleep 3 # The ground goes to the GPU over about 60 frames.
            Assert-That "opens inside the usable screen area" ([GameWindow]::InsideUsableArea($window)) "part of it is out of reach"
            Assert-Drawing "draws after opening"
            # Must match MIN_SIZE in crates/platform/src/window.rs. Display
            # scaling only makes it larger, on screens at least 300 wide.
            $width, $height = [GameWindow]::SmallestDrag($window)
            Assert-That "can't be dragged smaller than 240 x 1" ($width -ge 240 -and $height -ge 1) "the limit is $width x $height"
            Write-Output "  info  smallest drag: $width x $height"

            Assert-That "W does nothing before a click" (!(Test-Flying)) "the view changed"
            Send-Click
            Assert-That "W flies after a click" (Test-Flying) "the view stayed the same"
            Send-Escape; Start-Sleep -Milliseconds 200
            $game.Refresh()
            Assert-That "the first Escape doesn't exit" (!$game.HasExited) "the game has exited"
            Assert-That "the first Escape stops flying" (!(Test-Flying)) "the view changed"

            Send-Click
            Send-F1; Start-Sleep -Milliseconds 500
            $pixels = [GameWindow]::PanelPixels($window)
            Assert-That "F1 opens the menu" ($pixels -gt 100) "$pixels pixels changed"
            # Change a value with the keyboard: posted mouse messages don't work,
            # because Windows reports that the real mouse is somewhere else.
            # Tab: the arrow that folds the menu away, its title bar, the first tab,
            # "Foliage and debris", "Lighting"
            Send-Key 0x09 0x0F 5
            Send-Key 0x20 0x39         # Space
            # Tab: "World", "Used to the light", three sliders with their numbers,
            # "As it was", "Shadows", the mist, "Light of sky, shade and leaves",
            # "Colour of the horizon"
            Send-Key 0x09 0x0F 13
            Send-Key 0x20 0x39
            Start-Sleep -Milliseconds 300
            $before = ([GameWindow]::Colours($window) -split " ")[0]
            Send-Key 0x09 0x0F 2       # Tab: red slider, its number
            Send-Key 0x26 0x148 10     # Up
            Start-Sleep -Milliseconds 200
            $after = ([GameWindow]::Colours($window) -split " ")[0]
            Assert-That "the menu changes the colour of the horizon" ($after -ne $before) "it stayed $before"
            Send-Key 0x28 0x150 10     # Down, back to where it was
            # Tab: green and blue with their numbers, "Reset", then from the start
            # again to the last tab, "World"
            Send-Key 0x09 0x0F 11
            Send-Key 0x20 0x39; Start-Sleep -Milliseconds 300
            $before = [GameWindow]::Ground($window)
            # Tab: speed, its number, "Walk", "Vault site 1", "Bagby Hot Springs"
            Send-Key 0x09 0x0F 5
            Send-Key 0x20 0x39; Start-Sleep -Milliseconds 200
            Assert-That "the menu jumps to another place" ([GameWindow]::Ground($window) -ne $before) "the view stayed the same"
            # The checks further down need the view from the start: elsewhere there
            # may be a hillside where they look for the sky.
            $far = [GameWindow]::Ground($window)
            Send-Key 0x25 0x14B 1      # Left: "Vault site 1", where the game starts
            Send-Key 0x20 0x39; Start-Sleep -Milliseconds 200
            Assert-That "the menu jumps back" ([GameWindow]::Ground($window) -ne $far) "the view stayed the same"
            # Tab: two more places, three parts that are folded away, then from the
            # start again to "Video settings"
            Send-Key 0x09 0x0F 8
            Send-Key 0x20 0x39; Start-Sleep -Milliseconds 200
            # Tab: the other tabs, three qualities, "Window size", 82%
            Send-Key 0x09 0x0F 8
            Send-Key 0x20 0x39
            $upscaled = 0
            for ($i = 0; $i -lt 15 -and !$upscaled; $i++) { # The log has a reading every second.
                Start-Sleep -Milliseconds 200
                $upscaled = @(Get-Content $log | Where-Object { $_ -match "GPU POST: " }).Count
            }
            Assert-That "the menu changes the resolution" ($upscaled -gt 0) "nothing was upscaled"
            Send-F1; Start-Sleep -Milliseconds 300
            Send-Key 0xC0 0x29; Start-Sleep -Milliseconds 300
            $pixels = [GameWindow]::PanelPixels($window)
            Assert-That "backtick opens the menu" ($pixels -gt 100) "$pixels pixels changed"
            Send-F1; Start-Sleep -Milliseconds 300
            $pixels = [GameWindow]::PanelPixels($window)
            Assert-That "F1 closes the menu" ($pixels -eq 0) "$pixels pixels are a panel's"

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
        # A wrong timestamp shows up as a frame that took days.
        $worst = Get-Content $log | ForEach-Object { if ($_ -match "GPU TOTAL: .*worst ([\d.]+) ms") { [double]$Matches[1] } } |
            Measure-Object -Maximum
        Assert-That "GPU timings are plausible" ($worst.Count -gt 0 -and $worst.Maximum -lt 1000) "$($worst.Count) readings, worst $($worst.Maximum) ms"
        Get-Content $log | Where-Object { $_ -match "GPU:|ERROR|Error:|panicked" } | ForEach-Object { "  log   $_" }
    }
}
finally {
    $env:WGPU_BACKEND = $oldBackend; $env:RUST_LOG = $oldLog
    Remove-Item $log -ErrorAction SilentlyContinue
}
if ($script:failures) { Write-Output "$($script:failures) check(s) failed"; exit 1 }
Write-Output "All checks passed"
