# Changelog

Newest entry last. The format is defined in `CLAUDE.md`.

## 2026-12-22: Cargo workspace (feat/workspace-setup)
What changed: Created the workspace with 12 crates (10 in `crates/`, 2 in `tools/`), each holding a placeholder and one passing test. Added a Rust `.gitignore`, this changelog and the glossary.
Why: Gives every later feature a home, with the build and test routine working before there is real code.
Measured: Nothing to measure; no engine stage exists yet.
Concepts: crate, workspace (plus the supporting terms package, library/binary, unit test, lock file)
Unsafe / new dependencies: none

## 2026-12-22: Move CLAUDE.md to the project root (feat/workspace-setup)
What changed: Moved `docs/CLAUDE.md` to `CLAUDE.md`, contents unchanged.
Why: Claude Code loads it automatically at the start of a session only from the root.
Measured: Nothing to measure; no code changed.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-22: First window (feat/first-window)
What changed: `cargo run -p game` opens a resizable window filled with dark green every frame. Escape or the close button exits, and minimising pauses drawing. The GPU and graphics backend are logged at startup. `platform` owns the window and GPU, `render` clears the screen, and `game` picks the colour.
Why: First step of P0. Everything drawn later goes through this frame loop.
Settings to know about: the graphics driver's validation layer is off unless `WGPU_VALIDATION=1` is set, because the one in the installed Vulkan SDK (1.3.290) crashes on the second frame. DirectX 12 uses the FXC shader compiler, because wgpu otherwise picked up the SDK's `dxcompiler.dll` and failed to start. `WGPU_BACKEND=dx12` or `vulkan` forces a backend.
Measured: No stage timings against budget yet, because the profiler doesn't exist. On the reference PC, debug build, total process CPU was 47-78 ms over 2 s with the window visible and 0 ms minimised. Resize, minimise, maximise and both exits passed on Vulkan and DirectX 12. Not yet built or run on Linux or the Steam Deck.
Concepts: event loop, trait (plus the supporting terms backend, render pass, sRGB and linear colour, surface, validation layer, vsync)
Unsafe / new dependencies: no unsafe. New: winit 0.30.13 (Apache-2.0); wgpu 31.0.1, pollster 1.0.3, log 0.4.35 and env_logger 0.11.13 (all MIT or Apache-2.0)

## 2026-12-22: Fit the window to the monitor (feat/first-window)
What changed: The window opens at no more than 80% of the primary monitor's width and height, keeping its proportions, and is centred with its title bar included. Screens with enough room still get the full requested size. The limit applies only when the window opens.
Why: 1280 x 720 at 125% display scaling is 1600 x 900 real pixels, so on a 1366 x 768 screen the bottom edge was out of reach.
Measured: No engine stage affected. On the reference PC the window's bottom edge is at 714, and the taskbar starts at 718. Resize, minimise and exit checks still pass on Vulkan and DirectX 12. On Wayland (Linux) the primary monitor is unknown, so the limit isn't applied there.
Concepts: logical and physical pixels
Unsafe / new dependencies: none

## 2026-12-22: Window test script and notes for the rest of P0 (feat/window-test-script)
What changed: Added `tools/harness/window_test.ps1`, which drives the real game window on Vulkan and DirectX 12 and reports pass or fail. How to run it is at the top of the file. No engine code changed.
Why: An earlier version of it found both startup failures in the first window, which the unit tests had missed. Run it after changing the window or GPU setup.
Notes for later sessions (suggestions, not decisions):
- Measuring at 1080p: the reference PC's screen currently reports 1366 x 768, about half the pixels of 1920 x 1080, so timings taken in a window there look better than they should against the reference budget. Suggestion: have the profiler measure drawing to an off-screen 1920 x 1080 image.
- Validation layer: Vulkan SDK 1.4.370 is now installed, and the window test passes with its validation layer on (`WGPU_VALIDATION=1`), so the 1.3.290 crash is gone. The layer is still off by default in `instance_settings` (`crates/platform/src/gpu.rs`). Suggestion: turn it back on for debug builds.
- Order for the rest of P0: build the profiler and frame-time graph first, so that everything after it gets measured, then the debug panel with the clear-colour slider, and the RenderDoc capture.
Measured: No engine stage affected.
Concepts: none
Unsafe / new dependencies: none. The script calls Windows functions through PowerShell and is not part of the game.
