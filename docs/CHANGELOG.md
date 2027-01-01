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

## 2026-12-22: Frame-time graph and Tracy timing (feat/frame-graph)
What changed: The game shows a panel in the top-left corner with a table of timings (average and worst over 60 frames, next to the budget) and a graph of the last 200 frames. A row over budget turns red and gets a "!". `profiler` now holds the full budget table from `CLAUDE.md`, times CPU work, and times GPU work with timestamp queries that are read a few frames later. Building with `--features tracy` also sends zones and plots to the Tracy viewer. `platform` announces each phase of a frame, and `tools/harness/window_test.ps1` checks that the panel appears.
Why: P0 needs the graph, and everything built after this can be measured against its budget.
How to use Tracy: `cargo run -p game --release --features tracy`, then connect Tracy 0.15.0 (the version must match) to 127.0.0.1.
Settings to know about:
- The FRAME row and the bars turn red above 1.5 times the budget (24.9 ms), not above 16.6 ms. With vsync at 60 Hz, frames are 16.67 ms apart even when idle, so the plain budget would always be red. CPU and GPU work use the exact budgets.
- Budgets are always the reference machine's for now (`Tier::Reference` in `crates/game/src/main.rs`). The Deck needs `Tier::Floor`.
- `RUST_LOG=profiler=debug` prints the table once a second.
Measured: reference PC, release build, 1092 x 614 window, so not at 1080p. Ranges are the averages of the last second on Vulkan and DirectX 12.
- Render prep (CPU): 0.18 ms vs 1.0. UI (GPU, the panel itself): 0.004-0.009 ms vs 0.3. Lighting/sky (GPU, the background clear): 0.03-0.06 ms vs 2.0.
- MISS: render prep takes 8-13 ms on one frame in the first second, when the panel's GPU pipeline is created.
- MISS: a debug build averages 0.95 ms for render prep and peaks at 1.1 ms, so its row is red. Judge budgets on release builds.
- DirectX 12 missed one screen refresh (33 ms) in each of two runs of 7-9 s. CPU and GPU work in that second were normal in the run checked, so the cause is unknown.
- Not run on Linux or the Steam Deck.
Known gaps: GPU times are plots in Tracy, not zones on its timeline. wgpu makes one small memory allocation per frame for the GPU timing callback, on top of those it already makes for each frame.
Concepts: timestamp query, zone (plus the supporting terms Cargo feature, ring buffer, shader, Tracy)
Unsafe / new dependencies: no unsafe of our own. New, only with `--features tracy`: tracy-client 0.19.1 (MIT or Apache-2.0) and its tracy-client-sys 0.31.0 (MIT or Apache-2.0, and BSD-3-Clause), which compiles Tracy's C++ code. Approved by Ales.

## 2026-12-22: Debug panel with background colour sliders (feat/clear-color-slider)
What changed: F1 opens and closes a debug panel, made with egui. Its first contents are red, green and blue sliders for the background colour, and a Reset button. `debug_ui` connects egui to our window and GPU, including our own drawing code (`renderer.rs`), and `game` decides what is in the panel. `platform` now passes window events on to the program. If the panel is using the keyboard, Escape goes to the panel instead of closing the game. The profiler adds up several render passes in one stage, because the graph and the panel both count as UI.
Why: P0 needs one small feature taken from request to committed code, and later features need tuning panels.
Fixed: GPU timings on Vulkan were sometimes an earlier frame's, or zeros. This was in the frame graph from the start (14-17 bad frames in about 200) and could make GPU TOTAL show 31 days. The cause is a missing barrier in wgpu 31.0.1. The workaround is explained in `end_frame` in `crates/profiler/src/gpu_timer.rs`, and gave 0 bad frames in the same test. DirectX 12 showed no sign of it.
Why our own drawing code: egui-wgpu 0.38.1 needs wgpu 30 and we use 31. It can replace `renderer.rs` once it supports our version.
Measured: reference PC, release build, 1920 x 1080. One-second averages on Vulkan and DirectX 12.
- Render prep (CPU): 0.16-0.19 ms with the panel closed, 0.31-0.34 ms open, vs 1.0.
- UI (GPU): 0.003-0.009 ms closed, 0.007-0.022 ms open, vs 0.3.
- Lighting/sky (GPU, the background clear): 0.03-0.04 ms vs 2.0.
- MISS: the first time the panel opens, one frame needs 4-20 ms of render prep, to set up egui, its font and a GPU pipeline.
- MISS: the 7-13 ms frame at startup is still there.
- Not run on Linux or the Steam Deck.
Known gaps: egui allocates memory every frame while the panel is open (rule 6). It costs nothing while closed, so measure with it closed. A new colour appears one frame after the slider moves.
Tests: `window_test.ps1` now opens and closes the panel, changes the colour through it with the keyboard, and checks that GPU timings are plausible. A mouse drag is tested only without a window, so try one by hand.
Concepts: immediate-mode UI, closure (plus the supporting term barrier)
Unsafe / new dependencies: no unsafe. New: egui 0.38.1 and egui-winit 0.38.1 (MIT or Apache-2.0), with 37 smaller crates on Windows, all permissively licensed. egui's built-in fonts are under the OFL and Ubuntu font licences. Approved by Ales.

## 2026-12-22: Backtick also opens the debug panel (feat/clear-color-slider)
What changed: The backtick key (`), usually left of the 1, opens and closes the debug panel. F1 still works.
Why: Chromebook keyboards have no F1 key.
Measured: No engine stage affected.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-22: RenderDoc capture (feat/clear-color-slider)
What changed: Nothing in the code. Captured one frame of the debug build with RenderDoc 1.47 on Vulkan and on DirectX 12, and reopened both captures. Each shows the "clear screen", "frame graph" and "debug panels" passes by name, and the finished image.
Why: The last part of P0's exit test.
How to capture a frame:
1. Run `cargo build -p game`. Use the debug build: release builds leave out the pass names unless `WGPU_DEBUG=1` is set.
2. In RenderDoc's Launch Application tab, set Executable Path to `target/debug/game.exe` and press Launch.
3. With the game running, press "Capture Frame(s) Immediately" in the tab that appears, or F12 in the game window.
4. Double-click the capture's thumbnail. The Event Browser lists the passes, and the Texture Viewer shows the image as it is built up.
Measured: No engine stage affected. Timings taken while running under RenderDoc don't count.
Concepts: frame capture
Unsafe / new dependencies: none

## 2026-12-22: Start P1 (feat/start-p1)
What changed: The current phase in `CLAUDE.md` is now P1, with its exit test copied from `docs/DESIGN.md`. No code changed.
Why: All three P0 exit tests passed and P0 is merged.
Measured: Nothing to measure; no code changed.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-22: Minimum window size (fix/minimum-window-size)
What changed: The window can no longer be dragged smaller than 240 x 1 logical pixels (`MIN_SIZE` in `crates/platform/src/window.rs`). On a monitor too small for that, the limit shrinks the same way the opening size does. `tools/harness/window_test.ps1` checks the limit.
Why: The window could be shrunk to a few pixels, narrower than its own title bar buttons.
Measured: No engine stage affected, so no timings were taken. On the reference PC, at 125% scaling, the limit is 300 x 1 real pixels, and the window test passes on Vulkan and DirectX 12. In Ubuntu 24.04 on WSL, fmt, clippy, the tests and the release build pass, and the game asks Wayland for the same 240 x 1 minimum.
Known problem, not ours: in WSL, resizing the window can end the game with "Io error: Broken pipe". WSL's display server (Weston, in WSLg 1.0.79) crashes when a program enlarges shared memory that is on screen, which winit's window borders do. A small test program without our code crashes it too. In WSL, use X11 instead: `env -u WAYLAND_DISPLAY cargo run --release -p game`.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-22: Free-fly camera over a test grid (feat/fly-camera)
What changed: The game shows a flat ground with grid lines every 1 m (grey) and every 100 m (orange), and a camera to fly over it.
- Click the scene to fly. WASD moves, the mouse or the arrow keys look around, and the mouse wheel or the - and = keys change the speed, from 1.4 to 1500 m/s. Escape gives the mouse back, and a second Escape quits. Opening the debug panel also gives the mouse back.
- The debug panel has a Camera window: position, speed, jumps to the far corner and back, and a switch to draw the scene at the window's size, 1920 x 1080 or 960 x 600. The background sliders are now folded up.
- `ecs` has `WorldPosition` (tile plus local offset). `render` has the camera, the grid, the depth buffer and the resolution switch. `platform` has a new update step before drawing, counted as GAME LOGIC, and mouse capture. The flying itself is in `game`.
Why: Terrain needs a way to look around, positions that stay precise across 15 km, and a way to measure at both target resolutions. The PC's screen is 1366 x 768, so 1080p has to be drawn off-screen.
Decisions Ales may want to change:
- Tiles are 256 m (`TILE_SIZE` in `crates/ecs/src/position.rs`), because f32 handles powers of two without rounding. Easy to change now, hard once terrain or saves depend on it.
- The world runs from 0 to 15,000 m along x and z, so the far corner is in tile 58, 58.
- The grid counts as the TERRAIN stage.
Fixed on the way: winit 0.30.13 passes on absolute mouse positions, which Chrome Remote Desktop sends, as if they were movement. The camera would have spun wildly. `crates/platform/src/mouse.rs` turns them back into movement. They stop at the edge of the remote screen, so use the arrow keys to turn further.
Measured: reference PC, release build, debug panel closed, view from 1.7 m with ground on about 60% of the picture. Ranges are one-second averages on Vulkan and DirectX 12, in ms.
- GPU at 1920 x 1080 vs the reference budget: terrain (grid) 0.038-0.040 vs 1.0. Lighting/sky (clear) 0.013-0.029 vs 2.0. Post (stretching to the window) 0.022-0.024 vs 1.5. UI 0.005-0.009 vs 0.3. Total 0.097-0.145 vs 16.6.
- GPU at 960 x 600: terrain 0.012-0.016, or 0.015-0.021 with ground on every pixel. Lighting/sky 0.006-0.025. Post 0.017-0.021. UI 0.003-0.014. Total 0.047-0.102.
- Steam Deck, ESTIMATED as 8 times the 960 x 600 times, vs the floor budget: terrain 0.1-0.2 vs 2.0. Lighting/sky 0.05-0.2 vs 4.0. Post 0.14-0.17 vs 3.5. UI 0.02-0.11 vs 0.5. Total 0.4-0.8 vs 33.3.
- CPU: game logic under 0.001 vs 1.0. Render prep 0.21-0.28 vs 1.0.
- MISS, worse than before on DirectX 12: the first frame needs 33-35 ms of render prep there, and once 71 ms, up from 7-13 ms. Two more shaders are now compiled at startup, which is the likely cause. Vulkan still needs 9-10 ms. Suggestion: create pipelines before the first frame, when there is a loading step.
- MISS: render prep also goes over 1.0 ms for single frames around opening the debug panel (up to 3.3 ms seen).
- These times are so small that they say little about real terrain. Post was stretched to a 1092 x 614 window, so a full-size window will cost more.
- The picture at the far corner matches the one at the origin: 13 of 37,128 sampled pixels differ, by 1 step of 255.
Known gaps: nothing overlaps on a flat ground, so the depth buffer's precision is only covered by unit tests until there is terrain. Position maths gives the same bits on Windows and in WSL, but both run on the same processor.
Tests: `window_test.ps1` now also flies, checks both Escapes, and uses the jump and the resolution switch.
Concepts: reversed depth buffer, camera-relative rendering (plus the supporting terms absolute and relative mouse input, Option)
Unsafe / new dependencies: none

## 2026-12-22: Noisy hills (feat/noise-hills)
What changed: The flat test grid is gone, and the world has hills made from a seed, from -333 to 413 m high.
- `sim` has the noise and a map of heights, one every 4 m over 59 x 59 tiles. Two background threads make it in about 0.7 s while the window already responds. Only the sky shows until then, and for about a second more while the heights go to the GPU in slices.
- `render` draws the map with triangles that get larger with distance, in 6 levels, all the way across the world. Parts out of view are skipped. The sun, moss, soil and haze are simple placeholders.
- The camera stays at least 1.7 m above the ground and between 0 and 15,000 m, so flying low follows the hills upwards. The start is now 100 m from both edges, because closer by the view showed the empty space outside the world.
- The Camera panel can switch on grid lines every 1 m and 100 m.
Why: Seeded terrain is the core of P1.
Things to change by hand: `SEED` and `HILLS` at the top of `crates/game/src/main.rs`, then run again.
Decisions Ales may want to change:
- Heights are 4 m apart. The map uses 57 MB of RAM and 57 MB of VRAM. Every 2 m would be 4 times that. Finer detail near the camera can be added later without storing it.
- Height 0 is the average height. There is no sea level yet.
Not done yet: erosion, rivers and the job system. The two threads are plain standard library ones for now.
Measured: reference PC, release build, debug panel closed, from the start point and from high up looking across the world. Ranges are one-second averages on Vulkan and DirectX 12, in ms.
- GPU at 1920 x 1080 vs the reference budget: terrain 0.10-0.11 vs 1.0 (worst frame 0.40). Lighting/sky 0.01-0.04 vs 2.0. Post 0.02-0.03 vs 1.5. UI 0.003-0.016 vs 0.3. Total 0.14-0.26 vs 16.6.
- GPU at 960 x 600: terrain 0.064-0.086.
- Steam Deck, ESTIMATED as 8 times the 960 x 600 time: terrain 0.5-0.7 vs 2.0.
- CPU: game logic 0.001 vs 1.0. Render prep 0.22-0.27 vs 1.0 (worst frame 0.47).
- MISS, already there before: the first frame needs about 10 ms of render prep on Vulkan, and 54-96 ms on DirectX 12, where it was 33-71 ms. Setting up pipelines before the first frame is still the suggested fix.
- DirectX 12 missed one screen refresh (33 ms) in one of two runs after loading. CPU and GPU work were normal in that second.
Tests: Heights for the whole world are compared with a recorded checksum. They match on Windows and in Ubuntu on WSL, but both use the same processor, so P1's exit test still needs a second machine. `window_test.ps1` passes on both backends, and now waits for the ground.
Concepts: gradient noise and octaves, level of detail (plus the supporting terms culling, fixed point, height map, instance, normal, seed)
Unsafe / new dependencies: none

## 2026-12-22: Benchmark mode for other PCs (feat/benchmark)
What changed: `game --benchmark` measures three fixed views of a fixed world, writes a log beside the program and closes. It takes about 80 seconds.
- The views are top down over the whole terrain, eye level across the hills, and eye level from the highest point. Each is drawn at 1920 x 1080 and 960 x 600 with vsync off, for 3 seconds of warm-up and 10 seconds of measuring. Progress shows on screen, and Escape cancels.
- The log has the date (UTC), git commit, processor, GPU, driver, backend, power source, the hash of the heights, and the average, 99th percentile and maximum of every stage. Errors go into it too. User names, computer names and paths are taken out. Nothing is sent anywhere.
- The log is saved before the start and after every step, so a crash still leaves one, with what was measured until then.
- `tools/harness/package_benchmark.ps1` makes a zip for PCs without Rust or the Visual C++ runtime.
- The profiler has laptop budgets, twice the floor's, used automatically on a Radeon 610M. The floor has no CPU budgets, so the laptop has none either.
- `CLAUDE.md` now bases Steam Deck estimates on that laptop: half its GPU time at 960 x 600, plugged in. This replaces 8 times the reference PC's. The log works the estimate out, but only when those conditions are met.
Why: The laptop is much closer to a Steam Deck than the reference PC is, but it can only be reached by sending someone a file and getting a log back.
Settings to know about:
- The benchmark has its own seed, hills and views in `crates/game/src/benchmark.rs`, so changing the game's hills doesn't make logs impossible to compare. Changing how the ground is made does change the hash: record the new one there.
- Every stage's budget in the log applies at the machine's own resolution: 1920 x 1080 for the reference PC, 960 x 600 for the laptop.
- GPU POST stretches the picture to the window, whose size depends on the screen. The log gives the window's size.
- If the window is hidden, the current measurement starts again, and the log says so.
Measured: reference PC, packaged release build, one run each on Vulkan and DirectX 12. Ranges are the averages of the three views, in ms.
- GPU at 1920 x 1080 vs the reference budget: terrain 0.077-0.154 vs 1.0 (top down is the slowest). Lighting/sky 0.010-0.014 vs 2.0. Post 0.017-0.019 vs 1.5. UI 0.003-0.005 vs 0.3. Total 0.115-0.198 vs 16.6.
- GPU at 960 x 600: terrain 0.056-0.134. Total 0.085-0.168.
- CPU: game logic 0.001 vs 1.0. Render prep 0.19-0.23 vs 1.0, 99th percentile 0.35.
- MISS: single frames of render prep went over 1.0 ms, up to 3.8 on Vulkan and 1.2 on DirectX 12, out of more than 20,000 frames per view.
- Steam Deck: no estimate until there is a log from the laptop.
Tests: The benchmark's world has the recorded hash on Windows and in Ubuntu on WSL, on the same processor. The zip was tried on the reference PC only, with `PATH` cut down to Windows' own folders. The packaging script stops if the program needs the Visual C++ runtime. Nothing has run on the laptop yet, so recognising its graphics card is only tested with names it may report.
Concepts: percentile, build script (plus the supporting terms hash, warm-up, static linking, foreign function)
Unsafe / new dependencies: one `unsafe` block, in `crates/platform/src/machine.rs`: it calls Windows' `GetSystemPowerStatus` to find out whether the PC is plugged in. No new dependencies.

## 2026-12-22: Benchmark without a .bat file (feat/standalone-benchmark)
What changed: `package_benchmark.ps1` now makes a second zip, with "single" in its name. It holds only `understory-benchmark.exe` and a README. The program starts the benchmark by itself when its file name contains "benchmark", and keeps its text window open until Enter is pressed. If the log can't be saved beside the program, it goes to the temporary folder. The text window shows the full path, which is never written in the log.
Why: The .bat file may be what stops the benchmark on the test laptop, which runs Windows 11. The cause isn't confirmed.
Measured: No engine stage affected.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-22: Faster first frame (fix/first-frame)
What changed: Shaders, pipelines and the 57 MB image for the heights are now created before the first frame, in a new `App::prepare` step. That includes the debug panel's pipeline, so opening the panel for the first time has less to do. The heights go to the GPU in slices of 40 rows instead of 64, so the ground takes about 0.6 s longer to appear.
Why: The first frame had to wait for all of it, which was a budget miss in every changelog entry since the frame graph.
Measured: reference PC, release build, four starts per backend. Worst frame of render prep in the first second, vs 1.0 ms:
- Vulkan 2.9-3.0 ms, was 9.1-9.9. DirectX 12 1.6-1.8 ms, was 48-54.
- MISS, smaller than before: the driver takes 1-3 ms over the second frame it is given. Drawing hidden frames first was tried and didn't lower the worst time, so it was left out.
- The preparation itself takes about 10 ms on Vulkan and 50-55 ms on DirectX 12, before anything is on screen.
Concepts: pipeline
Unsafe / new dependencies: none

## 2026-12-22: Rivers wear down the hills (feat/erosion)
What changed: The hills now have ridges, branching valleys and flat valley floors. Rain falls evenly, flows downhill, and cuts faster where more of it comes together. Slopes that get too steep slide down. This runs on a grid of 64 m, then 32 m, then 16 m, and a smooth curve fills in the 4 m heights. Small bumps are added on dry slopes, but not on valley floors. The starting hills are taller (strength 700, was 520), because erosion lowers them. The renderer now has averaged heights for each coarser level of detail, because narrow ridges looked like saw teeth from far away. The benchmark log also says how long the world took to make.
Why: Noise alone gives round lumps with no valleys for water to follow. Rivers and wet ground need those later.
Measured: reference PC, release build, seed 42, benchmark on Vulkan and DirectX 12:
- GPU terrain: 0.055-0.105 ms on average at 1920 x 1080, vs 1.0 ms. 0.031-0.074 ms at 960 x 600.
- Render prep: 0.21-0.22 ms on average at 1920 x 1080, vs 1.0 ms. Highest single frame at either size 0.81 ms.
- MISS, as before this change: 3.0-3.1 ms (Vulkan) and 1.6-1.7 ms (DirectX 12) of render prep in the worst frame of the first second.
- Making the world takes 2.3-2.4 s in the background, on at most 2 threads. Sending it to the GPU takes about 2 s more at 60 fps, a third longer than before.
- The heights take 79 MB of video memory, was 57, and 76 MB of RAM, also was 57. Both are calculated, not measured.
- Steam Deck and test laptop: no numbers yet.
Tests: On the 16 m grid, water from every point flows downhill to the edge of the world, rivers lie in valleys, and the result is the same for any number of threads. The benchmark world has the same hash on Windows and in Ubuntu on WSL, on the same processor.
Known issues: Narrow diagonal ridges have zigzag shading at medium distance, because light is calculated per mesh corner. There is no water to see yet: valley floors are bare ground.
Note: The benchmark's world and its hash changed. Compare logs only if their "heights" value is the same.
Concepts: erosion, mip level
Unsafe / new dependencies: none

## 2026-12-22: The real Old Cascades (feat/old-cascades)
What changed: The world is now one fixed map of a real place: a 15.1 km square around Bagby Hot Springs in Oregon. `tools/baker` turns USGS elevation data into a 1.8 MB file that is built into the program. It is smoothed over about 16 m, because parts of the source have steps from old contour lines. Small bumps are still generated. The debug panel has a "Go to" row with three places, and the game starts at a possible vault site. Worlds made only from noise are gone.
Why: Ales wants every player to have the same, real place.
Measured: reference PC, release build, benchmark on Vulkan and DirectX 12:
- GPU terrain: 0.059-0.101 ms on average at 1920 x 1080, vs 1.0 ms. 0.031-0.072 ms at 960 x 600.
- Render prep: 0.21-0.22 ms on average at 1920 x 1080, vs 1.0 ms. MISS in single frames on DirectX 12: 3.6 ms once and 1.04 ms once, in about 90,000 frames.
- Making the world takes 0.5 s, was 2.4 s.
- Steam Deck and test laptop: no numbers yet.
Decision: River erosion is switched off (strength 0). It cut straight, unnatural gullies into the real hills, and real rivers have already shaped them. Slopes that are too steep still slide, and water can still flow out from everywhere. The code is still there to try.
Tests: The springs, a peak and the river have about their real heights. The world has the same hash on Windows and in Ubuntu on WSL, on the same processor. The window test now goes back to the start before it looks for the sky, because the far corner has a hillside there.
Known issues: Detail finer than about 30 m isn't from the real place. A few faint straight lines come from the source data.
Note: The benchmark now uses this world, so its logs can't be compared with older ones.
Concepts: elevation model
Unsafe / new dependencies: none

## 2026-12-23: Job system and entity storage (feat/jobs-and-entities)
What changed: `jobs` has groups of threads that share work out between them, and tasks that run in the background while the game goes on. Making the world uses it, on at most 2 threads. `ecs` stores entities with bevy_ecs. Systems whose order could change the result are refused until the order is given. `sim` has the fixed loop of 60 ticks per second, independent of the frame rate, with a clock as its first inhabitant: a day takes 45 real minutes. The Camera panel shows the time. `cargo run --release -p harness` measures entities and the job system.
Why: These are the last building blocks of P1. Snow, animals and plants will be entities and systems that run on them.
Measured: reference PC, release build:
- Moving entities on one core, per tick: 0.009 ms for 1,000, 0.092 ms for 10,000 and 0.92 ms for 100,000 (99th percentile 1.04 ms).
- Making 14 million heights of noise: 1.9 times as fast on 2 threads, 3.8 on 4, 6.4 on 8 and 7.6 on 16. The processor has 8 cores.
- Game logic with the clock: 0.002 ms on average, vs 1.0 ms (debug build).
- Making the world: 0.5 s, as before. GPU terrain: 0.059-0.101 ms at 1920 x 1080, vs 1.0 ms, as before.
- MISS, as before: one frame of 3.6 ms of render prep on DirectX 12, vs 1.0 ms.
- P1's exit test: met on the reference PC. Not yet shown for the Steam Deck (2.0 ms) and for identical heights on a second machine: both need the laptop's log.
Tests: The result is the same at 24, 30, 60, 144 and 1000 frames per second. Heights are the same for any number of threads, and on Windows and in Ubuntu on WSL, on the same processor.
Concepts: thread pool, entity component system (with system and tick)
Unsafe / new dependencies: no unsafe of our own. New: rayon 1.12.0 and bevy_ecs 0.20.1 (both MIT or Apache-2.0), with 38 smaller crates that are new to the Windows build, all under MIT, Apache-2.0 or zlib. Ales approved the two crates and 26 smaller ones: 12 that were already in `Cargo.lock` for other systems were missing from that count.

## 2026-12-23: Ground maps planned, P1 exit test reworded (feat/jobs-and-entities)
What changed: Documents only. `docs/DESIGN.md` lists ground maps as the first must-have of P2. P1's exit test now says "the map has identical heights on two machines" instead of "the same seed", because there is only one map.
Why: The forest needs to know about rock, water and soil before trees are placed.
Measured: The single slow frame on DirectX 12 (render prep, budget 1.0 ms) was looked into with five runs of the first benchmark view. It isn't left over from the start: after the warm-up, one run had a frame of 3.0 ms after about 10 s, one had 0.9 ms after about 5 s, and three had none above 0.9 ms. The time goes into handing the finished commands to DirectX. The cause isn't known. A longer warm-up wouldn't remove it.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-23: Slow DirectX 12 frame is P2's first job (feat/jobs-and-entities)
What changed: Documents only. `docs/DESIGN.md` lists finding and fixing the rare slow frame on DirectX 12 as the first must-have of P2, before GPU culling and the ground maps.
Why: Ales made it a priority. The forest will be drawn through the same code, and the cause is easier to find while there is little to draw.
Measured: nothing new. See the entry above.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-23: Slow frames in the benchmark log, and where the slow one comes from (feat/slow-frames)
What changed: For every view, the benchmark log lists the slowest frames: up to 3 with the longest total time and up to 3 with the most CPU work. It says when each happened, how long every step took, and what share of the time our thread was running. The table counts how many frames were over budget ("too slow"). Render prep is now timed in three steps: record, encode (translating the commands for the graphics card) and submit.
Why: Ales asked for a proper record, to find the rare slow frame on DirectX 12.
Measured: reference PC, one full benchmark per backend:
- DirectX 12: no frame over 1.0 ms of render prep, out of about 185,000.
- Vulkan: one frame with 3.9 ms of render prep, of which 3.6 ms were in encode. So it isn't a DirectX problem. Earlier it was in submit.
- A test program that only counts in a loop, without the game or any graphics, had one gap of 3.0 ms in 100 s.
- In both cases Windows says that the thread was running all along. So the likely cause is something beneath Windows that stops the core for a moment, such as the hypervisor that WSL uses, or the firmware. That part isn't proven.
- Averages are as before: GPU terrain 0.093 ms and render prep 0.20-0.22 ms on DirectX 12 at 1920 x 1080.
Concepts: hypervisor
Unsafe / new dependencies: `ThreadWork` in `platform` asks Windows, and Linux, how long a thread has run (two system calls and one processor instruction, once at the start and once at the end of each frame's work). No new dependencies.

## 2026-12-23: The benchmark as an Android app (feat/android-benchmark)
What changed: `tools/harness/package_android.ps1` makes an app (.apk) with the same benchmark, for Android 8 or newer on ARM phones and 64-bit Intel Chromebooks. Its first screen has a start button and shows and shares the log. Android adds the device's model, its battery and whether it slowed down from heat. To make this possible, the game is now a library with a tiny program beside it.
Why: Ales wants measurements from a phone and a Chromebook. A phone has a completely different processor, so it also tests whether the heights are the same on every machine.
Measured: nothing on Android yet, because no device was connected. The app builds, its signature is valid, and clippy finds nothing for either processor. It has NOT been run. Don't turn phone timings into Deck estimates: phones draw in a very different way and slow down when warm.
Concepts: APK
Unsafe / new dependencies: `android_main` has an `unsafe(no_mangle)` attribute, because Android finds it by its name. No new crates: winit's `android-native-activity` feature is on (approved by Ales). To build the app: Android's NDK 28.2 and two Rust targets (approved by Ales).

## 2026-12-23: Story decisions in the repository (feat/story-docs)
What changed: Documents only. New `docs/STORY.md`, a dated copy of Ales's story and gameplay document. `docs/DESIGN.md` now has the player as a maintenance tech instead of a scout, and lists vaults, orienteering, skills and the minimap option as features. Answered questions are ticked, wording about world seeds is gone, and the rare slow frame is no longer described as a DirectX 12 problem. `CLAUDE.md` says when to read `STORY.md`.
Why: The story was decided outside the repository, so the two had drifted apart.
Decisions Ales may want to change: vaults and orienteering are must-haves, and skills and the minimap are should-haves. The hours for P6 were not raised for them.
Measured: Nothing to measure; no code changed.

## 2026-12-23: P2 starts with the forest again (feat/android-benchmark)
What changed: Documents only. `docs/DESIGN.md` now says to keep watching the slow-frame record, instead of making the slow frame P2's first job.
Why: The slow frame also happens in a loop without the game, so there is probably nothing in our code to fix. Decided by Ales.
Measured: nothing new. See "Slow frames in the benchmark log".
Concepts: none
Unsafe / new dependencies: none

## 2026-12-23: Same heights on a phone (feat/phone-results)
What changed: Documents only. Ales ran the Android benchmark (commit 0da23060d706) on a Google Pixel 7a. It was the app's first run on a real device, and it finished without problems.
Why: P1's exit test asks for identical heights on two machines. Every check until now used the same processor.
Measured: Google Pixel 7a (chip GS201, GPU Mali-G710, Android 17), one run on Vulkan, on battery, no slowing down from heat. There are no budgets for phones.
- Heights: `450794ef35fdaba7`, the same as the reference PC. That part of P1's exit test is met, on two different kinds of processor (x86-64 and ARM).
- Whole frame, average: 2.8-3.9 ms at 1920 x 1080 and 2.4-3.4 ms at 960 x 600. The slowest single frame took 7.4 ms.
- GPU total, average: 2.1-3.3 ms at 1920 x 1080 and 1.6-2.9 ms at 960 x 600.
- Ignore the phone's times for single GPU stages, and "OVER" beside them. They add up to about three times the GPU total, so they overlap. The likely reason is that phone GPUs draw in tiles and work on several passes at once.
- P1's exit test: still open for the Steam Deck's 2.0 ms of terrain, which needs the laptop's log. The phone can't stand in for it.
Known issues: The log says "Processor: unknown" on the phone. The Chromebook (Acer CB3-431) wasn't tested: installing the app there needs ChromeOS's Linux environment, and it doesn't have enough space for that.
Concepts: tile-based rendering
Unsafe / new dependencies: none

## 2026-12-23: Ground maps (feat/ground-maps)
What changed: The world now knows what its ground is like. For every patch of 16 x 16 m there is a rock type, how much of it is bare rock, wetness, sunlight, soil depth and fertility. Nothing uses them yet; plants will.
- Water flows downhill over the whole map. Where 25 hectares have drained together, there is a stream. Sunlight adds up 24 places of the sun over the year, including the shadows of hills. Soil is thin on steep slopes and ridges, and deep in hollows.
- The debug panel has a "Ground" window. It describes the ground below the camera and can colour the land by any of the maps.
- A new "Budgets" window can show a rough Steam Deck estimate: this PC's GPU times x 8, against the Deck's budgets. Its lines say EST. Logs and Tracy still get what was measured, and exit tests still go by the laptop.
- The benchmark log has a hash of the ground maps, so other machines can confirm they make the same ones.
Why: Trees need to grow where they really would. First must-have of P2. P1 stays open until the laptop's log is in.
Decisions Ales may want to change: the rock layers are made up. They are typical for the area (lava flows with ash between them), but don't come from a geological map. They are in `crates/game/src/ground.rs`.
Measured: reference PC, release build, one benchmark each on Vulkan and DirectX 12, with no map showing:
- GPU terrain: 0.059-0.101 ms on average at 1920 x 1080, vs 1.0 ms. 0.031-0.072 ms at 960 x 600. As before.
- Render prep: 0.21-0.22 ms on average at 1920 x 1080, vs 1.0 ms. MISS in one frame at 960 x 600 on DirectX 12: 1.4 ms.
- Making the world takes 1.1-1.2 s in the background, was 0.5 s.
- The maps take 5.3 MB of RAM, and showing one takes 3.6 MB of video memory. Both are calculated, not measured.
- Steam Deck and test laptop: no numbers yet.
Tests: The maps are the same for any number of threads, and on Windows and in Ubuntu on WSL, on the same processor. The sun's places are checked against the formula. Bagby has a stream beside it, as in reality.
Known issues: Rivers only get rain that falls on the map, so ones that come in from outside are too small. Streams are 16 m wide on the maps, because that is the size of a patch. Clouds and trees don't affect sunlight. Choosing another map holds up one frame.
Concepts: flow accumulation, topographic wetness index
Unsafe / new dependencies: none

## 2026-12-23: Ground maps answer to each other, and a night-cold map (feat/ground-maps)
What changed: The maps no longer work each on their own.
- Wet ground now grows deeper soil. Rock crumbles into soil fastest where it is wet and barely at all where it is dry, so the same rock carries deep soil in one place and almost none in another.
- Bare rock now dries the ground out. It has no soil to hold water and sheds the rain that falls on it.
- New map: how cold a patch gets on a still night, worked out from the other maps. Cold air slides downhill, so it collects where a whole hillside stands above a patch, and runs off ridges and shoulders. Damp ground and shade start the night colder. This is what the design calls a cold hollow.
- `docs/DESIGN.md`: streams and rivers, and crafting and shelter, are now must-haves. Ales decided both.
Why: Ales asked for wetness and soil to be linked, for bare rock to affect weathering, and for a cold map made from the others rather than from scratch.
Measured: reference PC, release build, one benchmark each on Vulkan and DirectX 12:
- GPU terrain: 0.059-0.101 ms on average at 1920 x 1080, vs 1.0 ms. 0.031-0.072 ms at 960 x 600. Unchanged.
- Render prep: 0.21-0.22 ms on average at 1920 x 1080, vs 1.0 ms. Worst single frame 0.91 ms, so no miss in about 330,000 frames.
- Making the world: 1.1 s in the background, as before. The maps now take 6.2 MB of RAM, was 5.3. Calculated, not measured.
Tests: Hollows come out far colder than the ground above them, and ridges warmer. Wet ground has deeper soil than dry ground of the same rock on equally gentle slopes. Bare rock is drier than soil on the same slope. The maps are the same for any number of threads, and on Windows and in Ubuntu on WSL.
Answering a question Ales asked: rock bands do point to outcrops. The layers lie nearly flat, so a band of hard rock crosses a hillside at about the same height all along it. A test walks 400 m along the slope at an unchanged height: of 314 places tried, the rock is the same in 92%, against 58% when walking the same distance uphill instead, and the bare-rock share matches within 40 of 255 in 78%. So finding one outcrop predicts where the next cliffs and the next thin soil are.
Note: The ground maps' hash changed, so logs from before today can't be compared.
Concepts: chemical weathering, cold-air pooling
Unsafe / new dependencies: none

## 2026-12-23: Where the vaults and the power station could stand (feat/ground-maps)
What changed: The ground maps are now used to look for sites, instead of places being picked by hand.
- Every patch is tested against plain requirements. A vault needs hard rock, a hillside it can tunnel into with at least 300 m of rock overhead, dry ground, at least 40 m above the valley floor so the entrance drains by itself, and no frost pocket at the door. A power station needs flat ground with room to build, hard rock to drill through, no flooding, water nearby and the hot rock of the springs below.
- What passes is ranked, and sites are kept 1.5 km apart (800 m for stations) so each is its own place. The result is a shortlist of 8 vault sites and 3 station sites, not a decision.
- `game --sites` prints the list and stops. It needs no window and no graphics card. A "Vault sites" panel in the game lists them with a button to fly to each.
- Deep wells mean the station no longer has to stand on Bagby Hot Springs, which is on landslide ground. It only has to be within 4 km, over the same hot rock.
Why: Ales decided the vaults sit in fixed, carefully chosen places, so each one has to be justified.
Decisions for Ales: which of the eight vault sites are real, and which station. The old "Vault site 1" in the debug panel's "Go to" row is Claude's earlier guess and is not in this list.
Measured: reference PC, release build, Vulkan benchmark:
- The search itself takes about 0.1 s on 2 background threads. Making the whole world went from 1.10 s to 1.15 s, all of it in the background and off the critical path.
- GPU terrain 0.062-0.101 ms on average at 1920 x 1080 vs 1.0 ms, and render prep 0.21-0.22 ms vs 1.0 ms. Both unchanged, and no frame over budget. The panel is not in the benchmark, which draws none.
- The search keeps one extra height per patch while it runs: 3.6 MB, freed afterwards. Calculated, not measured.
Tests: The sites are the same for any number of threads, and the same in Ubuntu on WSL. Every site on the list meets every requirement, the list is in order, sites are far enough apart, and all of them are inside the part of the world the player can reach.
Known issues: The search steps across the land every 32 m, so a site may sit up to 32 m from the best spot nearby. Rock layer heights are still made up, so which rock a site sits in is not yet trustworthy.
Concepts: shortlist by requirement then rank
Unsafe / new dependencies: none

## 2026-12-23: The land from laser measurements, and a baker for the real geological map (feat/ground-maps)
What changed:
- The shape of the land now comes from lidar: a plane measured the bare ground through the trees with a laser. The old data was partly made from contour lines on paper maps. The world starts from real heights 8 m apart instead of 16 m.
- `tools/baker/fetch_terrain.ps1` downloads it in strips, because the server can't make the whole square at once. The baker turns feet into metres and now refuses data with gaps.
- The game no longer smooths the land after loading it. That had moved the ground by 0.4 m on average and up to 14 m. Slopes may be up to 63 degrees instead of 48, so real cliffs stay. The made-up small bumps are smaller, 16 m wide instead of 64 m, because lidar now covers the larger ones.
- New baker step: `tools/baker/fetch_geology.py` downloads the official geological map of Oregon (OGDC-8), cuts out our square, and `baker geology` turns it into `assets/old_cascades.geology`: for each 16 m patch the rock unit at the surface, and the solid rock beneath loose ground. The game does not use this file yet.
Why: Ales asked for lidar and for a rock map that matches the real geology.
Measured: reference PC, release build:
- Old against new heights, 35,000 places: usually within 10 m, at most 52 m apart. Shifting one map against the other only makes the match worse, so both are in the right position.
- GPU terrain 0.062-0.101 ms on average at 1920 x 1080 vs 1.0 ms, and render prep 0.21-0.22 ms vs 1.0 ms (Vulkan). Unchanged. No frame over budget. DirectX 12 gives about the same.
- Making the world takes 2.1 s instead of 1.15 s, on 2 background threads. It has four times as many real heights to work through.
- The heights file grew from 1.8 to 7.1 MB, and the geology file is 1.8 MB.
- The baked geology agrees with a separate calculation in Python on 99.9994% of the patches.
Tests: Same land and same ground maps in Ubuntu on WSL. New tests for feet, for gaps in the data, and for the geology baker: holes, the rock beneath, missing areas, and neighbours that share an edge. That last one caught a real rounding mistake.
Correction: the entry above says a power station needs water nearby. The search never checked that.
Credit: lidar and geological map by the Oregon Department of Geology and Mineral Industries (DOGAMI). They ask for it, so it has to be in the game's credits.
Known issues: Lidar also shows today's forest roads, as faint benches in the hillsides. After 300,000 years they should be gone. Heights and ground maps have new hashes, so benchmark logs from before today can't be compared: the laptop needs a new package.
Concepts: lidar, bare-earth model, scanline fill
Unsafe / new dependencies: none in the game. `fetch_geology.py` needs three Python packages (pyogrio, pyproj, shapely; MIT or BSD), only to bake the map again.

## 2026-12-23: The real rocks of the Old Cascades (feat/real-rock-map)
What changed:
- The rock under the world now comes from the geological map of Oregon: 28 named units, shown as 9 kinds of rock and loose ground. The invented stack of layers is gone.
- The map draws a whole pile of lava flows as one unit, so the old layer model fills in the beds between the flows. It now uses the average of 32 measured tilts, and the shape of the land decides close calls: a cliff keeps its hard lava, a bench gets the softer bed.
- Landslide debris, till and gravel are loose ground. On slopes steeper than 70% they are gone, and the rock beneath shows.
- Vaults and stations must stand on solid rock with nothing loose within 48 m. A station also needs a stream or river within 800 m. The shortlist is new, so the letters mean other places than before.
- The "Ground" panel names the geological unit below the camera.
Why: Ales asked for a rock map that matches the real geology, with the old model filling in what the map is too coarse for.
Changed test, approved by Ales: "a band of rock keeps its height along a hillside" was true for invented level layers, not for the real ones. It walked 400 m at the same height across any rock, and gave 52% of the 80% it asks for. It now walks 100 m in the same layered formation and follows the tilt: the same rock in 83% of 1986 places, against 57% when walking uphill. The check that neighbouring outcrops are about equally bare is dropped: 58% along the bed and 58% uphill, so a bed says nothing about that. The earlier claim in this file that one outcrop predicts the next cliffs and thin soil is no longer true.
Corrections: rock type can't be read from steepness here. The welded tuff is steeper (61%) than the lava (46%), and only loose ground stands out (27%).
Measured: reference PC, release build, Vulkan:
- GPU terrain 0.062-0.101 ms on average at 1920 x 1080 vs 1.0 ms, render prep 0.21-0.22 ms vs 1.0 ms. Unchanged, and no frame over budget at that size. At 960 x 600 one frame took 3.9 ms of render prep, the rare slow frame that is known already.
- Making the world takes 2.1 s in the background, as before.
Tests: Same rocks in Ubuntu on WSL. New tests for loose ground on steep slopes, for benches and cliffs, and that every unit on the map has a rock.
Known issues: Straight seams where two surveys meet and disagree, clearest in the south-east. How hard and fertile each rock is, and at which heights the beds lie, are estimates. DOGAMI's landslide database marks about 19% more of the map as landslide than the geological map; vaults A, D and F are on such ground. The ground maps have a new hash.
Concepts: formation, strike and dip
Unsafe / new dependencies: none

## 2026-12-23: Softer seams between the geological surveys (feat/survey-seams)
What changed:
- The geological map is put together from five surveys, and none of them share a unit name across a border. Within 240 m of a border, the slope of the lidar land now decides where landslides, till and gravel end, if one survey drew loose ground and the other solid rock. Above about 42% steep it becomes solid rock, below that loose ground. The further from the border, the clearer the slope has to be. 0.25% of the map changed.
- "Tuff of Pansy Basin", the big unit in the south-east, is now andesite lava and tuff in turn instead of only tuff. The survey lists both as major parts and says that the lava makes the cliffs.
- "Tertiary andesitic rocks", in the north-west corner, is now lava and mudflow rock. The survey lists only a little lava.
Why: Slides and till ended in straight lines, and the south-east was one block of tuff.
Correction: that the welded tuff is steeper than lava, in the entry above, was measured on the Pansy Basin unit. It has lava cliffs in it, so it says little about tuff alone.
Measured: share of neighbouring patches that differ across a border, before and after:
- Loose next to solid ground: 22.5% to 3.1% on all borders, 16.8% to 1.6% in the south-east. Inside the surveys it is 2.1%.
- Another solid rock: 39% to 30% on all borders, 62.5% to 36% in the south-east. Inside the surveys it is 7.7%.
- Reference PC, release build, Vulkan: GPU terrain 0.062-0.101 ms on average at 1920 x 1080 vs 1.0 ms, render prep 0.21-0.22 ms vs 1.0 ms. Unchanged. One frame went over budget, with 3.98 ms of render prep: the rare slow frame that is known already. Making the world takes 2.1 s, as before.
Tests: New ones for a slide cut off by a border, for edges inside one survey, which must not move, and for the steepness. Same rocks in Ubuntu on WSL. The ground maps have a new hash. The site shortlist has the same places.
Known issues: Which solid rock lies where still changes at the borders, because the surveys disagree and the shape of the land can't settle it. Where one survey drew a landslide and the other till, the straight edge is still there. The thickness of the tuff and lava beds is made up.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-23: 300,000 years of erosion, as a baker step (feat/land-evolution)
What changed: `baker evolve` takes the land of today and wears it down for 300,000 years. In every step the land rises, rivers cut into the rock that is at the surface at that moment, slopes wear back, soil creeps downhill, hollows fill with gravel, and hillsides that got too steep for their rock and their water fail as landslides, which leave debris. It makes new heights and a new geological map. The game still uses the land of today: switching over is a separate step. Today's land is now kept in `tools/baker/data`.
Why: Ales asked for erosion that takes uplift, exposed rock and landslides into account. In the baker it costs nothing while the game starts, and everybody gets the same land.
How it is set:
- Uplift and average wear are both 0.15 mm a year, 45 m in all. This is an estimate: measured are 0.06 to 0.12 mm in the Oregon Coast Range and 0.08 to 0.57 mm in the Cascades of Washington. Nothing was found for the Old Cascades themselves.
- How hard each rock is to cut follows from how steep today's rivers are in it (39 in gravel to 95 in basalt, for one square metre of land). That fits the hardness table of the game, so both use the same one.
- 80% of how a place differs from the usual one counts as being in balance already. With 0% all gullies melted away, and the roughness fell to a fifth.
- How often landslides happen was set so that they cover about as much as today.
Measured, on the new land: 90% of it changes by less than 23 m downwards, on average it sinks 11 m. 816 landslides. Slides cover 21% (today 23%), till 12% (12%), median slope 40% (41%), roughness 0.23 (0.25). Reference PC, Vulkan, 1920 x 1080: GPU terrain 0.061-0.101 ms vs 1.0 ms, render prep 0.21 ms vs 1.0 ms, one frame of 4.0 ms, the rare slow frame that is known already.
Also measured, on the test laptop at 960 x 600 with commit d5fff0f: GPU terrain 0.52-1.13 ms vs 4.0 ms, no frame over budget. It ran on battery, so this doesn't count as a Steam Deck estimate yet. Heights and ground maps are the same as on the reference PC.
Tests: Hard rock ends up higher, two runs are the same, water gets out from everywhere, landslides neither make nor lose ground, slopes that were always steep hold, ice ages keep the till. The rock lookup moved to `sim::Bedrock`, and the ground maps kept their hash.
Known issues: The edges of the world keep their height. Glaciers aren't simulated, they only bring the till back. Rock contacts go straight down. The baker rounds decimal numbers, so another computer could bake slightly different land. That is why the finished files are in the repository.
Concepts: landscape evolution model, uplift
Unsafe / new dependencies: none. The baker now uses `game` and `sim`.

## 2026-12-23: The game moves to the eroded land (feat/land-evolution)
What changed: The heights and the geological map in `assets` are now the ones that `baker evolve` makes: the Old Cascades after 300,000 years. The shortlist of vaults and stations is new, so the letters mean other places than before.
Why: The game takes place 300,000 years after humans left.
Changed test, approved by Ales: "rivers are where the real ones are" compares with the rivers of today, so it now runs on the land of today, with all its checks. On the eroded land, a stream near "Vault site 1" has moved to within 200 m. A new test there checks that Bagby still has its river and the peak has none.
Measured: See the entry above, which was measured on this land. Making the world takes 2.1 s in the background, as before.
Tests: Baking again gives exactly the same files. Same results in Ubuntu on WSL. Heights and ground maps have new hashes, so benchmark logs of older versions show other ones.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-23: Sites away from today's landslides (feat/station-search)
What changed: Vaults and power stations must now be 48 m or more from every landslide of today, besides standing on solid rock in the game's own time. The landslides come from the state's landslide database (SLIDO) and today's geological map. Together they mark 42% of the land, partly because some outlines in the database cover whole hillsides. A power station may now be up to 10 km from Bagby Hot Springs instead of 4 km, in a straight line. The shortlist is new, so the letters mean other places than before.
Why: All three stations and four of the eight vaults were on landslides of today. They only passed because the erosion had worn the debris away, which depends on a guess of how thick it is. The 10 km are how far Ales wants thermal wells to reach.
Measured: Only the search changed. Making the world takes 2.0 s in the background, as before.
Reference PC, release build, Vulkan, 1920 x 1080: GPU terrain 0.061-0.101 ms on average vs 1.0 ms, render prep 0.21-0.22 ms vs 1.0 ms. Unchanged. One frame took 3.6 ms of render prep, the rare slow frame that is known already.
Tests: Every site is checked against the landslides. The baked landslides fit the world, and agree with a separate calculation in Python on all 11 old and all 11 new sites.
Credit: The landslide database is by DOGAMI, who are in the credits already.
Concepts: bit mask
Unsafe / new dependencies: none

## 2026-12-23: Battery runs count for the Steam Deck (feat/running-water)
What changed: The benchmark log now also estimates the Steam Deck when the laptop ran on battery, and says so. `CLAUDE.md` has the new rule. Before, only plugged-in runs counted.
Why: Ales's decision: on battery is the slowest and the most common case.
Changed test, approved by Ales: the one that asked for a plugged-in laptop. A log that can't tell where its power came from still gives no estimate.
Measured: The log of 2026-12-23 from the test laptop, on battery, commit d5fff0f, counts now. GPU terrain at 960 x 600 took 1.13 ms from above, 0.52 ms across the hills and 0.58 ms from the highest point. Steam Deck, estimated: 0.57, 0.26 and 0.29 ms vs 2.0 ms. The laptop and the reference PC made identical heights. The reference PC needs 0.06-0.10 ms vs 1.0 ms. With that, all parts of the exit test of P1 are met, the Steam Deck's by estimate.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-23: Running water, and milder nights beside it (feat/running-water)
What changed:
- Every patch with a stream now knows how fast its water runs. That follows from how much land drains into it, how steep its bed is over the next 80 m, how rough the bed is, and how wide the stream gets. Hard rock leaves bigger boulders, and steep streams tumble over steps, so both slow the water down. The "Ground" panel has a map of it, and shows the speed below the camera.
- The night cold map takes water into account. Streams keep their banks milder: the more so the wider they are and the faster they run, up to about 50 m away and not on banks 16 m or more above them.
- The ground within 60 m of Bagby Hot Springs hardly gets cold.
Why: Ales asked whether running water changes the temperature around it. The map had it wrong: it counted streams as very damp ground, which made them the coldest places of all.
How it is set: The nearest river gauge has 2.3 m of rain and snow a year. An estimated 1.7 m of it ends up in streams, 54 litres per second from every square kilometre. Bagby's main spring is reported to give 1.5 litres per second at 59 degrees Celsius. How much milder the nights get is a guess, not a measurement.
Measured: Streams run at 0.26 to 1.14 m/s, half of them slower than 0.38 m/s. Reference PC, release build, Vulkan, 1920 x 1080: GPU terrain 0.061-0.101 ms on average vs 1.0 ms, render prep 0.20-0.21 ms vs 1.0 ms. Unchanged, and no frame over budget at that size. At 960 x 600 one frame took 3.8 ms of render prep, the rare slow frame that is known already. Making the world takes 2.1 s in the background, as before. The maps need 0.9 MB more RAM.
Tests: Speed against a value worked out by hand, more water and a steeper bed make it faster and boulders slower, only open water runs, water only ever makes nights milder, hot springs. In the real world: speeds are those of mountain streams, and Bagby is warm. Same results in Ubuntu on WSL. The site shortlist is the same, the ground maps have a new hash.
Known issues: The speeds are for an average day: no floods and no dry summers yet. Water that flows in from outside the world is missing. By day the same water should cool its banks, and there is no map for that yet.
Concepts: Manning's equation, runoff
Unsafe / new dependencies: none

## 2026-12-23: Smooth light on narrow ridges (fix/ridge-shading)
What changed: The zigzag shading on narrow diagonal ridges and gullies is gone, and far hills show more of their shape. Which way the ground faces is now looked up for every pixel, in a texture. Before, it was worked out at the corners of the triangles and blended between them, so the triangles showed.
Why: A flaw known since the terrain was first drawn. It would also have shown through sparse forest.
How it works: A normal for every height point is stored in 4 bytes, along with averages for further away. The GPU picks the averages that fit the size of a pixel, and blends them. The shape of the mesh is the same as before.
Alternatives: More triangles cost much more, and the teeth would only be smaller. Working out normals from the heights in every pixel needs many texture reads instead of one.
Measured: Reference PC, release build, Vulkan, 1920 x 1080: GPU terrain 0.070-0.107 ms on average vs 1.0 ms (before: 0.061-0.101), render prep 0.21-0.22 ms vs 1.0 ms, no frame over budget at that size. In a 1536 x 864 window it went from 0.06-0.07 to 0.10-0.11 ms. At 960 x 600 one frame took 3.9 ms of render prep, the rare slow frame that is known already. Not measured on the laptop yet, so there is no new Steam Deck estimate. Making the world takes 0.09 s longer. VRAM: 20 MB more, of 384 MB for terrain on the floor machine. RAM: 20 MB more. The ground appears about one second later at 60 fps, because twice as much is sent to the GPU, still one slice per frame.
Tests: Normals point away from a slope, up to and past the edges; far away, both sides of a ridge average to flat ground. Pictures before and after from the same places; Vulkan and DirectX 12 look the same.
Known issues: Ridges far away still have a slightly simpler outline against the sky than up close.
Concepts: normal map (and mip levels again)
Unsafe / new dependencies: none

## 2026-12-23: 200,000 crude trees, as a stress test (feat/tree-stress-test)
What changed: The renderer can draw a forest. Every frame the GPU goes through all the trees, leaves out those outside the picture, and sorts the rest by how tall they are on screen: every twig, a simpler mesh, or a flat picture taken from 8 sides. The trees are crude conifers made by the game itself, and go once real ones exist. "Stand-in trees" in the debug panels plants 200,704 of them around the camera. `--tree-benchmark` compares four ways to draw their leaves, and `package_benchmark.ps1` makes a third zip that runs it. `docs/TREES.md` has the plan and the species.
Why: Step 1 of the forest renderer. Drawing leaves is the riskiest part of the engine, so it gets measured before any real tree is made.
Measured: Reference PC, release build, 1920 x 1080, 200 trees per hectare, Vulkan. GPU foliage on average, vs 4.0 ms:
- Inside the forest: solid leaves 0.57 ms, depth first 1.10; leaf cards 0.59 ms, depth first 1.12.
- Over the treetops: solid leaves 0.82 ms, depth first 0.91; leaf cards 0.83 ms, depth first 0.89.
- GPU culling 0.02-0.03 ms vs 0.5 ms. Render prep 0.23-0.26 ms vs 1.0 ms. No frame over budget.
- DirectX 12: foliage 0.56-1.12 ms. It reports 0.000 ms for culling, which can't be right.
- Near trees have 4,700 (cards) or 7,300 (solid) triangles, simpler ones 800 or 1,320. An experiment with three times the twigs took 0.86 ms inside the forest.
- Not measured on the laptop yet, so there is no Steam Deck estimate.
What it says so far: On the reference PC, drawing depths first costs more than it saves, and solid leaves and cards are equally fast. Cards look much better. The laptop may differ.
Not in these numbers: shadows, wind, undergrowth, and blending more than two far-away pictures. Real trees will be heavier.
Tests: Trees and corners have the layout that the shaders expect; the view's edges match the picture; far-away pictures show the right side, and smaller versions don't get bald; meshes fit the size that culling uses; the forest is the same every time and stands on the ground. The old benchmark's steps are unchanged.
Known issues: Trees change detail with a visible jump. Seen from far above, the flat pictures look wrong. Hills beyond the planted square are bare. Planting holds up one frame.
Concepts: compute shader, indirect drawing, overdraw, depth prepass, impostor
Unsafe / new dependencies: none

## 2026-12-23: Douglas-firs from the generator (feat/douglas-fir)
What changed:
- `baker trees` grows eight Douglas-firs: a 5 m sapling, trees of 18, 33, 46, 53 and 64 m, a 74 m giant that lost its top, and a dead one. Young ones are cones down to the ground. In a dense forest the lower branches get no light and die, so older ones have a bare trunk with dead stubs, and a crown that turns from a cone into a ragged column. Low branches hang, high ones rise. Old bark is thick with deep furrows, young bark is smooth and grey.
- The baker also paints the bark and twigs. They are stand-ins until Ales's own art exists.
- The trees go into one file, `assets/douglas_fir.trees` (9.3 MB, 6.3 of it images), which is built into the game.
- The renderer can use several materials in one tree, such as bark that repeats around a trunk. Before, it knew only plain colours and one twig. Light also reaches the shaded sides of trees a little.
- "Trees" in the debug panels plants one of each side by side, or 200,704 around the camera. The crude trees are still there, for the laptop's benchmark.
- `--tree-benchmark` measures the Douglas-firs as well, so it has 12 steps instead of 8 and takes about 3 minutes.
Why: Step 2 of `docs/TREES.md`. The steps after it need real trees.
Measured: Reference PC, release build, 1920 x 1080, 200 trees per hectare, Vulkan, on average:
- GPU foliage, Douglas-firs: inside the forest 0.96 ms, over the treetops 0.77 ms, vs 4.0 ms. Depth first: 1.81 and 1.00 ms.
- GPU foliage, crude trees: 0.58-1.13 ms inside, 0.72-0.96 over the treetops. Same as before or slightly faster.
- GPU culling 0.02-0.03 ms vs 0.5 ms. GPU terrain 0.07-0.10 ms vs 1.0 ms. Render prep 0.22-0.30 ms vs 1.0 ms. No frame over budget.
- DirectX 12, shorter runs: foliage 0.97 ms inside, 0.86 over the treetops. It still reports 0.000 ms for culling, which can't be right.
- Near trees have up to about 14,000 triangles, simpler ones up to about 2,300.
- In an earlier run of the same day, three frames took 32-51 ms, waiting for something outside our code. It didn't happen again.
- Not measured on the laptop yet, so there is no Steam Deck estimate.
Found on the way: a sharper texture filter for bark (anisotropy) also applied to the far-away pictures, where it is useless, and cost 0.3 ms. They have their own setting now.
Decided: leaves are cards. The generator doesn't make solid ones, unless the laptop turns out to need them.
Tests: Trees have the size they were given, trunks only get thinner, meshes stay small, twigs have needles and empty edges, bark repeats without a seam, the file matches the code that made it, damaged files are refused, every shape gets planted. Changed test: the tree benchmark has 12 steps instead of 8.
Known issues: Trees change detail with a visible jump, and planting holds up a frame. No shadows, so the forest floor is too bright. Trees stand anywhere, also in streams. Branches end inside the trunk without a collar. Far-away pictures are still made while planting instead of by the baker.
Concepts: anisotropic filtering, `Result` and `?` (plus the supporting term whorl)
Unsafe / new dependencies: none. `baker` now uses our own `render` crate.

## 2026-12-23: Two million trees, and detail levels that match (feat/douglas-fir)
What changed:
- "Trees" in the debug panels can plant 2,002,225 Douglas-firs, on 8 m squares instead of 7 m: about 160 per hectare instead of 200. They fill 11.3 of the world's 15 km.
- The simpler mesh of a tree now has its branches in the same places as the near one, and they are as wide. The near meshes haven't changed at all.
- The lists of trees to draw take much less memory: 24 MB for two million trees instead of 192 MB, which would have been too much for one binding by default. Each list now has room for all trees of its own model, not for all trees.
Why: Ales asked for a larger test, and found the changes between detail levels jarring.
What was wrong with the levels: Both meshes took their random numbers from the same sequence, but the near one used extra numbers for twigs. After the first branch, all others were in different places. The simpler branches were also about twice as wide as the real ones.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average. 200,000 trees, then two million:
- GPU foliage vs 4.0 ms: inside the forest 0.94 and 1.25 ms, over the treetops 0.79 and 1.47 ms, 90 m above the highest point 0.60 and 2.10 ms, and looking down from there 1.18 and 2.67 ms.
- GPU culling vs 0.5 ms: 0.02-0.03 and 0.27-0.51 ms. MISS: 0.51 ms from above the highest point with two million trees. Leaving out whole tiles of trees first would fix that.
- No frame over 16.6 ms. Drawing depths first is still slower everywhere.
- How much of the near tree's shape the simpler one covers: 0.77 to 0.90, before 0.63 to 0.78.
- Planting two million trees takes 0.18 s in the background, and then holds up one frame for 0.10 s. With 200,000 it is 0.08 and 0.07 s.
Tests: The simpler mesh looks like the near one, every tree has room in the lists of its model, and the large forest fits in the world even when planted from a corner.
Known issues: Levels still change in one frame, without a blend.
Concepts: none new (level of detail and impostor again)
Unsafe / new dependencies: none

## 2026-12-23: Folded tops, and closer detail levels (feat/folded-tips)
What changed:
- Three new Douglas-firs whose top has snapped but still hangs from the trunk. One happened recently and is green. On the other two it is long dead and bare, and a branch below has turned upwards and become the new top.
- Of every 1000 trees, 8 have a fresh one and 52 a dead one. Ales's estimate was 0.5 to 1%, and about 5%.
- The simple trees have two crossed cards per branch. Both follow the straight line from the start of the branch to its end, as Ales suggested.
- Far-away pictures no longer change colour. They are drawn at double size and averaged, and the holes between needles take the colour of the needles around them.
- The renderer can have 16 tree models instead of 8.
Why: Ales has seen many firs like that, and noticed a jump in shading between simple trees and pictures.
What was wrong with the shading: The holes had one fixed colour, too brown, and faced straight up. Smaller versions of a picture mix the holes into the needles.
How folding works: The top grows upright as before. Then everything in it is turned over around the edge of the trunk, so its branches hang as they would.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 200,000 trees, on average: GPU foliage 0.93 ms inside the forest and 0.81 ms over the treetops vs 4.0 ms, GPU culling 0.02 ms vs 0.5 ms, render prep 0.25 ms vs 1.0 ms. Two million trees: foliage 1.28 to 2.68 ms, culling 0.26 to 0.48 ms. Unchanged.
How close the colours are: average green of the pictures, compared with the near trees, from four directions: 0.87 to 1.02 times as bright. Before, they were 0.94 to 1.13 times as bright as the simple trees and up to 1.32 times as red. The simple trees are 0.94 to 1.25 times as bright as the near ones, and too bright on the side away from the sun; their cards are 7% darker since that measurement.
Tests: Folded tops hang beside the trunk. Changed test: simple trees must share 0.72 of their shape with the near ones instead of 0.76, because the pictures it compares are finer now. On those, trees with misplaced branches score 0.56 to 0.69.
Known issues: The simple trees are still too bright seen from the shaded side.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-23: Fading between detail levels, trees from above, faster culling (feat/detail-levels)
What changed:
- Trees no longer switch to another level of detail in one frame. Around the switch, both levels are drawn, each in its own share of the pixels.
- Far-away pictures exist from three heights: level with the tree, 30 degrees above it and 60 degrees above it. Before, trees seen from above were cardboard standing upright.
- The GPU first leaves out whole blocks of 64 neighbouring trees, and then looks only at the trees in the other blocks.
- Planting no longer holds up a frame. The data gets ready on another thread and is sent in pieces of about 3 MB per frame.
- The large forest has 2,005,056 trees instead of 2,002,225, so that it divides into blocks.
Why: Step 3 of docs/TREES.md. The jumps were what Ales noticed first, and culling two million trees was over its budget.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average. 200,000 trees, then two million:
- GPU culling vs 0.5 ms: 0.01 and 0.05-0.17 ms. Before, 0.02-0.03 and 0.26-0.51 ms, which was a miss.
- GPU foliage vs 4.0 ms: inside the forest 1.10 and 1.37 ms, over the treetops 1.03 and 1.80 ms, 90 m above the highest point 0.78 and 2.48 ms, and looking down from there 1.57 and 3.18 ms. Slower than before by 0.1 to 0.5 ms: fading costs about 0.1 to 0.2 ms, and from above the trees now cover the pixels that they should.
- CPU render prep vs 1.0 ms: 0.25-0.28 ms. While two million trees are being sent, up to about 5 ms in a frame, which is over the budget but not over the frame: no frame took longer than 20 ms at 60 fps, where one took 331 ms with the first version of this change.
- GPU memory: about 92 MB for the pictures of the 11 models, by calculation, vs a pool of 128 MB (floor) and 512 MB (reference). The 36 planned models would need about 300 MB, too much for the floor. They need compression first.
- Colours seen from above, compared with near trees: simple trees 0.90 to 1.08 times as bright, pictures 0.92 to 1.07 times (green).
Alternatives: Blending two heights in every pixel looked no better than choosing one per tree and cost up to 0.7 ms.
Tests: Balls around blocks hold all of their trees, pictures from above fit the tree, and the pieces sent to the GPU cover every byte once.
Known issues: While a tree fades, a fine pattern of dots is visible up close in a still picture. The renderer has no antialiasing yet that would hide it.
Concepts: dithering, indirect dispatch
Unsafe / new dependencies: none

## 2026-12-23: Tree images take a fifth of the memory (feat/picture-compression)
What changed: Bark, twigs and far-away pictures are compressed in a way that the GPU reads directly. On a GPU that can't, such as in most phones, they are restored while they are sent, and take as much memory as before.
Why: The 36 planned models would have needed about 300 MB for their pictures. The pool for that is 128 MB on the floor machine.
How it works: Each block of 4 x 4 pixels stores two colours, and for every pixel one of four steps between them. The encoder is our own, about 200 lines, so no new crate was needed.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average:
- GPU memory by calculation: pictures of 11 models 17 MB instead of 92 MB, so about 57 MB for 36 models. Bark and twigs 2 MB per species instead of 8 MB.
- GPU foliage vs 4.0 ms, 200,000 trees: 1.08 ms inside the forest, 0.96 over the treetops, 0.70 and 1.47 from 90 m above the highest point. Two million: 1.33, 1.74, 2.41 and 3.06 ms. Up to 0.1 ms faster than before.
- GPU culling vs 0.5 ms and CPU render prep vs 1.0 ms: unchanged, at most 0.17 and 0.29 ms.
- How it looks: the average difference to the same view without compression is 0.2 of 255.
- Planting two million trees takes 2.6 s in the background: 1.6 s to draw the pictures, and 0.9 s to compress and arrange everything. Drawing them from three heights and at double size is what takes so long. With more species, the baker should do it.
Tests: Gradients and single colours come back nearly or exactly the same, blocks never use the mode with holes, and images smaller than a block work.
Known issues: None new.
Concepts: block compression
Unsafe / new dependencies: none. The GPU feature `TEXTURE_COMPRESSION_BC` is asked for where it exists.

## 2026-12-23: Seven more species (feat/more-species)
What changed:
- The baker grows western hemlock, Pacific silver fir, western redcedar, noble fir, mountain hemlock, red alder and vine maple: 25 new models, 36 in total. "Trees" in the debug panels shows all shapes of one species side by side.
- What used to be fixed numbers for Douglas-fir is now a table per species: how steeply branches rise, how far twigs hang, whether the tip nods, how wide the foot is, the bark and the leaves. The tables are in `tools/baker/src/species.rs`, one line per tree.
- Alder and maple have real leaves, oval and lobed. Vine maple has several stems from one place.
- A forest can mix species.
Why: Step 4 of docs/TREES.md.
Worth knowing: How each species looks comes from general knowledge, not from measurements or photographs. Heights, colours and shapes are for Ales to judge.
Measured: Reference PC, release build, Vulkan, 1920 x 1080: 200,000 Douglas-firs are drawn as fast as before, within 0.02 ms (foliage 1.08 ms inside the forest and 0.96 over the treetops vs 4.0 ms). Near trees have up to 14,400 triangles, simpler ones up to 2,450. Growing all species takes the baker about 6 s. The files take 24 MB together, because their images are compressed now; the Douglas-firs alone took 10.6 MB before. Forests of mixed species aren't planted yet, so not measured.
Tests: All earlier tests of trees and images now run for every species, unchanged. New: two species in one forest keep their own images. Douglas-firs are the same as before to within 0.02 mm.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-23: A forest that follows the ground (feat/forest-placement)
What changed:
- The game now begins with its forest: 2,297,279 trees of eight species over the whole world. The ground shows first, and the trees appear about 10 s later. "Trees" in the debug panels can remove them, plant them again, or show other forests.
- Which species grows where depends on height, wetness, sunlight, rock, how old the stand is, and what grows nearby. Douglas-fir and western hemlock share the low slopes, redcedar and alder the wet ground, silver and noble fir the high forest, and mountain hemlock the ridges.
- Bare rock, thin soil, swamps, frost hollows and high ridges have fewer trees, open water has none, and here and there trees have fallen and left a gap.
- Most of the forest is ancient. Some large patches burned more recently and have younger, even trees, with more Douglas-fir and noble fir.
- The tree benchmark also measures this forest: 14 steps instead of 12.
- The renderer can have 40 tree models instead of 16.
Why: Step 5 of docs/TREES.md.
Worth knowing: What each species likes is general knowledge, not measured. The tables are at the top of `crates/game/src/forest.rs` and easy to change, but every change makes another forest, and the test that knows its hash has to be told.
Shares of all trees: Douglas-fir 28%, silver fir 23%, western hemlock 17%, noble fir 12%, vine maple 7%, redcedar 6%, mountain hemlock 6%, alder 2%. About 101 trees per hectare: at most one per 8 x 8 m, so the small trees below are still missing.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average. Inside the forest, over the treetops, 90 m above the highest point, and looking down from there:
- GPU foliage vs 4.0 ms: 1.33, 1.39, 1.86 and 1.95 ms.
- GPU culling vs 0.5 ms: 0.13, 0.13, 0.26 and 0.25 ms. More than for two million Douglas-firs, because there are 108 lists to fill instead of 33.
- CPU render prep vs 1.0 ms: 0.32 to 0.33 ms, before 0.27 to 0.29 ms, for the additional draw calls.
- GPU memory by calculation: 64 MB for the trees and the lists of what is in view, 57 MB for the far-away pictures.
- Growing the forest takes under 1 s on two threads. Drawing and compressing the pictures of 36 models takes most of the 9.3 s.
Tests: The same forest with one thread and with several, on Windows and on Linux, and with the hash of the reference PC. Species grow where they belong, water stays open, trunks never touch, and the tables match the tree files. Changed test: the benchmark has 14 steps instead of 12.
Known issues: Trees appear all at once. Streams are 16 m wide gaps, whatever their size. The player can walk through trunks.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-23: Wind in the trees (feat/wind)
What changed:
- Trees sway. Tall ones swing slowly and small ones fast, each at its own moment, and the foot of the trunk stands still. On near trees, branches also bob up and down. Gusts travel over the land with the wind.
- "Trees" in the debug panels has a slider for the wind, from still air to a storm. It always comes from the west for now, a little from the north.
- A new test reads and checks all shaders of the `render` crate.
Why: Part of step 6 of docs/TREES.md.
How it works: The GPU moves every corner of a tree when it draws it, from the time and the place alone. The three levels of detail bend in the same way, so a tree that fades from one to the next doesn't show twice. Wind is only something to look at; it isn't part of the world's state.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average, the whole forest: GPU foliage 1.48 ms inside the forest, 1.49 over the treetops, 2.04 from 90 m above the highest point and 2.13 looking down from there, vs 4.0 ms. That is 0.1 to 0.2 ms more than without wind. GPU culling at most 0.26 ms vs 0.5 ms, CPU render prep 0.33 ms vs 1.0 ms.
Found on the way: a mistake in a shader passed every test and only showed when the game started. That is why there is a test for them now.
Tests: Shaders are correct and agree with the code about the size of the forest's data, and wind stays smooth after many hours.
Known issues: Leaves don't flutter on their own, and there is no sound.
Concepts: vertex animation
Unsafe / new dependencies: none. The test uses `naga`, the shader compiler inside `wgpu`.

## 2026-12-23: The forest is ready a little sooner (feat/faster-planting)
What changed: Preparing the forest takes about 8 s instead of 9.3 s on the reference PC, on two threads. Hidden needles no longer get a colour before they are covered up, and images are compressed on both threads.
Why: On the laptop it could take around half a minute, and the tree benchmark waits for it.
What is left: Nearly all of the time goes into drawing the far-away pictures, 24 for each of 36 models. The baker could draw them ahead of time. That would add about 57 MB of files to the repository, and again as much whenever a tree changes, so it needs a decision first.
Measured: Only the loading time changed. The pictures of ten models are the same as before, except for 0.7% of their numbers, nearly all by rounding.
Tests: The earlier ones.
Concepts: none new
Unsafe / new dependencies: none. `render` now uses our own `jobs` crate.

## 2026-12-24: Four ways to give young conifers volume, to compare (feat/conifer-volume)
What changed: "Trees" in the debug panels has a switch for each way, and trees to see them on. None of them is used in the game's forest yet.
- A: trees keep every twig up to 30 m away, whatever their size. This one works for every forest, at once. Before, a 5 m sapling lost its twigs 7 m from the camera, and an 18 m tree at 24 m.
- B: every twig is two crossed cards, with a smaller one that grows up or down beside it. The simpler model has three cards per branch instead of two.
- C: branches are lit like rounded things, and leaves are darker where other leaves are above them. The baker works that out from how many leaves are in each small cube around the tree.
- D: dark twigs hang around the trunk and close the holes.
- "Young firs around the camera" plants 5 m and 18 m Douglas-firs. Switching B, C or D changes them in place. "Side by side" shows the trees as they are now, with B, C and D alone, and with all three.
Why: Step 1 of "Better conifers" in docs/TREES.md. Young trees looked flat, like ferns. Ales wants to judge each way on its own.
To see them: run `cargo run --release -p baker volume assets/experiments` once. The file isn't in the repository, because it is only for this comparison.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average. GPU foliage vs 4.0 ms:
- In the middle of the young firs: 0.49 ms as they are now, 0.54 with A, and with A plus one more: B 1.07, C 0.54, D 0.62. All four: 1.17 ms.
- The whole forest: 1.48 ms inside it and 1.50 over the treetops, and with A 1.49 and 1.50.
- Triangles of the near 18 m tree: 10,494 now, 23,538 with B, 11,124 with D, 24,168 with all. C adds none.
Tests: Each way changes only what it should, the file can be read back, leaves above take light away, and the test trees stand where they should.
Known issues: Trees still have no real shadows; C only darkens leaves inside one tree.
Concepts: ambient occlusion
Unsafe / new dependencies: none

## 2026-12-24: New limbs to compare, and dead trees in the forest (feat/conifer-limbs)
What changed, to compare with switches under "Trees" in the debug panels:
- E: leaves slope down on both sides of a branch, and every twig is folded along its middle, so it looks like a ^ from its tip. A few stray twigs grow on top, more on old trees. This replaces B.
- F: foliage by age. Young trees have straight, dense branches. Old ones have twigs of uneven length and angle with gaps and bare ends, and some branches with few leaves or none.
- G: old trees have dead branches right below the crown, broken shorter further down, and the ends of older ones below that. Some trees have many of those and some few.
- C and D share one switch now. The test trees are 5, 18 and 64 m tall, and the file has to be made again: `cargo run --release -p baker volume assets/experiments`.
What changed in the game's forest: about 5% of the trees are young ones that have died, either whole or broken, and about 1.7% are thick, hollow stumps with a jagged edge. Stands that burned not long ago have more dead young trees and fewer stumps. Any conifer can be one, but the models are those of Douglas-fir.
Why: Ales wants the shape of conifers right before more work on light.
Worth knowing: How many are dead is a guess. The numbers are `DEAD_CONIFERS` and `STUMP` in `crates/game/src/forest.rs`. The forest's hash changed, because it is another forest.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average.
- The whole forest: GPU foliage 1.47 ms inside it and 1.48 over the treetops vs 4.0 ms, GPU culling 0.12 vs 0.5 ms, CPU render prep 0.32 vs 1.0 ms. As before.
- In the middle of the test firs, all with A, GPU foliage: 0.65 ms as they are now, E 0.87, F 0.67, G 0.65, those three 0.91, with C and D as well 0.99 ms.
- From the side, leaves and wood cover 48% more of the picture of the 5 m tree with E and F, 41% more for the 18 m tree, and 7% less for the 64 m tree.
Tests: Old twigs are sparser than even ones, both meshes of every test tree cover about as much, dead wood only grows on trees that aren't young, and the forest has as many dead trees and stumps as it should. Changed tests: the hash of the forest, and the number of Douglas-fir models, 14 instead of 11.
Known issues: Dead trees have no bark of their own. Stumps have no moss or rot yet.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: A scroll bar for the trees panel, and a light sky (fix/trees-panel)
What changed: "Trees" in the debug panels has a scroll bar where it would be taller than the screen. The sky, and what distant hills fade to, is now the light blue Ales chose: red 220, green 220, blue 255.
Why: The panel had grown to 950 pixels, and its lower end couldn't be reached.
Measured: Reference PC, only read from the table on screen: CPU render prep takes about 0.9 ms vs 1.0 ms with the panels open and 0.4 ms with them closed. It was 0.8 ms with the panels open before the bar could be seen. Single frames go over the budget with open panels.
Tests: The open panel fits on a screen 600 pixels high. Removed test: the background had to be a dark green, which is no longer wanted. The one in its place accepts any colour.
Concepts: hexadecimal numbers
Unsafe / new dependencies: none

## 2026-12-24: Fuller limbs for every conifer (feat/fuller-limbs)
What changed: The limbs Ales liked (E, F and G) are now in the game's forest, on all six conifers, with these changes:
- Another card stands on edge along every branch (I). It fills the space above and below the ^.
- Branches are three times as thick, but never more than 0.6 times the trunk where they grow. That limit matters on young trees and near the top.
- Four in five dead branches have broken off, at 12 to 50% of their length, with a splinter at the end. They are as thick as living ones. This includes the branches of dead trees.
- The panel compares limbs as in the forest without I, and with H (a steeper ^), I, both, and C with D. The forest has I. The test trees have to be made again: `cargo run --release -p baker volume assets/experiments`.
Why: Ales asked for a steeper ^ or a card from its top. In pictures and in numbers the card fills more. A steep ^ leaves gaps along the trunk of young trees.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average.
- The whole forest: GPU foliage 1.47 ms inside it and 1.54 over the treetops vs 4.0 ms (before: 1.47 and 1.48), GPU culling 0.12 vs 0.5 ms, CPU render prep 0.33 vs 1.0 ms.
- In the middle of the test firs, all with A, GPU foliage: 0.86 ms without H and I, H 0.92, I 0.85, both 0.89, with C and D as well 0.97 ms. I has fewer twigs, because the card fills part of the branch.
- From the side, a 5 m tree covers 25% more of the picture with I, and 14% more with H. An 18 m tree 19 and 14%, a 64 m tree 23 and 13%.
- The files of the conifers grew from 20 to 27 MB.
Tests: Branches are as thick as they should be, and 15 to 25% of the dead ones are whole. The limits for triangles, and for how much both meshes look alike, are the same as before and hold for every tree.
Known issues: Far pictures still come from the near mesh. Nothing hides the place where a very thick branch enters a thin trunk.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Leaf colours to tune, and narrower limbs (feat/leaf-colors)
What changed:
- "Leaf colours" in the debug panels: for every species a colour near the branch, one at the tips, and one for the treetop with how much of it. Trees change at once, and "Save all species" keeps the colours in `assets/leaf_colors.txt`.
- `baker images <folder>` writes the pictures of bark and leaves as TGA files. Changed ones in `assets/tree_images/<species>/` are used instead: see "Pictures and colours of leaves" in docs/TREES.md.
- Conifer branches are twice as thick as at first instead of three times. The limit of 0.6 times the trunk stays.
- Leaves begin 0.66 of a branch's radius above its middle.
- Twigs get shorter towards the tip of a branch, and the pictures of needles end in a thin tip.
Why: Ales wants to tune how each species looks, and to change the pictures. Three times was too thick.
How: The game multiplies the pictures with the chosen colour divided by their average. The shader tells leaves from wood by how green they are. So nothing has to be baked again, and near and far trees change together.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average.
- The whole forest: GPU foliage 1.57 ms inside it and 1.61 over the treetops vs 4.0 ms (before: 1.46 and 1.53).
- In the middle of the test firs, with A: GPU foliage 0.91 ms (before: 0.86).
- GPU culling 0.12 vs 0.5 ms, and CPU render prep 0.34 vs 1.0 ms, with the panels closed.
- Seen from the side, trees cover 10 to 13% less than before, because limbs are narrower.
Tests: A palette survives being saved, the average colour changes nothing, the average leaves out wood and holes, pictures survive being a file (also compressed, and with the last row first), a changed one replaces the drawn one, and branches are twice as thick.
Known issues: Twigs in far pictures are smaller than a pixel, so they get one colour from between the branch's and the tips'.
Concepts: gradient, TGA file
Unsafe / new dependencies: none

## 2026-12-24: One set of conifers, with the steeper limbs (feat/steeper-limbs)
What changed:
- Ales chose H from the trees side by side: a steeper ^, without the upright card. All six conifers have it now.
- The switches H and I and the trees side by side are gone. "Douglas-firs around the camera" shows the trees of the game, with C + D as the only switch, for the work on light that comes later.
- Douglas-fir leaves are 77 104 58 near the branch and 81 131 112 at the tips.
Why: One set to test, before Ales changes the pictures.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 3 s per view, on average. Ales's own game was open at the same time, so these may be a little high.
- The whole forest: GPU foliage 1.59 ms inside it and 1.53 over the treetops vs 4.0 ms (before: 1.57 and 1.61), GPU culling 0.13 vs 0.5 ms, CPU render prep 0.35 vs 1.0 ms.
- In the middle of the test firs, with A: GPU foliage 0.94 ms, and 1.02 with C and D.
Tests: Shaded trees have the same shape as the others. It replaces the test of all combinations, which no longer exist. The limits for triangles are the same, so twigs are 10% fewer than side by side.
Known issues: Without the card, there are small gaps along the trunks of young trees.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Trees shaped by wind and light, and flat twigs (feat/shaped-trees)
What changed:
- Branches of all conifers are nearly grey, and dead ones a little lighter. Trunks keep their colours.
- Twigs on branches are flat cards instead of folded ones. They hang down on both sides of the branch, so only the branch as a whole has the ^ shape, and each is turned by up to 5 degrees around its own length.
- The 46 m Douglas-fir has a short crown: the top quarter instead of about half. Trees of the canopy get it where others stand close, which is 31% of them.
- Every conifer has a weak side, and older ones have gaps in the crown. Trunks are more crooked.
- Every tree in the world has a "pull": the way that wind and light have drawn it while it grew. It leans that way, by up to 4.5% of its height, and has branches up to 30% longer there and up to 60% shorter on the other side. It is the sum of the wind (from the southwest; strong up high and on ridges, weak behind hills), the light that neighbours leave, the slope, and a little sun from the south.
- The wind that moves the trees now comes from the southwest too, instead of the west-northwest.
Why: Ales asked for them, before more work on light.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 2 s per view, on average. Ales's own game was open at the same time, so these may be a little high.
- The whole forest: GPU foliage 1.65 ms inside it and 1.57 over the treetops vs 4.0 ms (before: 1.59 and 1.53), GPU culling 0.13 vs 0.5 ms, CPU render prep 0.35 vs 1.0 ms.
- In the middle of the test firs, with A: GPU foliage 0.85 ms (before: 0.94).
- The forest is ready after 8.6 s (before: 8.9). A tree still takes 16 bytes.
Tests: Twigs are flat and turned by at most 5 degrees; crowns have a weak side and branches are grey; ridges pull trees along the wind and valleys don't; neighbours push each other away; the share of short crowns; heights that the world is made with match the files; the packed tree reads back right. The limits for triangles and likeness are the same. The number that stands for the forest has a new value, because the trees are different on purpose. They stand in the same places.
Known issues: A far-away picture can stretch to both sides but not lean out of its plane towards the viewer. The lean of an old tree is as strong as that of a young one. The wind is a rule of thumb, not a simulation.
Concepts: bit packing, flagging
Unsafe / new dependencies: none

## 2026-12-24: Bark that keeps still, greyer firs, every twig up to 30 m (feat/steady-bark)
What changed:
- Bark no longer creeps over trunks and branches in the wind. A trunk only sways as a whole, and a branch turns up and down around the place where it leaves the trunk, as one stiff piece. Dead branches only move with their trunk.
- Trees keep every twig up to 30 m away, in the whole forest. That was switch "A" for the test trees. It is on from the start now, and stays in the "Trees" panel to compare. The fading to the simpler tree begins at 30 m; with "A", 30 m was the middle of it.
- The trunks of Douglas-firs, old and young, are as grey as their branches. They are as bright as before. Other species keep their colours.
- docs/TREES.md has a plan for bark, "Bark of Douglas-fir", with sources.
Why: Ales asked for them.
How: The wind moved every corner of a tree up and down at a moment that came from its height and direction, so two sides of one trunk moved differently. Now every corner knows how far out on its branch it is, and the moment of that branch. That takes 4 more bytes per corner, 28 instead of 24, and the tree files grew from 29 to 31 MB. Old tree files can't be read any more.
Measured: Reference PC, release build, Vulkan, 1920 x 1080, 5 s per view, on average, before and after in a row.
- The whole forest: GPU foliage 1.64 ms inside it and 1.58 over the treetops vs 4.0 ms (before: 1.65 and 1.58), GPU culling 0.12 vs 0.5 ms (before: 0.12), CPU render prep 0.34 vs 1.0 ms (before: 0.34).
- Not measured: the middle of a dense stand of young trees, where 30 m costs most. The laptop.
Tests: No trunk moves up or down, and the corners of every triangle move at the same moment; bark of Douglas-fir is as grey as its branches; 30 m is on from the start.
Known issues: Every tree still has its own slight tint, from bluish to yellowish, so some trunks look a little warmer.
Concepts: vertex attribute
Unsafe / new dependencies: none

## 2026-12-24: Bark that grows, as rough height maps (feat/bark-growth)
What changed:
- `baker bark <folder>` grows Douglas-fir bark for seven places: trunks of 20, 80, 180 and 330 years, the last one also 30 m up, and both sides of a leaning tree of 600 years. Each gets a height map and colours of 1024 x 1024 pixels for 1.6 m. `all.tga` shows them side by side: heights, colours, and lit.
- Nobody draws the cracks. They follow from how much the trunk has grown since each layer was made. Colour shows where flakes came off and soft, late bark lies beneath.
- docs/CREDITS.md is new. It lists the sources so far, and Van Pelt's guide.
- docs/TREES.md compares that guide with our tree models.
Why: Ales asked for a reference height map, and for a procedural way to decide crack width and colour.
Measured: Nothing in the game changed, so no stage did. Making all maps takes about 9 s in a release build with compiling, on the reference PC.
Tests: Cracks get deeper and wider with age, 600 years give 30 to 38 cm; no colour on young trees or 30 m up, some at the foot at 330 years, most on the worn side; worn bark is less than half as rough and still over 5 cm thick on average; maps have no seam, and the same row comes out the same twice.
Known issues: Rough on purpose. Breaks across ridges are too straight, and flakes all have a similar size. Many numbers are guesses. The maps aren't in the game.
Concepts: epicormic branch
Unsafe / new dependencies: none

## 2026-12-24: A lab to play with bark and noise (feat/texture-lab)
What changed: `tools/texture_lab/index.html` is a page that grows textures live on the graphics card. It has ten starting points, about 40 sliders, five kinds of noise, "Grow" from 1 to 700 years, and "Breed", which shows eight children of a texture to pick from. It saves seamless pictures of height, colour and normals, and an `old_bark.tga` for the baker. Open it with a double click. Nothing has to be installed.
Why: Ales wants to play with noise and growth to make textures like the bark.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, while everything moves, at 1920 x 1080 with a texture of 2048 pixels, on the reference PC. Not measured on the laptop or the Chromebook.
Tests: Opening the page with `#check` at the end of its address tests that all ten textures have no seam, come out the same twice and aren't flat, that cracks open with age, that saved recipes load again, and the header of the TGA file. All fine in Chrome. The baker reads a saved `old_bark.tga`.
Known issues: Not a part of `cargo test`. The rule for cracks now exists twice, in `bark.rs` and in the page. A saved bark was baked into a Douglas-fir as a test, but not looked at in the game. The font comes from Google when online, and a usual one is used otherwise.
Also: the workspace in `Cargo.toml` leaves the page's folder out, because it took every folder in `tools` for a crate.
Concepts: seamless texture
Unsafe / new dependencies: none

## 2026-12-24: Finer ridges and calmer flakes in the lab (feat/texture-lab)
What changed: Large cracks go 60% as deep. A second, finer set of ridges deepens between 60 and 520 years. Flakes bend with the ridges, stop at cracks, and come off the crowns first; the separate noise for weathering is gone. A flake takes off 3 cm at most, unless a side is worn, and colour begins 0.5 cm deep. New sliders: "Depth of large cracks", "Small ridges", "Small ridges per large one", "Flaking" and "Colour starts this deep". Old recipes still load, but look calmer.
Why: Ales judged the first version.
Measured: No frame stage of the game is affected. The page at 1920 x 1080 on the reference PC, with everything moving: 60 fps with a texture of 1024 pixels (the usual one), 47 with 2048, which was 60 before.
Tests: `#check` also tests that small ridges grow with age. All fine in Chrome.
Known issues: `bark.rs` still has the first version of the rule.
Concepts: octave (already in the glossary)
Unsafe / new dependencies: none

## 2026-12-24: Bark as a net that keeps its area (feat/texture-lab)
What changed: The lab now counts in metres. All growth goes into cracks: first mostly into small ones, later into large ones, half to each at year 180. A layer keeps the size it was made with, and old layers fall off, so ridge tops keep 42% of the surface. Ridges swing against their neighbours and join where they meet, which leaves cracks like lenses. Tiles get wider as a trunk grows, but not taller. Bark is brown, lichen turns it grey and then adds white splotches. More roughness. New sliders: pattern, criss-cross, ridge tops, "Large cracks take over", and the height of a tile. "Separate plates" keeps the older pattern for mud, scales, pine and lava.
Why: Ales judged the second version.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, at 1920 x 1080 with a texture of 1024 pixels on the reference PC.
Tests: `#check` also tests that ridge tops never lose area between 60 and 700 years, for three amounts of criss-cross (1.1 to 6.3 square metres on 1.6 m of trunk), and that small cracks give way to large ones (86% of the relief at 60 years, 27% at 600). This replaces the test that small ridges grow with age, because Ales turned that rule around. All fine in Chrome.
Known issues: `bark.rs` still has the first version of the rule. Recipes from before today load, but look different.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Layers of a fixed size, and 12 major ridges (feat/texture-lab)
What changed: In the lab, a layer made when the trunk was d thick covers pi x d of the way around for ever. Before, ridge tops kept a share of the surface. A ridge top breaks off when it gets too high for its width (1.3 times, give or take a third for each ridge). There are 12 large ridges around a trunk instead of 32. Small cracks are as deep as large ones at first, and stop at about 90 years. The sides of ridges break into plates, 20 years thick. The camera no longer moves back while a trunk grows, which had made ridges look shorter. New sliders: "Tiles around the trunk" and "Ridge tops break at", instead of "Ridge tops".
Why: Ales judged the third version.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, at 1920 x 1080 with a texture of 1024 pixels on the reference PC.
Tests: `#check` tests that the first layer keeps its size from 150 to 700 years, within -7% and +15%, for three amounts of criss-cross. This is stricter than the test it replaces, that ridge tops never lose area. It found a seam in "Worn side", from a rounding mistake in numbering ridges, which is fixed. All fine in Chrome.
Known issues: `bark.rs` still has the first version of the rule. "Make a tile 1.6 m wide" fits whole tiles around the trunk, as the game does, so tiles are only about 1.6 m wide. It also rounds to whole ridges in a tile, which can change how many there are around the trunk. Recipes from before load, but look different.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Less repetition in the lab, and bark that grows with the trunk (feat/texture-lab)
What changed: Every ridge swings in its own uneven rhythm ("Uneven rhythm"; 0 is like a clock). Tiles of bark are 5 m tall instead of 2.5 m, so the pattern repeats half as often. Tiles that are taller than wide get more rows of pixels, also in saved pictures, so they stay as sharp. "Small ridges down per large one" is a slider of its own now. The thickness slider is now the trunk under its bark, and the floor of the deepest cracks sits on it. Bark gets thicker with that trunk: before, a thin and a thick tree of the same age had cracks of nearly the same depth, and rougher bark pushed the floor of the cracks inwards.
Why: Ales saw the large ridges repeat vertically, asked for the slider, and noticed that the depth of ridges did not follow the size of the tree.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, at 1920 x 1080 with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` also compares the bark with itself, moved up by one swing. With an even rhythm it is a copy (1.00), and usually there is no likeness (-0.08). Ridges are 13 to 14% as high as the trunk is thick for trunks of three sizes, and the floor of the cracks stays within 3 cm of the trunk with 4 cm of roughness. It also checks a tall TGA file. All fine in Chrome.
Known issues: The picture for the game is still 1.6 m tall, because the game repeats bark every 1.6 m. There, large ridges will repeat until the game can use taller pictures. `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Bark no longer seems to cut into the trunk (feat/texture-lab)
What changed: The camera of the lab keeps its distance to the middle of the trunk. It used to keep it to the front of the bark, so when bark grew, the bark seemed to stay and the cracks to sink in just as far. "Fit trunk" moves the camera to show the whole trunk.
Why: Ales saw bark grow inwards as much as outwards. The shape itself was right.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, on the reference PC.
Tests: Looked at pictures with six amounts of bark, and six ages. `#check` is still all fine in Chrome, but doesn't cover the camera.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Straight ridges that cross now and then (feat/texture-lab)
What changed: Ridges in the lab no longer swing all the time. They run straight, and each pair of neighbours leans over to meet at places of its own: a large ridge about every 20 widths, a small one every 6.5. A width is a ridge and its crack at 300 years. In some places all ridges lean gently together. New sliders: "Large ridges cross after", "Small ridges cross after", "Length of a crossing" and "Gentle diagonals". "Plates down" and "Small plates down per large one" now only matter for separate plates. Tiles of fir bark are 6.4 m tall.
Why: Ales judged the version before.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, at 1920 x 1080 with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` found that layers lost 8 to 15% of their size where ridges meet. Fixed: the first layer now stays within -6% and +10%. The check for an even rhythm uses shorter crossings, because long ones left no room for an uneven rhythm. Likeness is 1.00 with an even rhythm and 0.09 without. All fine in Chrome.
Known issues: "Make a tile 1.6 m wide and tall" leaves room for few large crossings. `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Layers, rounded tops and pulled-apart ridges in the lab (feat/texture-lab)
What changed: "Old Douglas-fir" in the lab is now the recipe Ales tuned by eye, and the other fir presets start from it. New sliders in a group "Layers": layers like tree rings on the walls of cracks, rounded ridge tops, breaks across ridges that open with age, and colour by the age of the layer (silver-grey where it weathered longest, red-brown where it is new). Small ridges now sit on the large ridge they belong to, so a large crack moves them apart where it used to cut through them. Small cracks stop growing more sharply at the takeover age.
Why: Ales compared the lab with live trees.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` has a new part: small cracks must grow between 60 and 120 years, and grow less than 15% between 300 and 600. Bark missing because of them, per metre of trunk: 7.4, 21.4, 26.0 and 25.6 cubic decimetres at 60, 120, 300 and 600 years (with a takeover at 90 years). The older parts of the check run with the four new effects off. All fine in Chrome.
Known issues: Layers are thin, so they show up close and fade at a distance or at low detail. The lab makes a height map, so a layer can't hang over the one below. `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Tapered cracks and cupped ridge tops in the lab (feat/texture-lab)
What changed: A new slider "Tapered cracks" narrows every crack to a line at the bottom; 0 gives the flat floors from before. Flat floors came from two places: where ridges lean apart, everything beyond a fixed distance became floor, and rough edges of small cracks reached the middle. "Ridge tops: cupped or round" now goes below 0, where edges curl up. Layers on crack walls are uneven in thickness, wavy, and missing in places.
Why: Ales asked for tapered cracks and couldn't find a setting for concave bark.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` has a new part: tapered cracks must have less than half the flat floor of untapered ones, and under 2% of the bark (3.2% before, 1.0% now). The check that small cracks give way to large ones failed at first. It counted worn-off ridge tops as cracks: 28.5 mm at 600 years on bark without any cracks. It now measures without that wear, and without the 5% of large cracks that were left in its "small cracks only" tree. What it demands is the same. All fine in Chrome.
Known issues: Cupping curls edges up, but a height map can't make them hang over the crack. `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Bark falls in chunks and turns grey again (feat/texture-lab)
What changed: Two new sliders under "Flakes". "Fall in chunks": a chunk is the top of a ridge from one break to the next, now and then of a whole large ridge. At 0 only small flakes fall, as before. "Years to turn grey again" (5): each fallen spot has a date, starts in the colour of new bark and ends in that of the oldest. Every spot falls again after 12 to 60 years, sooner with more weathering. The walls of cracks keep their colour.
Why: Ales asked for erosion that follows the ridges, and for exposed bark that ages.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` has three new parts: bark gets redder with a longer fading time, crack walls don't change with it, and chunks have less than 80% of the edge that small flakes have for their size (0.313 against 0.450). All fine in Chrome.
Known issues: When a spot falls again, its colour starts anew but its depth stays the same. `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: One colour scale from new to old bark (feat/texture-lab)
What changed: Fallen spots and crack walls in the lab share one scale from "Newest bark" to "Weathered longest", with a new shade every 5 years (new slider "Years per shade"). Fallen spots also grade from their rim to their middle. "Years to turn grey again" is now 20, because at 5 there is room for only one shade.
Why: Ales asked for a gradient between the two colours, in steps of about 5 years.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` has a new part: shades of 1 and 5 years give nearly the same redness, and one shade of 20 years gives more. The check for fading colour now uses shades of one year, because 1 and 5 years are the same shade otherwise. What it demands is the same. All fine in Chrome.
Known issues: On steep crack walls a shade is thinner than a pixel, so it looks smooth there. `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Young bark turns grey within five years, and Ales's final recipe (feat/texture-lab)
What changed: "Old Douglas-fir" in the lab is Ales's final recipe, and the other fir presets start from it. The colour of the outermost bark now counts from year 0 of the tree, over "Young bark is grey after" (5) years. Before, it counted from the first cracks, so a trunk stayed red-brown for 19 years and turned grey within two. The first cracks also get their colour slowly, over ten years. Bark that isn't many years thick yet has thinner sheets.
Why: Ales saw the leap at about 20 years.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, with a texture of 1024 x 2048 pixels on the reference PC.
Tests: `#check` has a new part: the colour of a trunk of 1 to 30 years, year by year, without leaps. Redness is 64, 45, 31, 18 and 10 in the first five years, and between 10 and 22 after that. The new recipe also made the check for seams fail, and it was right: chunks at the top and bottom of a tile could get different numbers, because mod() with decimals may give n in place of 0. They use whole numbers now. All fine in Chrome.
Known issues: `bark.rs` still has the first version of the rule.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: The baker grows the bark of the lab (feat/texture-lab)
What changed: `tools/baker/src/bark.rs` is rewritten. `baker bark` now grows the bark of the lab with Ales's final recipe. Maps are 8 m tall and reach half of the way around the trunk, in 1024 x 2048 pixels. A sheltered side keeps more bark than the recipe says, because the guide of Van Pelt names up to 35 cm and the recipe alone gives about 20. The game doesn't use these maps yet.
Why: Ales finished the recipe.
Measured: No frame stage is affected. Growing all seven maps took 29 s on the reference PC, with the build. Compared with the lab, pixel by pixel, for trunks of 80, 330 and 600 years: heights differ by 0.03 to 0.06 cm on average (correlation 0.9999), colours by less than 1 step of 255.
Tests: One new test: a young trunk turns grey slowly and stays grey. Limits of the old tests are the same. What the test for colours counts has changed with the rule: it counted fresh spots only where the bark beneath was made after year 200. Now chunks fall once the trunk is that old, whatever lies beneath, so it counts all fresh spots. Tests use maps of 128 x 256 pixels.
For the decision on image size (calculated, not measured): bark images in the game are 512 x 512 for 1.6 m, so 3 mm per pixel and 1.4 MB each. For 8 m that is 16 mm per pixel, too blurry close by. 1024 x 2048 gives 2 to 4 mm on trunks up to 330 years, for 11 MB each, or 2.8 MB with BC7 compression. Five ages would be 56 MB or 14 MB, of 384 MB for all vegetation on the Deck.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: The bark of the lab in the game (feat/lab-bark)
What changed: Living Douglas-firs have the bark of Ales's recipe. The baker grows five, of 30, 85, 190, 360 and 600 years, and each model gets the one that fits its thickness best. Images are 1024 x 2048 pixels for 8 m of trunk, compressed as BC1. Tree files can hold such large images beside the small square ones (`TREES 04`), and the renderer has a second set of images for them, without knowing about species. The far-away pictures of trees show the same bark. Light doesn't know the depth of cracks yet, so they are darkened in the image. Fallen spots now turn grey in 10 years in place of 65, in the lab and in the baker (in the commit before, on feat/texture-lab).
Why: Ales chose the compressed 1024 x 2048 images, and 10 years for now.
Measured: GPU Foliage, 1920 x 1080 on the reference PC, budget 4.0 ms, two runs each of 4 s: Douglas-firs from the inside 1.17 ms before, 1.22 now; from above 1.22 before, 1.26 now; the whole forest 1.64 before, 1.66 now, and 1.58 from above both times. Culling is the same, 0.12 of 0.5 ms. Not run on the laptop, so there is no estimate for the Deck.
Memory (calculated): 1.4 MB for each image with its smaller versions, 7 MB for five, of 384 MB for all vegetation on the Deck. The entry before this one said 14 MB with BC7: the game already had BC1, which is half of that and needs no new crate. GPUs without BC1, such as the one of the Pixel 7a, need 56 MB. `douglas_fir.trees` grew from 7.0 to 12.2 MB.
Tests: Two new ones: cracks get darker in the game and every trunk finds its bark, and a mesh whose bark is missing is refused. The test for reading and writing tree files covers large images too. No old test was loosened. But the one that Douglas-fir bark is as grey as the branches looks at the small images, which only dead trunks and thin wood still use. The new bark is redder than the branches, as in the recipe.
Known issues: Pale lichen from the recipe repeats every 8 m on a trunk, easy to see on the 190-year bark. One bark covers the whole height of a trunk, so tops of old trees have old bark too.
Concepts: texture array
Unsafe / new dependencies: none

## 2026-12-24: Younger bark higher up, and one grey for trunk and branches (feat/lab-bark)
What changed: Along the trunk of a living Douglas-fir, bark changes from old to young, as the wood does. The thickness at each height decides which of the barks it has, and there is a sixth one now, of 12 years, for the tops. Between two barks, dark cracks change first and grey plates last. Trunks are 40% greyer than the recipe in the lab, still a little red-brown. Living branches are as bright as the grey plates of trunks (119 of 255, before 104). For that, the smooth bark image of Douglas-fir is 20% brighter, which also makes thin dead trunks paler. A top that has folded over keeps the bark of its trunk.
Why: Ales asked for a slightly greyer trunk, branches that match it, and newer bark on higher parts.
Measured: GPU Foliage, 1920 x 1080 on the reference PC, budget 4.0 ms, one run of 4 s each: Douglas-firs from the inside 1.22 ms before, 1.23 now; from above 1.26 before, 1.24 now; the whole forest 1.65 before, 1.66 now, and 1.58 from above both times. No difference beyond chance. Not run on the laptop, so there is no estimate for the Deck.
Memory (calculated): 8.4 MB for six images, 1.4 MB more. Vertices are as large as before: trunks don't swing like branches, so the number for that says which bark they have. `douglas_fir.trees` is 13.3 MB.
Tests: Three new ones: branches are as grey as the plates, bark between two is cracked like the older one first, and bark is never younger further down. One old test changed: "all corners of a triangle have the same moment" no longer holds for trunks with grown bark, because the number means something else there. That those trunks don't swing is still tested.
Known issues: Thickness stands for age, so a thin old tree gets bark that is too young. Pale lichen still repeats every 8 m.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: A lab for twigs (feat/twig-lab)
What changed: `tools/twig_lab/index.html`, a page like the bark lab. It grows a conifer twig from 0 to 20 years, one piece for every year, with sliders for growth, where side shoots are, their angles, needles, wood, moss, lichen and colours. Nine starting points. The same twig can be shown with real needles, put together from four flat building blocks, or as one crossed pair of cards, from 30 cm to 10 m away with the camera angle of the game. Pictures can be saved as TGA for the baker, or as PNG.
Why: Ales wants to find the look of twigs before near trees get cards for single twigs.
Measured: No frame stage of the game is affected. The page runs at 60 fps, the limit of the screen, on the reference PC, while it grows and with 34,000 needles and pieces of moss. The 5-year Douglas-fir twig has 8,648 needles: 146,672 triangles here, or 1,680 as building blocks, without its wood.
Tests: `#check` grows every starting point twice and compares them, and tests growth, bare wood, density, moss, angles, the edges of pictures, that plain blocks fit onto each other, the sparse halves, the lighter tips, and that smaller versions of a picture cover as much. All fine in Chrome.
Known issues: The game can't use the building blocks or the picture from the side yet. Moss isn't in the building blocks, it is still drawn on top of them. Sizes come from general knowledge, not from measurements.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Blocks from the real twig, and needles that age (feat/twig-lab)
What changed: The four building blocks of the twig lab are now pictures from above of a straight piece of the twig itself, with its needles, wood, bud, moss and colours, instead of a simpler copy. A tip is photographed at one year, a plain piece at an age with its own slider. Needles have blunt tips. Every needle is darker at its foot, gets darker with the years, and gets a yellow tip after a while. A new group "Needle colours" and sliders for blunt needle tips and full round shoot tips.
Why: Ales asked for blocks that follow the settings of the branch, bullet-shaped tips, and colours that change with age.
Measured: No frame stage of the game is affected. The page still runs at 60 fps, the limit of the screen, on the reference PC. A needle has 20 triangles instead of 12 for its round tip: 228,416 for the 5-year Douglas-fir twig. As building blocks it stays at 1,680, without its wood.
Tests: `#check` also tests that blocks change with needles, angles, wood, yellow tips, age, moss, parting and blunt tips, that new needles have no yellow, and that old ones darken year by year while new ones don't. All fine in Chrome.
Known issues: All plain cards share one picture, so on cards the colours of the years between a tip and the oldest wood don't differ. Recipes from before get the new settings at their starting values and look a little different.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Cards as large as the real twig (feat/twig-lab)
What changed: In the twig lab, pictures on building blocks keep their real size. A tip card goes on past the bud as far as needles reach, a short piece shows a part of a picture instead of all of it squeezed together, and every card is as wide as needles get in its own direction.
Why: Ales saw that cards were smaller than the outline of the real needles. A tip card ended at the bud, about 2.5 cm too early, and short pieces had narrower cards.
Measured: No frame stage of the game is affected. From above, cards fill 95 to 99% of the outline of the real needles, before 66 to 85%, and 2 to 5% outside of it. From the side 87 to 98%, before 53 to 90%, and 6 to 23% outside. Ends are at most 2 mm apart, before up to 28 mm. In cells of 4 mm, for six starting points. The 5-year Douglas-fir twig has 1,684 triangles, before 1,680, without its wood.
Tests: `#check` compares these outlines for six starting points, from above and from the side. All fine in Chrome.
Known issues: Upright cards show the picture from above as well, so from the side they are less exact, most for Douglas-fir in shade. Cut needles can be seen from close up at the lower end of a twig, where the card starts.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Looser needles on twig cards (feat/twig-lab)
What changed: In the twig lab, needles on the pictures of building blocks have narrow bases, uneven widths and less even places and directions, are 20% narrower on average, and go from dark at the shoot to light outside. Five new sliders under "Building blocks" set how much. The real needles stay as they were.
Why: Ales asked for it, so that cards look more like single needles. Flat cards don't get the shade that real needles give each other.
Measured: No frame stage of the game is affected. From above, cards now cover 80 to 105% as many pixels as the real needles for six starting points, 95% on average. From the side 92 to 131%. The outline stays within the limits of the last entry. Numbers of cards and their triangles are the same.
Tests: `#check` also tests that each new slider changes the pictures, and prints how much is covered. All fine in Chrome.
Known issues: "Three years, for cards" is the thinnest from above, at 80%. Tips on very short shoots are still fuller and lighter than real ones.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Twig cards that don't vanish far away (feat/twig-lab)
What changed: In the twig lab, cards keep their volume when the camera moves away. Smaller versions of a picture are plain averages now. Up close the most solid pixels are drawn, as many as in the largest version. From about 1 m on noise takes over step by step: where needles cover a third of a pixel, a third of the pixels is drawn. The noise sticks to the card.
Why: Ales saw cards shrink and then disappear when zooming out. The solid pixels of small versions were all along the shoot, so cards got thinner. In the smallest versions, 2 x 2 pixels and 1 x 1, no pixel was solid enough, so cards that used them weren't drawn at all.
Measured: No frame stage of the game is affected. Pixels filled by the 5-year Douglas-fir twig in sun, compared to its real needles: at 5 m 82%, before 60%; at 10 m 81%, before 11%; at 15 m 79%, before 8%. In a picture of 1000 x 800 pixels.
Tests: `#check` compares the brightness of blocks and real needles for six starting points at 0.5, 1, 3, 5 and 10 m: 81 to 121%, allowed are 70 to 140%. It also tests that all versions cover the same on average. All fine in Chrome.
Known issues: Far away, cards look grainier than real needles. The game cuts out its leaf cards with the old rule (`mip_levels` in `impostor.rs`), so small cards would vanish there too. Not changed yet.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Fuller, lighter twig cards, and needles that change to cards (feat/twig-lab)
What changed: In the twig lab, cards have 25% more needles, their widths and places are more even, fewer pieces are sparse (15% instead of 25%), and the gradient is lighter. New sliders for needles on cards and brightness of cards. A new view "Needles, then cards" shows real needles up close and cards further away. Two sliders set where the change ends (5 m) and how long it is (2 m). Each pixel shows one of both, by the same noise the game uses between two levels of a tree. New buttons for 4 m and 5 m away.
Why: Ales asked for denser, more even and lighter cards, and thinks single needles are only needed up to about 5 m if the change is smooth.
Measured: No frame stage of the game is affected. Brightness and size together, compared to real needles at 5 m, for six starting points: 99 to 127%, 114% on average. With "Brightness of cards" at 0.9 it is 87 to 114%, 100% on average. In the middle of the change the picture is as bright as the average of needles and cards.
Tests: `#check` also tests the change (only needles at 1 m, half way at 4 m, only cards at 7 m) and the new sliders. The test that plain pieces fit onto each other now allows as much difference as between neighbouring rows inside the pictures (9 and 10 pixels) where that is more than the old limit of 3, because more needles cross the edge. Measured 6 and 0. All fine in Chrome.
Known issues: Cards are a little yellower than real needles at 4 m. One 5-year twig with real needles has 265,520 triangles here with its wood, about 17 times the limit of a whole near tree in the game (16,000), so real needles up to 5 m need far simpler needles or a shorter distance.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Another quarter more needles on twig cards (feat/twig-lab)
What changed: In the twig lab, "Needles on cards" starts at 1.56 instead of 1.25.
Why: Ales asked for another 25%.
Measured: No frame stage of the game is affected. The number of cards and their triangles is the same. From above, cards cover 101 to 113% as many pixels as real needles for six starting points. Brightness and size together at 5 m: 101 to 133%, 119% on average.
Tests: `#check` is all fine in Chrome. Noble fir is at the upper limit of 140% at 10 m.
Known issues: As in the last entry.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Groups of twig cards, and an uneven gradient (feat/twig-lab)
What changed: The twig lab has a third step for cards. Up to 8 pieces that grow from each other are one group, and become two larger cards: one in the plane the shoots lie in, one upright through the spine. Each group has its own two pictures of 128 x 128 pixels, taken of its small cards. New view "Groups of cards". "Changing by distance" goes from real needles (up to 0.3 m) over small cards (up to 2 m) to groups, with sliders. The dark middle of small cards is now stronger in some places than in others, and changes smoothly along a shoot (slider "Uneven gradient").
Why: Ales asked for a cheaper step that might hold up to about 5 m, and saw lines where the same gradient repeats from card to card.
Measured: No frame stage of the game is affected. 5-year Douglas-fir twig: 154 cards instead of 842, 308 triangles instead of 1,684. With wood 1,540 instead of 3,444. Brightness and size together, compared to small cards, for seven starting points at 1 to 10 m from above: 87 to 110%. From the side and below at 2 and 5 m: 83 to 105%. Making the pictures of that twig takes about 85 ms in the browser.
Tests: `#check` also tests that every piece is in exactly one group of at most 8, how groups compare to small cards from above, from the side, from below and along the twig, and that the uneven gradient changes the picture but hardly its brightness. All fine in Chrome.
Known issues: Straight along a thin twig both cards of a group are seen from their edge: "Three years, for cards" keeps only about 55% there, so the test allows more from that direction. The pictures need more memory than the four blocks: 154 of them are about 3.4 MB compressed (calculated: 1 byte per pixel, and a third more for smaller versions). Bare wood is now most of the triangles.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: A test Douglas-fir from twig cards (feat/twig-fir)
What changed: The debug panel "Trees" can plant 5 m Douglas-firs whose leaves come from Ales's recipe in the twig lab. The lab has a new button "Save for the game", which writes ten twigs of one to five years with their cards and pictures. `baker twigs` puts them on the branches of two trees. The renderer can draw leaves as cards of two sizes: small ones up to about 1 m from the camera, and large ones, each with a picture of about five shoots, further away. Both use the lab's rule for what is cut out, so they don't vanish far away. A tree now has two distances up to which it is a mesh, one for the near mesh and one for either. The forest itself has not changed.
Why: Ales chose a recipe and wants to know how such trees look and what they cost.
Measured: Reference PC, 1920 x 1080, GPU foliage, budget 4.0 ms. A thicket of 5 m firs, 4 m apart: 1.5 to 2.7 ms, with today's trees 0.26 to 0.42 ms. One tree alone: 0.05 ms from 10 m, 0.24 from 3 m, 1.4 from 1.3 m and 2.4 from 0.9 m. About 1.0 ms of the thicket stays with a quarter of the pixels, so that part is triangles. Drawing depths first makes it slower (6 m: 2.2 instead of 1.6 ms), and meshes only up to 15 m save 0.4 ms. The whole forest as it is costs the same as before: 1.66 ms. Triangles of a tree: about 36,000 with large cards, and 223,000 to 247,000 with small ones too. The Steam Deck was not estimated, because there is no laptop log of this.
Memory: calculated, about 12 MB for the pictures and 37 MB for the two trees.
Tests: reading the lab's file and refusing damaged ones, what is in which mesh, the same tree every time, the smaller versions of pictures, and large meshes in tree files. `#check` in the lab is all fine. The new button in the panel was not clicked in a test.
Known issues: The simplest mesh has more than twice the 16,000 triangles that the game's own trees may have near the camera. That limit still holds for those: these trees aren't among them. A thicket and the forest behind it together would be close to the budget or over it. Real needles up to 30 cm are not in the game yet. A tree carries all its small cards on its own instead of sharing twigs.
Also fixed: nothing could be built on `feat/twig-lab`, because Cargo took the folder of the twig lab for a crate.
Concepts: mipmaps, texture atlas
Unsafe / new dependencies: none

## 2026-12-24: The whole tree in the twig lab (feat/tree-lab)
What changed: The twig lab has a second view, "Whole tree". It grows a young conifer from the twig in the page, with sliders for its shape and for how twigs sit on branches. The tree can be seen in four stages: small cards, groups of cards, whole branches (two or three cards each) and one picture of the whole tree. Two stages can be shown side by side or in turn, at any distance, and "By distance" changes between them as you zoom. A table compares size (pixels filled), light and colour of every stage with small cards. "Match all" finds the fullness and light that make them equal. The light is the game's. Recipes hold the twig and the tree, and Ales's Douglas-fir is a new starting point.
Why: Ales asked for a tool like the twig lab for the whole tree, to match the models at every distance before cheaper stages go into the game.
Measured: No frame stage of the game is affected. The 5 m Douglas-fir has 207,624 triangles as small cards, 41,332 as groups, 740 as whole branches and 2 as one picture. Compared to small cards, before matching: groups 98% size and 105% light at 2.6 m, whole branches 104% and 93% at 6 m, one picture 86% and 105% at 30 m. After matching all three are 100% there, and at twice the distance 100 to 106% in size and 100 to 103% in light.
Tests: `#treecheck` tests that the same recipe gives the same tree, that shape sliders do something, that stages get simpler, the matching, and that nothing is missing at six distances. `#check` is all fine too. The buttons, undo, recipes and matching were also clicked through in Chrome.
Known issues: The game does not read the tree's recipe yet: `baker twigs` still has its own shape for the tree. Whole branches are smoother and have more contrast than groups when seen from 6 m side by side. The table compares averages over the tree, so it doesn't see that. There is no ground, no wind and no shadow from one branch on another, only less light inside the crown.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Folded cards for whole branches (feat/tree-lab)
What changed: In the whole tree of the twig lab, the flat card of every whole branch is two cards that meet in the middle. Their heights at the start, the middle and the end are the ones that fit the needles of that branch best. Both halves use the picture that was there before. "Parts of the flat card" switches back to one.
Why: Ales suggested it, because branches bend upwards and a flat card can't follow that.
Measured: No frame stage of the game is affected. Filled pixels in another place than with small cards (squares of 8 x 8 pixels, matched size and light, four sides): 19% instead of 24% at 6 m, 16% instead of 20% at 12 m, and 11% instead of 17% at 6 m seen from 5 m up. Groups of cards have 5% at 6 m. Triangles of the 5 m fir: 912 instead of 740. No more memory for pictures.
Tests: `#treecheck` also tests the fold on a made-up branch, and that folded cards are closer to small cards than flat ones. All fine, `#check` too.
Known issues: Whole branches still have more contrast than groups, because each card has almost one direction for light.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Directions for whole branches, and changes branch by branch (feat/tree-lab)
What changed: In the whole tree of the twig lab, every whole branch has a second picture that says where its needles face, so light and dark mix within a card. Pictures are 384 pixels wide instead of 256 (slider, up to 512), those of directions half as wide. Every branch changes from groups to a whole branch at its own distance, measured to a point just past its middle; "Change branch by branch" switches back to the whole tree at once. The change starts at 4.5 m instead of 6. The third card, across the branch, is gone. The table also compares contrast: how much squares of 8 x 8 pixels differ in light. The line below the tree shows the memory of the branch pictures and, with "By distance", the triangles at this distance.
Why: Ales wanted the direction pictures, sharper pictures and changes per branch, and saw that the card across the branch adds more errors than it hides: it stood out as upright spikes.
Measured: No frame stage of the game is affected. Contrast compared to small cards at 6 m: 97%, before 106%. The average hides the main gain, which is that single branches are no longer almost black. Triangles in a thicket of 5 m firs 4 m apart, within 12 m (calculated for groups and whole branches): 429,000 when whole trees change at 6 m, 354,000 branch by branch at 5.5 m, where the closest whole branch is as far away as before, and 241,000 at 4.5 m. Without the third card, filled pixels in another place: 19.2% instead of 18.8% at 6 m, 12.6% instead of 11.5% from 5 m up, 10.1% instead of 6.1% from 9 m up. Triangles of a tree 740 instead of 912. Pictures of branches 8.8 MB instead of 13.3 (calculated, compressed). 256, 384 and 512 pixels give the same numbers from 4 to 12 m.
Tests: `#treecheck` also tests the contrast of whole branches and that branches change one by one. `#check` is all fine, and the buttons were clicked through in Chrome.
Known issues: Without the third card, whole branches fill 89% of the pixels before matching, and "Match all" sets their fullness to about 1.8. That makes them too full from above. Branches that point at the camera become thin lines. Their contrast can't be matched by a slider, nor can that of the one picture (111% at 30 m).
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Mixed heights far away, and groups for branches that point at the camera (feat/tree-lab)
What changed: Two things in the whole tree of the twig lab. The farthest stage has pictures from three heights and showed the nearest one. Now every pixel picks one of the two nearest by noise, so one fades into the other. And branches that point at the camera, within about 18 degrees, stay groups of cards up to 10 m (new slider) instead of 4.5 m. Up to about 37 degrees the distance gets shorter step by step. Branches on the far side that point away don't count.
Why: Whole branches are flat cards, and from their tip they were thin lines. Ales also asked for a soft change between the far pictures. Blending two of them for every pixel cost up to 0.7 ms in the game, picking one reads no more pictures than before.
Measured: No frame stage of the game is affected, and the noise was not measured in the game. Most change of the farthest stage while the camera rises by one degree at 30 m: 8%, before 62%. Triangles in a thicket of 5 m firs 4 m apart, within 20 m (calculated): 372,000, before 273,000; with the new slider at 8 m 326,000. If branches that point away counted too it would be 504,000. Pixels in another place than with small cards at 7 m: 16.7%, before 18.3%.
Tests: `#treecheck` also tests that heights no longer jump, and that the groups on branches that point at the camera bring the tree closer to small cards. `#check` is all fine, and the buttons were clicked through in Chrome.
Known issues: While two heights mix, the far tree looks a little grainy.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-24: Branches change by what would appear (feat/tree-lab)
What changed: In the whole tree of the twig lab, a new rule decides when a branch turns from one flat pair of cards into groups. The lab measures for every kind of branch how much of it whole branches lack, from 49 directions. Each branch then changes where that would be 600 pixels of a picture 1080 pixels high. Sliders: "Pixels that may appear at once", the least and the most distance, and how long the change takes. The rule for branches that point at the camera is gone: the new one covers them. Trees saved before get the new starting values.
Why: Ales saw a few branches shimmer into existence when coming closer. Averages over the tree hardly show those, so rules are now compared by their worst spot (most pixels missing in a square of 48 x 48) and by spots where most is missing.
Measured: No frame stage of the game is affected. At 5 to 15 m from eight sides, both rules with 373,000 triangles in a thicket of 5 m firs within 20 m: worst spot 405 to 409 pixels, before 571; vanished spots per view 2.9, before 5.8. Compared to one distance for all branches (5.2 m) at the same cost, from 20 views at 5 to 11 m, the gain is smaller: worst spot 390 instead of 436, vanished spots 57 instead of 70. One number scales the rule: 200 pixels take 1,014,000 triangles (worst spot 289), 300 take 696,000 (351), 700 take 328,000 (472).
Tried and dropped, at the same triangles: the angle of the flat card, less weight for hidden branches, more weight for branches that vanish almost completely, and pixels per triangle. None beat the plain rule on the worst spot. A fade over 35% instead of 16% of the distance takes 59% more triangles.
Tests: `#treecheck` tests that branches lack more seen from their tip than from above, that fewer pixels take more triangles, and that the rule has a better worst spot and fewer vanished spots than one distance for all branches with the same triangles. `#check` is all fine, and the buttons were clicked through in Chrome.
Known issues: A few thin branches are left in some views. How much a branch lacks is measured on its own, so what hides behind other branches counts too. "Match all" compares whole branches at twice the least distance now.
Concepts: screen-space error
Unsafe / new dependencies: none

## 2026-12-24: The tree from the lab in the game (feat/lab-tree)
What changed: The game can draw a whole tree from the twig lab, with all four stages. The lab has a new button, "Save this tree for the game"; its file goes to `assets/experiments/fir.branches`. In the game: "Trees", then "Douglas-firs from the tree lab". That plants 11.5 m firs from Ales's recipe (`tools/twig_lab/recipes/douglas_fir_tree.json`) around the camera. A slider, "pixels may appear", sets how soon branches turn into groups of twigs. A tree has 207 branches, but only 18 different ones are in memory. Every frame the GPU goes through the branches of all trees within 18 m, leaves out those out of view, and picks a stage for each. Trunks have the bark of the game's own firs. Pictures of all far trees, also in the real forest, now change from one height to the next pixel by pixel instead of at once, as in the lab.
Why: Ales wants to know what these settings cost. The single number for quality is also meant for faster computers later.
Measured: Trees and foliage, RX 6600 XT, 1920 x 1080, Vulkan, budget 4.0 ms. In a stand of these firs 4 m apart, at 600 pixels as in the recipe: 0.43 ms in a gap 10 m from the nearest tree in front, 0.73 at 6 m, 1.09 at 3 m, 1.74 at 2 m, 2.93 at 1.3 m, and 3.26 ms among the branches, 0.6 m from the trunk (99th percentile 3.54). At other settings, 10 m and 1.3 m away: 1500 pixels 0.37 and 2.64 ms, 200 pixels 0.93 and 3.55 ms. 100 pixels take 3.89 ms at 1.3 m, with a 99th percentile of 4.16: over budget. Today's young firs in the same places: 0.22 to 0.43 ms. Choosing trees and branches: 0.03 ms, budget 0.5. Among the branches small cards take 2.0 of the 3.26 ms, groups 0.9, and whole branches almost nothing. Mixing heights in the real forest: no difference in three views (0.422 and 0.423 ms). Memory, calculated: 21 MB for pictures and 4 MB for the rest, however many trees there are. No Steam Deck estimate: that needs a log from the laptop.
Tests: Reading the lab's file and refusing broken ones, draw calls and lists, the ball around a branch, the quality number, and the layout of the new shader data. The lab's own checks are all fine. The button and slider in the game were not clicked, only the same trees through the benchmark.
Known issues: Trees beyond 18 m, one picture each, look thinner and more layered than nearer ones. In the lab they fill 21 to 24% fewer pixels, and "Match all" evens that out there (fullness 1.56), but in the game it hardly shows. The likely reason is that the pictures are taken from level or above, and in the game one looks up at these trees. Pieces of wood in a branch don't join smoothly. Light inside a branch goes evenly from its start to its tip, where the lab has it for every card. Only one such tree can be planted at a time, not mixed with other trees, and its branches don't follow wind and shade in their growth.
Concepts: vertex pulling
Unsafe / new dependencies: none

## 2026-12-25: A forest floor (feat/forest-floor)
What changed: Two things. First, the ground has a look of its own everywhere: patches of moss, needle litter, soil and rock, with single needles close to the camera. It is worked out in the shader, without pictures. Second, a test that is off by default: "Forest floor" in the debug panels puts stones, outcrops, fallen logs in five stages of decay, sticks and six kinds of plants within 72 m of the camera. The baker makes their 26 shapes and 10 pictures: `cargo run --release -p baker floor assets/experiments`. Where things lie follows the map: outcrops where the rock map says so, cobbles along streams, plants by height and wetness, and no log through a trunk. The same place always gets the same things, whichever way one comes from.
Why: Ales asked for rubble, ground cover, debris and exposed rock, as far as they don't depend on open decisions. Numbers for how much there is come from surveys of old forests in the Cascades, see `docs/GROUND.md`.
Measured: RX 6600 XT, 1920 x 1080, Vulkan. Seven views, each with and without the things on the floor. Trees and foliage: 0.11 to 0.33 ms more, 1.38 ms at most, budget 4.0. Terrain with the new ground: 0.25 to 0.46 ms, before 0.07 to 0.10, budget 1.0. Plants cover 47% of the ground (surveys: 43 to 62%), logs come to 292 cubic metres per hectare (219 to 324), and there are at most 15,311 things at once. No Steam Deck estimate: that needs a log from the laptop.
Tests: The same things every time and from everywhere, a fixed hash (also the same on Linux), cover, volume of logs, room in the buffers, tilt, shapes and pictures. The world's forest is unchanged. The switch in the game was not clicked, only the same floor through the benchmark.
Known issues: Plants appear and vanish at 72 m. Stones aren't tilted to the slope. Nothing throws a shadow, so things look as if they float a little. Trunks meet the ground in a hard edge. How many logs are in each stage of decay is a guess, except for stage 2. Shaders for the floor are compiled a second time, although they are the same as for trees.
Concepts: value noise
Unsafe / new dependencies: none

## 2026-12-25: Six more conifers as drafts, and far trees seen from below (feat/forest-floor)
What changed: Three things. Six draft recipes for the twig lab, from the sizes in `docs/SPECIES.md`: western hemlock, Pacific silver fir, noble fir, mountain hemlock, subalpine fir and Pacific yew. In the game, "Trees" has a list to plant any of them around the camera. Pictures of far trees, also in the real forest, are now taken from 30 degrees below, level, and 30 degrees above. Before it was level, 30 and 60 degrees above. And the lab no longer stops with an error when a tree has too many cards.
Why: Ales asked for the other species. The first pictures showed that far silver and noble firs turned into bare skeletons: their sprays are flat, and from the side one sees almost nothing of them. People on the ground look up at trees, not down.
Measured: RX 6600 XT, 1920 x 1080, Vulkan, foliage budget 4.0 ms. A stand of one species, 4 m apart, at 600 pixels; 6 m and 2 m from the nearest tree in front, and right beside a tree. Western hemlock 0.79, 1.40 and 1.93 ms. Silver fir 0.34, 0.64, 1.26. Noble fir 0.32, 0.60, 0.98. Mountain hemlock 0.33, 0.65, 1.27. Subalpine fir 0.26, 0.51, 1.39. Yew 0.83, 1.78, 2.35. Douglas-fir 0.72, 1.75, 3.05. The real forest costs the same as before (seven views, at most 0.02 ms apart), and memory is the same. The far picture of the 5 m fir in the lab fills 87% of the pixels it should, before 76 to 79%. The noble fir's needed 2.68 times its fullness to match before, and needs 1.13 now.
Tests: Pictures from below fit the whole tree, and every tree in the list has a recipe. Two tests looked for the level picture in the first place and now ask for it by name. The lab's own checks are all fine. The new list in the game was not clicked: the same trees were seen through the benchmark.
Known issues: All six have the bark of Douglas-fir. Colours are a guess, and those of noble and subalpine fir may be too blue. Seen from more than 30 degrees above, far trees use the picture from 30 degrees. Files saved from the lab before today no longer work and have to be saved again; the game says so in its log.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-25: Stones that follow the slope, and a floor that fades out (feat/forest-floor)
What changed: Stones, boulders and rubble tilt with the ground they lie on, with their long side up or down the slope. Before, they stood level and were sunk into it. Things on the forest floor now fade out between 65 and 77 m from the camera, and are planted up to 88 m. Before, they appeared and vanished at 72 m.
Why: Both stood out in the pictures for the review.
Measured: RX 6600 XT, 1920 x 1080, Vulkan. Foliage with the floor in the same six views as before: at most 1.39 ms of 4.0, before 1.38. At most 21,976 things at once, before 15,311. Plants cover 48% of the ground, logs come to 298 cubic metres per hectare.
Tests: Things are gone before the distance where planting may end. The floor's hash changed on purpose, because its rules did. The world's forest is unchanged.
Known issues: On slopes all stones point up or down, within about 17 degrees. Moss on stones has strands that are too large up close.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-25: Shadows of the sun, in four versions (feat/shadows)
What changed: The sun throws shadows. A new panel "Shadows" switches between five settings while the game runs. "Off" is the default until one is chosen.
- Fast: three maps of 1024 pixels up to 300 m away, simpler shapes.
- Sharp: four maps of 2048 pixels up to 420 m away, with every twig close to the camera.
- Soft: the same maps, and each pixel of ground, wood and stone blends nine looks. The blur is a few pixels of the map wide.
- Real sun: the same maps, but the blur follows from the size of the sun and the distance to what throws the shadow.
In all of them only the nearest map and one other are drawn each frame. Maps from the third on only contain the ground and the pictures of trees. The panel also has the number of pixels, the size of the sun and how much light there is in the shade. The tree benchmark measures all four in the whole forest.
How: The world is drawn from the sun's side with the shaders it already has. A view can now be parallel, as if from infinitely far away. The lists of chosen trees are used in turns by the camera and all maps, so 2.3 million trees need no second set of them.
Why: Things on the ground seemed to float, and the forest was as bright inside as outside.
Measured: RX 6600 XT, 1920 x 1080, Vulkan, with the forest floor. Shadows have 2.5 ms, foliage 4.0 and terrain 1.0. The highest average of six views, and in brackets the slowest frames:
- Off: foliage 1.50 ms, terrain 0.41.
- Fast: shadows 0.85 ms (1.42), foliage 1.80, terrain 0.44.
- Sharp: shadows 1.82 ms (2.40), foliage 1.88, terrain 0.45. Two views only.
- Soft: shadows 1.83 ms (2.46), foliage 2.08, terrain 0.52.
- Real sun: shadows 1.83 ms (2.50), foliage 3.44, terrain 0.86.
Right beside the 11.5 m firs from the lab, foliage goes from 3.29 ms to 3.63 with Fast, 3.65 with Soft, and 4.14 with Real sun, which is over its budget. The first version of the detailed maps took 6.1 ms, before far maps used pictures and took turns.
Over budget: CPU render preparation averages 0.8 ms, but single frames reach 1.0 to 1.35 of 1.0 ms with shadows on. Every map records its own draw calls.
Memory: 13 MB for Fast and 67 MB for the others, of 128 MB on a Steam Deck and 512 MB on the reference PC.
Tests: Everything in view is on its map, maps move by whole pixels, older maps still show the same places, the axes are right, the sun is the same in Rust and in the shader, and maps fit into memory.
Known issues: Past 420 m (300 with Fast) there are no shadows, and they fade out before that. Plants and stones throw none beyond about 30 m. Large leaves close to the camera show a fine grain with Real sun. Not measured on the laptop yet, so there is no estimate for the Steam Deck.
Concepts: shadow map, penumbra
Unsafe / new dependencies: none

## 2026-12-25: A benchmark for shadows, to take to the laptop (feat/shadow-benchmark)
What changed: `--shadow-benchmark` measures no shadows and all four versions in low forest and beside a stream, both with everything on the forest floor, and 2 m from a fir from the lab. `package_benchmark.ps1 -OnlyShadows` puts it into a zip with "Run shadow benchmark.bat". Without that option the script makes it as a fourth zip.
How: The forest floor and the lab trees are not in the repository or in the program. The program now looks for them in a folder "data" beside itself first, and then in the repository. A view is only measured once its forest floor has been planted.
Why: The tree benchmark measures shadows without the forest floor, where they cost 0.2 to 0.3 ms instead of up to 1.8. That would have given an estimate for the Steam Deck that is far too good.
Measured: From the unzipped folder on the RX 6600 XT, 1920 x 1080, Vulkan. All averages are within budget. The most expensive view is low forest: shadows 0.85 ms with Fast and 1.84 with the others, of 2.5; foliage 1.46 without shadows, 1.77 Fast, 1.87 Sharp, 2.10 Soft and 3.47 Real sun, of 4.0. It takes about four minutes.
Known issues: The view of the lab fir is not the closest one from before, so it does not show that Real sun goes over the budget there (4.14 ms). No laptop log yet.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Clean up after the tree experiments (feat/cleanup)
What changed:
- Removed, as Ales decided: the light experiment "C + D", and the 5 m fir from twig cards. That includes their baker commands `volume` and `twigs`, their buttons, a shader file, and the "Save for the game" button for single twigs in the lab. "Save this tree for the game" stays.
- The Douglas-fir from the lab has a trunk of 17 cm instead of 9 and branches of 2.2 m instead of 1.6. It had the numbers of a 5 m tree at a height of 11.5 m.
- Fixed: the Android version didn't compile since the tree benchmark was added on 2026-12-23. Nothing else checks it, so try `cargo check -p game --lib --target aarch64-linux-android` after changes to how the game starts.
- Fixed: a ticked "C + D" could block the lab trees. That switch is gone.
- The debug panels moved out of `lib.rs` (936 lines, now about 300) into `panels.rs` and `tree_panel.rs`.
- The baker uses the game's random numbers and its length of bark instead of copies.
Why: Old experiments made the code harder to follow, and two copies of a rule can drift apart.
Measured: RX 6600 XT, 1920 x 1080, Vulkan, in a stand of lab firs. With the same fir, `main` and this branch take the same time (1.92 and 1.93 ms) and draw the same picture. The new fir with soft shadows, of 4.0 ms for foliage: 2.1 ms from 6 m (before 1.2), 4.0 from 2 m (before 2.0).
Over budget: 5.9 ms at 1.3 m and 5.2 at 0.6 m. The old fir took 4.6 and 4.3 there, so it was over too. Earlier entries say 2.9 to 3.3, from another camera. Only the test stands have these trees, not the forest.
Tests: 9 went with the code they tested. The others are the same, and the baked trees of the forest are byte for byte the same.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Plan for the detail levels of real trees (feat/tree-plan)
What changed: Documents only. `STATUS.md` has the next step for the trees: shared, blended branches made from the forest's own models, and then no more lab fir. `TREES.md` has what needles cost.
Why: Ales only wanted the lab fir to test blending, and wants levels that match the silhouettes of the real models.
Measured: see "What needles cost" in `TREES.md`.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Shared branches for the forest's own firs (feat/blended-trees)
What changed: The 5 m and 18 m Douglas-firs of the forest can be drawn like the fir from the lab: with 16 branches that all places on the tree share, and with every branch blending to a simpler version at its own distance. A new command, `baker branches assets/experiments`, cuts them up. In the game, "Trees" has "Shared" and "Now", which plant the same trees in the same places both ways. The forest itself hasn't changed yet.
How: A whole branch is two pictures that lean against each other like a roof, because the limbs of these trees do. All levels are made from the closest one. The file format has a second version for the baker, and the lab's still works.
Why: Step 1 of the plan for the trees. Ales wants levels whose silhouettes match the real models.
Measured: RX 6600 XT, 1920 x 1080, Vulkan, soft shadows, a stand with a tree every 4 m. Budgets: foliage 4.0 ms, shadows 2.5, culling 0.5, CPU render preparation 1.0. All averages are within budget.
- 18 m firs, from 6 m to 0.6 m: foliage 1.99 to 2.26 ms, now 1.75 to 2.11. Shadows 1.48 to 1.49, now 1.98 to 2.06, where the slowest frames are over budget (2.8). Together a little less than now.
- 18 m firs from outside the stand: foliage 0.78 ms, now 1.03.
- 5 m firs, from 6 m to 0.6 m: foliage 0.38 to 0.73 ms, now 0.39 to 0.57. Shadows 0.31 to 0.33, now 0.35 to 0.38.
- Culling 0.03 to 0.07 ms, now 0.01. CPU render preparation 0.42 to 0.48, now 0.35 to 0.41.
- Memory for the pictures of one model, calculated: about 9 MB. No Steam Deck estimate: that needs a log from the laptop.
Tests: Outlines of all levels from 24 directions, that cutting loses nothing, that every place gets a branch of about its size, that branches lack most seen from their tip, that the file survives being written and read, and the triangles of groups. The baked trees of the forest are unchanged. The buttons in the game were not clicked: the same trees were seen through the new `--branch-benchmark`. Not run in WSL.
Known issues: Treetops look a little softer than now. Whole branches seen level cover 7 to 11% less than twigs. Only one such model can be planted at a time, and wind and shade don't shape its branches. The lab fir took 6.7 ms at 1.3 m and 5.7 at 0.6 m in a run while other programs were busy, more than the 5.9 and 5.2 measured before. Part of that may be the leaf colours that its shader now has too. It was over budget already, and it goes away.
Concepts: k-medoids, orthographic projection
Unsafe / new dependencies: none

## 2026-12-25: Branches as fast as before (feat/blended-trees)
What changed: Trees with shared branches draw faster, close up by 7 to 28%. They look the same, except that thin wood in pictures of twigs now gets the colour of the leaves too.
Why: The change before this one had made the lab fir slower. Its entry blamed other programs for part of that, which was wrong. The shader divided whole numbers for every pixel to find a picture on its image, by a number that is only known at run time. GPUs are slow at that. Now it happens once for every corner of a card. The colour of leaves also went to every pixel as a value of its own, and is now part of the colour of the corners.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, foliage in ms, of 4.0. Before the slowdown, with it, and now:
- 11.5 m lab firs, 1.3 m from a trunk: 5.93, 6.75, 5.92. At 0.6 m: 5.20, 5.67, 5.23. Both are over budget, as before.
- Only groups, 1.3 m: 3.06, 3.81, 3.04.
- 18 m firs with shared branches, 6 m to 0.6 m: now 1.60 to 1.82, before 1.99 to 2.26. As they are in the forest: 1.70 to 2.13.
- 5 m firs, the same: now 0.34 to 0.56, before 0.38 to 0.73. As in the forest: 0.39 to 0.58.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Lab twigs on the forest's firs, trimmed cards, and three settings (feat/blended-trees)
What changed: The 5 m and 18 m firs can have the twigs from Ales's lab recipe on their own limbs: "Trees", then "Lab twigs". "Detail" there switches between Best, Better and Potato. All three have the same trees, and differ in how close more detail appears. Cards of twigs are now cut to a polygon around their needles. The forest itself hasn't changed.
How: The baker lays a branch from the lab where each twig card of a limb was. There is a new level between groups of twigs and whole branches, a flat picture of a spray, because the 18 m fir has 370,000 groups. The vertex shader looks at the distance of a twig before anything else.
Why: Ales asked for the lab's twigs on the real trees, for trimmed cards with a good balance of corners, and for settings from best to potato.
Measured: RX 6600 XT, 1920 x 1080, Vulkan, soft shadows, a stand with a tree every 4 m, 1.5 s for every view. Foliage of 4.0 ms, from 6 m to 0.6 m from a trunk:
- 18 m firs: Better 1.34 to 3.60 (99th percentile 4.00 at 1.3 m, 3 of 242 frames over budget), Potato 0.89 to 1.30, now 1.77 to 2.08. **Best is over budget: 5.46 at 1.3 m and 4.60 at 0.6 m.** It is meant for faster GPUs.
- 5 m firs: Best 0.36 to 2.49, Better 0.33 to 1.77, Potato 0.33 to 0.43, now 0.39 to 0.57.
- The 11.5 m lab fir got faster too: 4.58 ms at 1.3 m, still over budget, and 3.88 at 0.6 m. Before it was 5.92 and 5.23.
- Shadows of 2.5 ms: 18 m firs 1.48 to 1.54, now 2.00 to 2.08 with about half of the frames over budget.
- Trimmed cards: the best balance is that a corner cuts off at least 3% of its picture. Plain rectangles took 9 to 27% longer.
- No Steam Deck estimate: that needs a log from the laptop.
Tests: Outlines hold everything solid and have no useless corners, twigs from the lab begin and point where the cards did, files with sprays survive writing and reading, broken ones are refused, and better settings show detail further away. The baked trees of the forest are unchanged. Checked for Android, not run in WSL. The buttons were not clicked by hand.
Known issues: Flat sprays disappear when they are seen exactly from their edge, so some tips of twigs get grainy between 1.2 and 2 m on Better. Potato is blurry closer than about 1 m. The colours are those of the recipe, so the palette for leaves doesn't change these trees. Twigs that are skipped by distance ignore wind, with 0.3 m to spare. Every file is 85 to 98 MB and not in git.
Concepts: convex hull, spray
Unsafe / new dependencies: none

## 2026-12-25: Benchmarks as one program (feat/benchmark-package)
What changed: `package_benchmark.ps1 branch` makes a single .exe that holds its data files and starts the benchmark by itself with a double-click. It tells what to do, says where the log is, and stays open until Enter is pressed, as the .bat did. `ground`, `tree` and `shadow` work the same way, and no name makes all four. There is also a zip of each, because that is smaller to send. The zips with a .bat and a folder "data" are gone.
How: Windows ignores what comes after the end of a program. `game --pack` writes a copy of the program with the files, a list of them and the benchmark's option attached (`crates/game/src/package.rs`).
Why: Ales wants packages with the .bat built in from now on.
Measured: no change to any stage. The packed branch benchmark waits 3 s and measures 4 s for each of its 40 views, because slow PCs draw few frames in a moment. So it takes about six minutes.
Tests: A package gives back what was put in, the program at its start is unchanged, and nothing can be packed twice.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Branches as thick as their age (feat/branch-ages)
What changed: The wood of all conifers' branches follows the rule from the twig lab: a new shoot, plus some millimetres for each year, times the square root of how fast the branch grew. A branch is as old as the trunk where it grows, so branches get thinner towards the top. Dead ones below the crown stay as thick as the lowest living ones, because that is the age at which they die. The lowest limbs of the 18 m fir are 2.4 cm across now, before 18 cm. Those of the 74 m fir are 10 cm.
Also: Twigs from the lab brought the wood of whole limbs with them, up to 5 cm across. That made grey planks between the needles. They have the wood of twigs now, and none is thicker than its limb.
Growth: The years come from a curve for each species, of how fast it gets tall on ordinary ground (`grows` in `species.rs`). Trees on good ground are the same models but larger, from fertility, soil and height above the sea, and so their branches are thicker by the same factor. The curves are judgement, not measured.
Why: Ales: thickness in proportion to age, thinner near the top, and with the growth that a place allows. Dead branches are as thick as an average branch gets.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, a tree every 4 m. 18 m firs, foliage of 4.0 ms from 6 m to 0.6 m: Better 1.44 to 3.65, Potato 0.82 to 1.38, now 1.68 to 1.98. **Best is still over budget: 4.93 at 1.3 m, before 5.46.** Shadows of 2.5 ms: 1.51 to 1.57, now 1.90 to 1.96. The whole forest was not measured again.
Tests: Thickness falls towards the top of every conifer, the numbers of the lab come out, a thin trunk limits it, twigs are never thicker than their limb, and shared branches are at most 2.4 mm off. The old test wanted branches twice as thick as at first, which this replaces. No limit was changed. Simple trees far away got 10 to 13% narrower cards, because thick wood no longer hides that they were too wide, and the twigs of noble firs are 2% smaller to stay within their reach.
Known issues: The age in years is used only for branches. Bark and the choice of trees in the forest still have their own ideas of age.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Limbs grow as measured (feat/branch-growth)
What changed: Limbs of conifers get thicker fast at first, then slower, and stop 8 years before they die. A typical one goes from 4 to 15 mm in its first six years, to 25 mm in twelve, and ends near 33 mm. The formulas are from studies of Douglas-fir: see `GROWTH.md`. How fast trees get taller comes from a study in these mountains.
Compared to the last version: limbs in the lower crown are thicker on trees up to 53 m (18 m fir 24 to 29 mm, 33 m fir 29 to 48, 53 m fir 48 to 73), and the 74 m fir's about the same (96 to 90 mm). Dead ones are thinner than the lowest living ones now, because they died when they were smaller.
Why: Ales asked for fast growth in the first six years, out to about 30 mm, and for a model that follows the studies.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, 18 m firs, foliage of 4.0 ms at 6, 1.3 and 0.6 m: now 1.97, 1.75, 1.62. Better 1.41, 4.00, 3.74, before 1.44, 3.37, 3.65: **right at the budget, with single frames over it.** Potato 1.38, 0.81, 0.84. **Best is over budget: 5.82 and 4.81, before 4.93 and 4.70.** Shadows of 2.5 ms: 1.51 to 1.58, now 1.89 to 1.97. One run each.
Tests: The height curve gives the numbers printed in the study. The growth formula gives 1 to 2 mm a year for the study's average branch, and is fastest near 15 mm. Limbs grow faster in their first twelve years than in the next twelve, and dead ones don't grow. This replaces the test of the rule before. No limit of another test changed. Shared branches are now also chosen by how thick they are, at most 5.0 mm off.
Known issues: The formula was measured on trees younger than 22 years. Trunk thickness is still set by hand.
Concepts: site index, epicormic branch
Unsafe / new dependencies: none

## 2026-12-25: Uneven crowns, brown needles, and roots (feat/branch-growth)
What changed: Crowns of conifers follow age and crowding. Low limbs of crowded trees have died, and old trees have lost limbs all the way up, so they are sparse and uneven, with some limbs longer than the rest. New limbs point up and old ones hang. Old limbs are bare near the trunk, with twigs in tufts. Some needles are brown, mostly low and near the trunk. Trunks over 0.4 m have buttresses, and five roots that go into the ground. The largest trees have longer limbs: 8.2 instead of 6.4 m on the 64 m fir.
Why: Ales asked for it. The rules and their sources are in `GROWTH.md`.
Measured: RX 6600 XT, 1920 x 1080, one run each. The whole forest from inside, foliage of 4.0 ms: 2.02, before 1.93. With fast shadows 2.29, before 2.19. The view over the treetops was not measured. 18 m firs at 6, 1.3 and 0.6 m: Better 1.38, 3.37, 3.61, Potato 1.36, 0.74, 0.80, now 1.92, 1.60, 1.63. **Best is over budget: 4.33 and 4.65.** 5 m firs got slower close up: Best 2.91, before 2.29. Shadows of 2.5 ms: at most 1.87.
Tests: Crowding and age change how long limbs live, their angle, bare wood, brown needles and the distance of rings. Buttresses are only on thick trunks and gone further up. The test of dead branches now counts all of them, also in the crown, with the same limits. No limit was changed. Shared branches never stand in for one that is nearly twice as long, or for one with more or fewer leaves.
Known issues: Trees with shared branches and lab twigs have no brown needles yet, because every use of a branch has the same colours. Roots don't know the slope: they are steep enough to reach the ground on most. Nothing on the ground changes below old trees yet. The world has as many old trees as before, in the same places.
Concepts: buttress
Unsafe / new dependencies: none

## 2026-12-25: All living Douglas-firs with lab twigs (feat/twig-tree-set)
What changed: Ten Douglas-firs, from 5 to 74 m and three with folded tops, have shared branches and the twigs of Ales's lab recipe. Before, there were only the 5 and 18 m ones. "Trees" has a list with "All sizes" or a single one, and buttons for "Lab twigs", "Own twigs" and "As now". They also have the brown needles that were missing. The forest itself hasn't changed.
How: All ten share one library of 128 kinds of branches, and lab twigs are stored once. The renderer draws up to 16 such trees at a time. Long twigs of old trees are made of several lab twigs instead of stretched ones. Whole branches change to pictures further away the longer they are, because pictures of 8 m limbs looked like blobs.
Why: Ales asked for a set of trees with the new twigs.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, two runs that agree. Foliage of 4.0 ms: all sizes together at most 3.07 on Better, 0.90 on Potato, 3.88 on Best. 18 m firs at most 3.08 on Better and 1.17 on Potato. **Best is over budget at 0.6 m from an 18 m fir: 4.53**, and up to a fifth of its frames are in three other views. Shadows of 2.5 ms: at most 1.60 with lab twigs, 1.85 as now. Another window of the game was open, so times may be slightly high. The file has 306 MB. Memory on the GPU is about 100 MB of the 384 MB for vegetation on the Deck: worked out from the formats, not measured, because the driver only reports large blocks.
Laptop, with the version before: Potato takes up to 9.9 ms of 16, so an estimated 5 of 8 on the Steam Deck. Better and Best are over budget close up. **Shadows are over budget in all settings in the 18 m stand: 27 to 41 ms of 10.** Tables are in `TREES.md`.
Tests: One tree taken out of the set keeps only its own branches, long twigs aren't stretched too far, folded tops hang, and a stand has all sizes with room for each. Outlines of the 5 and 18 m trees keep their limits. The new large trees have wider ones: see `TREES.md`. The branch benchmark no longer measures the forest's own twigs on shared branches, so only one file has to be packed, and it has a view up into the crowns.
Known issues: Of the largest trees, whole branches cover up to 23% less than twigs from some sides, so crowns get a little thinner there with distance. Not run in WSL or on Android. The buttons were not clicked by hand.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Flared bases that fit slopes, and gnarled old limbs (feat/twig-tree-set)
What changed: Buttresses are much larger and uneven. Each model has a side that holds on uphill, with wide ones that begin higher up, and a side where they hug the trunk and go mostly down. On slopes of more than about 11%, trees turn that side downhill. The thin roots that stood in the air are gone. Firs from 40 m on have crooked limbs, more uneven twigs in clearer tufts, a slightly more crooked trunk, and crooked dead limbs.
The world: **only which way trees face has changed**, so the forest has a new hash. Places, species, sizes and the number of trees are the same.
How: Limbs share three ways to bend, or no branch could stand in for another. Pictures of whole branches got a knee halfway, because flat ones missed up to 40% of a crooked limb's outline from some sides.
Why: Ales asked for gnarlier old firs, flared buttresses, and bases that look right on hillsides.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run. Foliage of 4.0 ms: Better at most 3.17, Potato 1.23. **Best is over budget at 1.3 and 0.6 m from an 18 m fir: 4.11 and 5.38**, before 3.90 and 4.53. Trees face other ways now, so other twigs are in those views. Shadows of 2.5 ms: at most 1.63 with lab twigs. In the forest's own version of the dense 18 m stand 1.95, with up to a third of its frames over. The whole forest was not measured again.
Tests: Buttresses are stronger uphill, and get wide further down on the other side. Trees on slopes turn to within 6 degrees of uphill before luck, in all directions. No limit was changed. Two tests that wrote out the most cards of a branch now use its constant, which went from 3 to 4.
Known issues: How crooked limbs can be is limited by how well their pictures follow them. Living ones could only get much wilder with more pictures.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-25: Smooth edges (feat/antialiasing)
What changed: Edges of trunks and leaves no longer show stair steps and loose specks. It is on by default, with a checkbox "Smooth edges (antialiasing)" in the panel "Camera". The benchmarks have it on too, so their "GPU POST" is higher than in older logs.
How: Temporal antialiasing. Every frame, the camera moves by less than a pixel, and a tenth of the new picture is blended with what was there before. The distance of every pixel tells where it was on the last picture. Old colours that no longer fit their surroundings are pulled back to ones that do. A light sharpening follows. The noise that fades branches in and softens shadows now differs from frame to frame, so it blends away as well.
Why: Ales asked whether the look holds up with antialiasing. The alternative is several samples per pixel (MSAA). That gets expensive with this many overlapping leaves, and doesn't smooth cut-out leaves or fading by itself. Smoothing one picture alone (FXAA) is cheaper, but can't bring back twigs thinner than a pixel.
Measured: RX 6600 XT, 1920 x 1080, one run of the branch benchmark. Post-processing 0.43 to 0.49 ms of 1.5, before 0.02. Foliage was 0 to 0.25 ms higher than in the run without it. Best is still over budget at 1.3 and 0.6 m from an 18 m fir: 4.21 and 5.52 of 4.0 ms. Memory, calculated: about 41 MB at 1080p. Not measured on the laptop yet.
Tests: What a moving or turning camera finds on the last picture, checked with a copy of the shader's formula in Rust. The camera's places inside a pixel are spread evenly.
Known issues: Leaves in the wind have no motion of their own in the calculation. The colour check hides that, but fast sway may look a little soft.
Concepts: antialiasing, temporal antialiasing (TAA), reprojection
Unsafe / new dependencies: none

## 2026-12-25: Slow shadows, and shade from the crowns (feat/slow-shadows)
What changed: A fifth way to draw shadows, "Slow", for weak PCs. It draws one map per frame instead of two, and only up to 50 m. Further away, the forest shades as a whole. That shade is new in all ways: under dense crowns, the light of the sky is weaker too, where it was as bright as in the open. The slider "shade of crowns" sets how much.
How:
- **One map per frame.** The nearest gets every second turn. The camera is in the middle of the maps, so turning around needs no new ones. Because the sun moves during the day, shadows can't be baked for good.
- **A compute shader for the crowns.** A map says for every 4 m how tall and dense the trees are. From that, the GPU works out how much sun and sky reaches the ground and the tops, for 2 x 2 km, and whether hills are in the way. It takes 32 frames, and then nothing until the camera has moved about 200 m.
- **Edges blended over time.** One look per pixel, at another spot in each frame. The smooth edges from the entry before make a soft shadow of it, so this way needs them.
- **Pictures on the second map** instead of tree meshes.
40% of the sky's light always stays, for the light that leaves scatter and because eyes adapt. Without it, a dense stand was almost black.
Why: Shadows in a dense stand were an estimated 14 ms of 5.0 on the Steam Deck. Ales asked for shadows that are drawn less often, for compute, and for shade where it belongs.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run, shadows of 2.5 ms, average and high: dense firs, Slow 0.45 and 0.73, Soft 1.55 and 2.27. Low forest 0.55 and 0.58, Soft 1.81 and 2.34. Beside a stream 0.49 and 0.74, Soft 1.69 and 2.21. The shade of the crowns adds 0.08 to 0.17 ms to foliage and about 0.02 to terrain. If the Deck gains as much, it needs about 4 ms of 5.0 (estimated). Memory, calculated: 28 MB for the map of crowns, on the GPU and in RAM, and 8 MB for the result. The maps of "Slow" take 19 MB, those of "Soft" 67.
Tests: Crowns are where trees are, bare trunks let more light through, and what is in the way doesn't depend on where in a square a tree stands. All maps get their turn, and with "Slow" only one per frame. Maps around the camera cover every view.
Benchmarks: The shadow benchmark has a dense stand of 18 m firs instead of the old lab fir. Run from the source code, it takes 50 seconds and not four minutes. Older logs of it can't be compared.
Known issues: With "Slow", plants and stones beyond 12 m throw no shadows. Dead trees and leaves of all species count only by how solid their pictures are. The forest is not in this map beyond 1 km from the camera, where full light fades in.
Concepts: compute shader, transmittance, canopy light map
Unsafe / new dependencies: none

## 2026-12-26: Soil around roots, and debris on trunks (feat/root-soil)
What changed: With "Stones, logs and plants" on, every trunk thicker than 40 cm stands in a low mound of soil and litter. It is higher uphill, where a trunk holds back what comes down the slope: 20 to 60 cm beside a trunk of 2 m. On almost one in three of those trunks, fallen branches and slabs of bark lean, mostly uphill too.
How: Mounds are models of the forest floor, in two sizes, tilted with the slope. They have no picture of their own. Their shader works out the ground's pattern for their place in the world, so it carries on from the terrain without a visible edge. For that, the ground's look moved from terrain.wgsl to ground.wgsl. The only difference is more litter close to the trunk.
Why: Ales asked for soil and debris around the roots. Roots ended in a hard line on flat ground before.
Fixed on the way: The light on tilted stones and logs now follows their tilt.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after: foliage without shadows 1.60 ms before 1.53 in low forest, 1.52 before 1.50 beside a stream, of 4.0. With shadows, no difference outside of the noise. One mound has at most 392 triangles.
Tests: Every thick trunk in 100 places has exactly one mound, and its strong side is uphill. Trunks are as thick as in their models. Mounds end in the ground, and debris stays outside of the trunk. The hash of the floor is new, because there is more on it. Everything that was there before stays where it was, and so does the forest.
Known issues: Only the real forest has mounds, not the test stands. The floor is still an experiment: run `cargo run --release -p baker floor assets/experiments` once to get the new models.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Low plants, twigs and piles of branches (feat/ground-cover)
What changed: With "Stones, logs and plants" on, nearly all of the ground is covered. There are three kinds of low plants, 3 to 15 cm tall for the most part, twigs with flakes of bark, and piles of fallen branches up to about 40 cm. Only the foot of trunks is brown, with twigs. The bare ground itself shows small leaves instead of moss, and twigs in its brown parts, also without the panel's setting.
How: The shader decides where the ground is green. The game now does the same maths on the CPU, and plants there. So plants near the camera and the green ground further away are the same patches. Low things end at about 30 m, because one can't see them from further.
Why: Ales compared the game with pictures of real forests: there was practically no debris.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after. Foliage without shadows 1.62 ms before 1.60 in low forest, 1.51 before 1.52 beside a stream, of 4.0. Terrain 0.49 before 0.41 and 0.46 before 0.39, of 1.0. With "Real sun" shadows the terrain takes 0.95, so there is little left. Not measured on the laptop yet.
Tests: Bare ground at 100 places is below 12% (it is about 1%). Heights of the new models, their triangles, where low things end, and the patches on the CPU. The hash of the floor is new on purpose. What was there before stays in its place, but small stones and plants now fade out closer to the camera.
Known issues: Nothing compares the patches of the shader with those of the CPU but the eye. In total there are more plants than in the survey of old forests, see GROUND.md. The game needs `cargo run --release -p baker floor assets/experiments` once again.
Concepts: ground cover, the same maths in two places
Unsafe / new dependencies: none

## 2026-12-26: Half plants, half dead wood (feat/ground-by-survey)
What changed: Plants now cover 53% of the ground, and dead material fills the rest. Dead wood comes in all thicknesses that surveys count, with as many metres of each as in eight measured plots of old Cascades forest. New are large branches and trunks of small dead trees, 5 and 9 m long, and fine twigs with cones. Fine twigs lie where nothing larger has fallen. Dry twigs are nearly white, wet ones dark grey, and long-fallen wood is dark and lumpy.
Why: Ales wants every amount to have a reason. The version before had 73% below plants, and no wood at all between 8 and 23 cm.
Measured: see the entry of the branch that joins all of tonight's work.
Tests: Cover of all plants together, counted once where they overlap: 47 to 57%. Metres of wood in each class: within a quarter of the average of the plots, and within their range. The baker's models have as much wood as the game thinks. The test for bare ground stays, but its two lower limits for the number of low plants and litter are gone: they stood for the denser version, and the new tests replace them. The hash of the floor is new on purpose. Plants moved a little, because the old sticks are gone.
Known issues: Rain doesn't make wood darker yet.
Concepts: size classes of dead wood, calibration
Unsafe / new dependencies: none

## 2026-12-26: Moss on stones only where it is wet (feat/moss-by-wetness)
What changed: How many stones have moss follows the wetness of the map: 3% on dry ground, up to 85% on the wettest, 60% in streams. Before, it was about half everywhere.
Why: Ales's rule: large moss is rare, except in very wet places.
Measured: nothing new to draw, so no change is expected.
Tests: Less than 15% of the stones on dry ground have moss, and more than 55% on wet ground. The hash of the floor is new on purpose.
Known issues: Old logs still have the same moss everywhere. That needs models of dry logs.
Concepts: none
## 2026-12-26: Settings parity test (feat/settings-parity)
What changed: `game.exe --parity-test` draws nine fixed views in every setting and compares them with the best one: what is covered up to 10, 25, 50 and 100 m, how much of imaginary people at those distances is hidden, and light, colour and contrast. It writes a log and pictures, and ends with exit code 1 if a setting fails. `tools/harness/parity_test.ps1` starts it. How to read it and where the limits are from is in `PARITY.md`.
How: The pictures and their depths are copied into buffers that the CPU reads some frames later, never in the same one. The wind stands still, and every result is the average of 16 pictures. The game itself draws as before: only the test uses the copies.
Why: `DESIGN.md` asks for it from P2 on. Low settings may cut decoration, but never sight lines.
Measured: RX 6600 XT, two full runs with the same failures. **20 of 98 comparisons fail**, and the limits stay as they are. Without shadows, all nine views are too light. Fast and Slow shadows have patches of light in other places in two views. At 960 x 600, one person at 50 m is 94% hidden instead of 72 to 74%. Better, Potato, Sharp, Soft and rough edges pass everywhere. Frame times don't apply: nothing in the game's frame changed.
Tests: The comparing maths with made-up pictures: equal ones, a bush that disappears, leaves that move a little, darker, flatter and greener ones. Every view has people on the ground at every distance. The checksums of the picture files are those of the standard.
Known issues: Five of the eight limits are guesses, and so is how much of a person has to change to count. There are no animals to look at yet, and nothing that moves is compared.
Concepts: settings parity, CIE L*a*b*
## 2026-12-26: Leaves in the wind stay sharp (feat/moving-leaves)
What changed: With smooth edges on, branches that sway close to the camera are no longer smeared. Everything is also sharper while walking and turning, and a little sharper when standing still.
Why: The blend finds a leaf on the last picture from its distance and the movement of the camera. It didn't know that the wind had moved the leaf too. In a breeze, the end of a 3 m branch moves by 1.6 pixels per frame at 1 m, and by 0.16 at 10 m (1080p, 60 fps). Nine frames of the past count on average, so even 0.05 pixels per frame, which is at about 30 m, blur by half a pixel.
How:
- **Wind:** the shader of trees and floor works out where the wind had the branch one frame ago. How far it rose goes to the blend in the fourth number of the colour, which nothing else used. So it needs no memory. It covers up and down only: sideways swaying is much less close to the camera, except in the tops of the smallest trees.
- **Walking and turning:** looking between the pixels of the old picture blurs it a little every time. Where things move by a pixel or more per frame, the new picture counts 20% and not 10%, so fewer of these looks add up.
- **Standing still:** old colours may be further from those around them before they are pulled back.
Alternatives, measured: an image of its own for motion in all directions was as sharp, but foliage took up to 0.31 ms longer instead of up to 0.17. Trusting the past less where leaves move, without knowing how far, helped less (error 8.09 in a breeze, against 7.77 with their motion and 8.86 before). Counting the new picture 30% was sharper still, but trees that fade in showed dots, and a slow turn flickered more than it should.
Measured, sharpness: the truth is the average of 256 frames of the same frozen moment. Average error of 255 steps, and in brackets how much of the fine detail is left. Two places in the forest, before and after:

| | Beside a conifer | In front of a fir |
| --- | --- | --- |
| Breeze | 8.86 (81%), now 7.58 (89%) | 8.26 (78%), now 7.01 (87%) |
| Storm | 11.93 (65%), now 9.40 (75%) | 11.45 (59%), now 9.17 (70%) |
| Walking sideways | 13.12 (45%), now 11.35 (57%) | 11.38 (56%), now 9.97 (69%) |
| Walking ahead | 11.52 (53%), now 9.93 (63%) | 11.36 (51%), now 10.16 (60%) |
| Turning, 0.5 rad/s | 9.36 (54%), now 8.01 (73%) | 8.90 (53%), now 7.19 (71%) |
| Standing still, no wind | 6.27 (93%), now 6.09 (97%) | 5.37 (92%), now 5.22 (96%) |

Measured, time: RX 6600 XT, 1920 x 1080, shadow benchmark, two runs each that agree. Foliage of 4.0 ms takes 0.03 to 0.17 ms longer: 2.56 before 2.42 in low forest with soft shadows, 1.34 before 1.27 in dense firs. **Over budget: 4.07 before 3.93 in low forest with "Real sun" shadows.** Post-processing of 1.5 ms: 0.49 to 0.52, before 0.46 to 0.51. Not measured on the laptop, so there is no estimate for the Steam Deck.
Tests: While the camera walks and turns in a storm, a leaf is found on the last picture within 0.15 pixels, with a copy of the shader's formulas in Rust. Rounding the motion to 256 steps is too small to see.
Known issues: Walking still costs a third or more of the fine detail. Trees that fade show slightly more dots while the camera moves slowly. New movement in the wind that isn't up and down, such as hanging lichen, needs more than this one number.
Concepts: motion vector, resampling
## 2026-12-26: Mist and shafts of light (feat/light-shafts)
What changed: A panel "Mist" turns on mist, and with it shafts of light where the sun gets through gaps between trees. It is off by default. "visibility here" sets how far one can see at the height of the camera, from 200 m to 35 km, and "depth" how fast the mist gets thinner on the way up. At 35 km only today's haze is left. Mist stays at its height when the camera moves, so valleys have more of it.
How:
- **The light of all mist along the way to a pixel is added up,** in ten steps that get longer with distance. Each step looks up whether the sun gets there: first on the shadow maps, further away in the light below crowns, which also knows the shade of hills. Droplets send most light nearly straight on, so shafts are bright towards the sun and weak away from it.
- **Only a share is worked out at half the resolution.** How much mist is in the way has an exact formula, so that part is done for every pixel and trunks stay sharp. The share of it that is lit is blended from nine neighbours, but only those about as far away.
- **The haze isn't counted twice.** While mist is on, the ground and trees leave out their haze, and the mist adds both.
Why: Ales asked for god rays. They were planned for P4, and this is an early version. Drawing blurred streaks around the sun would be cheaper, but only works while the sun is in the picture, and doesn't follow the real gaps.
Measured: RX 6600 XT, 1920 x 1080, Vulkan, shadow benchmark, two runs that agree, visibility 1000 m. Lighting, sky and fog of 2.0 ms: low forest 0.45 with "Soft" and 0.43 with "Slow" shadows, beside a stream 0.50 and 0.43, dense firs 0.40 and 0.39. Before, and with mist off, 0.01. The goal was 0.5. Against the sun, the graph in the game shows 0.55. With mist off, no other stage has changed. Also run on DirectX 12, with the same picture. Steam Deck: about 1.1 of 4.0 ms (estimated from the number of pixels and the factor of 8 used before, not from the laptop). Memory, calculated: 4 MB at 1080p.
Benchmark: The shadow benchmark has two new ways per view, "soft" and "slow shadows and mist". The other ways are the same as before.
Tests: Light is only sent elsewhere and none is lost, 2% of the contrast is left at the visibility, the formula for mist equals adding it up in small steps, the steps add up to exactly the haze, and at the end of the slider it is the haze from before. The formula also has no jumps: that caused single black pixels at the horizon while moving, which none of the 60 pictures taken since show. These use a copy of the shader's formulas in Rust. The test that counts the steps of the shadow benchmark expects the new ones too.
Known issues: See "What is simplified" in `LIGHT.md`. Without smooth edges, shafts have a slight grain. Mist needs shadows for its shafts, and says so. Very bright mist near the sun turns white, because the picture doesn't adapt to brightness yet. Not run on the laptop.
Concepts: phase function, single scattering
## 2026-12-26: Low plants of real species (feat/ground-plants)
What changed: With "Stones, logs and plants" on, the low plants are 15 real species of old forests in the western Oregon Cascades, instead of three general kinds of leaves. Among them are Oregon oxalis, vanilla leaf, twinflower, bunchberry, inside-out flower, deer fern and beargrass. Each has its own leaves, height and way of growing. Most of them grow in patches of one kind, and each prefers certain heights above the sea and a certain wetness.
How: The baker draws 14 new leaf pictures and builds 18 models from them. Creeping plants are mats of many shoots, tussocks are single plants. In the game, a table says for each species where it grows and how common it is. Every species has its own smooth noise, and at each spot the one that suits best wins. Trillium and deer fern stand singly between the others. The sizes, sources and guesses are in GROUND_PLANTS.md. There is room for 64 models now, before 40.
Why: Plants on the forest floor should be recognisable, and grow where they really grow.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, while other programs were compiling. Averages in ms:
- **Foliage of 4.0:** without shadows 1.65 before 1.62 in low forest, 1.52 before 1.51 beside a stream, 0.99 in both runs in dense firs. With "Real sun" shadows in low forest 4.00 before 3.91, so that setting is right at its budget.
- **Culling of 0.5:** at most 0.110 before 0.104.
- **Terrain of 1.0 and shadows of 2.5:** the averages differ by 0.04 or less.
- **Render prep on the CPU of 1.0:** over budget in low forest with sharp, soft and real sun shadows, at 1.07 to 1.10 before 0.88 to 0.90. Beside a stream it was between 0.95 and 1.05 in both runs with real sun and soft shadows. The compiling may be the reason, so this needs another run on a quiet PC.
- **Memory, calculated:** about 14 MB more on the GPU. About 9 MB of that are pictures for far away, which are never drawn for low plants.
After these runs, beargrass leaves got another bend, and beadlily leaves got flatter and wider. The number of triangles is the same. Not measured on the laptop yet.
Tests: Heights of the models against the sources, their triangles, and that patches get thinner at the edge. Species grow at their heights and wetness, and neighbours are mostly of one kind. The hash of the floor is new on purpose. The test for bare ground now uses a reach of 0.6 m for the new mats, because they are wider than the old ones, and the limit of 12% is the same. Bare ground is 5.5%, before about 1%.
Known issues: Mats don't follow bumps and float a little on steep ground. Blackberry and twinflower hardly stand out from the green ground. The full list is in GROUND_PLANTS.md. The game needs `cargo run --release -p baker floor assets/experiments` once again.
Concepts: rhizome, plant association
Unsafe / new dependencies: none

## 2026-12-26: Soft shadows from the start (feat/tonight)
What changed: The game starts with soft shadows instead of none. The panel "Shadows" still offers all ways. STATUS.md has the decisions about shadows, mist and darker ground.
Why: Ales decided that shadows are always on while testing, unless there is a good reason. Without them the forest is far too light to judge.
Measured: Nothing new. Benchmarks and the parity test choose their own shadows, so they are the same as before. Soft shadows took at most 2.91 of 2.5 ms on the RX 6600 XT, on a steep shady slope: over budget there, as before.
Tests: The test for the setting at the start expected no shadows. It now wants "Soft", because of this decision.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Decisions about density, plants and logs (feat/tonight)
What changed: STATUS.md has four things from Ales: yes to the denser forest, 27% plant cover instead of 52%, "Real sun" may go slightly over budget, and big nurse logs are missing. Only documents: nothing is built yet.
Why: So that the next steps don't wait for these answers.
Measured: 298 cubic metres of logs per hectare in the game, within the 219 to 324 of real old forest. No log is thicker than about 1.1 m.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Big nurse logs, with moss on top (feat/nurse-logs)
What changed: Fallen logs are now up to 37 m long and 1.4 m thick, with about 5 per hectare over 1.1 m. There are fewer small ones, so the volume stays about the same. Old logs are green on top and have small bushes growing on them. Long logs bridge dips, and lie the same wherever the camera is.
Also fixed: the surface of all logs pointed inwards. So their tops were lit as if they faced the ground, and the moss was on the underside.
Why: Ales missed big nurse logs. Old firs are 1.2 to 1.4 m thick, but no log was over 1.1 m, and none looked mossy.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Foliage with soft shadows 2.51 before and after in low forest, and 2.32 before 2.22 beside a stream, of 4.0 ms. With "Real sun" in low forest 4.02 before and after: over budget, as it was. Soft shadows 1.83 before 1.84, and 1.77 before 1.71, of 2.5 ms. Terrain at most 0.98 before 0.96 of 1.0 ms. The small differences are chance: other programs were busy during the first run, so its CPU times beside the stream mean nothing. Render prep after the change is at most 1.02 of 1.0 ms, with soft shadows and mist in low forest: slightly over. Not measured on the laptop.
Tests: Logs over 1.1 m per hectare, long logs are the same from two places 30 m apart, the surface of logs points outwards, and moss lies on top. The volume of logs is still tested against the survey. The hash of the floor changes on purpose.
Known issues: The edge of the moss is jagged. The bushes are red huckleberry only: no young hemlocks yet. A log fades by the distance to its middle, so the near end of a long one can fade from about 47 m. Every log of the last stages has moss, also on dry ground. The game needs `cargo run --release -p baker floor assets/experiments` once again.
Concepts: normal (which way a surface faces)

## 2026-12-26: Moss and lichen on old limbs (feat/hanging-lichen)
What changed: Old Douglas-firs with lab twigs carry pale green and dark brown lichen that hangs from bare and dead limbs, leafy lichen in the middle of the crown, and moss around thick limbs further down. In "Trees" there is a slider "Moss and lichen" from dry to very wet. At its default there is little of it, and in very wet places a lot.
How: The baker decides for every possible tuft where it is, how large, and how damp a place has to be for it to grow. That follows from the age of the tree, how long the limb has been bare, the height, and measured zones. The game then knows from the map's wetness how damp each tree stands, and the graphics card skips tufts that need more. So one model does for the whole map. Lichens are smaller where it is only just damp enough. Moss isn't: at first it was, and since it is several cards that have to meet around the limb, that left strips of bare wood. A mark in the file now tells the shader which tufts are wrapped around wood. A tuft is one card with a picture that is drawn in code. Those further than 60 m or smaller than 7 pixels are left out.
Why: Ales asked for furry and hanging moss and lichen on older dead branches, only on large wood, and large ones only where it is very wet. The alternative was several models of each tree, from dry to wet, but each would need memory of its own and the steps between them would show.
Measured: RX 6600 XT, 1920 x 1080, branch benchmark, before, at the default and at the wettest. Foliage of 4.0 ms. No difference at the default. At the wettest, 0.02 to 0.05 ms more: looking up into the crowns of all sizes with Best, 0.99 before and 1.03 after. The 5 and 18 m firs are too young for any. Best is still over budget beside an 18 m fir, 4.4 and 5.7 ms at 1.3 and 0.6 m, as before. The benchmark has no view from inside an old crown, where most of it is. Four fixed views in a stand of 64 m firs, read from the overlay once each, at the default and at the wettest: 3.14 and 3.25, 2.82 and 2.90, 2.49 and 2.55, 2.34 and 2.41 ms. Those views have Soft shadows, which took 2.1 to 3.4 of 2.5 ms: over budget in two of the four. Tufts aren't drawn in shadows. The file of models grew from 307 to 314 MB. Not measured on the laptop yet.
Tests: The zones follow each other from the ground up. Moss and leafy lichen are rare in a typical place. Lengths of strands have the distribution that growth and breaking give. Young trees have next to nothing. Hair hangs straight down and starts outside of the trunk. Moss stays outside of the wood on steep limbs, and the mat on its side begins further up than the roof ends. The dead limbs that the baker lists are where their wood gets drawn. Only tufts for the dampest tree are drawn. Baking twice gives the same file. One old test now expects the six new pictures.
Known issues: Old models have to be baked again: `cargo run --release -p baker branches assets/experiments`, about a minute. Older files still load, without moss and lichen. Small flecks of bare wood still show along the ridge of the moss. Mats differ in thickness, so there are steps between them, and they are very dark in shade. Far limbs are pictures that follow the real limb only roughly, so moss may not fit them exactly. Tufts throw no shadows, and pictures of far trees don't have them. Only the firs with lab twigs have any. The amounts, and how they rise with dampness, are guesses: see EPIPHYTES.md. Real old forests nearby have more than our default.
Concepts: epiphyte, exponential distribution

## 2026-12-26: Needles, soil and leaves one can see (feat/ground-texture)
What changed: Close to the camera, the ground shows single needles, crumbs of soil and small leaves instead of blurry noise. It gets coarser with the distance on purpose, and ends 8 to 14 m away. Further away it looks as before.
How: When the game starts, it lets thousands of simple shapes fall on a square of 1.6 m, for three pictures. Heights, shade in gaps and slopes follow from how they come to rest. The shader moves the pictures differently in every winding patch, so they don't visibly repeat, and the higher of two materials is on top. Mounds at trunks have their own shader now, with the same look. `GROUND.md` has the reasons for the sizes.
Why: Ales asked for a fine texture of the forest floor that gets coarser fast with the distance. The noise was coarse up close and slow.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after. Terrain of 1.0 ms:

| Shadows | Low forest | Beside a stream | Dense firs |
| --- | --- | --- | --- |
| None | 0.53, now 0.41 | 0.47, now 0.39 | 0.24, now 0.23 |
| Fast | 0.54, now 0.46 | 0.51, now 0.43 | 0.25, now 0.25 |
| Sharp | 0.55, now 0.47 | 0.52, now 0.45 | 0.26, now 0.25 |
| Soft | 0.61, now 0.59 | 0.61, now 0.57 | 0.28, now 0.29 |
| Real sun | 0.96, now 0.93 | 0.96, now 0.94 | 0.33, now 0.34 |
| Slow | 0.55, now 0.46 | 0.51, now 0.44 | 0.26, now 0.25 |

Looking straight at the ground without shadows: 0.71, now 0.36. Foliage of 4.0 ms, for the version before this branch, for this branch at first, and now:

| Shadows | Low forest | Beside a stream | Dense firs |
| --- | --- | --- | --- |
| None | 1.62, 1.64, now 1.60 | 1.51, 1.54, now 1.53 | 0.99, 0.99, now 1.00 |
| Soft | 2.41, 2.66, now 2.34 | 2.13, 2.31, now 2.11 | 1.25, 1.26, now 1.27 |
| Real sun | 3.91, **4.21**, now 3.77 | 3.16, 3.36, now 3.05 | 1.60, 1.59, now 1.59 |

At first "Real sun" was over the budget in low forest, because the graphics driver made a slower program of the leaves' shader once the ground was no longer part of it. Why exactly is not known. Two changes make up for it: sides of leaves and wood that the sun can't light no longer look at its shadows, and leaves and wood now each have their own look at the shadows, so that the driver can leave out what leaves don't need. With Fast, Sharp and Slow shadows, foliage takes at most 0.02 ms more than before the branch, and up to 0.08 less. Memory, calculated: 24 MB on the GPU. Making the pictures: 5.4 s in the background. Not measured on the laptop, so nothing is known about the Steam Deck.
Tests: The same pictures come out with any number of threads. Things come to rest on what is highest, and what falls over an edge comes in on the other side. Pictures are as bright as the colours for far away at every size, and fit into 32 MB. Only models made of ground get its shader. No limit was changed.
Pictures of the forest before and after the faster leaves differ no more than two pictures of the same version, with "Soft" and "Real sun", at two places.
Known issues: At two fuller spots than those of the benchmark, with everything on the floor, "Real sun" is still over budget: foliage 4.29 (before the faster leaves 4.78) and 4.14 ms (before 4.48) of 4.0, and terrain 1.06 of 1.0 at the second. With "Soft" both spots fit: 2.76 and 2.61. The faster leaves were only measured with AMD's Vulkan driver on Windows. Pictures are stretched on very steep ground, as the noise was. Graphics cards that can't read compressed pictures were not tried.
Concepts: height blending, texel
Unsafe / new dependencies: none

## 2026-12-26: Nurse logs, hanging moss and the ground texture joined (feat/tonight)
What changed: `feat/nurse-logs`, `feat/hanging-lichen` and `feat/ground-texture` are part of `feat/tonight`. Two things needed more than putting lines together. Moss on branches tells the smoothing how far it rose with its branch, like leaves do, so that it stays sharp in the wind. The parity test draws the new ground, and waits for its pictures.
Why: Ales asked for it.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before the three joins and after, averages. Low forest with soft shadows: foliage 2.51 before 2.42 of 4.0 ms, terrain 0.61 before 0.59 of 1.0, shadows 1.83 and 1.84 of 2.5. With "Real sun": foliage 4.02 before 3.88, terrain 0.96 before 0.94. No GPU stage is over budget on average in any of the 26 cases. CPU render prep is 1.00 to 1.03 of 1.0 ms in four cases, all in low forest or with mist: slightly over. Not measured on the laptop, so there is no estimate for the Deck.
Known issues: Both model files have to be baked again: `floor.trees` and `douglas_firs_twigs.branches`.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: A quarter plants, and dead wood where trees shed it (feat/plant-cover)
What changed: Plants cover 27% of the ground on average instead of 52%, and places differ much more: most have between 8 and 53%. Twigs, piles and fallen limbs lie where the trees around a place shed much: every tree sheds as much as its trunk has area, within 10 m. Before, there was a fixed amount more near thick trunks. In all, there is about as much dead wood as before, and as in the survey. Gaps without trees can be bare soil and needles.
Why: Ales decided on the average of the eight measured plots, and that dead material follows what the plants of the area shed.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Low forest with soft shadows: foliage 2.42 before 2.37 of 4.0 ms, shadows 1.84 before 1.75 of 2.5, terrain 0.59 before 0.60 of 1.0. With "Real sun": foliage 3.88 before 3.75, terrain 0.94 both times. No GPU stage is over budget on average. CPU render prep is up to 1.01 of 1.0 ms with soft shadows and mist; the first three cases of this run were disturbed (up to 2.11) and don't count. How long planting takes in the background wasn't measured on its own. Not measured on the laptop.
Tests: Two tests have new targets because of the decision: all plants together 24 to 30% (was 47 to 57%), and the larger ones alone 17 to 25% (was 43 to 62%). New: how much places differ, trees shed as much as their trunks have area, and more lies where more is shed. The hash of the floor changes on purpose.
Known issues: The green of the ground doesn't know about trees, so plants don't get fewer in deep shade. All trees shed alike, and shrubs nothing. The ground's picture shows needles in gaps too.
Concepts: litterfall
Unsafe / new dependencies: none

## 2026-12-26: Undergrowth that follows the land (feat/undergrowth-map)
What changed: A map says for every 16 m how well shrubs and herbs grow there. It follows from rock, soil, wetness and height. Warm, dry slopes have more shrubs, moist ones more ferns and herbs, and high ground has less of both. Planting and the green of the ground use the same map. Chance still makes the small patches. Two new layers in the panel "Ground" show it. `UNDERGROWTH.md` explains where the numbers come from, and what makes real undergrowth patchy.
Why: Ales asked to compare undergrowth with the local geology and to build the result in.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Low forest with soft shadows: foliage 2.40, before 2.34 of 4.0 ms, terrain 0.60, before 0.59 of 1.0. With "Real sun": foliage 3.86, before 3.72, because there are more ferns at this spot. No GPU stage is over budget on average. CPU render prep is up to 1.01 of 1.0 ms with soft shadows and mist, before 1.00. Memory, calculated: 0.9 MB on the GPU. How long making the map takes wasn't measured on its own. Not measured on the laptop.
Tests: The same map with any number of threads, and a hash. Shrubs like it warm and dry, and herbs moist. What gets planted follows the map: shrubs cover 10, 15 and 22% from the poorest third of 100 places to the richest. Twice the herbs are twice the green. All plants together still cover 28%, and no limit was changed. The hash of the floor changes on purpose.
Known issues: Gaps between crowns and past fires are what makes undergrowth patchy at 10 m and from stand to stand, and noise still stands in for both. The formula for herbs is weak.
Concepts: lookup table, moisture stress
Unsafe / new dependencies: none

## 2026-12-26: The sky lights the forest (feat/sky-light)
What changed: The sky is a source of light. It is deep blue above, pale at the horizon and brighter around the sun, and those same colours light everything. Shade is bluish and has shape: things are brighter above and on the side of a gap between crowns, and get a little brown light from the ground. The sun's shadows take away 95% of its light instead of all. One sees the sky instead of one flat colour. The panel "Shadows" has a new slider, "strength of sun shadows", and "light in the shade" is now "light of the sky".
How: What the sky gives to a surface is added up once and kept as four colours. The map of light below crowns, which is only made again after 192 m, now also knows from which side more sky comes. `LIGHT.md` explains it.
Why: Ales asked for it. All shade had the same colour, whichever way it faced.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before (`feat/undergrowth-map`) and after, averages. Low forest with soft shadows: foliage 2.52, before 2.40 of 4.0 ms; terrain 0.61, before 0.60 of 1.0; shadows 1.77 both times of 2.5; light and sky 0.02 of 2.0. With "Real sun": foliage 3.97, before 3.86, which is just within the budget. No GPU stage is over budget on average. CPU render prep is up to 1.01 of 1.0 ms with soft shadows and mist, as before. No more memory: two unused numbers of the map are used now. Not measured on the laptop, so there is no estimate for the Deck.
Tests: Four colours are within 0.02 of the exact sum for 60 directions. The sky gives a small, blue part of all light. The horizon has the colour of the haze, so that there is no seam. Shaders and Rust have the same numbers. The parity test fails 14 of 98 comparisons, before 17.
Known issues: Hills don't take away sky. The sun's disc isn't drawn. "Real sun" goes over the foliage budget at fuller spots than those of the benchmark, as before, and now by about 0.1 ms more.
Concepts: irradiance
Unsafe / new dependencies: none

## 2026-12-26: Two tries at a cheaper "Real sun", and less wind (feat/cheaper-real-sun)
What changed: Pictures of trees and shared branches that face away from the sun no longer look at the shadow maps, as nearby models already didn't. The default wind is 0.1 instead of 0.3. The benchmarks and the parity test use the same wind.
Why: Ales asked for both, and for stopping early in full shade, without any added grain. Stopping early is not in the game, because no version was both free of grain and faster.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, "Real sun", one or two runs each, averages, in ms. The picture is the same: in nine views, no pixel is off by more than 2 of 255.

| | Foliage, low forest (4.0) | Terrain (1.0) | Shadows (2.5) | GPU total | Foliage, dense firs |
| --- | --- | --- | --- | --- | --- |
| Before | 3.95 to 3.97 | 0.95 | 1.76 | 7.38 to 7.41 | 1.72 |
| Now | 3.97 | 0.95 | 1.76 | 7.41 | 1.69 |

So skipping sides that face away saves nothing that one can measure in the forest. Less wind doesn't change the times either. CPU render prep is up to 1.02 of 1.0 ms with soft shadows and mist, as before. Not measured on the laptop, so there is no estimate for the Deck. The parity test fails 14 of 98 comparisons, as before.
Tried and taken out, stopping early in full shade:
- **If all 6 looks of the search find something in the way:** foliage 3.51 and GPU total 6.79 ms. But the search misses small patches of light by chance, and neighbouring pixels miss different ones. Their edges get dots: single frames are up to 20% rougher there. The average over the whole picture hid that, and only looking at the picture showed it.
- **Also asking the first few of the 12 looks:** up to 7% rougher with 4 of them and 3% with 6 or 8. With 6 and 8, foliage took 4.04 and 4.16 ms, so not faster at all.
- **Knowing for certain,** from the lowest and highest depth around every 8 x 8 pixels of a map: the picture is the same, foliage 3.88 and terrain 0.86 ms. But working those out takes 0.37 ms per frame, so the GPU total rises to 7.60 ms.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Simpler edges on far shadows for "Real sun" (feat/cheaper-real-sun)
What changed: With "Real sun", trunks, stones and the ground on the two far shadow maps, from about 30 m on, get the edges of "Soft": 9 looks in a fixed pattern instead of up to 18 random ones. Nearby shadows, leaves and needles are as before.
Why: Ales asked for a cheaper "Real sun" without added grain. One pixel of those maps covers 14 cm or more. The real sun's edges could only be 0.8 to 1.5 of those pixels wide there, so finding the exact width was hardly visible.
How: One condition in `light_on_map` in `shadows.wgsl`. It asks whether the widest edge is wider than a pixel and a half of the map, not which map it is. With a larger sun, far maps get the real sun's edges back.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, "Real sun", one run each before and after, averages, in ms. Not measured on the laptop, so there is no estimate for the Deck.

| | Foliage (4.0) | Terrain (1.0) | Shadows (2.5) | GPU total |
| --- | --- | --- | --- | --- |
| Low forest | 3.81, before 3.97 | 0.87, before 0.95 | 1.77, before 1.76 | 7.16, before 7.40 |
| Beside a stream | 2.98, before 3.06 | 0.87, before 0.96 | 1.66, before 1.65 | 6.22, before 6.41 |
| Dense firs | 1.70 both times | 0.36 both times | 1.56 both times | 4.30 both times |

The other kinds of shadows take as long as before, within 0.02 ms per stage in nearly all cases.
Grain: single frames of nine views, without smooth edges. Where the picture changed, it is 1 to 2% smoother in six views, and the other three hardly change. At most 0.05% of the pixels are off by more than 10 of 255. The parity test fails 14 of 98 comparisons, as before.
Tried and left out: the same for leaves and needles, with one look instead of three. Another 0.05 ms faster, but up to 0.7% rougher where the picture changed.
Tests: only the two far maps of the game's four count as too coarse.
Known issues: The two fuller spots where "Real sun" was over the foliage budget weren't measured again.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Leaves, wood and stones reflect the sky (feat/sky-reflection)
What changed: What sees the sky now also reflects a little of it, without colouring it. Fern fronds, salal, logs and stones get paler, most of all at a slant. Moss does so less. Trees get an even, small share. The panel "Shadows" has a slider for it, "reflections of the sky", from 0 (matt, as before) to 3.
Why: Ales asked for it. In photos of the area, the tops of things that see the sky are markedly paler, and every surface in the game was matt.
How: The view is mirrored at the surface, and the blurred light of the sky from there is added, by a known formula for how much gets reflected. The shader now knows which materials have no holes, to tell moss and wood from leaves. `LIGHT.md` explains it, and compares it to a traced picture.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before (`feat/cheaper-real-sun`) and after, averages, in ms. Not measured on the laptop, so there is no estimate for the Deck.

| | Foliage (4.0) | GPU total |
| --- | --- | --- |
| Low forest, soft shadows | 2.72, before 2.54 | 5.78, before 5.59 |
| Low forest, "Real sun" | 4.00, before 3.80 | 7.30, before 7.09 |
| Beside a stream, soft shadows | 2.30, before 2.18 | 5.23, before 5.12 |
| Beside a stream, "Real sun" | 3.10, before 2.97 | 6.31, before 6.19 |
| Dense firs, "Real sun" | 1.73, before 1.70 | 4.31, before 4.28 |

Terrain and shadows take as long as before. CPU render prep is up to 1.04 of 1.0 ms with soft shadows and mist, before 1.03, so still slightly over.
Grain: single frames of nine views, without smooth edges, are 3 to 9% less rough than before, and flicker 1 to 9% less. The parity test fails 13 of 98 comparisons, before 14.
Tried and changed: at first, all wood on trees had the full formula too. That took "Real sun" to 4.09 to 4.11 ms, which is over the budget, and near trunks would have looked different from far ones.
Tests: The shader has the numbers of the formula. Needles reflect the average of leaves that lie in all ways. Surfaces reflect 2 to 5% head-on, and more at a slant. Only materials without holes count as solid.
Known issues: "Real sun" has no room left in low forest. It was already over the foliage budget at two fuller spots, and will be further over now: they weren't measured again. The ground is still matt, and the sun isn't reflected. The roughness of everything is a guess.
Concepts: Fresnel effect, roughness

## 2026-12-26: Crooked sticks (feat/crooked-sticks)
What changed: Twigs, litter, branch piles and fallen limbs bend up and down and not only sideways. They have knots, and ends that are torn at different thicknesses. Side twigs start on the bent wood instead of beside it.
Why: Ales saw that all sticks look straight. From the side they were: they rose evenly and only turned left and right. A surface can't hide that, because the outline comes from the triangles alone.
How: Longer sticks have more pieces, and those in piles have 3 sides instead of 4, so they need about as many triangles. The simple models from about 13 m on got a bend too. Bends up and down are weaker, because a bent stick rolls over until it lies flat, and they never stick out of a pile. How much they bend is a guess, by eye.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Low forest with soft shadows: foliage 2.37 before 2.36 of 4.0 ms, shadows 1.75 before 1.74 of 2.5. With "Real sun": foliage 3.75 before 3.73. The differences are chance. CPU render prep with soft shadows and mist up to 1.08 of 1.0 ms, before 1.01: slightly over both times, and other programs were compiling at the end of the second run. Not measured on the laptop.
Tests: New: sticks are crooked from the side as well, and still end as high as they should. The metres of wood in each class match the same numbers as before, with other random numbers for six of the seven models. No limit was changed.
Known issues: Up close, bends are corners and not curves. The game needs `cargo run --release -p baker floor assets/experiments` once again.
Concepts: silhouette
Unsafe / new dependencies: none

## 2026-12-27: Bumps on trunks (feat/rough-trunks)
What changed: Trunks from 25 cm on have soft bumps and hollows, 0.5 to 2 m long, up to 10 m high. A few small lumps interrupt them, such as old knots. Every side and every tree is different. Red alder has them too.
Why: Ales asked for uneven outlines of trunks, with bumps that tilt by 0.5 to 5 degrees on average, and the occasional small interruption.
How: It is real shape, made by the baker. The near model has 38 rings of corners instead of 22, most of them below 10 m. A first version put narrow strips along every edge and cut the bark's cracks into them. Ales wanted something broader, and the strips took three times as long to draw (0.07 ms), so they are gone.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Low forest with soft shadows: foliage 2.36 before 2.37 of 4.0 ms, shadows 1.74 before 1.75 of 2.5. With "Real sun": foliage 3.73 before 3.75. No GPU stage is over budget on average. CPU render prep up to 1.02 of 1.0 ms with soft shadows and mist, before up to 1.08: slightly over both times. Near models have at most 14,784 triangles of 16,000. Not measured on the laptop, so there is no estimate for the Deck.
Tests: New: every trunk tilts by 0.5 to 5 degrees on average. They have 1.0 to 2.7, and 5% of their surface has more than 2.7 to 7.3. No limit was changed.
Known issues: The simpler model from further away has no bumps. Trunks above 10 m, dead tops and roots are smooth. The game needs `cargo run --release -p baker branches assets/experiments` once again for the firs with twigs from the lab.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-27: Bellies on slopes, and dirt in the bark (feat/slope-trunks)
What changed: Conifers without buttresses bulge out downhill, most at 1 m above the ground, and more on steeper slopes. Near the ground, bark takes on the russet of the needles there: from 90 cm down in its cracks, and further down on its plates too.
Why: Ales has seen both on real firs.
How: The game stores how steep the ground is at every tree and how much belly the tree has. The 16 bytes per tree were full, so this is in the last 8 bits of its height above the sea, which moves a tree up or down by at most 3 cm. The vertex shader moves the trunk, and the pixel shader compares the bark with the bark around it to find cracks. How large the belly is and how high the dirt climbs are guesses, by eye.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Low forest with soft shadows: foliage 2.37 before 2.45 of 4.0 ms, shadows 1.75 both times of 2.5. With "Real sun": foliage 3.75 before 3.83. No GPU stage is over budget on average. CPU render prep 1.02 of 1.0 ms with soft shadows and mist, the same as before: slightly over. Not measured on the laptop, so there is no estimate for the Deck.
Tests: New: conifers without buttresses have bellies, no other tree does, and slopes are the same again from the same map. The forest's hash is the same as before; it does not cover the new numbers. Parity test: 16 comparisons fail. All of them failed before too, when there were 17.
Known issues: Only trunks under about 75 cm have a belly, because the models of all thicker firs have buttresses. The light on a belly is still that of a straight trunk. Pictures of far trees have neither.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-27: Larger bellies (feat/slope-trunks)
What changed: Bellies of trunks on slopes are nearly twice as large: up to 0.55 m for each metre that the ground falls on 1 m, instead of 0.3 m. Firs with buttresses still have none.
Why: Ales wants them more prominent, and confirmed that firs with buttresses don't seem to have them.
Measured: Not again: only one number changed, and the work is the same.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Sky, reflections and undergrowth joined with the new trunks (feat/sky-reflection)
What changed: `feat/undergrowth-map`, `feat/sky-light`, `feat/cheaper-real-sun` and `feat/sky-reflection` are together with the crooked sticks and the bumps, bellies and dirt of trunks, and all of it is in `main`.
Why: Ales asked for the merge.
How: Two places had changed on both sides. Bark now has its dirt and reflects the sky, and the changelog has all entries.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run, averages. Low forest with soft shadows: foliage 2.78 of 4.0 ms, terrain 0.61 of 1.0, shadows 1.77 of 2.5, GPU total 5.88. With "Real sun": foliage 4.06 of 4.0 ms, so slightly over; 4.00 without the new trunks. CPU render prep is up to 1.02 of 1.0 ms with soft shadows and mist, slightly over as before. Not measured on the laptop, so there is no estimate for the Deck. The parity test fails 15 of 98 comparisons; `main` had 16 and the branch 13.
Known issues: "Real sun" is over the foliage budget in low forest.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Stronger reflections of the sky (feat/sky-reflection)
What changed: "Reflections of the sky" starts at 2.4 instead of 1, for all kinds of shadows. No shader changed. Also written down: "Real sun" shadows belong to the "best" setting and "Soft" to "better". The game already starts with "Soft".
Why: Ales compared the game with photos of shaded places on sunny days, and about 80% of the slider's range came closest.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages. Low forest with soft shadows: foliage 2.80, before 2.78 of 4.0 ms. With "Real sun": 4.08, before 4.06, so still slightly over. The differences are chance. CPU render prep is up to 1.02 of 1.0 ms with soft shadows and mist, as before. Not measured on the laptop, so there is no estimate for the Deck. The parity test fails 15 of 98 comparisons, as before.
Known issues: 2.4 is more than the formula says for such surfaces. Grain wasn't measured again.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: As many trees as a real forest (feat/denser-forest)
What changed: The forest has about 440 living trees per hectare instead of 100, or 820 on ordinary ground where it is young. How many there are, how thick, and which kind, follows from how long ago the place burned. Old stands have about 60 firs of 1.3 m, many middle trees and clumps of small ones. 78% of the land is old, 29% has young firs between old ones after a weaker fire.
How: Each 4 m square has a candidate for a tree in each of three layers. Of two big ones that are too close, one goes. Small ones are fewer near big ones and more in gaps. Each square only depends on its surroundings, so any part of the world can be planted on its own. The canopy, 3.97 million trees, is planted in the whole world. The trees below it are planted up to 640 m around the camera, on another thread, and share the canopy's models.
Why: Ales wanted a denser forest, with more old trees, that follows measured ones. Numbers and links are in FOREST_STRUCTURE.md. This changes the world: a proposal.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages for low forest and beside a stream. Foliage with soft shadows 2.41 before 3.23, and 2.13 before 3.66, of 4.0 ms. **Over budget:** foliage with real sun shadows 3.91 before 4.64, and 3.16 before 5.09. **Shadows over budget:** sharp, soft and real sun 1.8 before 3.4, and 1.7 before 3.8, of 2.5 ms. Within it: fast 0.8 before 1.5, slow 0.6 before 0.9 and 0.5 before 1.0. The game itself showed up to 4.6 for foliage and 5.3 for shadows inside old forest, with soft shadows. Render prep is 1.0 to 1.1 of 1.0 ms with most shadows, before 0.9. Culling 0.13 and 0.18 of 0.5. The canopy takes about 111 MB of GPU memory, before 65 (calculated), of 384 for vegetation. Planting the world took 19 to 24 s in the background while the PC was busy, before about 11. Not measured on the laptop, so there is no estimate for the Deck.
Tests: Trees per hectare in young, mature and old stands lie within the 95% limits of Spies and Franklin, and those that burned or didn't within two standard errors of Tepley's. Dead trees, how old the land is, and which distances trees keep. The old test for 90 to 150 trees per hectare now wants 370 to 548 living ones, from the same source. The hashes of the forest and the floor change on purpose. The undergrowth has its own, and is the same from wherever it is planted. On the floor, logs get 16 tries to find room instead of 8, or there were too few between so many trunks, and uphill is measured 2 m to each side of every trunk.
Known issues: Too slow for the detailed shadows. Hemlocks and silver firs have branches down to the ground even in deep shade, so they fill much of the view at eye level. Real ones lose the lowest, but there are no such models yet. With shadows on, it is very dark inside, because the shade was tuned for the thinner forest. `DENSITY` in `forest.rs` thins the whole forest, and is at 100%. The undergrowth ends 640 m away. The smooth shade far away ignores it. There is no yew, and hemlocks don't grow in rows on logs.
Concepts: stand, shade tolerance, thinning, pair correlation
Unsafe / new dependencies: none

## 2026-12-26: The real trees at Bagby, on paper (feat/denser-forest)
What changed: FOREST_STRUCTURE.md has the trees of a measured hectare at Bagby, inside our map, and compares the game with it. Only documents: the forest is the same.
Why: Ales asked for a survey of Bagby before deciding how dense the forest should be. It had 367 living trees per hectare in 2016. Old forest in the game has 468.
Measured: Nothing in the game. The numbers were worked out from the study's own tables, whose checksum matches.
Known issues: Real small hemlocks there have living branches on only 15% of their height. Ours have them down to the ground.
Concepts: none
Unsafe / new dependencies: none. The data is CC BY 4.0: whoever uses it must credit Franklin and others 2026.

## 2026-12-26: The denser forest joined with the forest floor (feat/denser-forest)
What changed: The denser forest is in `main`, together with the new trunks, the forest floor and the sky light. Small trees below the canopy stand on slopes like the big ones. The settings parity test shows them too.
Why: Ales approved the merge before its two open points were solved: see "Known issues".
How: With real trunk thicknesses, 1.6 times as much was shed, so the floor's constants changed until it fit the surveys again. No test or limit changed, only the expected hash of the floor. A log or limb that has no room between the trunks now tries other directions. Trunks are sorted into squares of 16 m, so a place only looks at those close by. Planting the floor takes 0.05 s in the background, and took 0.18 s in the dense forest before that. The small trees are in `low_trees.rs`, because `undergrowth.rs` is the map of shrubs and herbs.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages for low forest and beside a stream, with soft shadows. **Shadows are over budget:** 3.37 (before: 1.76) and 3.78 (1.66) of 2.5 ms. **CPU render prep is over budget:** 1.19 (0.98) of 1.0 ms. **Foliage is slightly over beside the stream:** 4.03 (2.35) of 4.0 ms; in low forest 3.73 (2.78). With "Real sun" foliage takes 5.2 ms. "Slow" shadows take 0.9 to 1.0 ms, within budget. GPU total 8.6 (5.9) and 9.3 (5.3) of 16.6 ms. Not measured on the laptop, so there is no estimate for the Deck. The parity test fails 16 of 98 comparisons; `main` had 15.
Tests: All pass. The floor has 294 m³ of logs per hectare, 27% of it is below plants, and there are as many branches as in surveys.
Known issues: Small hemlocks and silver firs have branches down to the ground, so some places are walls of green. Shadows, render prep and foliage are over budget as listed. It is dark inside.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: The story documents joined with `main` (feat/story-docs)
What changed: Documents only. `docs/STORY.md` is in `main`, and `DESIGN.md` has the maintenance tech, vaults, orienteering, skills and the minimap option. Where both sides had changed `DESIGN.md`, the newer text counts: lidar data, the slow-frame record, and shelter as a must-have. The number of features is counted again: 38 must-haves, 9 should-haves, 2 deferred.
Why: Ales approved the documents as they are. Sessions that work from `main` couldn't see the story decisions.
Measured: Nothing to measure; no code changed.
Known issues: `STORY.md` is the copy of 2026-12-23. The document it was copied from counts where they differ. "Vault site 1" in both files is an old name.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-26: Every species in the labs, and a list of undergrowth plants (feat/species-labs)
What changed: The branch and tree lab has a list of its seven conifers, and the bark lab one of the eight species in the game. Each species keeps its own changes, and "Original" brings its recipe back. The bark lab also shows the two flat pictures of bark that a species has in the game now. Seven of its recipes are new drafts. `docs/UNDERGROWTH_SPECIES.md` compares the real shapes of the undergrowth plants with our models, for Ales to correct.
Why: Ales wants to get all tree species right before anything else, and then the undergrowth.
Fixed: The whole tree was tiny and in a corner when the page opened with it. "By distance" measures branches the first time it draws, and left the graphics card drawing into the small area of that measurement. It now measures first.
Measured: Nothing in the game changed. The checks of the bark lab, now with the eight species, and both checks of the tree lab pass. The bark lab's copy of the game's bark was compared with the baker's pictures of three species at three places each, and is the same.
Known issues: Colours of the game's bark are in `species.rs` and copied in the bark lab, and the tree recipes are in files and copied in the tree lab. A change in one has to be made in the other by hand. Lab trees reach the game only through the panel "Trees", not the forest.
Concepts: viewport
Unsafe / new dependencies: none

## 2026-12-27: Lab twigs on the Douglas-firs of the forest (feat/lab-firs-in-forest)
What changed: All living Douglas-firs of the real forest have the twigs of Ales's lab recipe, in the canopy and below it. Trunks, limbs and places are the same, and so are dead trees and other species: the hash of the forest hasn't changed. "Detail" in "Trees" works in the forest too. The shadow benchmark has a new view, "Young firs", in the densest young stand of the map. The parity test compares "Better" and "Potato" in the forest as well, 108 comparisons instead of 98.
Why: Ales likes the lab twigs, and wants only those replaced.
How: Trees with and without shared branches can now stand in one forest, so each model has its own distances for getting simpler, its own leaf colours, and small-card pictures of its own. Trees below the canopy share the shapes and pictures of the canopy's branches. That alone cost 0.5 ms more CPU time, because every kind of branch had draw calls of its own. Now one call draws all kinds of a level, and one all models of trees. Settings of branches only go to the GPU when they change.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each before and after, averages with soft shadows, in ms for young firs / low forest / beside a stream. **Foliage is over budget in two of them:** 4.57 (before: 4.27) / 3.76 (3.84) / 4.08 (4.03) of 4.0. **Shadows are over budget as before:** 3.81 (4.75) / 3.33 (3.36) / 3.61 (3.80) of 2.5. CPU render prep is within budget now: 0.87 (1.19) / 0.86 (1.19) / 0.86 (1.70) of 1.0. Culling 0.27 (0.17) / 0.21 (0.14) / 0.26 (0.19) of 0.5. GPU total 9.74 (10.24) / 8.55 (8.66) / 9.24 (9.26) of 16.6. Low forest and the stream have hardly any near Douglas-firs in view. Without shadows, foliage among young firs is 3.88 (3.32). The benchmark takes about 260 MB more GPU memory and 360 MB more RAM: 1.32 GB and 2.06 GB in all, with a second forest that the game doesn't have. Not measured on the laptop, so there is no estimate for the Deck. The parity test fails 11 of 108 comparisons; the last run before had 16 of 98. Nine of them are "no shadows".
Tests: Draw calls of a level follow each other and begin where their lists do. Branches know the number of their tree in the forest. The benchmark's test counts the views of the real forest from their list, now three.
Known issues: `douglas_firs_twigs.branches` has 314 MB and isn't in the repository, because its pictures aren't compressed. Without it the forest has the old firs, and the log warns. Packages of the tree benchmark contain it now. (Compressed since: see the next entry.) Among young firs, foliage is over budget.
Concepts: multi-draw
Unsafe / new dependencies: none. The GPU feature `INDIRECT_FIRST_INSTANCE` is used where there is one.

## 2026-12-27: A small file for the twigs, and Ales's hemlock twig (feat/lab-firs-in-forest)
What changed: `douglas_firs_twigs.branches` has 36 MB instead of 314. In the branch and tree lab, Ales's own recipe for the twig of western hemlock is now the "Original". The lab's tree for it is still a draft, and the forest doesn't use either yet.
Why: Ales asked for both. 310 of the 314 MB were 1,078 pictures as raw pixels. GitHub allows 100 MB per file.
How: Pictures in the file are BC1 or BC3 blocks, like those of the other trees. Blocks that repeat, mostly empty ones around a branch, are only counted. Unpacking a block no longer works out its table of transparency again for each pixel.
Measured: What the graphics card gets differs from before by 0.04 to 0.33 of 255 (root mean square), while its own compression costs 2 to 7. Reading the file and unpacking takes 0.87 s instead of 0.18, in the background; all trees are ready after 22.1 s, before 22.3. RX 6600 XT, 1920 x 1080, shadow benchmark, one run each, young firs with soft shadows: foliage 4.56 of 4.0 ms, before 4.57, so over budget as before. Memory of the game should be the same, because pictures are unpacked as before; not measured. The parity test wasn't run again.
Tests: Pictures survive a file almost unchanged, and everything else exactly. Repeated blocks, more of them than one count holds, and damaged pictures. The baker's test compares pictures with a small tolerance now, and the rest exactly as before. Both checks of the lab pass.
Known issues: Older programs can't read the new file; the new one reads older files.
Later that day: Ales approved this branch. The file is in the repository now, as an exception in `.gitignore`. `docs/STATUS.md` has a part for new sessions, `docs/TREES.md` says what the next species needs, and `CLAUDE.md` names both and the phase P2.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-27: A plan for the memory and light of branches (feat/branch-memory-plan)
What changed: Documents only. `TREES.md` has the order in which shared branches get smaller and get more detail in their light, before the next species.
Why: Ales asked how to deal with the memory, decided on 64 kinds of branches for every species, and asked for pictures that help light and reflections.
Measured: Nothing. Sizes of pictures are calculated.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-27: One small pool for all lists of branches (feat/shared-branch-lists)
What changed: The lists of branches that the GPU makes in every frame take 7.1 MB instead of 52.5. More kinds of branches or more species need no more room. If there are ever too many close branches, the nearest keep their details, and the others become pictures. Benchmark logs list what takes the GPU's memory, by name.
Why: Step 1 of the plan for shared branches. Every list had room for 1,024 near trees of every model, but the densest young stand uses about 2,000 of 4.7 million places for details, and 88,000 of 1.2 million for whole branches.
How: Close branches first go into one list without order. A second step adds up how long each list is, which says where each begins, and a third moves everything there. There is room for 65,536 details (at most 8,288 were needed, with "Best" beside the 18 m fir) and 262,144 whole branches. A first version went through all branches twice and took 0.53 ms for culling, over its budget of 0.5. A second one added up the lists on a single thread of the GPU, which took 0.07 ms each time. GPUs that can't let a draw call begin in the middle of a list keep the old lists.
Measured: RX 6600 XT, 1920 x 1080, shadow benchmark, one run each, averages with soft shadows, in ms for young firs / low forest / beside a stream; the last two compare with the entry about lab twigs. Culling 0.34 (before: 0.27) / 0.26 (0.21) / 0.31 (0.26) of 0.5. **Over budget as before:** foliage 4.58 (4.56) / 3.76 (3.76) / 4.07 (4.08) of 4.0, shadows 3.78 (3.76) / 3.32 (3.33) / 3.60 (3.61) of 2.5. CPU render prep 0.89 to 0.91 of 1.0, up to 0.97 with mist. GPU memory in the first view 592 MB, before 638. Not measured on the laptop, so there is no estimate for the Deck. The parity test fails the same number as before, 11 of 108 comparisons.
Tests: Lists with and without a pool, and where they are. Memory is added up by name. By hand: with room for only 900 details and 12,000 whole branches, those up to 3.5 m and 45 m stayed, and the lists held 884 and 10,547. The old way still works on a GPU that is told to use it.
Known issues: The GPU steps have no automatic test, because tests don't open a GPU. Shadows don't check whether there is too little room, since that would take 0.03 ms for each map: beyond 262,144 whole branches, some would have no shadow. "Chosen trees", the lists of whole trees, take 46 MB and could shrink in the same way.
Concepts: memory pool, prefix sum
Unsafe / new dependencies: none

## 2026-12-27: Light and shade inside twigs, and less detail in dense stands (feat/branch-light)
What changed: Needles close to the camera now catch light by the way they face, and those deep inside a twig are darker. Before, a whole card of needles had one direction. The baker can make 64 kinds of branches instead of 128 (`baker branches <folder> few`). In dense stands, close-up detail of firs with shared branches ends 2 m from the camera, with a slider in "Trees". **The game only shows the light with a newly baked file of firs, which isn't in the repository yet.**
Why: Steps 2 to 4 of the plan for shared branches. For the Deck, Ales wants good shade more than the newest effects. Ales also asked for the least detail where the forest is densest, nearly the least at half of that, and quickly more below.
How: Every picture of groups, sprays and whole branches has a second one, half as wide: how far needles lean in two directions, and how much sky they see past the rest of the card. Its average is 1, so that nothing gets darker as a whole. The lab saves these for groups in a new version of its file, `BRANCH03`, and the baker works out the rest, for `BRANCH08`. Older files still work. How crowded a tree stands is counted when the forest is planted, within 12 m; 7 trees on 100 m² count as full. It shares 4 bytes with how damp the tree stands. Shadows skip a calculation that only detail needs.
Measured: RX 6600 XT, 1920 x 1080, one run each, averages in ms, 64 kinds. Young firs, soft shadows: **foliage 4.79 of 4.0, over budget** (4.67 without light and shade, 4.79 without the rule for dense stands), **shadows 3.75 of 2.5, over budget** (before 3.84), culling 0.33 of 0.5 (0.32), CPU render prep 0.87 of 1.0. Low forest and stream were only measured with a version that skipped the calculation for the camera too: foliage 3.76 and 4.00, shadows 3.27 and 3.53, culling 0.19 and 0.24. The rule for dense stands, foliage with "Better": 6 m from 5 m firs 0.39 (before 0.41); 18 m firs at 6 m 2.01 (1.58), at 1.3 m 3.46 (3.75), at 0.6 m **4.59 of 4.0, over budget** (3.81). "Potato" there: 1.89 (1.09). GPU memory in the first view 564 MB: 592 with 128 kinds, 562 with 64, and light adds 2. Not measured on the laptop, so there is no estimate for the Deck.
Tests: How pictures of lean and sky are made: as bright as without, darker beside a higher twig, and the right way round. Files with and without them. Every kind for limbs in reach fits. How crowded trees stand, on grids of known density, and always the same. All 426 tests pass.
Known issues: With 64 kinds, three or four of the largest firs miss the limits of the outline test by 1 to 4 points, so 128 stays the default, and no limit was changed. The parity test fails 19 of 108 comparisons; it was 11 with 128 kinds, and 17 with 64 before light. Of the eight more, six are one person more or less that can be seen, and two are contrast with fast shadows. Less detail in dense stands is slower at large firs, because pictures of whole branches are mostly empty; long ones look blurry in sunlight up close. The step on the GPU that chooses branches has no automatic test. Leaving out the largest size of every tree picture for the Deck was only tried, for pictures to compare.
Concepts: lean (a normal map in two colours), draw order and overdraw
Unsafe / new dependencies: none

## 2026-12-27: 64 kinds as the default, and plain ground (feat/branch-light)
What changed: The game's file of Douglas-firs has 64 kinds of branches, with light and shade inside twigs, so the forest shows both now. The ground itself has no green any more, near or far: only soil, needles and twigs. Plants, and moss on logs and stones, are things of their own and stay where they were.
Why: Ales agreed to 64 kinds and the new file, and asked for a base ground of plain dirt.
How: `baker branches <folder>` makes 64 kinds, and `many` at the end still makes 128. The ground's shader lost its green patches, the picture of small leaves, and the map of how well low plants grow. `render::low_plants` stays, because it decides where plants stand.
Measured: RX 6600 XT, 1920 x 1080, one run, young firs with soft shadows, averages in ms: terrain 0.37 of 1.0 (before 0.42), **foliage 4.76 of 4.0, over budget** (4.79), **shadows 3.74 of 2.5, over budget** (3.75), culling 0.33 of 0.5, CPU render prep 0.88 of 1.0. GPU memory in the first view 555 MB, before 564. The pictures of the ground are ready after 3.4 s in the background. Not measured on the laptop.
Tests: **Wider limits, agreed with Ales:** with 64 kinds, six firs from 45 m on missed the outline test by up to 5 points at their closest level. For firs from 40 m on, the size may now be 87 to 115% (before 93 to 114), and 79% has to be in its place (before 84). Whole branches and smaller firs keep their limits. The test that shadows of the ground need only its shape now compares with the shader for pixels, because the one for corners reads no map any more. All 426 tests pass. The parity test fails the same 19 of 108 comparisons as before this change.
Known issues: From 30 to 40 m on, where low plants end, the ground is brown now.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-27: A blanket of litter, as a prototype (feat/litter-blanket)
What changed: A nearly solid layer of dead twigs can cover the forest floor, 3 to 45 cm deep. It mounds up over fallen limbs and against logs. Plants and piles of branches stand on it, and it replaces most loose twigs. Off by default: a checkbox in the panel "Forest floor", or the option `--litter`, which also works after `--shadow-benchmark` and `--parity-test`.
Why: Ales wants such a layer over the whole forest, and foliage is over its budget already. So it is a surface that is drawn as ground, and not more models.
How: `crates/game/src/litter.rs` works out the thickness for a point every 25 cm, together with the plants. `crates/render/src/blanket.rs` draws it before the terrain, so the soil below costs nothing. Its triangles merge into larger ones 12 and 22 m away. The ground has a third picture, of twigs that fell on each other, with slopes for the light (a normal map).
Measured: RX 6600 XT, 1920 x 1080, one run each, soft shadows, averages in ms, without and with the blanket. Young firs: terrain 0.40 and 0.44 of 1.0, **foliage 4.79 and 4.64 of 4.0, over budget**, **shadows 3.76 and 3.63 of 2.5, over budget**, whole GPU 9.88 and 9.65. Low forest: terrain 0.60 and 0.69, foliage 3.75 and 3.64, **shadows 3.27 and 3.21, over budget**, whole GPU 8.48 and 8.40. With "Real sun", which may go over, terrain takes up to 1.00. CPU render prep 0.88 of 1.0. GPU memory in the first view 564 MB, 8 more than before, also without the blanket. The pictures of the ground are ready after 5.5 s in the background, before 3.4. Not measured on the laptop.
Tests: thickness is the same wherever the camera is, 90% of tested ground is below at least 3 cm, trunks and water stay free, and the blanket reaches further than it is shown. All 432 pass. The hash of the floor without the blanket is unchanged. The parity test was not run in full.
Known issues: The blanket casts no shadow. Nobody walks on it yet. A thick log can still go under for a short stretch.
Concepts: normal map (again), overdraw
Unsafe / new dependencies: none

## 2026-12-27: A lab for undergrowth plants (feat/plant-lab)
What changed: A new page for the browser, `tools/plant_lab/index.html`, grows sword fern, salal, thinleaf huckleberry, red huckleberry and dwarf Oregon grape, with a slider for every number. It shows one plant, a patch or a single leaf, compares sizes with measurements, and copies recipes as text. The game itself is unchanged.
Why: Ales chose it as the next step. The game's shrubs are bundles of leaves without wood, and Ales can judge shapes better by moving sliders than by reading numbers.
How: Two ways of growing are enough for all five: large leaves with rows of leaflets from one place (fern, Oregon grape), and woody stems with a leaf at every bend (the others). Chance depends only on the number of the plant and of its part, so one slider changes one thing.
Measured: Nothing in the game changed. In the browser on the development PC, a plant takes 2 to 52 ms to grow, and a patch 22 to 680 ms. Plants have 7,000 to 260,000 triangles, so they can't go into the game as they are.
Tests: With `#check` at the end of the address, the page grows every starting point twice and compares, looks for broken triangles, reads recipes back, and compares the first starting point of each plant with the measurements. Sliders, undo, recipes and broken recipes were tried by hand in the built-in browser.
Known issues: Colours and numbers of stems and leaves are judgement. Sliders are slow with a patch of large plants.
Concepts: recipe (again), seed (again)
Unsafe / new dependencies: none

## 2026-12-27: Sword ferns with character in the plant lab (feat/plant-lab)
What changed: Leaflets in the lab have an S-curve, bend towards the tip of the frond like a sickle, tilt so that their upper side faces it, and have a V-shaped groove. Every frond has its own share of unevenness, more when it is old. Tips can curl or turn up. New starting points: even, very uneven, curled, perked up, and drooping with a strong S. In a patch, plants with fronds differ around the recipe.
Why: Ales described real sword ferns, which vary far more than one recipe showed.
How: The groove is only light and shade, worked out in the shader as a normal map would do it, so it costs no triangles. The curves are real shape. The plant in the middle of a patch follows the sliders exactly, and the others change its numbers by chance.
Measured: Nothing in the game changed. A sword fern has about 80,000 triangles in the lab, before 66,000.
Tests: The page's own test also checks that leaflets tilt the right way, and that the middle of a patch is the single plant.
Known issues: How strong each of these is was set by eye. Shrubs in a patch differ only by chance, not in character.
Concepts: normal map (again)
Unsafe / new dependencies: none

## 2026-12-27: Sword ferns from the plant lab, in nine forms (feat/plant-lab)
What changed: The game's sword ferns come from Ales's recipe now, and there are nine forms instead of two: young, 18 fronds, average, very uneven, old with 45, upright ones for the sun, double, giant double, and half ferns on trunks and rocks. The plant lab has them as starting points, with sliders for a second crown and for half a plant.
Why: Ales described how real ones differ by light, water and age, and sent a recipe for the average one.
How: The baker reads the lab's recipe files. A frond is one bent strip that follows the lab's curve, with a picture of its leaflets painted from the same numbers. Most ferns have about 18 fronds. A second group has 45, mostly in old forest and on wet ground. Some parts of the forest, about 100 m wide, have older ferns than others. Where trunks are few and the slope is sunny, ferns are upright and stand together. Half ferns are placed on the measured surface of trunks and on ledges that a test compares with the rocks.
Measured: RX 6600 XT, 1920 x 1080, one run each, soft shadows, averages in ms, before and after. Low forest: foliage 3.72 and 3.74 of 4.0, **shadows 3.24 and 3.25 of 2.5, over budget**, whole GPU 8.50 and 8.54. Young firs: **foliage 4.75 and 4.77 of 4.0, over budget**, **shadows 3.71 and 3.72, over budget**, whole GPU 9.90 and 9.93. Terrain unchanged at 0.40 to 0.60 of 1.0. CPU render prep 0.89 of 1.0. GPU memory in the first view 564 MB, as before. Not measured on the laptop.
Tests: recipes are read as the lab writes them, models are as high as in the lab, half ferns hold on to something, and the number of fronds has its middle at 18 to 20 with more large ones on moist ground. The hash of the floor changed on purpose. Tests about plant cover keep their limits. All 438 pass. The parity test was not run.
Known issues: All 64 places for models are used now. The lab's own test remarks that Ales's average fern has 24 fronds, one more than measured averages. A half fern can stand a few centimetres off the bark or sink into it, because trunks are uneven. The shares of the forms are judgement.
Concepts: distribution with two peaks
Unsafe / new dependencies: none

## 2026-12-27: Sharp ferns with normal maps up close (feat/plant-lab)
What changed: Sword ferns up to about 13 m away have a picture with four times as many pixels along the frond, a normal map, and strips with twice as many bends. Single leaflets show their groove, S-curve and tilt in the light. Ferns further away are as before.
Why: Ales saw the polygons, and asked for a normal map and a more detailed picture from about 2 m on.
How: The polygons showed mostly because leaves reflected the sky by how each triangle lies. Close ferns now use the smooth surface with the normal map instead. The two frond pictures of 512 x 2048 and their normal maps go where trees have their large bark, which the floor didn't use. Smaller versions of each picture (mip levels) take over with distance, so the full detail shows only close up. Tree files with such leaves have version 05; those of trees stay at 04. The new code is left out of the programs that draw trees, because it made them 0.12 ms slower.
Measured: RX 6600 XT, 1920 x 1080, one run each, soft shadows, averages in ms, before and after. Low forest: foliage 3.74 and 3.84 of 4.0, **shadows 3.25 and 3.29 of 2.5, over budget**, whole GPU 8.54 and 8.71. Young firs: **foliage 4.77 and 4.81 of 4.0, over budget**, **shadows 3.72 and 3.75, over budget**, whole GPU 9.93 and 10.02. With "Real sun" foliage was not measured again after the last change. CPU render prep 0.87 of 1.0. The new pictures take about 5.3 MB of GPU memory, worked out from their size. Not measured on the laptop.
Tests: files with large leaves survive being written and read, only near meshes use the large pictures, both pictures cover about as much of a frond (10% less in the large one), and leaflets lean both ways. All 441 pass. The parity test was not run.
Known issues: `floor.trees` has to be baked again. Only sword ferns have this. Other plants still show their triangles in reflections.
Concepts: normal map (again), mip levels
Unsafe / new dependencies: none

## 2026-12-27: Walk, crouch and lie down, and smooth reflections on all low plants (feat/plant-lab)
What changed: The camera can walk. F changes between walking and flying, and C crouches, lies down and stands up again. The "Camera" panel has the same choices. Eyes are 1.7 m, 0.8 m or 0.25 m above the ground, and crouching and lying are slower. While flying, one can now go down to 0.2 m instead of 1.7 m. All low plants, near and far, now reflect the sky by their smooth surface, like close ferns.
Why: Ales couldn't get close enough to small plants to judge them, and other plants still showed their polygons.
How: Corners of leaves used to store a direction that was tilted upwards, for soft light. That is wrong for reflections, so those used the flat triangles. Now corners store how the leaf really lies, and the shader adds the tilt for the light only. This is a camera for looking around, not the player: nothing but the ground stops it, and it isn't part of the simulation.
Measured: RX 6600 XT, 1920 x 1080, one run each, soft shadows, averages in ms, before and after. Low forest: foliage 3.84 and 3.87 of 4.0, **shadows 3.29 and 3.30 of 2.5, over budget**, whole GPU 8.71 and 8.71. Young firs: **foliage 4.81 and 4.83 of 4.0, over budget**, **shadows 3.75 and 3.74, over budget**, whole GPU 10.02 and 10.03. "Real sun" in low forest: foliage 5.41, **over budget**. The differences are within the noise. CPU render prep 0.88 of 1.0. Not measured on the laptop.
Tests: walking follows the ground up and down and isn't slower when looking down, one gets down and up smoothly, and flying gets its speed back. All 443 pass. The parity test was not run.
Known issues: `floor.trees` has to be baked again. Flat carpets of oxalis look a little paler at a low angle.
Concepts: normal (again), easing
Unsafe / new dependencies: none

## 2026-12-27: Far trees keep their shade and their branches (feat/plant-lab)
What changed: The flat pictures that stand for far trees are darker between branches and brighter on top of them, reflect less sky deep in the crown, and no longer lose thin branches and leaning trunks.
Why: Ales saw far trees as slabs of one green that didn't look like the trees they replace.
How: Three causes. (1) Pictures had no shade of their own. `self_shade.rs` now sorts a tree's leaves into boxes and works out how much light from the sky gets through to each one, compared to others at that height. This goes into the colours when pictures are made. (2) The sky's reflection was as strong inside the crown as outside, which laid a blue-grey veil over shaded trees. How much sky a place sees is now in the length of its stored direction, so it needs no memory. (3) Every pixel blended the two nearest of 8 sides, and what was on only one of them vanished. Now each pixel shows one of the two, as heights do already. Resolution was not the cause: at 1080p a stored pixel is about as large as one on the screen where trees change.
Measured: RX 6600 XT, 1920 x 1080, one run each, soft shadows, averages in ms, before and after. Low forest: foliage 3.87 and 3.88 of 4.0, **shadows 3.30 and 3.41 of 2.5, over budget**, whole GPU 8.71 and 8.86. Young firs: **foliage 4.83 and 4.83 of 4.0, over budget**, **shadows 3.74 and 3.90, over budget**, whole GPU 10.03 and 10.19. Shadows probably cost more because thin branches and trunks no longer vanish there. CPU render prep 0.88 of 1.0. GPU memory 562 MB. While the game starts, the shade takes about 2 s of processor time in all, shared between cores, and about 1 s of needless work is gone. Not measured on the laptop. Lightness of far trees compared to full models, in four views with pictures shown at half their usual distance: 1.0 to 2.9 steps off before, 0.2 to 1.7 now. Contrast in them is 6 to 14% stronger than in models; before it was 8% weaker to 4% stronger. At the usual distance both differ little.
Tests: it is darker between branches than on top, light gets in from the side, and holes give no shade. All 446 pass. The parity test fails 13 of 108 comparisons, 11 of them for "no shadows" and "fast shadows"; it was 19 at the last count, before the ferns.
Known issues: The change between two sides shows as fine grain on some trees. Shadows on far trees still fall on a flat sheet.
Concepts: ambient occlusion
Unsafe / new dependencies: none

## 2026-12-27: The firs baked again, from the right lab file (feat/plant-lab)
What changed: `douglas_firs_twigs.branches` has the light pictures of close twigs again. `STATUS.md` is ready for a new session.
Why: The version with shade in the far pictures was baked from an old lab file without them, so close Douglas-fir twigs lost their own light and shade. Far trees were right.
Measured: RX 6600 XT, 1920 x 1080, one run each, soft shadows, averages in ms. Young firs: **foliage 4.87 of 4.0, over budget**, **shadows 3.91 of 2.5, over budget**, whole GPU 10.24. Low forest: foliage 3.88 of 4.0, **shadows 3.40 of 2.5, over budget**, whole GPU 8.84. CPU render prep 0.88 of 1.0. GPU memory 564 MB.
Tests: all 446 pass. The parity test fails 13 of 108 comparisons, as with the wrong file. No test notices that these pictures are missing.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-27: Real salal leaves in the plant lab (feat/plant-lab)
What changed: Salal leaves in the lab are saddles whose halves each arch up. They have a tip that the edge curves in to, 5 or 6 side veins on each half that get closer towards it, bulges between the veins, and waves at random places in the edge. No two leaves are alike. There are sliders for all of it in "Broad leaf", and a new view, "Six leaves".
Why: Ales described real salal leaves. The lab's leaf was three points wide, too few for halves that arch.
How: The saddle, the arches and the waves are real shape. Veins and bulges are worked out in the shader, as a normal map would do it, so they cost no triangles. Each leaf stores its own strength of the bulge and its number of veins on both sides. Other plants keep the simple leaf, because their number of side veins is 0.
Measured: Nothing in the game changed. A salal plant has about 87,000 triangles in the lab.
Tests: the page's own test also checks that a salal leaf is a saddle, that both halves arch up, that the edge curves in towards the tip, that waves appear, that there are 5 or 6 veins, and that the ground hides nothing. Its only remark is the known one about 24 fronds.
Known issues: How strong everything is was set by eye. Bulges don't show in the outline of a leaf seen from the side.
Concepts: saddle, normal map (again)
Unsafe / new dependencies: none

## 2026-12-27: Ales's salal, with finer veins and five forms (feat/plant-lab)
What changed: The lab's salal starts from Ales's recipe. Its main vein is much thinner. Side veins alternate between left and right, end before the edge, and wander a little. Two new sliders make shrubs denser towards the top and turn them to the sun. New forms: big old thicket, small undergrowth, dense in the sun, and tall in deep shade.
Why: Ales compared the leaf with real ones, and described how salal grows in sun and shade.
How: Each leaf carries a random number that shifts its veins, so no two match. "Denser towards the top" moves branches up and drops low leaves. "Sunny place" bends branches to the sun, and near the top it makes more leaves flat, turned to the sun and paler. Ales's recipe came before these sliders, so its values for them (0.5 and 0.3) and for the veins are drafts.
Measured: Nothing in the game changed. Triangles in the lab: usual 327,000, big old thicket 1.8 million, small undergrowth 14,000. The game needs far simpler models.
Tests: the page's own test also checks that the slider moves leaves up, that leaves in the sun face it and are paler, and that the five recipe files match the lab. Its only remark is the known one about 24 fronds.
Known issues: A patch of big thickets shows only two or so, because more don't fit. The shape of the four new forms is judgement.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-27: Salal leaves with a smooth edge (feat/plant-lab)
What changed: All five forms of salal in the plant lab have no teeth on their leaves any more. The slider "Teeth" is still there.
Why: Ales: the teeth are too small to really see in the game.
Measured: Nothing in the game changed.
Tests: the page's own test, whose only remark is the known one about 24 fronds, and all 446 of the project.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-27: Salal from the plant lab in the forest (feat/plant-lab)
What changed: Salal in the game is the salal of the plant lab, in five forms: usual, big old thicket, small undergrowth, dense in the sun, and tall in deep shade. In the lab and the game, leaves in the sun are about half as pale as before, and stems of big thickets lean and arch less (12 instead of 20 degrees, and 24 instead of 34), which also makes their middle denser.
Why: Ales liked the forms, asked for these two changes, and for the bake. The old salal was 22 strips with a picture of leaves, without stems.
How: `shrubs.rs` in the baker grows salal by the same rules as the lab. Up to 13 m away, outer leaves are two triangles each, bent like the real ones, with a sharp picture and a normal map for veins and bulges. Behind them are cards with a picture of 46 leaves, each a low mound so that it isn't flat from the side. Further away there are only cards. For each leaf, the baker counts how many layers of leaves are outside of it. **Ales asked for three layers of single leaves, and big thickets don't have them:** that would be nearly all of their 18,800 leaves, or 37,000 triangles. They have the outermost 4,000 or so, and cards for the rest. The other four forms have only single leaves. In the forest, open sky and sunlight choose the sunny form, closed forest the tall one, and old parts of the forest have more thickets. Branches that reach for the sun really point to it. The shares are guesses.
More models: 64 were all in use. A tree's number for its model has 7 bits now instead of 6. The bit comes from its size, which has 128 steps instead of 256: at most 0.4% of a plant's size. The limit is 84, because each block of trees goes through all lists in rounds of 64, and 128 models took 0.1 ms more.
A mistake on the way: `choose_branches.wgsl` had the old 64 written into a sum, so every tree with real branches vanished near the camera. No test noticed. It showed because the forest was 1.5 ms faster, which made no sense. A test now compares all shaders with the limit.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run each, averages in ms, before and after. Young firs: **foliage 4.83 and 4.83 of 4.0, over budget**, **shadows 3.89 and 3.91 of 2.5, over budget**, culling 0.35 and 0.39 of 0.5, whole GPU 10.17 and 10.27. Low forest: foliage 3.85 and 3.92 of 4.0, **shadows 3.39 and 3.41, over budget**, culling 0.26 and 0.29, whole GPU 8.78 and 8.92. Two new places full of salal, which aren't in the usual benchmark. In the sun: **foliage 4.24 and 4.18, over budget**, **shadows 2.92 and 3.02, over budget**. Big thickets: foliage 3.52 and 3.72, **shadows 3.04 and 3.22, over budget**. CPU render prep 0.88 to 0.91 of 1.0. GPU memory 827 and 844 MB in that benchmark. `floor.trees` grew from 19 to 25 MB. Not measured on the laptop.
Tests: salal is about as high as in the lab and cheap enough, a leaf fits its two triangles, clusters cover as much as they are counted for, leaves in the sun are paler and face it, every form grows somewhere and covers what the plan says, and all shaders have room for as many models. The hash of the forest floor changed on purpose. All 452 pass. **The parity test fails 16 of 108 comparisons; it was 13 before.** 11 are "no shadows" and "fast shadows", as before. The other 5, up from 2, each have one imaginary person who is hidden better or worse than at the best setting. Beside a big trunk, for example, somebody at 10 m is 73% hidden at "Best" and 90% at "Better" and "Potato". New plants stand in these views now, but which of them causes it wasn't looked into.
Known issues: `floor.trees` has to be baked again. In shade, salal looks silvery: it reflects the sky as strongly as all plants, and its own colour is darker. From less than about 2 m, single cards can be made out in big thickets. The game's salal has no berries yet.
Concepts: leaf area, bit field
Unsafe / new dependencies: none

## 2026-12-28: Exposure, a truer sky, green shade, and dark below plants (feat/daylight)
What changed: The picture gets used to the light around the camera, as eyes do, and shows far more of it. The sky has measured or worked out brightness and colours instead of chosen ones: deeper above, no longer violet at the horizon, brighter around the sun. Shade below crowns gets warm green light from the leaves above instead of 40% of the blue sky. Leaves and needles glow when the sun is behind them. It is dark below ground cover, logs and young trees. The sun is as bright on a plant's inner leaves as on its outer ones. New panel "Exposure", and three new sliders in "Shadows".
Why: Ales found the light "a bit funny overall", picked these from a list of what was missing, and noticed that there was no shade at all below ground cover. In six places in the forest, half of each picture was darker than about 40 of 255, and nothing was really dark or bright.
How: The world is drawn with 16 bits per colour, and the last step makes a picture of it. The exposure follows from the map of crowns within 16 m, on the CPU, and only from the place: nothing is read back from the GPU, and every setting gets the same. The shade below plants is a depth map from straight above, drawn again when the camera has moved 2.5 m. `LIGHT.md` has every number and where it is from. **Several are guesses:** the colour and amount of light from leaves, how much passes through them, the brightness of the horizon. The formulas for how bright sun and sky are were written down from memory, because no page with them could be opened.
Not changed: reflections at 2.4 and sun shadows at 95%, which Ales chose for a picture without all this. They may need another look.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run each, averages in ms, before and after. Young firs: terrain 0.40 and 0.50 of 1.0, **foliage 4.83 and 5.27 of 4.0, over budget**, **shadows 3.91 and 3.92 of 2.5, over budget**, whole GPU 10.27 and 10.78. Low forest: terrain 0.60 and 0.71, **foliage 3.92 and 4.40, over budget now**, **shadows 3.41 and 3.41, over budget**, whole GPU 8.92 and 9.50. Salal in the sun: terrain 0.57 and 0.71, **foliage 4.18 and 4.80, over budget**, **shadows 3.02 and 3.03, over budget**, whole GPU 8.85 and 9.58. Salal thicket: terrain 0.36 and 0.47, **foliage 3.72 and 4.26, over budget now**, **shadows 3.22 and 3.22, over budget**, whole GPU 8.23 and 8.92. CPU render prep 0.88 to 0.91 before and 0.93 to 0.94 now, of 1.0. The map from above costs 0.13 to 0.27 ms, only in frames that draw it. Not measured on the laptop.
Tests: medium light becomes grey and nothing gets too bright, shade stays darker than the open, light changes slowly on the way into a forest, places stay put on the map from above, and the shaders have the same numbers. The sky's light needed a fifth colour, because the brighter sky around the sun was 0.029 off with four and the test allows 0.02. All 459 pass. **The parity test fails 30 of 108 comparisons; it was 16 before.** "No shadows" fails in all nine views and five comparisons change an imaginary person, both as before. The other 16, up from 2, are "Fast" and "Slow" shadows and the weak PC, in the light: their patches of sun always lay a little differently than those of "Real sun", but the dim picture hid it. No limit was changed.
Known issues: The exposure doesn't know where one looks, and hills that hide the sun aren't counted. Shade below plants ends about 17 m away. Trunks of large trees don't throw any of it.
Concepts: exposure, tone curve, high dynamic range
Unsafe / new dependencies: none

## 2026-12-28: Shadows with 1024 pixels, strengths at 1, and salal without cards at its sides (feat/daylight)
What changed: All shadow maps have 1024 pixels along each side (2048 before, and 1536 for "Slow"). Sun shadows, reflections of the sky and shade below plants are at strength 1 (0.95, 2.4 and 0.92 before). Big salal thickets have single leaves all around, and cards only deep inside.
Why: Ales asked for the first two after seeing the new light, and noticed that thickets had leaves on top and in the middle, with large clusters sticking out of the sides.
How: A big thicket has room for about a quarter of its leaves, less than its outermost layer. Many leaves were equally far outside, and of those the first to grow won, which are in the middle. Now luck decides. Cards lay flat like shelves, and now face outwards. They are only where at least 1.5 layers of leaves are outside of them, counted to the sides, up and down. Cards that this leaves out would have been hidden or in the way, and their triangles went to leaves: 4,878 instead of 4,336.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run each, averages in ms, before and after. Young firs: **foliage 5.27 and 5.15 of 4.0, over budget**, shadows 3.92 and 1.52 of 2.5, whole GPU 10.78 and 8.22. Low forest: **foliage 4.40 and 4.22, over budget**, shadows 3.41 and 1.44, whole GPU 9.50 and 7.27. Salal in the sun: **foliage 4.80 and 4.68, over budget**, shadows 3.03 and 1.33, whole GPU 9.58 and 7.70. Salal thicket: **foliage 4.26 and 4.10, over budget**, shadows 3.22 and 1.43, whole GPU 8.92 and 6.91. Terrain 0.43 to 0.65 of 1.0, CPU render prep 0.91 to 0.93 of 1.0. **Shadows are within their budget now.** `STATUS.md` lists what each way to save foliage would bring. Not measured on the laptop.
Tests: a new one draws big thickets from four sides and from above, and checks that less than 40% of what one sees are cards. It is 7 to 18% now, and was 63 to 80%. All 460 pass. **The parity test fails 32 of 108 comparisons; it was 30 before.** The two new ones are "Slow" shadows. With darker shade, its sun patches in other places count more: blocks differ by up to 29 steps of 10, 21 before. No limit was changed.
Known issues: Sun patches and edges of shadows are coarser. Salal in shade is less silvery, because it reflects less. Below dense plants it gets fully black in places.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Plants on far ground, two passes and 85% size (feat/daylight)
What changed: Ferns and shrubs no longer vanish at 65 m. They turn into pictures 20 to 35 m away, which reach up to 140 m, and further away the ground has blobs of their colour, all the way to the horizon. Low plants turn into such blobs at about 30 m. Things on the ground are drawn in two passes, first only their depths. The game draws at 85% of the window's width and height, and stretches that; "Camera" has the full size, too.
Why: Ales picked the two passes and 85% from the list of ways to save foliage time, and wanted real levels of detail for floor plants, with at least vague blobs of ground cover far away.
How: The pictures existed already, but nothing drew them. Ferns and shrubs are planted up to 176 m around the camera now, at the same places as when one stands beside them: 11,000 to 30,000 more. Planting takes 95 to 127 ms in the background. For the blobs, the game works out for every patch of 16 m how much of the ground plants cover and in which colour, from the same rules that plant them. The engine only knows colours and shares. The colours are the averages of the models' pictures. How strong, dark and large the blobs are was chosen by eye.
Not changed: benchmarks still measure all of 1920 x 1080, so the budgets mean what they did.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run each, averages in ms, before and after, and then at 1632 x 918 (85%). Young firs: **foliage 5.15, 4.71 (over the budget of 4.0) and 3.91**, terrain 0.48, 0.56 and 0.42 of 1.0, whole GPU 8.22, 7.91 and 6.80. Low forest: foliage 4.22, 3.54 and 3.06, terrain 0.64, 0.82 and 0.61, whole GPU 7.27, 6.81 and 5.92. Salal in the sun: foliage 4.68, 3.93 and 3.44, terrain 0.65, 0.79 and 0.59, whole GPU 7.70, 7.10 and 6.29. Salal thicket: foliage 4.10, 3.26 and 2.80, terrain 0.43, 0.52 and 0.39, whole GPU 6.91, 6.18 and 5.48. Shadows 1.35 to 1.56 of 2.5, culling 0.25 to 0.36 of 0.5. Blobs cost 0.06 to 0.14 ms of terrain. Pictures cost nothing, because they replace meshes. Two passes save 0.41 to 0.95 ms on the GPU and take about 0.03 on the CPU: **render prep is 0.96 to 0.98 of 1.0**, 0.91 to 0.93 before. Not measured on the laptop.
Tests: far plants are the same as near ones, pictures are gone where planting ends, far ground is as green as what grows there (and the same for any number of threads), and its colours are those of the models. All 464 pass. The parity test fails 32 of 108 comparisons, as many as before. No limit was changed.
Known issues: Carpets of oxalis have no pictures, and are missing between about 33 and 100 m. Large blobs are as many as the plants, but not in the same places. Logs, stones and branches still end at 65 m. Far pictures of plants throw no shadows.
Concepts: render scale
Unsafe / new dependencies: none

## 2026-12-28: Salal with rolled, yellowish leaf edges (feat/daylight)
What changed: Ales's new recipe for salal: fuller leaves with a shorter tip, four or five side veins, clearer veins, and leaves that hang more. It is mostly about leaves, so all five forms have it. New in the lab and the game: the outermost 1 to 2 mm of a leaf roll down sharply, and a thin, slightly yellow line runs along the edge. The lab has two new sliders for that, "Edge rolls down" and "Coloured line along the edge", and a colour. Leaves in the game now have as many waves in their edge as the recipe says. Before, each had one, whatever it said.
Why: Ales asked for the edge and the border, and sent the recipe.
How: Both are only in the leaf's picture and normal map, so they cost no triangles. They follow the distance to the edge, not a share of the width, so they are equally wide at the base and the tip. How strong both are (0.7 and 0.35) was chosen by eye. The normal map shows 45% of the height of waves: all of it made black spots. The shine in the recipe (0.08) isn't used by the game, where all plants reflect the same.
Leaves are fuller and cover 70% of the area around them instead of 60%, so more layers lie outside of each leaf. The limits for cards went up by as much (1.5 to 1.75 and 3 to 3.5 layers), or cards would show inside thickets.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run each, foliage in ms with the old and the new salal: young firs 4.67 and **4.66 (over the budget of 4.0, as before)**, low forest 3.51 and 3.51, salal in the sun 3.91 and 3.90, salal thicket 3.17 and 3.16. At 85% size: 3.89 and 3.88, 3.03 and 3.03, 3.41 and 3.37, 2.74 and 2.72. CPU render prep 0.96 to 0.99 of 1.0, and 0.95 to 0.98 with the old salal in the same program: noise, since nothing on the CPU changed. Not measured on the laptop.
Tests: one new, for the edge's slope and colour. One check in the lab ("the edge curves in towards the tip") now sets the two numbers that it is about, because the new recipe hardly curves in. All 465 pass. The parity test fails 32 of 108 comparisons, as many as before.
Known issues: from more than about 2 m away, the yellow line can hardly be seen.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Fainter leaf border and calmer waves on salal (feat/daylight)
What changed: The yellow line along the edge of salal leaves goes from 0.35 to 0.12, as in Ales's recipe. Waves in the edge are about half as high (0.5 instead of 0.97), in the lab and in the game, for all five forms.
Why: Ales asked for both. Ales's recipe still had 0.97 for the waves; Claude chose 0.5 by eye.
Measured: not again. Only numbers in the recipes changed, and with them the leaf's pictures, not the number of leaves.
Tests: all 465 pass. The parity test wasn't run again.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Things hide the sky from reflections (feat/daylight)
What changed: Leaves, wood and stones on the ground no longer mirror sky that trees, crowns or their neighbours stand in front of. The grey veil over undergrowth is gone, greens are deeper, and only leaves with open sky in the right direction still shine.
Why: Ales noticed that reflections didn't seem to be hidden by anything. They were only dimmed by how much sky a place sees in all, not by what stands in the direction that is mirrored.
How: Two steps in `sky_shine`. `crowns_towards` turns the light through crowns into light from one direction: little from the horizon, more from above. `open_towards` looks at three places along the mirrored direction, on the map of heights from above that the shade below plants uses already. See `LIGHT.md`.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run each, foliage in ms before (measured earlier the same day) and after: young firs 4.66 and **4.70 (over the budget of 4.0, as before)**, low forest 3.51 and 3.57, salal in the sun 3.90 and 3.96, salal thicket 3.16 and 3.23. At 85% size: 3.88 and 3.91, 3.03 and 3.08, 3.37 and 3.45, 2.72 and 2.78. CPU render prep was 0.95 to 0.97 of 1.0 in seven of eight, and **1.04 among young firs at 85% size**. Nothing on the CPU changed. Not measured on the laptop.
Tests: two new. Crowns let through as much light as before in all, within 4% of an open sky, and the furthest look stays on the map. The parity test fails 32 of 108 comparisons, as many as before.
Known issues: large trunks aren't on the map from above. Trees themselves still reflect by how much sky a place sees. How bright mirrored plants are (12%) is a guess.
Concepts: occlusion of reflections
Unsafe / new dependencies: none

## 2026-12-28: Hardly any wind at the forest floor (feat/daylight)
What changed: Plants on the ground move with a fifth of the trees' wind instead of 71%. On an ordinary day that is 0.02 instead of 0.07, on the scale where 1 is a storm. The panel "Forest floor" has a slider for it, down to 0.
Why: Ales asked for 0 or about 0.02 down there. It is a share, so plants still move more when the wind in the trees gets stronger.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, foliage in ms: young firs **4.73 (over the budget of 4.0, as before)**, low forest 3.58, salal in the sun 3.97, salal thicket 3.25. That is as before, within 0.03. CPU render prep 0.95 to 0.99 of 1.0, also among young firs at 85% size, where one run of the change before this had 1.04.
Tests: one new, for the 0.02. All 468 pass. The parity test wasn't run again: it holds the wind still.
Known issues: young trees between the plants still have the wind of the trees.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: Thinleaf huckleberry in the plant lab, with sun and shade (feat/daylight)
What changed: The plant lab starts with Ales's recipe for thinleaf huckleberry, and has new forms for full sun and full shade. The sliders in "Broad leaf" now work for all shrubs, also with few or no side veins. A new slider, "Grows in sheets", spreads side branches out level. Nothing changed in the game.
Why: Ales sent the recipe as a working state, wants to finish its leaves with the same sliders as salal, and described both forms. Sun: pointier, lighter, yellower leaves that face up more, curl less and are further apart. Shade: wider, rounder, wavier, more uneven, dark green leaves in sheets.
How: The number of side veins also told the shader whether a leaf is a broad one. With "Side veins" at 0.5, about half of the leaves had none, and lost their edge, line, bulges and thin main vein. Now a leaf always says what it is. All shrubs use the same leaf, so "Wavy", which did nothing for these, is hidden. Red huckleberry has small numbers of its own for the new sliders.
The numbers of both forms are Claude's, by eye: leaves 0.44 as wide as long in the sun, 0.53 usually and 0.68 in shade, and 3.6, 1.9 and 1.9 cm between two of them.
Measured: nothing, because no engine code changed. One plant has 4,857 leaves (usual), 4,076 (sun) and 4,207 (shade), which is far too many triangles for the game without the baker's cards.
Tests: two new ones in the lab's own check, for leaves without side veins and for sheets. It has only its known remark about 24 fronds. All 468 of the project pass.
Known issues: the game still has the old huckleberry. The baker doesn't know "Grows in sheets" and "Curved down" yet, and has to learn both.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: Salal shines, in the lab and in the game (feat/daylight)
What changed: "Shine" of all five forms of salal goes from 0.08 to 0.5. The game follows that number now: sunlit leaves mirror the sun, most of all along their rolled edges, and leaves seen at a slant mirror more sky. All other plants look as before.
Why: Ales asked for 50% shine. Until now the game ignored that slider, and mirrored the sun on nothing.
How: The normal maps of large leaves had an empty colour, blue, which now says how much a leaf shines (`slope_pixel`). So this takes no memory. `sun_glint` in `shadows.wgsl` adds the sun with the lab's formula, only on the upper side and where no shadow is. For the sky, the known formula for reflections goes from the usual roughness of 0.4 towards perfectly smooth.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run, foliage in ms: young firs **4.72 (over the budget of 4.0, as before)**, low forest 3.57, salal in the sun 3.94, salal thicket 3.22. Within 0.03 of the last change. At 85% size: 3.91, 3.08, 3.43 and 2.78. CPU render prep 0.95 to 0.97 of 1.0. Not measured on the laptop.
Tests: one new, that pictures have the shine of the recipe, and one covers the new constants too. All 469 pass. The lab's check has only its known remark. The parity test fails 32 of 108 comparisons, as many as before.
Known issues: only the close model shines, up to about 13 m away. Ferns have a shine of 0.21 in their recipe, which the game still ignores, because Ales judged them without it.
Concepts: specular highlight
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Sword ferns shine too (feat/daylight)
What changed: "Shine" of all nine sword fern recipes goes from 0.21 to 0.41. The game follows it now, as it does for salal: leaflets in the sun get soft highlights. In shade there is little difference.
Why: Ales asked for 0.2 more.
How: The normal maps of close fronds now store the recipe's shine in blue. No shader changed.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, two runs, foliage in ms: young firs **4.73 and 4.75 (over the budget of 4.0, as before)**, low forest 3.59, salal in the sun 3.96 and 3.94, salal thicket 3.24. Within 0.03 of the last change. CPU render prep is mostly 0.95 to 1.00 of 1.0, but **three of 16 readings were over: 1.12, 1.32 and 1.08**. They were at other places in each run and no CPU code changed, so probably other programs caused them. Not measured on the laptop.
Tests: one new, that pictures have the shine of the recipe. All 470 pass. The parity test fails 32 of 108 comparisons, as many as before. The lab's check has only its known remark.
Known issues: only the close model shines, as with salal.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Red huckleberry, from the plant lab into the game (feat/daylight)
What changed: Ales's red huckleberry grows in the lab and in the game: bushes of about 1.6 m on the ground, and young ones on rotten logs. The lab has two new sliders for all shrubs, "Sheets sag" and "Sheets tilt differently", because Ales saw that all branches were exactly level.
Why: Ales sent the recipe. It is the first shrub that is new in the game, and the first with small leaves.
How: About 10,000 leaves of 1.7 cm can't be single models as in salal: most would be smaller than a pixel. In the new `sprays.rs` of the baker, strips with a picture of leafy twigs follow each branch. They are cut between leaves, on the left and right half on its own, so no leaf is cut. From about 13 m on, one card shows a whole branch, and short branches only the tip of that picture, so leaves keep their size. Growth is that of salal, which now knows "Grows in sheets", sag and tilt. Sag (12 degrees at the tip) and tilt (6 degrees either way) are Claude's numbers from Ales's "slightly" and "within 5 degrees or so".
Where: up to about 1,200 m, best below 900, on moderately moist ground: about 50 per hectare on the ground and 17 on logs. The height is from the summary of a web search about Mount Hood, not read at its source. The Forest Service's review of the species could not be read. How many there are, and how often on logs, is a guess.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run, foliage in ms: young firs **4.74 (over the budget of 4.0, as before)**, low forest 3.60, salal in the sun 3.96, salal thicket 3.27. At most 0.06 more than before. At 85% size: 3.93, 3.11, 3.45 and 2.81. CPU render prep 0.96 to 0.98 of 1.0. Not measured: a place with many of these bushes close to the camera, and the laptop. A close bush has 8,400 triangles, about half of a salal thicket. `floor.trees` grew from 24.7 to 27.8 MB.
Tests: five new ones: size and amount of leaf compared with the lab's growth (within 30%, near and far), sag and tilt, shine, cuts between leaves, and that bushes stand on the ground or on a log. All 475 pass. The parity test fails 32 of 108 comparisons, as many as before. The floor's hash is new: without the new bushes it is exactly the old one, so nothing else moved. In the lab, three checks were wrong for this plant and are fixed: whole numbers of side veins, sheets being level (now without leaves turning to the light), and leaves getting paler in the sun (now as a share of the way to the pale colour, which is stricter for salal). The lab's check has only its known remark.
Known issues: undersides have no colour of their own in the game. No berries yet. The old, small huckleberry twigs on logs are still there. Bushes on logs disappear together with their logs, at about 68 m.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again: the floor has 70 models now.

## 2026-12-28: Oregon grape in the plant lab, as a shrub with lobed, curled leaflets (feat/daylight)
What changed: Dwarf Oregon grape grew like a fern in the lab. Now it grows like the other shrubs: a few short, woody stems with leaves gathered at the top. Each leaf is a stalk with pairs of leaflets and one at the end. Leaflets have pointed lobes, and the edge between them curls. Two new groups of sliders do this, "Whole leaves" and "Lobes", and every shrub has them. Lab only: the game is unchanged.
Why: Ales's description of 2026-12-28: regular underbrush logic, pointed lobes, and highly curled leaves between.
How: "Teeth" only cut notches into a picture of a leaf. Lobes are real shapes: the edge has its rows of corners where points and curves need them. The curl bends the outer part of the leaf around instead of only lifting it, so the leaf keeps its size. It uses the same count along the edge as the lobes, so it can't drift away from them. The points bend one way and the edge between them the other way, and below 0 it is the other way round.
Measured: nothing in the game changed. In the lab, one plant has about 109,000 triangles and a patch 2 million, which is for the lab only. The game's models will need far fewer.
Tests: the lab's check has new parts for all shrubs: 3, 5 and 8 lobes give as many points, the edge curls both ways, curls sit between the points, and a leaf has as many leaflets as its slider says. It has only its known remark. All 54 shapes of the other plants are exactly as before, compared number by number with the last version.
Known issues: the numbers are a first try by Claude, for Ales to tune. An own version of Oregon grape saved in the browser before today is dropped, because the fern's numbers mean something else now. The baker doesn't know leaflets and lobes yet, and there is no recipe file yet. Veins still leave the middle one after another, while real leaflets have several from the base.
Concepts: compound leaf
Unsafe / new dependencies: none

## 2026-12-28: Oregon grape, second round: uneven lobes, long points, many waves (feat/daylight)
What changed: In the plant lab, lobes can differ in length, place and depth ("Uneven lobes"), points can be longer ("Longer points") and sharper ("How pointed" goes to 2), and a leaf can have up to 30 waves in its edge, up to three times as high as before ("How high they are" goes to 3). Oregon grape uses all of it. Its curl for each lobe is at 0, but the slider is still there. Lab only.
Why: Ales's answer to the first round: more uneven lobes, an option for sharper and longer ones, and waves along the edge with a much higher limit instead of a curl for each lobe.
How: Above 4 waves, they are spread along both edges, mostly up and down in turns, and bend the edge around as the curl did, so a leaf doesn't stretch. Up to 4 waves work as before, because salal and huckleberry use them. Uneven points move along the edge by at most 0.3 of a lobe, so the edge never folds over itself.
Measured: nothing in the game changed. One plant in the lab has about 157,000 triangles.
Tests: the lab's check has three new parts for all shrubs: longer points, uneven lobes and many waves. It has only its known remark. All 54 shapes of the other plants are exactly as before. New sliders at both ends of their range give no broken triangles.
Known issues: the coloured line and the rolled edge follow the average lobe, not each uneven one. Both are at 0 for Oregon grape. The baker has to learn all of this.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: Oregon grape, third round: lobes cut from a smooth leaf (feat/daylight)
What changed: In the plant lab, the left and right side of a leaflet can have different numbers of lobes ("Number differs"), and lobes differ in how much of the edge they take up and how long they are ("Uneven size"). "Points sweep forward" is now in degrees, from 85 back to 85 forward, and swings the points themselves. The straight folds from the middle of a leaf to its points are gone. Lab only.
Why: Ales asked for uneven size and number on each side, saw the folds, and saw that the points didn't turn and that the slider ended too early.
How: Before, a leaf was squeezed and stretched to the width of each lobe, and its arch, waves, veins and groove with it. That made the folds. Now there is one smooth leaf as a formula, and lobes are cut out of it, so bends and veins run on into the points. Each point swings around its foot and keeps its length, and bends more towards its end. The angle can't reach 90 degrees, so a point never turns inside out.
Measured: nothing in the game changed. In the lab, one plant has about 208,000 triangles, and a patch of 2.2 million takes 2.9 s to grow in the built-in browser.
Tests: the lab's check for lobes was rewritten, because its old parts measured the old shape: the number of lobes on each side, sides that differ in number and size, points that sweep both ways while the curves between them stay, longer points, curls between lobes, and no fold along the middle of a leaf. It has only its known remark. All 54 shapes of the other plants are exactly as before. Sliders at both ends of their range give no broken triangles.
Known issues: long points of neighbouring leaflets can go through each other. The baker has to learn all of this.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: Oregon grape from the plant lab into the game (feat/daylight)
What changed: Ales's Oregon grape replaces the old one, which was built like a fern. It is a low bush, about 36 cm high and 1.1 m wide, of leaves with 7 to 15 leaflets. Leaflets have pointed lobes, a groove, and a curl. In the lab, new sliders: "More lobes towards the tip" (0.35), "More sweep near the tip" (18 degrees), "Coloured points" (0.45, a yellow end on each point) and "Number of pairs differs" (1.5). Those four numbers are Claude's; everything else is Ales's recipe.
Leaves no longer turn upside down: Ales saw odd ones on upright stems. A leaf that grows straight up has no upper side, so chance turned it anywhere. Whole leaves now lean out of the plant, rise less steeply, and keep their upper side to the sky.
Why: Ales sent the recipe and asked for these five things.
How: The new `grape.rs` in the baker. Close to the camera, each leaflet is four triangles, bent as in the lab, cut out of one of four pictures. Groove and waves are in the normal map. From about 13 m on, a whole leaf is one card. The outline is cut along its real line, because a point that sweeps forward hangs over: one width for each place along the leaf cut it off square. `shrubs.rs` now grows whole leaves too.
Where: as before. Each bush counts as 0.55 m² of cover instead of 0.42 (an estimate from its width), so there are fewer of them.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, foliage in ms, old and new plant in turns, two runs each: salal in the sun **4.09, over the budget of 4.0 (3.99 with the old plant)**, young firs **4.78 (over before too: 4.73)**, low forest 3.69 (3.66), salal thicket 3.38 (3.38). Shadows up to 0.18 more: 1.57 to 1.68 of 2.5. At 85% size, one run: 3.59, 3.97, 3.17 and 2.92. CPU render prep 0.95 to 0.98 of 1.0. Two extreme versions were tried: flat leaflets without stalks saved 0.04 ms at most, half as many far leaves nothing, so neither is used. Not measured: the laptop. A close bush has 3,624 triangles, a far one 264. `floor.trees` grew from 27.8 to 30.1 MB.
Tests: seven new ones: size, upper sides up and differing numbers of leaflets, leaflets inside their triangles, lobes on both sides, points hanging over, shine, and a card covering as much as its leaflets. All 482 pass. The lab has new checks for the new sliders and for leaves facing up. Its other plants are bit for bit the same, and it has only its known remark. In `floor.trees`, only the parts of the old Oregon grape changed. The parity test fails 30 of 108 comparisons (32 before). The floor's hash is new, because of the cover.
Known issues: the yellow ends are too small to see from standing height. No fruit yet. Undersides have no colour of their own in the game.
Concepts: outline and winding (how often an outline passes around a place tells whether it is inside)
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Red huckleberry sags and spreads more (feat/daylight)
What changed: Ales's second recipe for red huckleberry, in the lab and in the game, for the bush and the young one on logs: stems are more crooked (0.28 instead of 0.16), sheets sag more (21 degrees instead of 12) and tilt more differently (16 instead of 6). The bush in the game is another plant of the same recipe, because the old choice came out unusually low (127 cm): now 156 cm high and 266 wide. Twelve plants in the lab are 149 cm high on average.
Why: Ales sent it.
Measured: RX 6600 XT, 1920 x 1080, one run, foliage in ms: young firs 4.76 and salal in the sun 4.10, **both over the budget of 4.0 as before**, low forest 3.68, salal thicket 3.37. No change above 0.02. CPU render prep 0.96 to 0.97 of 1.0.
Tests: the test for sag and tilt had a range that fitted only the old numbers. It now works that out from the recipe, and is stricter. The size test compares with the average of twelve plants in the lab. All 482 pass. The floor's hash is the same.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again.

## 2026-12-28: Thinleaf huckleberry from the plant lab into the game, in three forms (feat/daylight)
What changed: Ales's huckleberry replaces the old one, which was a bundle of ribbons. Leaves of about 3.5 cm grow in two rows along thin side twigs. There are three forms: the usual one (91 cm high, 1.8 m wide), a small, open, yellow green one for sunny places, and a broad, dark one in sheets for deep shade. With this, all plants of the lab are in the game.
In the lab, "Full sun" and "Full shade" are built on the new recipe. Their own numbers were moved along with it: Claude's choice. Both now also have leaves in two rows at a wide angle, 70 and 85 degrees.
Why: Ales sent the recipe, after a closer look at the plant.
How: The new `huckleberry.rs` in the baker. Close to the camera, each leaf is two triangles, cut out of one of eight pictures: four for the usual form, two for each other. The bent leaflets of Oregon grape are now shared code. From about 13 m on, each twig is a card with a picture of a twig of its form, and shorter twigs show only the tip of it. The two models of old ribbons and twigs in the baker are gone, because nothing uses them. Small twigs on rotten logs and in the trailing carpet used the old picture, and now have that of red huckleberry.
Where: where the old one was. In the game, 71% are the usual form, 7% that for the sun and 21% that for the shade. The shares are a guess.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, two runs, foliage in ms, before in brackets: young firs **4.80 (4.76)** and salal in the sun **4.15 (4.10), both over the budget of 4.0, as before**; low forest 3.78 (3.68), salal thicket 3.59 (3.37). Shadows 1.64 to 1.85 of 2.5, up to 0.18 more. At 85% size, one run: 4.01, 3.65, 3.25 and 3.13. CPU render prep 0.95 to 0.97 of 1.0. Not measured: the laptop, and a place with many of these bushes close to the camera. A close bush has about 6,300 to 8,000 triangles, a far one up to 1,052. `floor.trees` grew from 30.1 to 33.5 MB.
Tests: five new ones: size compared with the lab, far ones having as much leaf as close ones, colours of the forms, shine, and which form grows where. The count of models is 72 instead of 70, and the average colour of far huckleberries is that of the new ones. All 487 pass. The parity test fails 32 of 108 comparisons, as often before. The floor's hash is new: on that patch, all 22,466 other things are exactly where they were. The lab's check has only its known remark.
Known issues: no berries in the game yet, though the recipe has some. Undersides have no colour of their own. In shade the leaves look a little blue, which is the recipe's green (#32623f) in the light of the sky.
Concepts: none new
Unsafe / new dependencies: none. `floor.trees` has to be baked again: the floor has 72 models now.

## 2026-12-28: The rest of the undergrowth in the plant lab (feat/daylight)
What changed: 20 more plants in the lab, so all 25 species of the notes are there now. Ferns: lady fern and deer fern. Shrubs: oval-leaf huckleberry, Pacific rhododendron, devil's club and vine maple. Low plants: twinflower, bunchberry, vanilla leaf, oxalis, goldthread, inside-out flower, foamflower and coolwort, trillium, prince's pine, queencup beadlily, evergreen violet, starry Solomon's seal, trailing blackberry and beargrass. Each has 3 to 6 starting points. The list of plants is in three groups.
Why: Ales asked for the remainder of the species. Nothing in the game changes until Ales has tuned them.
How: The lab couldn't grow many of these shapes, so shrubs have new sliders, all off for the plants that were there before. "Hands and fans": lobes that start at one point (2 make a heart, 3 to 5 a fan, 7 to 9 a hand) and leaflets that start at one point, also divided twice. "Around stems and tips": pairs and rings of leaves, and leaves around the ends of branches. Also stems that creep, branches that stand up, spines, blades of grass, and clusters of berries at the tips. Ferns can have fronds divided twice, and upright fronds with spores. Low plants use the same sliders with other limits.
Measured: not the game, which is unchanged. In the lab, vine maple is the heaviest with 870,000 triangles, and takes about 0.7 s to grow again after a slider moves.
Tests: 98 views of the five older plants are exactly the same as before, compared number by number. The lab's check covers the new shapes and all new plants, and takes about a minute instead of half. It can be split now: `#check-1of3`, `#check-2of3` and `#check-3of3` in three tabs. It has only its known remark, about sword fern.
Known issues: every recipe of a new plant is Claude's, made from the measurements in the notes. Numbers of stems, colours and unevenness are guesses. No plant has flowers. Vine maple doesn't take root where it touches the ground. Blackberry shows the first 90 cm of its stems. Mushrooms are not in, because no species has been chosen. Recipes of older plants get extra lines for the new sliders when copied, which the baker ignores.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: The game draws at 82% of the window (feat/daylight)
What changed: The game starts at 82% of the window's width and height instead of 85%, and stretches that to the window as before. That is 7% fewer pixels. It is for the whole scene. Benchmarks still measure all of 1920 x 1080, because the budgets are written for that.
Why: Ales asked for it, to bring the young firs under the budget for foliage.
Measured: RX 6600 XT, soft shadows, one run, in ms, at 85% (1632 x 918) and 82% (1574 x 885). Foliage, budget 4.0: young firs 3.98 and 3.85, low forest 3.23 and 3.11, salal in the sun 3.63 and 3.53, salal thicket 3.08 and 2.99. Whole GPU: 0.15 to 0.20 less. CPU render prep 0.95 to 0.97 of 1.0, no change. **At the full 1920 x 1080, foliage is still over its budget** among young firs (4.80) and at salal in the sun (4.15), measured before this change. Not measured: the laptop.
Known issues: Nobody has compared the sharpness of 82% and 85% yet.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: The GPU leaves out hidden trees and branches (feat/skip-hidden-trees)
What changed: Trees and branches that are completely behind others aren't drawn any more. The picture is the same, pixel for pixel. In the panel for trees, "Leave out what is hidden" turns it off, to compare.
Why: Foliage was over its budget. A search for the reason showed that Douglas-firs cost about 2.6 ms, and that about half of that went into pictures of far trees, nearly all of them hidden: more than a million per frame. Salal costs almost nothing (0 to 0.15 ms). Ales asked for hidden branches to be left out, too.
How: The camera's trees are drawn in two turns. First the ground, all that lies on it, and the trees less than 30 m away. From the depths of that, the GPU makes a small map of how far away the furthest thing is in every part of the picture (`furthest.wgsl`). Then it compares every block of 64 trees, every tree and every whole branch further away than 30 m with that map (`hidden.wgsl`), and draws only what isn't behind it. Each is tested as a box that is a little too large, with room for the wind, so if in doubt it is drawn. All of this happens within one frame. Many engines use the depths of the frame before, which is cheaper, but then things can pop up late when the camera turns.
Not included: things on the floor, branches of trees closer than 30 m that are behind each other, and shadows.
Render prep paid for the second turn, so four things got cheaper: settings of branches are only sent when they change (smooth edges had made them look different in every frame), what the GPU needs for each view is written without slow iterators (0.05 to 0.01 ms per frame), draw calls that can never have anything are left out, and the ground clears the picture itself.
Measured: RX 6600 XT, 1920 x 1080, soft shadows, one run per view, in ms, before and after:

| View | Foliage (4.0) | Culling (0.5) | Whole GPU |
| --- | --- | --- | --- |
| Young firs | 4.78 → 3.45 | 0.36 → 0.41 | 8.13 → 6.82 |
| Low forest | 3.82 → 2.68 | 0.22 → 0.36 | 7.19 → 6.17 |
| Salal in the sun, north | 5.38 → 3.74 | 0.27 → 0.41 | 8.93 → 7.42 |
| Salal in the sun, east | 5.36 → 3.66 | 0.36 → 0.41 | 8.94 → 7.24 |
| Salal in the sun, south | 4.39 → 2.85 | 0.30 → 0.41 | 7.74 → 6.26 |
| Salal in the sun, west | 4.60 → 3.11 | 0.28 → 0.41 | 8.11 → 6.70 |
| Thicket, north | 2.50 → 2.03 | 0.13 → 0.33 | 5.86 → 5.58 |
| Thicket, east | 2.65 → 2.07 | 0.12 → 0.32 | 5.83 → 5.45 |
| Thicket, south | 5.02 → 3.13 | 0.32 → 0.39 | 8.53 → 6.68 |
| Thicket, west | 5.19 → 3.31 | 0.42 → 0.44 | 8.92 → 7.00 |

"Before" is the same program with the switch off: for young firs, salal east and thicket west from an early build of this branch, for the others from the last one, whose "off" is up to 0.2 ms slower in foliage than `main` was. Shadows 1.64 to 1.86 of 2.5, unchanged. CPU render prep 0.95 to 0.98 of 1.0, measured in two views (0.94 to 0.96 before). Not measured: the laptop, and the Deck.
Tests: 13 views, each in calm and in storm, drawn with and without hidden things: no pixel differs. The same check with a mistake of 10% built in on purpose found it. The parity test has a new comparison for it, "hidden things drawn too", which passes in all nine views. It fails 32 of 117 comparisons, the same number as before (32 of 108). Three new unit tests, for the size of the map, for numbers that shaders and code share, and for the edges of a box in the picture. All 490 pass.
Known issues: the 30 m are a guess that worked at once. Other distances were not tried.
Concepts: occlusion culling, depth pyramid
Unsafe / new dependencies: none

## 2026-12-28: Shadows belong to the quality, and Slow and Fast look like Real sun (feat/shadow-parity)
What changed: "Best", "Better" and "Potato" now choose the shadows too: "Real sun", "Fast" and "Slow", as Ales decided. The buttons are at the top of the panel "Trees". The game starts with "Better", so with "Fast" instead of "Soft" shadows. The panel "Shadows" can still try others, until the quality changes. "Fast" and "Slow" put sun and shade nearly where "Real sun" does.
Why: a weak PC should not show patches of sun in other places. The parity test failed 14 times for these two.
How: 22 variations of "Real sun", "Fast" and "Slow", each with a few things changed, showed the reason. Distance, blur and the number of pixels hardly mattered. Nearly all of it came from the simpler meshes of trees, above all of the young ones below the canopy: they let the sun through in other places than their twigs do.
- **Fast** has every twig on its nearest map, as the better ones do, and its maps reach 8, 30 and 300 m (before: 14, 70 and 300). Edges are blended over time instead of sharp.
- **Slow** has every twig of trees on the nearest map, and real branches of big trees on the second one, where only pictures were. To pay for that, its maps reach 8 and 30 m (before: 12 and 50) and have 768 pixels instead of 1024. One pixel is still smaller than before. It blurs as for something 16 m above instead of 8, which costs nothing.
- `Shadows` in the renderer now says for the floor, for the undergrowth and for the forest how detailed they are on which map.
Measured: RX 6600 XT, 1920 x 1080, averages in ms. Shadows of 2.5, average of three forest views: Slow 0.61 (before: 0.66), Fast 1.64 (1.77). Young firs in the shadow benchmark, one run, shadows / foliage of 4.0: Slow 0.67 / 3.46, Fast 1.71 / 3.48, Soft 1.70 / 3.45. **"Real sun" is slightly over the foliage budget there: 4.03 of 4.0.** CPU render prep 0.81 with Slow, 0.95 with Fast, 0.98 with "Real sun", of 1.0. "Fast" costs as much as "Soft" there. Not measured on the laptop, so there is no estimate for the Deck.
Tests: **the parity test fails 17 of 126 comparisons; it was 32 of 117.** Nine are "No shadows", four the weak PC (Potato, "Slow", 960 x 600), and one each "Better", "Potato", "Better" with "Fast", and 960 x 600. "Slow" and "Fast" pass all nine views. On the slope, "Slow" was off by 28.8 steps of 10 and is by 5.3 now. No limit was changed. New comparison: "usual PC", which is "Better" with "Fast". New unit test: every quality brings its own shadows. All 491 pass.
Known issues: "Fast" and "Slow" need smooth edges: without them, edges of shadows are grainy. The settings were chosen by looking at these same nine views, and views outside the test were not compared.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: Other shadows may move more light in the parity test (feat/shadow-parity)
What changed: where a setting draws shadows another way than the reference, 95 of 100 blocks may now differ by 15 steps of lightness instead of 10. All other settings keep 10, and all other limits stay the same for everyone. `feat/skip-hidden-trees` and `feat/shadow-parity` go into `main`.
Why: Ales looked at the shadows, approved them, and chose 15: patches of sun that move a little don't affect the game. The 10 was a guess.
Measured: nothing in the game's frame changed. The parity test fails 15 of 126 comparisons, before 17. Nine are "No shadows". In the other six, one person comes out of hiding or gets hidden: "Better", "Potato", "usual PC" and twice the weak PC, and 960 x 600. No setting but "No shadows" fails because of its light any more.
Tests: a new one checks that only other shadows get the wider limit, and only for the light of blocks. All 492 pass.
Known issues: the weak PC has other shadows, so it gets the 15 for everything it changes, also for its fewer pixels. "Potato" and "960 x 600" on their own are still compared with 10.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: The game draws every pixel of the window (feat/full-picture-size)
What changed: The game starts at the full size of the window instead of 82% of its width and height. That is about half as many pixels again, and nothing is stretched any more. "82% of the window (faster)" is still in the panel "Camera".
Why: Ales wanted a sharper picture, and leaving out hidden trees made room for it.
Measured: nothing new, because the benchmarks always draw all of 1920 x 1080. RX 6600 XT, averages in ms, from the two entries about hidden trees and shadows: foliage with "Fast" shadows 3.48 of 4.0 among young firs, and up to 3.74 in ten views with "Soft" ones. Culling up to 0.44 of 0.5, shadows 1.71 of 2.5 with "Fast". CPU render prep 0.95 of 1.0 with "Fast". Not measured on the laptop, so there is no estimate for the Deck.
Tests: none new. All 492 pass.
Known issues: in a window larger than 1920 x 1080 there are more pixels than the budgets are for. With "Real sun" shadows, foliage among young firs is slightly over: 4.03.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-28: Western hemlocks with Ales's twig, and one test program for the laptop (feat/hemlock-twigs)
What changed:
- All living western hemlocks of the forest have the twigs that Ales made in the lab, as the Douglas-firs do. Trunks, places and lengths of limbs stay, and so does the forest's hash. Their shared branches are in a file of their own (`western_hemlocks_twigs.branches`, 21 MB), and the game joins both species into one library while it loads. Without that file, hemlocks look as before, and the log says so.
- The baker takes a list of species, and can bake only one. It never puts a branch in a place for which it is twice too large or small. The file of the Douglas-firs comes out the same as before, byte for byte.
- `--quality-benchmark` measures the forest as players see it: each quality with its own shadows, in four views, and "Potato" also without anything on the floor and at 1280 x 800.
- `--laptop-test` runs all five benchmarks in a row and leaves one log. `package_benchmark.ps1` makes one program of it, unless it gets the name of a single benchmark.
Why: Ales wants the species right first, and a full set of tests for the laptop.
Measured: RX 6600 XT, 1920 x 1080, averages in ms, before and after.
- Beside a young hemlock, "Fast" shadows: foliage 2.41 and 3.09 of 4.0, shadows 1.49 and 1.48 of 2.5, culling 0.40 and 0.46 of 0.5. Below a tall one: foliage 2.48 and 2.72, shadows 1.78 and 1.66.
- Low forest and young firs, "Fast": foliage 2.63 and 2.61, 3.48 and 3.42. Shadows 1.63 and 1.60, 1.72 and 1.68.
- **CPU render prep is at its limit, and over it in some views:** 0.95 to 0.97 before, 0.97 to 1.00 now, of 1.0. The highest average with shadows is 1.01, with "Real sun", and 1.02 with mist. wgpu checks 185 more draw calls.
- Graphics memory: 1315 MB before and 1317 MB after, for the whole program.
- **Best is further over the foliage budget than noted before:** 4.57 of 4.0 among young firs, and 4.44 beside a hemlock. The 4.03 from the entry about shadows were "Real sun" with the branches of Better.
- Better with "Fast": 3.47 at most in the four views of the new benchmark. Potato with "Slow": 2.57 at most.
- Parity test: 17 of 126 fail, before 15. See `PARITY.md`.
- Laptop and Steam Deck: not measured yet.
Tests: outlines of every level of the hemlocks, two species in one library, materials of each species, and what the new benchmarks contain. 498 pass.
Known issues: no third species fits into the library yet (see `TREES.md`). Silver firs still have their old branches, which stand out more now.
Concepts: process, texture array
Unsafe / new dependencies: none

## 2026-12-28: The game as one program (feat/game-package)
What changed: `package_benchmark.ps1 game` makes a single program of the game that carries the files for the trees and the forest floor. It needs nothing else installed. Trees from the lab that aren't part of the forest are not in it: the panel "Trees" says which file is missing.
Why: Ales wants the current build by itself.
Measured: nothing new, because the game runs the same code.
Tests: a new one checks that a packed game has all the files it reads. 499 pass.
Known issues: a text window opens beside the game. "Save all species" in the panel "Leaf colours" only works on a PC with the source code.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-29: Fuller hemlock branches, and results from the laptop (fix/fuller-branch-cards)
What changed: The baker thickens the needles on pictures of whole hemlock branches, by a third of a pixel to every side, wherever a picture covers too little. Outlines of branches, bare wood and the Douglas-firs stay the same. `STATUS.md` has what the laptop's log says about a Steam Deck.
Why: Ales found the cards of whole hemlock branches a bit bare. They were: a picture shows twigs that are above each other only once, so branches shorter than 2 m covered only 60 to 75% of what their twigs do. Making cards larger, as for long branches, would have moved the outline.
Measured: whole trees now cover 0.83 to 1.05 times as much as with twigs, before 0.79 to 0.96, and more of it is in the right place. RX 6600 XT, 1920 x 1080: beside a young hemlock with "Fast" shadows, foliage 3.10 and now 3.08 of 4.0 ms, shadows 1.49 of 2.5 both times, CPU render prep 1.00 of 1.0 both times. Parity test: 15 of 126 fail, before 17.
Laptop on battery at 960 x 600, commit 95fd29f, as Steam Deck estimates: Potato with "Slow" 21.5 to 29.6 of 33.3 ms on the GPU, foliage 9.9 to 16.0 of 8.0 (**over**), shadows 5.3 to 6.2 of 5.0 (**over**), terrain 1.5 to 2.7 of 2.0 (**over in three of four views**), culling 0.6 to 1.7 of 1.0 (**over in two**).
Tests: a new one checks that thicker needles fill gaps, leave the cards alone and don't touch wood. 500 pass.
Known issues: needles on the smallest branches run together a little, which only shows close up with "Potato". A few small sprigs on the pictures float beside their branch, as before.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-29: A guide to how the program fits together, and a shorter status (feat/architecture-guide)
What changed: `docs/ARCHITECTURE.md` is new. It says what is built and what is only planned, in which order a frame is drawn, how shaders are joined, which values must match and which of those no test guards, what is in the files, what to bake after which change, and where to start for common changes. `docs/STATUS.md` is about a quarter shorter: the history of merges and finished steps is gone, because this changelog has it. `CLAUDE.md` tells new sessions to read the guide and to keep it true.
Corrected in `STATUS.md`: the game starts with "Fast" shadows and not "Soft"; two files with shared branches are in the repository and not one; "Current phase" in `CLAUDE.md` is P2 already; the laptop has measured shadows on battery; `lean`, `reach` and `BELLY` are in `tree_data.wgsl`.
Why: every session had to work out the same things from the code again, and some old lines pointed the wrong way.
Measured: nothing, because no code changed.
Tests: none new. Every file, link and name in both documents was looked up in the repository.
Known issues: `DESIGN.md` still describes the plan as if it were built, such as the "extract" step. The guide lists the differences. Many values that must match still have no test.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-29: Tests for values that must match (feat/matching-tests)
What changed:
- The baker's list of shapes for the forest floor carries the game's own name for each, and a test compares the order. Another one compares every recipe with the lab's file of that name.
- A test compares which models share branches, their order, the species and the name of the file.
- 13 tests in the renderer compare constants with the shaders: trees, branches, canopy, blanket, ground, pictures and the smoothing of edges. Others compare the baker with the shaders and with `sim`, and the direction in which plants face the sun.
- Some numbers have only one place now, so they can't differ: the size of logs, the trunks that mounds are made for, the tallest low plant and the wettest ground.
- `ARCHITECTURE.md` lists what is still without a test.
Why: if one side of such a pair changes, nothing gives an error. The game would only plant the wrong thing, or draw it wrongly.
Measured: no timing, because all values are the same as before. The baker makes `floor.trees` exactly as before, byte for byte, and the hashes of the world are the same.
Tests: 21 new ones. Each of those that compare two sides was seen to fail with a wrong value: 28 values were broken for a moment, and all were noticed. 521 pass.
Known issues: formulas that exist twice, the order of fields in structs, and the labs still have no test. No test can tell whether a baked file is older than the code. Found on the way: the baker's salal grows towards a sun that is 41° high, while the renderer's is 32° high. The direction is the same. Not changed, because it would change the plants.
Concepts: single source of truth, mutation testing
Unsafe / new dependencies: none

## 2026-12-29: One menu instead of eleven panels (feat/one-menu)
What changed: F1 or backtick opens one window, "Settings", with four tabs. `menu.rs` is new and puts them together.
- **Video settings:** quality, detail in dense stands, resolution, smooth edges, Steam Deck estimate.
- **Foliage and debris:** stones, logs and plants, litter, moss and lichen, wind. Folded away: leaf colours, and looking at one species or a tree from the twig lab.
- **Lighting:** exposure, shadows, mist. Folded away: light of the sky, shade and leaves, and the colour of the horizon.
- **World:** clock, position, speed, walking, places. Folded away: maps of the ground, vault sites, keys.
Gone, because they were for experiments that are decided: crude trees and the four ways to draw their leaves, stands of 200,000 and 2,000,000 Douglas-firs, the grove, "Lab twigs", "Own twigs" and "Old firs", the switches for near twigs and hidden trees (both always on, as they were), the shadow panel's twigs, maps per frame and pixels, and the jump to the far corner. The benchmarks still use the stands they need. `baker branches` no longer writes the files with the forest's own twigs, and stops with a message if the lab's file is missing.
Also: files that nothing uses any more were deleted, 9.4 GB, and the names of merged branches. The list is in `understory-handoff\kept`.
Why: Ales asked for fewer tabs, with only the settings that still do something.
Measured: no stage is drawn differently, and all settings start as before. The hash of the forest is the same (0x4636932B7988D259), and the world is planted as fast: 24.6 s, before 23.7. With the menu open, CPU render prep is over its 1.0 ms at the start view (1.05 to 1.27, window of 1092 x 614); not compared with the old panels, and the menu costs nothing while closed.
Tests: every tab fits on a small screen, looking at one changes nothing, and mouse and keys choose tabs. They replace the test of the size of the panel "Trees". `window_test.ps1` uses the new menu, and its checks of it pass on Vulkan. DirectX 12 wasn't run.
Known issues: `window_test.ps1` fails six or six or seven checks per run that failed before this change as well, because it expects the first version's flat sky.
Concepts: focus order
Unsafe / new dependencies: none

## 2026-12-29: Audit of time and memory (feat/optimization-audit)
What changed: `AUDIT.md` is new: 11 ranked findings, with what each saves, its risk and how to check it, the ideas that didn't work, and a suggested order. **No game code changed.** The measuring code was removed again.
Why: Ales wanted to know which optimizations are worth building, and what comes first: cheaper foliage on the Deck or silver fir.
Found: at 960 x 600, foliage mostly pays for corners of triangles, not for pixels as at 1920 x 1080. Trees with shared branches turn into pictures at the same distance with every quality and resolution, so Potato hardly helps in ordinary forest.
Measured: RX 6600 XT, four views, averages in ms. At 960 x 600 with Potato, tree pictures by resolution take foliage from 1.01, 1.38, 1.26 and 1.32 to 0.93, 1.05, 1.10 and 1.22 (Deck, estimated: 9.9 to 16.0 now, 9.2 to 12.9 then, of 8.0). Pictures in the second map of "Slow" take shadows from 0.50 to 0.60 down to 0.30 to 0.40 (Deck, estimated: 5.3 to 6.2 now, 3.2 to 4.3 then, of 5.0). Without wgpu's check of indirect calls, CPU render prep goes from 0.84 to 0.69 with Potato and from 1.00 to 0.80 with Better, of 1.0. Planting takes 24.3 s, and 12.1 with 6 threads and a cheaper square root in the canopy's light. Not measured: the laptop, DirectX 12.
Disproved: cutting cards of whole branches to outlines saves nothing worth having, and drawing the floor in one pass is slower at 960 x 600 as well.
Tests: none new, since no code changed. The parity test fails 15 of 126 as before, 20 with the first idea and 15 with the second.
Concepts: ablation test, vertex cache
Unsafe / new dependencies: none

## 2026-12-29: Cheaper pictures for the Deck (feat/deck-pictures)
What changed:
- Douglas-firs and western hemlocks turn into a single picture sooner if the game draws fewer than 1080 rows of pixels: at 600 rows from 3.1 times their height on, instead of 3.6. With 1080 rows or more, nothing changes.
- "Slow" shadows, which belong to Potato, draw trees as pictures in their second map (8 to 30 m). The nearest map keeps its models with twigs. "Fast" and "Real sun" are as before.
Why: findings 1 and 2 of `AUDIT.md`. The distance was right for 1080 rows. On a Deck, the same trees have fewer pixels, so their models showed more than the screen can.
How: `picture_distance` in `forest_data.rs`. `FOLLOWS_ROWS` says how much of the distance follows the resolution. Following it completely saves more, but hides two people in the parity test that "Best" shows, so it is 0.3.
Measured: RX 6600 XT, Potato at 960 x 600, averages in ms, for young firs, low forest, stream and young hemlock. Foliage 1.02, 1.38, 1.27 and 1.30 before, 1.00, 1.26, 1.20 and 1.28 after. Shadows 0.60, 0.50, 0.57 and 0.51 before, 0.39, 0.40, 0.40 and 0.30 after. Whole GPU 2.30, 2.68, 2.62 and 2.65 before, 2.08, 2.45, 2.39 and 2.38 after. Steam Deck, estimated from the laptop's log: shadows 5.3 to 6.2 before, **3.2 to 4.3 of 5.0** after. Foliage 9.9 to 16.0 before, **9.8 to 14.5 of 8.0 after, so still over**. CPU render prep is the same. Measured with a factor of 0.863, and the game uses 0.867. Not measured: the laptop itself.
Tests: two new ones, for the distance and for which maps have models. The parity test fails the same 15 of 126 as before.
Known issues: at 0.6 instead of 0.3, foliage in "Low forest" would take 1.15 instead of 1.26, for one more hidden person among the lab firs. Ales decides.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-29: Render prep without wgpu's checks (feat/skip-indirect-check)
What changed:
- Release builds on Vulkan no longer have wgpu check every indirect draw call. Debug builds and DirectX 12 still do. The log says which: "indirect draw calls: checked" or "not checked". `WGPU_VALIDATION_INDIRECT_CALL=1` turns the checks on again.
- wgpu wants to know this before it can say which backend it chose. So the game opens the GPU as before, and if that is Vulkan, opens it once more without the checks. If that fails or gives another GPU, the first one stays.
- A bug that nobody has seen yet is fixed. If a map of shadows ever had more than 262,144 whole branches, its draw call would have read entries of other lists, because only writing stopped at the end of the list. Now the count stops there as well. The checks wouldn't have noticed: they only compare with the whole buffer.
Why: finding 3 of `AUDIT.md`. Render prep was at its limit, and the next species needs some of it.
Measured: RX 6600 XT, four views, averages of two runs each, taking turns. **CPU render prep** of 1.0 ms: Better 0.98 to 1.01 before, 0.81 to 0.82 after. Potato 0.83 to 0.84 before, 0.68 after. Best 0.99 to 1.02 before, 0.81 to 0.83 after. VRAM -8 MB. GPU: culling -0.01, everything else within 0.04. Opening the GPU twice adds about 0.03 s to the start, which is less than starts differ anyway. Not measured: the laptop. The Deck uses Vulkan too.
Tests: which builds and backends skip the checks, and that all draw calls stay inside their index buffers and lists. To try the full list, a temporary build had room for only 1,024 whole branches: the old shader still drew more than that, and with the new one shadows take up to 0.12 ms less. The parity test fails 16 of 126 in one run without the checks and 15 in the next, and 15 with them. The one that comes and goes is noise at a limit: see `PARITY.md`.
Known issues: a wrong draw call in a release build can now crash the graphics driver. The parity test and the benchmark use release builds, so new shaders for culling should also run once with `WGPU_VALIDATION_INDIRECT_CALL=1`, or in a debug build.
Concepts: undefined behaviour
Unsafe / new dependencies: none

## 2026-12-29: Modules of the renderer from top to bottom (feat/tidy-render)
What changed: **nothing that you can see or measure.** The code inside `crates/render` is arranged differently.
- Of 26 modules, 21 used each other in one circle. Now there are 35, and no circles.
- Nine new small modules at the bottom hold what others share: `view` (what an eye sees), `target` (what passes draw to), `heights` (the ground's heights and normals), `mesh`, `materials`, `pixels`, `resources` (images and groups of buffers on the GPU), `forest` (trees, models, wind and limits) and `sun`. Their code was moved, not rewritten. Most of it came from `trees.rs` (1,351 lines, now 881), `terrain.rs` (1,335, now 814) and `impostor.rs` (712, now 388).
- The two longest functions are split along their steps. `SceneRenderer::draw` went from 262 lines to 34 and calls one function for each part of a frame. `BranchData::new` went from 296 to 76. The longest functions now are `new` (166) and `make` (157) in `trees.rs` and `new` in `terrain.rs` (147). They stay: they are long lists of settings, not many steps.
- `game`, `debug_ui` and the baker are unchanged: `render` offers the same names as before. In shaders, only comments that name a file changed.
Why: Ales wanted dependencies from top to bottom inside `render` too, before silver fir changes `branches.rs`, `branch_file.rs` and `forest_data.rs`.
Measured: RX 6600 XT, `--quality-benchmark`, average of 20 views in ms, old program and then two runs of the new one. Foliage 2.49, 2.48 and 2.48. Shadows 0.86, 0.86 and 0.86. Terrain 0.63, 0.62 and 0.63. Culling 0.37, 0.37 and 0.37. CPU render prep 0.73, 0.72 and 0.72 of 1.0. The forest has the same hash (0x4636932B7988D259). All 99 MB that `BranchData` makes for the GPU from the two files with shared branches are the same, byte for byte. The parity test fails the same 15 of 126 comparisons as before, with and without wgpu's checks of indirect draw calls. Not measured: the laptop, DirectX 12.
Tests: 532, before 528. None was removed or weakened; one that covered three modules is now three tests. New: `module_circles.rs` fails if modules use each other in a circle, and it does fail with the old code.
Concepts: module, visibility, refactoring
Unsafe / new dependencies: none

## 2026-12-29: Notes from the rock branch (feat/tidy-render)
What changed: Only documents. What only the documents and recipes of `feat/rock-kinds` knew is now in `GROUND.md`: how its bare ground follows the ground maps, how six kinds of rock break and look, where loose stones come from, and Ales's order for the stone project. `STATUS.md` has Ales's decisions of today: that branch isn't merged as a whole, the stones and their moss stay as in `main`, the look of its bare ground comes later with finer debris and without moss, and the set of rock shapes grows slightly with proper formations.
Why: The branch has old code in 17 files that `main` has changed too, and most of it isn't wanted now. Its knowledge is.
Measured: Nothing to measure; no code changed.
Concepts: joint (in rock), lookup texture, tiling picture
Unsafe / new dependencies: none

## 2026-12-29: No needles on the ground (feat/no-needles)
What changed: The ground is plain soil now. The needles are gone from its colour, from its close-up pictures and from the blanket of dead twigs, and also from the plans for the bare ground. More twigs fill the gaps that they leave in the picture of dead twigs. The soil is as bright on average as the needles were, 30% darker than it was on steep ground, so light and shade in the forest stay as judged. The russet dirt on trunks keeps its colour.
Why: Ales wants no needles on the ground at all.
Measured: RX 6600 XT, `--quality-benchmark`, average of 20 views in ms, before and after. Terrain 0.625 and 0.622 of 1.0. Foliage 2.48 and 2.49 of 4.0. GPU total 4.90 and 4.90. CPU render prep 0.72 and 0.72 of 1.0. Over budget as before: terrain in one view with Best, 1.003 of 1.0 (1.008 before), and foliage among young firs with Best, 4.60 of 4.0 (4.57 before). GPU memory: 8 MB less. The forest has the same hash (0x4636932B7988D259). Parity test: 16 of 126 fail, 15 before; the new one is right at its limit, 10.0 of 10, and was 10.0 before too. Not measured: the laptop, DirectX 12.
Tests: 532. The test that needles hide the humus now checks the same for crumbs of soil, because there are no needles any more.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Notes on building and digging, and a new order of work (feat/building-notes)
What changed: Only documents. `DESIGN.md` has a section "Building and digging": what Ales wants, what is only suggested, and four things that earlier phases must not block. `STATUS.md` has the new order: ground plants, then ground debris, then silver fir. It also has the idea of single needles close to the camera with Best.
Why: Building comes in P6, and these decisions would be forgotten until then.
Measured: Nothing to measure; no code changed.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Leaflets of ferns closer together at one end (feat/leaflet-density)
What changed: The plant lab has a new slider for all ferns, "Leaflets closer together towards the tip", under "Frond". Above 0 leaflets are closer together towards the tip, below 0 towards the base. At either end of the slider, one end of the frond has 6 times the density of the other. The number of pairs and the outline of the frond stay the same. Where leaflets are close together, they get narrower if they would overlap too much. The baker's sword ferns follow the same number, called `pack` in a recipe. "Leaflets in all" in the lab's table now counts every leaflet of a fern; before, it left out those near the base and the tip.
Why: Ales asked for it.
Measured: Nothing in the game changed, because all recipes have 0 there, so no frame times were measured. At 0 all 20 forms of sword, deer and lady fern have the same corners as before, compared by hash.
Tests: 533, before 532. New: the baker's leaflets keep their order and their ends, with the right density. The lab's own check has a new part for every fern, and only its known remark is left: "Average: Fronds is 24".
Known issues: in the game all sword ferns share two pictures of fronds, from the recipes "Average" and "Very uneven". The slider shows there only if one of these two changes. The baker has no code for lady fern and doesn't read a recipe for deer fern.
Concepts: exponential function
Unsafe / new dependencies: none

## 2026-12-29: Small leaves of lady fern closer together at their tip (feat/leaflet-density)
What changed: Where leaflets of a fern are divided again, a second new slider, "Small ones closer together towards their tip", moves the small leaves along each leaflet. It is `tpack` in a recipe, works like the slider for leaflets, and is 0 in all recipes. It only shows where "Divided again" is above 0, as in lady fern.
Why: Ales found the tips of leaflets much too sparse. Small leaves shrink towards the tip, but their distance stayed the same.
Measured: Only the lab changed, so no frame times. At 0 all 20 forms of ferns have the same corners as before, compared by hash.
Tests: a new part in the lab's own check: small leaves move outwards or inwards, and their number stays. Its known remark is the only one. No Rust code changed.
Known issues: the baker has no code for lady fern yet. When it gets some, it needs `tpack` too.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Small leaves of lady fern point forward or backward (feat/leaflet-density)
What changed: A third new slider for ferns in the plant lab, "Angle of the small ones", turns the small leaves on divided leaflets. Small numbers point to the tip of their leaflet, and above 90 degrees they point back. It is `tang` in a recipe and starts at 66, which was fixed until now. Those near the tip still point up to 22 degrees further forward.
Why: Ales asked for it.
Measured: Only the lab changed, so no frame times. At 66 all 20 forms of ferns have the same corners as before, compared by hash.
Tests: a new part in the lab's own check: small leaves reach further out when they point forward. Its known remark is the only one. No Rust code changed.
Known issues: the baker's code for lady fern, which doesn't exist yet, needs `tang` too.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Fern leaflets really get denser towards the tip (feat/leaflet-density)
What changed: Both sliders for spacing in the plant lab work differently above 0, and sub-leaflets have a mistake less. This replaces what the entries above say about both sliders.
- **Above 0, leaflets are added towards the tip,** and the base keeps its spacing. Before, their number was fixed, so the base got sparse. The distance between leaflets now follows their size: at 0.67 gaps shrink as much as leaflets do, which looks equally dense everywhere, and at 1 they shrink faster, so the tip is denser. The same goes for sub-leaflets. Below 0 nothing changed: none are added, and gaps grow towards the tip.
- **Leaflets near the tip and the base of a frond have as many sub-leaflets as the others.** Before, short leaflets had fewer, so gaps between sub-leaflets stayed as wide there although the sub-leaflets were smaller.
- The baker's sword ferns follow the first slider in the same way.
Why: Ales saw that density still fell towards the tip, and was only equal with the slider at its end. The sliders counted leaflets per centimetre, but leaflets shrink, so what the eye sees is the gap compared with the leaflet.
Measured: Only the lab looks different, so no frame times. Gap compared with the size of a leaflet, at 85% of a sword fern's blade against 10%: 2.47 times at 0, 1.00 at 0.67 and 0.64 at 1. All 16 forms of sword and deer fern have the same corners as before. Lady ferns have 31 to 47% more triangles in the lab, because of the second change.
Tests: 533. The baker's test and the lab's own check of this branch now compare gaps with the size of leaflets, and check that the base keeps its spacing. New in the lab's check: as many sub-leaflets near the tip as in the middle. Its known remark is the only one.
Known issues: with both sliders at 1, "Large, by a stream" has more triangles than the lab can show, and it says so below the picture.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Keep your own recipes in the plant lab (feat/leaflet-density)
What changed: "Keep this" at the top of the plant lab keeps the plant under a name. It gets a card before the starting points, with a cross to delete it. "Usual", "Original" and reloading the page leave these recipes alone. Using a name again asks for a second press, and deleting asks first. The text above "Recipe" now says that "Use this" is for pasted recipes.
Why: Ales lost a recipe with one click on "Usual".
Measured: Only the lab changed, so no frame times.
Tests: a new part in the lab's own check: recipes come back as they were, stay with their plant, only the right one is deleted, and a list that can't be read is never written over. It uses a place of its own, so real recipes stay as they are. By hand, in the browser: keep, click "Usual", reload, load, undo, replace and delete. No Rust code changed.
Known issues: the browser keeps the recipes, for one browser and one address. The page opened as a file and through a local web server have separate lists, and clearing the browser's data deletes them. "Undo" still forgets everything on a reload.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Lady fern and deer fern, from the plant lab into the game (feat/lady-fern)
What changed: Both ferns grow in the game from Ales's recipes.
- **Lady fern** is new. It stands on wet ground up to about 1,700 m, in groups along streams. Its leaflets are divided again, and the picture shows every small leaf.
- **Deer fern** replaces the old model in the same places. Leafy fronds have green stalks and lie out flat. Upright fronds with spores have very dark brown stalks, and 0.7 times as many leaflets. Leaflets roll down towards their edges and tip in the normal map, as far as "V-shaped groove" and "Curled down" in the recipe say.
- **In the lab,** both recipes are the first starting points. A new slider, "Leaflets on those", sets how many leaflets fronds with spores have.
Why: Ales sent both recipes and asked for dark stalks, fewer leaflets and the rolled leaflets. That "a bit less leaflets" means the fronds with spores, and 0.7, are Claude's reading.
How: `ferns.rs` in the baker now knows three kinds of fern. Both fronds of deer fern share one picture, side by side, so it needs one place among the pictures and not two. The small picture of deer fern is painted four times as tall and then made smaller, because leaflets of two pixels lost or gained too much of their size.
Measured: reference PC, 1920 x 1080, before and after with the same cameras. At 2328, 8306, among many lady ferns: foliage 2.10 to 2.33 of 4.0 ms with "Real sun" shadows, and 1.66 to 1.82 with fast ones. Shadows 1.13 to 1.18 of 2.5 ms, culling 0.35 to 0.37 of 0.5. Render prep 0.82 and 0.80 of 1.0 ms, no real change. In "Low forest" nothing changed by more than 0.01 ms. `floor.trees` grew from 33.5 to 38.0 MB. No Deck estimate was made.
Tests: new: small fronds on lady fern, two kinds of fronds on deer fern with the right stalks and rounded leaflets, and lady fern on wet ground (26 per hectare on average, 734 on wet ground, 13 elsewhere). The hash of the floor changed on purpose. Without lady ferns it is the old one, so nothing else moved.
Known issues: how common lady fern is is a guess. It looks a little blue beside other plants. It doesn't die back in winter, because there are no seasons yet.
Concepts: none new; the rolled edge is a normal map
Unsafe / new dependencies: none

## 2026-12-29: Oval-leaf huckleberry, from the plant lab into the game (feat/oval-huckleberry)
What changed: A new bush of about 1.4 m, from Ales's recipe, on moist ground at middle heights. It is the first starting point of its plant in the lab.
Why: Ales sent the recipe.
How: It is a fourth form in `huckleberry.rs`, because the thinleaf huckleberry has the same way of growing. It has about 7,400 leaves, nearly three times as many. So close bushes have two of three leaves on the smallest twigs, each 1.22 times as long, which is as much leaf. Far ones have one of four of the smallest twigs, larger. The large picture now has ten leaves above each other instead of eight.
Measured: reference PC, 1920 x 1080, with and without this bush, at the place with the most of them within 4 m (14341, 3826). With "Better": foliage 3.64 to 3.91 of 4.0 ms, shadows 2.14 to 2.28 of 2.5, culling 0.40 of 0.5, render prep 0.82 to 0.84 of 1.0. **With "Best", foliage is over budget there: 5.06 ms, and it was over before, 4.73.** In the usual view "Low forest": foliage 2.59 to 2.75, shadows 1.59 to 1.72. The first version had all leaves and was more common, and took 4.05 ms with "Better".
Tests: new: bushes grow only at middle heights, and there are enough of them. The tests for size, leaf area, shine and recipes include this bush. The floor's hash changed on purpose.
Known issues: how common it is and that it likes moist ground are guesses. No berries yet, although the recipe has some. Only "Usual" is in the game, not the low form for shade.
Concepts: none
Unsafe / new dependencies: none

## 2026-12-29: Rhododendron thickets and large patches of salal (feat/rhododendron)
What changed:
- **Rhododendron** comes from Ales's recipe and replaces the old model. Long leaves stand around the tips of bent stems. Bushes are 0.72 times their usual size on poor ground on average, and 1.10 times on fertile ground.
- **Rhododendron thickets,** about 100 m wide, at 14 of 100 places. There, bushes of up to 3 m have branches that reach into each other: 1.3 times the ground, counted one by one. Their form is new in the lab, as "Thicket". Its numbers are Claude's.
- **Salal** has a few such patches too, at 3 of 100 places, with the thickets it already had.
Why: Ales wants rhododendron to differ a lot with fertility, up to thickets that one can hardly get through, and a few extended patches of salal.
How: A plant in `PLANTS` can have `thickets`. Smooth noise with bumps of about 100 m, plus how fertile the ground map says the place is, decides where they are. In between, the number of plants changes gradually, so patches have soft edges. Far ground uses the same rule. Rhododendron outside of thickets is rarer than before, so that all plants together still cover 29% of the ground, as in the survey. `grow` in `shrubs.rs` learned leaves around tips and branches that turn up. The new `rhododendron.rs` makes both models: close leaves have two or four triangles, and far away one shallow bowl of four triangles is all leaves of a tip.
Measured: reference PC, 1920 x 1080, foliage (budget 4.0 ms) with "Better" and with "Best": in rhododendron thickets 2.79 and 3.45 (9766, 11393), 2.63 and 3.14 (6855, 8270); in the salal patch 2.82 and 3.44 (14296, 782). Shadows there 1.53 to 2.07 of 2.5, culling at most 0.44 of 0.5, render prep 0.80 to 0.82 of 1.0. The densest place with oval-leaf huckleberries (14341, 3826) stays at 3.90 with "Better", and **over budget with "Best": 5.04.** These places were not measured before this change. No Deck estimate was made.
Tests: new: thickets of both plants exist, are not everywhere and cover more than 80% of their ground; rhododendron is larger on fertile ground; its size, leaf area, shine, and leaves only at tips. The test for the forms of salal now looks only outside of its large patches, because `covers` describes those plants. Its limits are the same. The floor's hash changed on purpose.
Known issues: you can walk straight through a thicket. Undersides of leaves have no colour of their own. No form for deep shade, and no flowers yet. Leaves very close to the camera are cut off by it.
Concepts: noise with a threshold
Unsafe / new dependencies: none

## 2026-12-29: Branching veins in the plant lab (feat/devils-club-veins)
What changed: broad leaves in the plant lab can have a net of veins that branches up to three times: side veins, their branches, and the branches of those. Veins keep apart and never cross. New group of sliders, "Branching veins": octaves, how much finer each is, angle, and room between veins. The older sliders for side veins (number, sweep, reach, wander, thickness) work with it. The surface bulges between veins of every octave. Devil's club and vine maple have three octaves from the start, other plants 0, so their recipes look as before.
Why: Ales wants dendritic veins of two or three octaves for devil's club, whose veins are its hallmark, without veins of neighbouring lobes getting in each other's way. He also wants them for maple and other broad leaves.
How: every lobe is a room with walls, and `veinNet` in `tools/plant_lab/index.html` grows veins in it. All veins of an octave grow at the same time, step by step. Near another vein or a wall they turn away, and where there is no room they end. The result is drawn once into pictures that store distances to the nearest vein, one channel for each octave. The shader makes lines and bulges from them. Hands of more than four lobes have two nets for each lobe, others four, and leaves without lobes six.
Measured: a change of a slider for veins takes about 0.23 s for devil's club on the reference PC. Other sliders don't grow the nets again. The game is unchanged.
Tests: in the lab's own check, for eight settings with extreme sliders: no veins cross, none leaves its lobe, all octaves are there, the same recipe gives the same net, and every layer has its picture. It has only its known remark, "Average: Fronds is 24".
Known issues: the game can't show these nets yet; the baker has to learn to grow them. Teeth along the edge don't have a vein each. On leaves with "Lobes" (holly, Oregon grape), veins follow the smooth leaf that the lobes are cut from.
Concepts: dendritic, distance field
Unsafe / new dependencies: none

## 2026-12-29: Small side lobes for devil's club in the plant lab (feat/devils-club-veins)
What changed: lobes can have small side lobes, 0.75 of the way to their tips: two on the front lobe, and one on every other, on the side away from the front. Larger veins lead to their tips. Four new sliders in "Hands and fans": on how many lobes, where, how large, and how thick their veins are. The front lobe always comes first, then the next one on each side, and so on. At first they came by chance, which Ales corrected on the same day. Devil's club has them on three lobes, other plants on none.
Why: Ales saw this on real devil's club.
How: the outline of a lobe gets a point for each small one, with a notch towards the large tip, and the mesh has corners exactly there. The larger veins are drawn before all others, so those keep away from them. Only lobes that can have small ones get the larger veins. With a number like 3.5, a lobe that goes without still has them, because leaves share their nets.
Measured: not measured. Only the lab changed, not the game.
Tests: in the lab's own check: five lobes with small ones have exactly 11 tips, at the place that the slider says, for three places. They are on the front lobe and those next to it, on the right side, for five settings with eight leaves each. Two more settings in the check that veins don't cross or leave their lobe.
Known issues: none.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-29: Devil's club, from the plant lab into the game (feat/devils-club)
What changed: devil's club grows at springs and streams, from Ales's recipe. Thick stems full of spines carry flat leaves on long stalks. Leaves have the branching veins and the small side lobes of the lab, as dark lines and as bulges in the light. In the best places there are more than 300 plants within 25 m.
Why: Ales sent the recipe. Its veins are its hallmark, so the baker had to learn them first.
How: the new `veins.rs` in the baker grows the outline and the veins with the same rules and the same chance as the lab, so both have the same veins to the last piece. `devils_club.rs` paints two different halves of a leaf, 0.3 mm to a pixel, and a leaf takes any two of them, one as in a mirror. That gives twice the detail for the same memory, and four different leaves. Halves meet in the middle of the front lobe. Close leaves are fans of triangles with three bends, and far ones are one bent card each. Spines are strips that stand out from a stem on six sides. It is the last plant in `PLANTS`, so all others stay where they were.
Measured: reference PC, 1920 x 1080, with and without devil's club. Foliage (budget 4.0 ms) in its densest stand (11752, 4546): 3.32 and 3.18 with "Better", and **over budget with "Best": 4.25 and 4.06,** so also without it. Among the plants (11753, 4538): 2.30 and 2.14, and 3.02 and 2.82 with "Best". Shadows there 1.80 at most (2.5), culling 0.41 (0.5), render prep 0.80 to 0.84 (1.0). Terrain with "Best" is 1.03 of 1.0 among the plants, and 1.02 without them. The densest place of all (14341, 3826), with oval-leaf huckleberries, takes 3.99 with "Better" and 3.96 without devil's club, but **5.35 with "Best"** (5.31 without). No Deck estimate was made.
Tests: new: the veins of six lobes are those of the lab; veins never cross; small lobes are on the sides that Ales described; the size and number of leaves are those of the lab; near and far plants have as much leaf; models cut nothing off; any two halves fit. The test for lady fern now also checks that devil's club grows on wet ground: 534 for each wet hectare and 3 for each dry one. The number of models in the floor is 76. The lab's own checks for lobes set their numbers themselves now, the same as before, because devil's club starts with Ales's recipe. The floor's hash changed on purpose.
Known issues: how common it is, is Claude's guess. Undersides have no colour and no spines of their own. No berries, and no bare winter form, although it loses its leaves. Far away, veins stay a little darker than in the lab, which fades thin ones out. You can walk through it without being hurt.
Concepts: mirrored texture coordinates
Unsafe / new dependencies: none

## 2026-12-29: Vine maple and all low plants from the plant lab (feat/usual-plants)
What changed: vine maple in the game grows from Ales's recipe: arching stems, level twigs, and leaves with 11 pointed lobes. The 14 low plants, from twinflower to beargrass, grow from the "Usual" recipes of the lab instead of the older models. **Those 14 are Claude's first recipes, and nobody has checked them.** The lab shows vine maple whole now: Ales's recipe was too large for it, so it had left out a part without him knowing more than "too large to show everything".
Why: Ales sent the recipe for vine maple and asked for all remaining ground plants as "Usual", to be corrected by a botanist later.
How: `shrubs.rs` in the baker can also grow rings of leaves and stems that creep. The new `leaves.rs` paints small leaves of any shape. In `ground_plants.rs`, one card is a whole leaf with all its leaflets, or a ring of leaves around a stem, at its real size. All of them use the models and pictures that the older ones had, so the floor still has 76 of 84 models. One thing differs from the lab: stems of creeping plants stand closer in the middle of a patch (`grow_thinning`), because the lab spreads them evenly, and then patches of vanilla leaf and inside-out flower hardly thinned out towards their edge. `vine_maple.rs` puts one card along each twig. The game's tables have its new heights (2.6 and 3.8 m, before 4.5 and 7) and trunks. The lab gives lobed leaves a simpler form on plants that would not fit.
Measured: reference PC, 1920 x 1080, the older models and then the new ones. Foliage (budget 4.0 ms) with "Better": 3.31 and 3.30 in the devil's club stand (11752, 4546), 2.26 and 2.24 among low plants (11655, 13242), 2.87 and 2.97 among vine maples (12350, 2582). With "Best": **4.23 and 4.21 in the stand, over budget as before,** 2.91 and 2.89, 3.76 and 3.86. With the new ones, on average: shadows 1.78 at most (2.5), culling 0.43 (0.5), terrain 0.95 (1.0), render prep 0.81 (1.0). GPU memory is the same, 884 MB. No Deck estimate was made. The densest place with oval-leaf huckleberries was not measured again.
Tests: new: each low plant is as high and wide as in the lab, give or take a third; near and far models have as much leaf; patches thin out towards an uneven edge, the same rule and numbers as before, now checked on the finished plants; vine maple has the height of the lab's, enough leaf and few enough triangles. The test that files come from this code builds vine maple with its new code. The hash of the small trees and two average colours changed on purpose. The other seven tree files are the same to the last byte. The lab's own check includes the 15 new files.
Known issues: a card of vine maple has a little more than half of the leaf area of the lab, because leaves on a twig cover each other. Leaflets of inside-out flower overlap into a "C", as in the lab. Trailing blackberry and violet are hard to see. No flowers or fruit. Vine maple stands alone and makes no thickets.
Concepts: none new (overdraw explained again)
Unsafe / new dependencies: none

## 2026-12-30: Darker, slightly bluer low plants (feat/usual-plants)
What changed: the leaves of the 14 low plants, from twinflower to beargrass, are about 30% darker and a little bluer. Ferns, shrubs, vine maple and moss stay as they were.
Why: Ales walked through and asked for it. Apart from that, he finds the low plants sufficient for now.
How: red x 0.68, green x 0.70 and blue x 0.82, on the colour numbers in the recipes and in the lab, for young and old leaves, undersides and veins. So the lab shows what the game has. The two average colours that the game uses for the ground far away (`COLORS` for oxalis, and `LOW_COLOR`) follow the new models.
Measured: reference PC, 1920 x 1080, before and after, the first minute of the shadow benchmark with the forest floor: foliage 3.42 and 3.42 ms with fast shadows, 3.92 and 3.93 with real sun (4.0), shadows 1.65 and 1.66 (2.5), terrain 0.74 and 0.74 (1.0), culling 0.40 and 0.40 (0.5), render prep 0.82 and 0.82 (1.0). GPU memory is the same, 613 MB. No Deck estimate was made. In pictures, bunchberry in the shade is 25% darker on screen, together with the other plants there.
Tests: the test that compares far colours with the models found the difference, as it should, and passes with the new ones. No test was changed.
Known issues: other forms in the lab with colours of their own, such as "Autumn" and "New leaves", keep them.
Concepts: albedo
Unsafe / new dependencies: none

## 2026-12-30: Oxalis in its old colours again (fix/oxalis-color)
What changed: Oregon oxalis has the colours from before it was made darker, in the recipe, the lab and the game. The other 13 low plants stay darker and bluer.
Why: Ales looked again: oxalis was good as it was, and the others are good now.
Measured: not measured again. Only colours changed, and the same change in the other direction made no difference to any stage earlier on the same day.
Tests: none new. The average colours of the distant ground follow the models again.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-30: A lab for soil and sticks (feat/ground-lab)
What changed: `tools/ground_lab/index.html` shows 2 x 2 m of ground with sliders for soil, sticks, other bits and how they pile up. It has five places: under old firs, dry ridge, wet hollow with muck, foot of a large trunk, and storm pile. Each has a recipe in `tools/ground_lab/recipes`. **The game is unchanged, and all numbers and colours are Claude's guesses.**
Why: Ales asked for ground debris next, and for a lab if one is possible.
How: pieces fall on a map of heights and come to rest by the same rule as in the game's ground pictures. Sticks from 15 mm on are 3D shapes, thinner ones are part of the surface, because the game has to divide them like that as well. Painted sticks first looked like walls, because a height map can't show a gap below something. Now they hang down into gaps, and steep walls are drawn as dark gaps. No needles and no moss.
Measured: only the lab, in the browser on the reference PC: 0.3 s for the coarse picture while a slider moves, 1.5 to 3 s for the fine one after it rests. No stage of the game is affected, and what this ground would cost there is unknown.
Tests: the lab's own check (`#check`): the same ground twice, as many metres of wood as the sliders say, no seam at the edges, no green, a bare ring and no sticks in the trunk, recipes the same as the files. Five mistakes made on purpose were all found; the trunk's only after its test was made stricter. The first test for seams compared the edge with one line inside and failed without a seam. It now compares it with all lines.
In `Cargo.toml`, the folder is left out of the workspace like the other labs: every folder in `tools` counts as a Rust package otherwise, and nothing builds. The Rust code is unchanged.
Known issues: wet or pale thin sticks have slightly jagged edges from close by. A log doesn't repeat, so "Copies around it" is off with a log or a trunk. Dead leaves of broadleaf trees are missing.
Concepts: tiling, displaced mesh
Unsafe / new dependencies: none

## 2026-12-30: Sticks fall and no longer go through each other (feat/stick-physics)
What changed: in the ground lab, the 3D sticks have physics. They fall, roll and wedge until they lie still. Painted twigs keep their old check. The game is unchanged.
Why: Ales asked how sticks can stop clipping, and chose this.
How: before, a stick looked at nine points below its middle line, and was then pushed down on purpose to look less stiff. Now it is a stiff body of rods, and a small position-based solver in the page pushes apart what overlaps. The physics is limited by an amount of work and not by time, so a recipe gives the same pile every time in the same browser. Colours, bark and wetness don't start it again. "Close" now stays above high piles.
Measured: only the lab, on the reference PC. Before, main stems only: 17, 2, 11, 5 and 61 pairs of overlapping sticks (old firs, dry ridge, wet hollow, trunk foot, storm pile), the worst by 6 cm. Now 0 pairs over 0.5 mm in all five, side twigs included, also with other seeds and with a log. The fine picture takes 3 to 4 s in headless Chrome with other checks running, and the coarse one of the storm pile about 1 s. No stage of the game is affected.
Tests: the lab's check looks at places 3 mm apart along every rod, without using the solver, and also makes sure that nothing hangs in the air and that a remembered pile is the same. Two mistakes made on purpose, rods too thin for the solver and sticks that never fall, were found. The check itself found that the storm pile lost wood when a jammed stick was removed. Such a stick now falls again.
Known issues: twigs don't bend or break, so the storm pile is airy, with tips up to about 1 m. With hundreds of 3D sticks some stay in the air, and the table says so.
Concepts: rigid body, position-based dynamics
Unsafe / new dependencies: none

## 2026-12-30: The lab's ground in the game, as a prototype (feat/lab-ground)
What changed: `--lab-ground`, or a checkbox under "Foliage and debris", replaces the bare ground and its dead wood with the five places of the ground lab, each for flat, medium and steep ground. **It is off by default, and the usual ground is unchanged.** Stones, boulders, logs, leaning branches and plants stay as they were. The lab has a new slider for the slope: sticks roll downhill, and litter gets thinner and collects uphill of things.
Why: Ales asked to walk through all of them before anything is tuned.
How: `tools/ground_lab/export.ps1` has headless Chrome save the 15 patches, and `baker ground` makes pictures of the soil and models of the 3D sticks. The game chooses a place for every metre from the ground maps, the slope, large trunks and the map of fallen wood. The shader shows each metre as a cell with crooked edges and its own part of a picture, turned downhill, so nothing repeats. Alternatives: repeating each picture and hiding the repeats would have been cheaper, but slopes need turned pictures anyway. Drawing the real heights would need many more triangles.
Fixed on the way: storm piles covered 27% of the sample at first, now 12%. Mounds of litter around sticks that are not in the picture looked like brown ovals; the export leaves them out.
Measured: reference PC, 1920 x 1080, quality benchmark, usual ground and then the lab's.
- Terrain (budget 1.0 ms) with "Better": 0.49 to 0.72, 0.73 to 0.97, 0.68 to 0.88, 0.71 to 0.80 (young firs, low forest, stream, young hemlock). With "Best" it is **over budget**: at worst 1.03 to 1.30. The usual ground is over there, too.
- Foliage (4.0 ms) with "Better": 3.43 to 3.52 at worst, 0.12 more at most. At the densest place (14341, 3826), read from the graph in the game with vsync on, two of four views are **over budget with both grounds**: 4.37 and 4.36, 4.68 and 4.73. That is more than the 3.91 of `STATUS.md`, which was measured in another way.
- Shadows at most 0.05 more. Culling and render prep the same within 0.02. 31 MB more video memory for the pictures.
- The Deck was not measured or estimated.
- Parity test: 13 of 126 fail with each ground, all of the known kinds: nine without shadows, the others about one hidden person or, with the usual ground, one right at its limit.
Tests: the same cells from two places, only dead wood is replaced, all 15 kinds occur in the world and none covers more than 40%, a file read back is the same, average colours, the shader's sizes, a pile and a heap from a small patch. The lab's own check passes for all five places, now with a slope as well.
Known issues: which place lies where, and from which slopes, is Claude's guess. Large stones, wet shine and real depth are missing. Both files have to be made on each PC, because they are not in the repository.
Concepts: mosaic of the ground, height blend
Unsafe / new dependencies: none. The baker now also uses our own crate `jobs`.

## 2026-12-30: The forest floor in layers, and plain brown ground (feat/lab-ground)
What changed: With `--lab-ground`, the forest floor is built in the order that Ales described: trees, then rocks and logs, large plants, sticks, the blanket of litter, and low plants on top. Each layer makes room for those before it. Piles of sticks no longer exist as models: 14 single sticks come to rest on litter, logs, rocks and each other, more and thicker ones near large trees. The blanket shows the lab's pictures and climbs into piles, and up at rocks and trunks. **The usual floor has the same things in the same places** (its hash is unchanged), but its ground is one solid brown, as Ales asked. The pictures of soil and twigs are gone, and so is `--litter`, which the layers replace.
Why: Ales saw piles repeat and go through logs, rocks and plants, and plants stand in trees.
How: Everything that would like to lie somewhere is worked out first, as a line with a width. A thing goes away if something stronger touches it, whether that stays or not. That needs only what is close, so everything is the same from everywhere. The alternative, asking what really stayed, would keep a few more things, but then one log could change the forest far away. For sticks, a map with cells of 12.5 cm says how high things reach. A stick is a stiff rod on that map, and then becomes part of it. Real physics for thousands of sticks would take much longer each time the player walks 8 m.
Fixed on the way: sticks moved when the camera did, because the litter they lie on ended 48 m away. It is worked out for a square of 160 m now, and 96 m of that are drawn. The blanket ended in a straight line at streams.
Measured: reference PC, 1920 x 1080, quality benchmark, worst average of four scenes, usual floor and then the new one.
- Terrain (budget 1.0 ms): 0.60 and 0.88 with "Better", 0.58 and 0.86 with "Potato". With "Best" 0.80 and 1.28, **over budget**. The first prototype had 0.97 and 1.30 with "Better" and "Best".
- Foliage (4.0 ms) with "Better": 3.39 and 3.24. With "Best" 4.44 and 4.28, **over budget with both**, as before.
- Shadows (2.5 ms) with "Better": 1.71 and 1.48. Culling and render prep are the same.
- At the densest place (14341, 3826), highest numbers in the game's graph over four views: foliage 4.73 and 4.44, **over budget with both**; shadows 2.89, over budget, and 2.35; culling 0.55 with both, over the 0.5.
- Planting takes 0.40 to 0.43 s in the background after every 8 m, with 28,000 to 36,000 things. Starting has 3.4 s less work in the background and 16 MB less video memory. The lab's pictures need 31 MB.
- The Deck was not measured or estimated.
- Parity test: 13 of 126 fail with the usual floor, 15 with the new one, all of the known kinds.
Tests: new ones for the same things from everywhere, far plants in the same places as close ones, no rock, log, plant or stick inside anything stronger, sticks between the ground and 60 cm above it, more sticks where trees shed more, how a stick lies, distances between outlines, reach of low branches as in the models, and a part of the blanket is the same as the whole. **Gone, together with the code they tested:** eleven for the pictures of soil and twigs, one for heaps, one for "only dead wood is replaced". The one for a pile is now about a stick, and the one for bare ground around trunks only about water, because litter now goes up to them. The test for the blanket now looks at the new one, and the one for bindings at the blanket's shader, because plain ground has no pictures.
Known issues: about 30% of the large plants have no room and are gone. All numbers are Claude's guesses. Beyond 35 m the ground is plain brown. Hanging lichen is missing: Ales decides first where it may be common.
Concepts: local rule, relief map
Unsafe / new dependencies: none

## 2026-12-30: Needles, red rotten wood and dark soil (feat/lab-ground)
What changed: With `--lab-ground`, the floor is mostly brown needles, with patches of red rotten wood, dark deep soil where it is especially bare, and branches that stand up out of it. Some sticks have dark bark in torn pieces with pale wood between them. Fewer are all pale, and those mostly reach up. The ground lab has sliders for needles, red wood and bare places, and darker, warmer colours for soil, bark and wood. The usual floor looks as before.
Why: Ales asked for it after walking through the floor in layers. Needles had been taken out on 2026-12-29 by mistake: Ales had taken white sticks painted on the soil for needles.
How: needles are thrown one by one on the lab's map of heights, like everything else there, so they lie over twigs and in gaps and cost the game nothing more: they are part of the same pictures. Patches are bumps cut off at the height that leaves the wanted share. Torn bark is one new picture (`PatchyBark`), which needs no more triangles. The alternative, bark as a second layer of triangles, would show an edge up close but costs foliage time. A stick that stands up has one end in the litter and must be above everything else, or it tries another direction.
Fixed on the way: standing sticks began at the soil and not at the litter, so the litter itself was in their way and only 3% of all sticks stood. A thick pale stick could get a far thinner model; the test for thickness found that.
Measured: reference PC, 1920 x 1080, quality benchmark with `--lab-ground`, worst average of the scenes, before and after.
- Terrain (budget 1.0 ms): "Better" 0.88 and 0.87, "Potato" 0.86 and 0.85, "Best" 1.28 and 1.27, **over budget** as before.
- Foliage (4.0 ms): "Better" 3.24 and 3.23, "Best" 4.28 and 4.29, **over budget** as before.
- Shadows (2.5 ms) 1.48 both, culling (0.5) 0.44 and 0.45, render prep (1.0) 0.83 and 0.84, all with "Better". In the game's graph, single frames reach 2.9 for shadows and 1.1 for render prep, over budget; such peaks were there before.
- The Deck was not measured or estimated.
- Parity test: 15 of 126 fail, as before, all of the known kinds. One run in between had 16: a block of light at the lab firs was right at its limit of 15.0.
Tests: new one that sticks reaching up are pale more often. The one for the baker's sticks also checks the new picture. The lab's own check passes for all five places; its test for muck now also leaves out needles and red wood, like all other debris.
Known issues: all amounts and colours are Claude's guesses. `floor.trees`, `ground_lab.mosaic` and `ground_lab.trees` have to be made again on each PC: `baker floor`, `export.ps1`, `baker ground`.
Concepts: brown rot
Unsafe / new dependencies: none

## 2026-12-30: Litter on slopes, soil where it is thin, and hanging lichen (feat/lab-ground)
What changed: With `--lab-ground`, litter and loose sticks collect above logs, rocks and trunks on a slope, and are thin or missing right below. Where litter is thin, dark crumbs of soil show: the old picture of the ground, without its pale twigs. Red rotten wood is a little less red. **In all of the game**, the bellies of trunks on slopes are widest at the ground and not at 1 m. Hanging lichen follows the age of a tree, height in the crown and altitude, and no longer how damp a place is; moss and leafy lichen follow dampness as before.
Why: Ales asked for all of it, and chose the new rule for lichen.
How: each obstacle knows which way the ground rises. Whether a point is above or below it is a dot product of two directions, from 1 to -1, so a log that lies straight down the slope holds up nothing. Each tuft of hanging lichen has the altitude that it needs, and the shader compares that with the tree's own, which it already has. The alternative, one more number per tree, would need memory for four million trees.
Fixed on the way: hanging lichen was drawn before, but dark, thin and hidden below 7 to 14 pixels, so nobody could see it. It is paler and denser, and has a limit of its own.
Measured: reference PC, 1920 x 1080, quality benchmark with `--lab-ground`, worst average of the scenes, before and after.
- Terrain (budget 1.0 ms): "Better" 0.87 and 0.90, "Potato" 0.85 and 0.88, "Best" 1.27 and 1.33, **over budget** as before.
- Foliage (4.0 ms): "Better" 3.23 and 3.26, "Best" 4.29 and 4.30, **over budget** as before.
- Shadows (2.5 ms) with "Better" 1.48 both.
- None of these scenes is inside of an old crown. There, 32 m up, the game's graph shows 2.6 to 3.2 for foliage.
- In the game's graph, single frames reach 2.5 for shadows and 1.5 for render prep, over budget. Such peaks were there before.
- The Deck was not measured or estimated.
- Parity test: 15 of 126 fail, as before, all of the known kinds.
Tests: new ones for litter above and below a log, for soil without pale twigs, and for where hanging lichen grows and how long it is. **One changed because the rule changed:** it said that even the luckiest hanging lichen needs damp air. It now checks the same for moss, and for lichen with altitude. The lab's check found that fallen lichen was green on the ground, so it is bleached now; the check stayed as it was.
Known issues: the two `_twigs.branches` files are not in this commit, because Ales decides about new versions of them. With the old files, hanging lichen still follows dampness. `ground_lab.mosaic` has to be made again on each PC (`export.ps1`, `baker ground`). All amounts are Claude's guesses.
Concepts: lee
Unsafe / new dependencies: none

## 2026-12-30: Ales's recipe on steep slopes, and lichen on sticks and trunks (feat/lab-ground)
What changed: With `--lab-ground`, the floor turns into Ales's recipe the steeper it gets: litter 15 cm thick, almost even and loose, more thick sticks, and no needles, red wood or dark spots. On other ground, dark spots stay only where it is bare. Some sticks, mostly those that stand up, have crusts of lichen and wisps of beard lichen. **In all of the game**, short strands hang in patches from the bark of old trunks.
Why: Ales sent the recipe for about 45 degrees, and asked for less red wood and needles on slopes, and for lichen on the higher litter and on tree faces.
How: the lab mixes every number and colour of a place with those of the recipe, by how steep it is, and the game has pictures for three slopes. The thickness of the real litter follows the same curve. The alternative, a sixth place only for slopes, would change at a line; this has no line. The old rule, that slopes lose litter, is gone.
Fixed on the way: the lab missed sticks that overlap at their thick ends, because it compared them only where their middles are closest. The first versions of the new lichen looked like flags or shingles, so it has a picture with ragged tops.
Measured: reference PC, 1920 x 1080, quality benchmark with `--lab-ground`, worst average of the scenes, before and after.
- Terrain (budget 1.0 ms): "Better" 0.90 both, "Potato" 0.88 both, "Best" 1.33 and 1.34, **over budget** as before.
- Foliage (4.0 ms): "Better" 3.26 and 3.27, "Best" 4.30 and 4.29, **over budget** as before.
- With "Better": shadows (2.5 ms) 1.48 both, culling (0.5) 0.46 and 0.44, render prep (1.0) 0.84 and 0.83. Single frames of render prep reach 1.3, as before.
- The benchmark has no steep slope. In the game's graph on one, terrain takes 0.5 and foliage up to 2.8. After it, only the picture of the wisps on sticks became denser.
- The Deck was not measured or estimated.
- Parity test: 13 of 126 fail, 15 before, all of the known kinds.
Tests: new ones for thick, even litter on slopes, and for strands on the faces of old trunks. The one for sticks now also says that lichen is mostly on those that stand. **Two changed because the rule or a number changed:** the lab's check said that slopes keep less litter, and now says that they are the recipe; and there are seven pictures of moss and lichen, not six.
Known issues: with `--lab-ground` all 84 places for models are taken, and more need another layout for pictures of far trees. The two `_twigs.branches` files are still not in the commit. After pulling, `baker floor`, `export.ps1` and `baker ground` have to run again. Except for the recipe, all amounts are Claude's guesses.
Concepts: interpolation
Unsafe / new dependencies: none

## 2026-12-30: Twisted sticks, moss on damp ones, and rare red ground (feat/lab-ground)
What changed: Sticks on the ground wind, twist and have knots and ragged ends, and their bark has normal maps. Some sticks on damp ground carry fluffy moss. Dry patches of needles are much paler. Red ground is rare now, a little less red, and lies on level ground against trunks, along rotten logs and between ferns and other plants on stalks.
Why: Ales asked for it after another walk through the prototype.
How: red ground was part of every picture, so it lay everywhere. Now it has its own picture and a mask that the game works out from what stands there. The alternative, less red in all pictures, would make it rare but not put it in the right places. The mask is the second number of each point in the map of the blanket. Close up, sticks have more triangles; from further away they are the same simple pipes as before.
Fixed on the way: places in a picture can't be negative in our files, which drew stripes around the first sticks. The lab's new place had rows of sticks that pressed into each other, and has thinner ones now.
Measured: reference PC, 1920 x 1080, quality benchmark with `--lab-ground`, worst average of the scenes, before and after.
- Terrain (budget 1.0 ms): "Better" 0.90 both, "Potato" 0.88 both, "Best" 1.34 and 1.36, **over budget** as before.
- Foliage (4.0 ms): "Better" 3.27 and 3.35, "Best" 4.29 and 4.35, **over budget** as before.
- With "Better": shadows (2.5 ms) 1.48 and 1.55, culling (0.5) 0.44 and 0.46, render prep (1.0) 0.83 and 0.86.
- Not in the benchmark: at 7243, 6948, between many sticks, the game's graph shows shadows at 2.27 on average and 2.76 in the slowest frame. Before it was 2.06 and 2.50. Single frames there are **over budget**.
- Memory of the GPU: 925 MB with "Better".
- The Deck was not measured or estimated.
- Parity test: 14 of 126 fail, 13 before. The new one is of a known kind: one hidden figure of an imaginary person changes on a slope, now with the weak PC too.
Tests: new ones for normal maps, for uneven sticks that still lie on the ground, for moss on top of sticks and only in damp places, and for red ground that is rare, on level ground and next to things. **One changed because the pictures did:** the list of solid and cut-out pictures has a new order and the new pictures.
Known issues: all amounts are Claude's guesses. The two `_twigs.branches` files are still not in the commit. After pulling, `baker floor`, `export.ps1` and `baker ground` have to run again.
Concepts: mask (and normal map, used on wood for the first time)
Unsafe / new dependencies: none

## 2026-12-30: Red ground below trunks, and calmer dry patches (feat/lab-ground)
What changed: Dry patches of needles are about half as pale as before. Trunks have more red ground around them, on slopes too, and most of it on their lower side.
Why: Ales found the patches too pale, and wants extra red around trunks, especially downhill.
How: each trunk now knows which way its ground rises. Red ground there no longer fades out with steepness, and reaches further on the lower side. It also hides most of the bare soil that thin litter shows below a trunk, or that would have covered the red. Everything else keeps the rule that red is only on level ground.
Measured: reference PC, 1920 x 1080, quality benchmark with `--lab-ground`, worst average of the scenes, before and after.
- Terrain (budget 1.0 ms): "Better" 0.90 and 0.91, "Potato" 0.88 both, "Best" 1.36 both, **over budget** as before.
- Foliage (4.0 ms): "Better" 3.35 both, "Best" 4.35 and 4.41, **over budget** as before.
- With "Better": shadows (2.5 ms) 1.55 and 1.56, culling (0.5) 0.46 both, render prep (1.0) 0.86 and 0.85.
- The Deck was not measured or estimated.
- Parity test: 14 of 126 fail, as before, and of the same kinds.
Tests: a new one says that on slopes debris stays at trunks, with most of it below. **One changed because the rule did:** the check that no red lies on steep ground now leaves out the ground within 4 m of a trunk.
Known issues: red covers 6.5% of the ground in a sample of 50 places, up from 1.4%. The two `_twigs.branches` files are still not in the commit. After pulling, `export.ps1` and `baker ground` have to run again.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-31: Real plots to check the plants against (feat/lab-ground)
What changed: 79 plots of the Forest Service that lie on our map are in the project now, with every plant and how much of the ground it covers. A script takes them out of the full data set, which Ales downloaded. GROUND_PLOTS.md compares them with the game. The game itself is unchanged.
Why: Where low plants grow came from descriptions such as "moist", turned into numbers by judgement. Ales asked for real examples with coordinates.
Found: The game's wetness puts plants of moist ground where they really grow. Oxalis is in 1 of 79 plots, but the game makes it 10 to 14% of the low plants up to 1000 m. Inside-out flower grows mostly high up, not low down. Sunlight matters as much as wetness, and the choice of low plants ignores it. The plots are much greener than the game: about 58% against 27%, though counted more generously.
Measured: No engine stage affected.
Tests: a new one checks that the wettest third of the plots has more plants of moist ground than the driest third. It has 3.85 of six, against 1.81.
Known issues: the coordinates may be off by some way, so slope and wetness are less certain than height. The plots say nothing about needles, dead wood or moss.
Concepts: rank correlation
Unsafe / new dependencies: none

## 2026-12-31: Plants follow the real plots (feat/lab-ground)
What changed: Oxalis is nearly gone, inside-out flower grows high up, and twinflower gets rarer with height. Many low plants now prefer shady or sunny slopes, and so do oval-leaf huckleberry and devil's club. The ground is about twice as green: 55% of it is below plants, 27% before.
Why: Ales decided to follow the 79 real plots on our map, and to raise the cover to their 58%.
How: each plant has one more number, how much it likes sun. Shrubs have the cover of the plots, species by species. Even the barest parts of the forest have some shrubs, as real ones do.
Measured: reference PC, 1920 x 1080, quality benchmark with `--lab-ground`, worst average of the scenes, before and after.
- Foliage (budget 4.0 ms): "Better" 3.35 and 3.62, "Potato" 2.43 and 2.54, "Best" 4.41 and 4.73, **over budget** as before.
- With "Better": shadows (2.5 ms) 1.56 and 1.75, terrain (1.0) 0.91 both, culling (0.5) 0.46 and 0.45, render prep (1.0) 0.85 and 0.83.
- **MISS:** not in the benchmark, at the densest places, foliage is over budget with "Better": 4.57 at 14341, 3826, 4.08 at 14300, 3900, and 4.27 at 11500, 9000. It was 4.46, 3.96 and 4.02 before. Culling is over there, too, as before: 0.54. Single frames of shadows reach 2.6.
- The Deck was not measured or estimated.
- Parity test: 12 of 126 fail, 14 before, all of known kinds. It ran before the last change, which made two huckleberries rarer.
Tests: new ones compare the game with the plots, count the cover on the layered floor, and check sun and shade. **Four changed because the decision did:** the cover of all plants (24 to 30% became 54 to 62%), the cover of large ones (17 to 25% became 45 to 56%), how common oval-leaf huckleberry is, and where oxalis grows.
Known issues: the floor in layers has only 50%, because some plants find no room. Ferns cover ten times as much as in the plots, and devil's club less.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-31: All plants as the plots have them (feat/lab-ground)
What changed: Every plant now covers about as much ground as on the 79 real plots, and at the same heights. Sword ferns are rare: they cover a tenth of what they did. Devil's club stands on shady, moist slopes from about 1000 m on. Goldthread goes higher, beargrass begins lower, trillium is more common, and Solomon's seal and deer fern are rarer. 54% of the ground is below plants.
Why: Ales: "All should be as the Plots will it!"
How: the comparison with the plots counts plants of one kind that overlap once, as the plots do. The numbers of each plant were then changed until both agreed.
Measured: reference PC, 1920 x 1080, with `--lab-ground`, before and after this change.
- Foliage (budget 4.0 ms), quality benchmark, worst average: "Better" 3.62 both, "Potato" 2.54 and 2.51, "Best" 4.73 and 4.71, **over budget** as before.
- With "Better": shadows (2.5 ms) 1.75 and 1.73, terrain (1.0) 0.91 and 0.90, culling (0.5) 0.45 and 0.44.
- **MISS:** foliage at the densest places, not in the benchmark: 4.41 at 14341, 3826 (4.57 before), 4.08 at 14300, 3900 (4.08), and 4.21 at 11500, 9000 (4.27). Culling 0.53 there, as before.
- **MISS, not from this change:** render prep (1.0) is 1.03 to 1.04 in the benchmark with "Better" since this afternoon. The version before this change has 1.04 now as well, and had 0.83 earlier the same day. Outside of the benchmark it is 0.82. The cause is unknown.
- The Deck was not measured or estimated.
- Parity test: 10 of 126 fail, 12 before, all of known kinds.
Tests: **five changed because the decision did:** trillium may be 90 of 1000 low plants (25 before), devil's club may stand up to 1660 m (1460 before), large plants cover 40 to 50% (45 to 56% before), all plants 52 to 62% (54 to 62% before), and inside-out flower counts as a plant of high ground.
Known issues: devil's club has half of what the plots have. Bare patches of several metres remain between the plants.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-31: Plan and data for the next forest floor (feat/lab-ground)
What changed: Documents and two baked files, no code. Both `_twigs.branches` files are new, with hanging lichen by age and altitude, and on the faces of trunks (Ales, 2026-12-31). `docs/FLOOR_PLAN.md` holds the approved plan for the forest floor, Ales's decisions, and numbers from papers, snow stations and four NEON data sets. `docs/floor_data` has the results as small tables. Decided: a year of 180 days, snow that lies, fewer and more broken logs, and thin, patchy moss on still ground.
Why: Ales wants the information together before a new session turns it into models.
Measured: nothing new. The measurements of the entries before this one were made with these twig files on Ales's PC, where they have been since 2026-12-30.
Tests: 580 pass. Both twig files were baked again and came out the same, byte for byte.
Concepts: none new
Unsafe / new dependencies: none

## 2026-12-31: Broken logs (feat/broken-logs)
What changed: On the floor in layers (`--lab-ground`) there are fewer fallen trees, and most are broken. Each tree falls as one line and is cut by its stage of decay: fresh ones are mostly whole, rotten ones short. On level ground the pieces stay in that line, with gaps and small turns. On slopes, pieces that lie across have rolled up to 6.5 m downhill until something stopped them. Moss, huckleberries, litter, sticks and red debris follow the pieces. There are eight new models: four stages, two lengths. The usual floor looks as before, and its hash is unchanged.
Why: Ales decided on fewer and more broken logs. How long pieces are at each stage follows the NEON survey in `docs/FLOOR_PLAN.md`. How they lie to each other is a guess after what Ales described.
Also: `MAX_MODELS` went from 84 to 96, as agreed. Models that never use a picture for far away no longer take memory for one, and the shader that fills the lists no longer goes through all of them for each list.
Important: bake first, with `cargo run --release -p baker floor assets/experiments`. The game refuses a `floor.trees` with another number of shapes.
Result, from a sample of 50 places: 171 m³ of logs per hectare (294 before, about 185 was the aim), and 96 to 249 in 8 of 10 places. 39 logs per hectare are over 50 cm thick, more than the 28 and 37 of the survey. Lengths by stage are in `docs/GROUND.md`.
Measured: reference PC, 1920 x 1080, `--lab-ground`, before and after within the same hour, in ms. Nine views with Better, four with Best and Potato, among them the densest one we know (14341, 3826, looking west).
- **MISS, as before:** foliage (budget 4.0) at the densest view with Better: 4.05 before, 4.08 after. Elsewhere 3.60 at most. With Best 5.68 before and 5.69 after, with Potato 3.41 and 3.43.
- **MISS, as before:** culling (0.5) at the densest view: 0.520 and 0.546 with Better, 0.504 and 0.528 with Potato, 0.571 and 0.594 with Best. Elsewhere 0.49 at most. So more models cost about 0.02 ms there.
- Terrain (1.0) with Better 0.92 at most. With Best 1.38 beside the stream, a MISS that was the same before.
- Shadows (2.5) 2.09 and 2.11. Render prep on the CPU (1.0) 0.83 at most with Better, both times. Whole GPU frame at the densest view 8.01 and 8.09.
- GPU memory 789 MB, 926 before.
- The Deck was not measured or estimated.
- Parity test: 10 of 126 fail, as before, all of known kinds.
Tests: 584 pass. New: volume and lengths against the survey, the same pieces from everywhere, pieces roll only across slopes and only downhill, and models without pictures leave no gap between the others. The number of shapes in one of the baker's tests went from 76 to 84.
Known issues: about a third of the wood is lost, mostly where logs cross. Slabs of bark and stubs of branches in the gaps are missing. Breaks look for bends of the ground, but not for rocks or other logs. Stages don't depend on the history of a place yet.
Concepts: capsule, deadlock (one of the new tests had one, and the game never did)
Unsafe / new dependencies: none

## 2026-12-31: Conditions of the forest floor (feat/floor-conditions)
What changed: On the floor in layers (`--lab-ground`), three things about each place are now worked out once, and everything there reads the same ones. **Dampness** counts wetness, sun and shade, soil depth, small hollows and open ground. It decides about moss on stones, boulders and sticks, small ferns on trunks and rocks, and where the lab's wet hollow and dry ridge lie. **History** decides how many logs there are and how rotten they are: many old ones in young forest, few in mature forest, all stages in old forest, and rotten ones where a weaker fire burned. **Trees nearby** are known by species, for the litter that comes next. The menu shows all three below the camera, and as three new colour maps under "World", "Maps of the ground". The usual floor and the forest are as before, with the same hashes.
Why: step 2 of `docs/FLOOR_PLAN.md`. Before, each rule asked the ground maps in its own way, and logs lay as in old forest everywhere.
How: volumes by age follow Spies and others. How much sun and soil count was fitted to our 79 plots. Hollows, open ground, and which logs are left from before a fire are guesses. `docs/GROUND.md` has the tables.
Not changed on purpose: plants still follow the map's wetness and sun, because they were fitted to the plots that way. Moss and lichen on trees keep Ales's rules. No rule reads the species of trees yet.
Result: 170 m³ of logs per hectare (171 before), 95 to 249 in 8 of 10 places, 40 logs per hectare over 50 cm thick (39 before). By age: young 154, mature 101, old 196. That is 78% and 51% of old forest, and 84% and 47% in the survey. To keep the lengths of the survey, fewer mostly fresh trees stay whole and more break short (`WHOLE` and `SHORT`).
Measured: reference PC, 1920 x 1080, `--lab-ground`, one run before and one after within two minutes, nine views, in ms.
- **MISS, as before:** foliage (budget 4.0) at the densest view with Better: 4.04 before, 4.07 after. Elsewhere 3.56 at most. With Best 5.66 and 5.70, and 4.57 and 4.58 at the second densest place. Potato 3.42 and 3.44 at the densest view.
- **MISS, as before:** culling (0.5) at the densest view: 0.523 and 0.526 with Better, 0.506 and 0.509 with Potato, 0.567 and 0.569 with Best.
- **MISS, as before:** terrain (1.0) with Best 1.05 and 1.06 at 11500, 9000, and 1.05 both times among young firs. With Better 0.89 at most.
- Shadows (2.5) 2.36 and 2.35 at most on average. Single frames among old firs take 2.9, both times. Render prep on the CPU (1.0) 0.84 at most, both times.
- Planting the floor, on background threads: 517 to 652 ms before and 516 to 645 after at six places, no difference beyond noise.
- The Deck was not measured or estimated.
- Parity test: 10 of 126 fail, the same ones as before, all of known kinds.
Tests: 591 pass. New: conditions are the same from everywhere, half of the ground is less damp than the typical place, the mix of trees follows height, trunks know their species and patches their history, everything on the floor follows the same dampness (all dry, then all soaked), log volumes by age, and every colour map has colours. **One test changed:** the one that compares the colours of a dry and a soaked patch leaves out the three new maps, which need more than a patch. The new test covers all 13.
Known issues: colour maps have one colour for each 16 m, so hollows are missing there. In the first half minute after the start they wait for the forest.
Concepts: shared conditions, bilinear interpolation
Unsafe / new dependencies: none

## 2026-12-31: Plants on wet and dry ground as in the real plots (feat/floor-conditions)
What changed: Seven plants have a new rule for how wet they like it: sword fern, Oregon grape, devil's club, twinflower, prince's pine, inside-out flower and foamflower. All of them were too choosy. Plants of wet ground now also grow on middling ground, and plants of dry ground reach further onto moist ground. Amounts were adjusted so that every plant still covers about as much as in the plots; devil's club now covers 2.6% there instead of 1.4, and the plots have 2.7. This changes both floors, the usual one and the one in layers. Trees and the forest's hash are as before.
Why: Ales wants every plant to follow the data. Cover, height and sun did already. Wetness was still a judgement from words in a book.
How: each rule was refitted to the 79 plots and tried on plots held back from the fit. Refitting wetness helped there (about 5% less error), refitting height as well made it worse. `docs/GROUND_PLOTS.md` has the numbers, which plants the plots can't decide, and what it would take to use the rules for a new area.
Not changed on purpose: salal, rhododendron and the rest, where no other rule fits clearly better.
Result: all plants cover 54.7% of the ground, and 49.0% on the floor in layers.
Measured: reference PC, 1920 x 1080, `--lab-ground`, one run before and one after within minutes, four views, in ms.
- **MISS, as before and slightly worse:** foliage (budget 4.0) at the densest view with Better: 4.05 before, 4.11 after. With Best 5.68 and 5.74, with Potato 3.42 and 3.47. At the other three views no difference beyond 0.03.
- **MISS, as before:** culling (0.5) at the densest view with Better: 0.524 and 0.526.
- **MISS, as before:** terrain (1.0) with Best beside a stream: 1.09 both times. With Better 0.75 at most.
- Shadows (2.5) 2.09 and 2.14 at the densest view. Render prep on the CPU (1.0) 0.84 at most with Better. GPU memory 793 MB at most.
- Planting the floor at four places: 564 to 603 ms before and 565 to 603 after in layers, 44 to 52 ms both times for the usual floor.
- The Deck was not measured or estimated.
- **Parity test: 14 of 126 fail, 10 before.** The four new ones are one person 10 m away beside a stream, hidden with Best and not quite with the others: see `docs/PARITY.md`.
Tests: 592 pass. New: `plants_are_no_choosier_about_wetness_than_in_real_plots` compares the driest, middle and wettest third of the plots with the game. **One test changed because the decision did:** `some_plants_grow_on_wet_ground` asked for 10 times as many devil's clubs on wet ground as elsewhere, and now asks for 2 times (480 and 225 per hectare). Lady fern still needs 10. The usual floor has a new hash.
Known issues: the rules were fitted to the same 79 plots they are compared with. For single places they are only about 6% better than the average of each plant everywhere.
Concepts: held-back plots (cross-validation), overfitting
Unsafe / new dependencies: none

## 2026-12-31: Litter from fall and rot (feat/litter-fall-and-rot)
What changed: On the floor in layers (`--lab-ground`), the litter now follows what falls and how fast it rots. Each tree drops needles, leaves, bark, cones and twigs by its species and size, and each of them rots at its own speed, faster where it is damp. What is left decides how thick the blanket is, how many sticks lie there and what one sees: brown leaves under red alder and vine maple, needles under conifers, flakes of bark within 3 m of thick Douglas-firs, and cones here and there. The ground lab has a new place, "Under alder and vine maple". Loose leaves, bark and cones are pictures with gaps that the game strews over any ground, as many as belong there. No new models. Trees, plants and the usual floor are as before, with the same hashes.
Why: step 3 of `docs/FLOOR_PLAN.md`. Before, the same needles lay under every tree.
How: the steady amount is what falls in a year, divided by the part that rots in a year. Measured: needles and twigs that fall, and how fast needles, bark, cones and twigs rot. **Guesses:** how much falls of leaves, bark and cones, how fast leaves rot on land, which species drops how much, how much ground a gram hides, that dampness decides where in its range a speed lies, and how thick litter is in centimetres. All are listed in `docs/GROUND.md`.
Not in it on purpose: moss, seasons and snow, which are later steps. What falls is given per year, and a season can change it later.
Result: seen from above in 29 old forests, the same places before and after: litter 75.4 and 75.9% (aim 55), wood and bark from 5 mm 17.1 and 19.5% (aim 16), moss 2.6 and 2.5% (aim 14), bare soil and rock 4.9 and 2.1% (aim 1 to 2). Litter stays above its aim until moss takes its share.
Important: the file `ground_lab.mosaic` has a new number of pictures, 21 instead of 17. On another PC, run `tools/ground_lab/export.ps1` and `baker ground` again. Older versions of the game can't read the new file.
Measured: reference PC, 1920 x 1080, `--lab-ground`, two runs before and two after, taking turns, nine views, in ms. Higher of the two runs. After that, only the colour, shape and number of flakes in the picture of bark changed.
- Terrain (budget 1.0) with Better: up to 0.08 more, 0.92 at most, beside a stream. **MISS, as before and worse:** with Best 1.41 beside a stream (1.38 before), 1.30 under silver firs (1.21), 1.27 at old firs (1.18), 1.20 and 1.16 under alder (1.11 and 1.09), 1.06 at 11500, 9000 (1.07).
- **MISS, as before:** foliage (4.0) at the densest view, 14341, 3826: 4.11 before and after with Better, 5.73 both times with Best, and 4.75 both times at 14300, 3900 with Best.
- **MISS, as before:** culling (0.5) at the densest view: 0.526 and 0.527 with Better, 0.569 and 0.570 with Best, and 0.510 and 0.514 at 14300, 3900 with Best.
- Shadows (2.5) 2.22 at most, and 2.20 after. Render prep on the CPU (1.0) 0.85 at most, both times.
- GPU memory 793 MB before, 802 after.
- Planting the floor, on background threads, at ten places: 576 to 581 ms on average before and 580 to 584 after, with 521 to 631 and 523 to 653 for single places.
- The Deck was not measured or estimated.
- **Parity test: 15 of 126 fail, 14 before.** The new one is one person beside a big trunk with the weak PC, right at the line: see `docs/PARITY.md`.
Tests: 599 pass. New: more falls or less rots, more lies there; the forest sheds about as much as the baskets caught; leaves lie below broadleaf trees only; as much is strewn as should show; and what lies on top, counted at 34 places. The baker refuses pictures that show other shares than the game expects.
Known issues: moss is missing, so litter covers more than in the survey and varies less from place to place. Flakes of bark are flat pictures, without real slabs. Red debris still follows its own rule.
Concepts: steady state, point count
Unsafe / new dependencies: none

## 2026-12-31: Moss on rocks, logs and the ground (feat/floor-moss)
What changed: On the floor in layers (`--lab-ground`), moss grows where it is damp and has had time, and is lost where litter buries it or the ground slides. Rocks and logs each have their own amount, in patches from the top down: rotten logs are green, fresh ones bare, and rocks on dry ground have next to none. The ground has thin, patchy moss for the first time, mostly on level, damp ground below old conifers, and hardly any below alder or on steep slopes. The usual floor, trees and plants are as before, with the same hashes. No new models.
Why: step 4 of `docs/FLOOR_PLAN.md`. Before, moss on logs came with the model, so every old log was equally green, and the ground had none.
How: on the ground, how well moss grows (dampness, years since a fire, chance) divided by what is lost (needles, leaves, sliding). Where that is above 1, it covers 1 - 1 / that. One number makes it more or less: `MUCH` in `floor/moss.rs`. **Nearly all numbers are guesses.** Measured are the 14% of the ground, how much water rotten wood holds, and how mossy logs are. How fast it grows was set so that the count fits. `docs/GROUND.md` has all of them.
Result: seen from above in 29 old forests, the same places before and after: litter 75.9 and 65.4%, wood and bark 19.5 and 18.9% (aim 16), moss 2.5 and 13.9% (aim 14), bare soil and rock 2.1 and 1.8% (aim 1 to 2). The aim for litter is 55, but the aims only add up to 86: shared out, it would be 64. Moss is 3 to 29% in 8 of 10 places (survey: 3 to 25), 20.6% in the dampest third and 6.9% in the driest. With only the years changed: 6.8% after 30 years, 13.0 after 100, 14.9 after 500.
Important: the file `ground_lab.mosaic` has 22 pictures instead of 21. On another PC, run `baker ground` again; the exports from the lab are the same. Older versions of the game can't read the new file.
Measured: reference PC, 1920 x 1080, `--lab-ground`, two runs before and two after, taking turns, eight views (four of them at the densest place), in ms. Higher of the two runs.
- **NEW MISS:** terrain (budget 1.0) with Better beside a stream 1.024 (0.952 before) and among hemlock logs 1.020 (0.942). Moss costs 0.03 to 0.09 where the camera looks at the ground. Four ways to make it cheaper were tried, and one is in: the moss of the ground has no relief of its own, which saves 0.01 to 0.03 and shows no difference. The rest is the look at one more picture.
- **MISS, as before and worse:** terrain with Best 1.493 beside a stream (1.395), 1.417 among hemlock logs (1.317), 1.285 under silver firs (1.167), 1.243 on mossy ground (1.179). New with Best: 1.101 in one view of the densest place (0.973).
- **MISS, as before:** foliage (4.0) in the densest view, 14341, 3826 looking west: 4.130 before and 4.146 after with Better, 5.783 and 5.792 with Best, and 4.855 and 4.861 looking north with Best. On rocks and logs, moss costs up to 0.04.
- **MISS, as before:** culling (0.5) in the same views: 0.545 and 0.543 with Better, 0.586 and 0.590 with Best, and 0.512 and 0.513 looking north with Best.
- Shadows (2.5) 2.13 at most, before and after. Render prep on the CPU (1.0) 0.87 before and 0.86 after.
- GPU memory 802 MB before, 804 after.
- Planting the floor, on background threads, at five places: 576 and 582 ms on average before, 588 and 584 after.
- The Deck was not measured or estimated.
- Parity test: 14 of 126 fail, 15 before: see `docs/PARITY.md`.
Tests: 609 pass. New: moss on the ground wants dampness, age and stillness, and fewer needles and leaves; moss on logs comes with rot, and on rocks with dampness; it is the same from everywhere; all of it follows the shared dampness; only rocks and logs carry an amount; young forest has less; and the picture shows exactly as much as one asks for. **One test changed because the rule did:** the count of what lies on top asked for less than 5% moss and 62 to 78% litter, with a note that moss would take its share. It now asks for 11 to 17% moss and 58 to 70% litter, and for more moss in damp places than in dry ones.
Known issues: the picture of moss on rocks and logs still has large strands up close. Where one 16 m patch has another fire history than the next, the amount changes at once. Moss doesn't catch litter yet, and no ferns root in it.
Concepts: percentile rank, override constants
Unsafe / new dependencies: none

## 2026-12-31: Dirt climbs trunks in grains (feat/floor-colours-and-trunk-moss)
What changed:
- **Dirt on trunks reaches about twice as high,** and no longer as an even fade: single grains stick to the bark or don't, in cracks first, more in some places than in others. How many do falls with the inverse square of the height, so most is right at the bottom and a few grains get up to 2 m.
- **Higher on the side that faces up a slope,** lower on the side that faces down: twice and half as high at 45 degrees.
- Trees farther away than 35 m, and all trees on the usual floor, have the same kind of falloff up to 1.8 m (0.9 before), without grains and without the difference between uphill and downhill.
Why: Ales asked for it after seeing the trunks of the entry before.
How: `soiled` and `dirt_share` in `trees.wgsl`. Every place on the bark has a random number, and is dirty if that is below the share for its height. A tree already knows its slope and which way is down. **Guesses, by eye:** heights, size of grains, and how much the slope matters.
Measured: reference PC, 1920 x 1080, `--lab-ground`, old and new one after the other, one run each, eight views, in ms.
- Foliage (4.0) costs 0.00 to 0.18 more with Better and up to 0.24 with Best. Most at the densest place looking south: 3.08 to 3.26 with Better.
- **MISS, as before:** foliage in the densest view looking west, 4.47 with Better (4.43) and 6.10 with Best (6.08), and looking north with Best 5.18 (5.15). With Better everything else is within budget, 3.91 at most.
- **MISS, as before:** terrain (1.0) beside a stream 1.08 with Better (1.07), and with Best in five places, 1.54 at most (1.54). Culling (0.5) in the densest view 0.54 with Better (0.54) and 0.61 with Best (0.58), and looking north with Best 0.51 (0.50). Neither was touched.
- Shadows (2.5) 2.12 at most. Render prep on the CPU (1.0) 0.88 at most.
- The Deck was not measured or estimated.
- Parity test: 13 of 126 fail, the same ones as before.
Tests: 614 pass. None is new: this is only in a shader, which the tests can't run. Checked with pictures, one of them with the uphill side in red.
Concepts: inverse square, threshold (a random number against a share)
Unsafe / new dependencies: none
