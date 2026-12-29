# CLAUDE.md: project "understory"

Read this whole file at the start of every session, then `docs/STATUS.md` (what is open, and what a new session needs to know), `docs/ARCHITECTURE.md` (what is built, and where to find it), `docs/DESIGN.md` and the latest entries in `docs/CHANGELOG.md`. Before work on story, vaults, wildlife, skills or survival, also read `docs/STORY.md`. It is a copy of a document Ales edits elsewhere: don't change its decisions, and build only on rows marked Decided.

## What this is

A custom game engine and a first-person survival and ecology game set in a Pacific Northwest temperate rainforest, 300,000 years after humans left. Every player gets the same map: a real 15 × 15 km piece of the Old Cascades in Oregon, with procedurally generated detail and forest. The art direction is realistic. Performance is the reason this engine exists: dense, realistic forest on Steam Deck-class hardware.

## Who does what

- **Ales** owns the project: design decisions, budgets, testing on real hardware, all art and animation, and merging. He does not yet read Rust and is learning.
- **Claude** writes the code, tests and tools, measures, and explains (see "Teaching").
- When a request is ambiguous or conflicts with this file, ask before building.

## Hard rules

1. Never commit to `main`. Work on a branch named `feat/<short-name>` or `fix/<short-name>`. Ales merges.
2. Never change a performance budget, delete or weaken a test, or disable a budget alarm to make something pass. Report the miss instead.
3. Ask before adding any third-party crate. Only MIT, Apache-2.0, BSD, zlib or similarly permissive licences. Say what the crate does, its licence, and why it beats writing the code.
4. Dependencies point down only: `game` → engine frame loop → engine services → platform. Engine crates never contain game-specific logic (no species, items or rules).
5. No `unsafe` without a `// SAFETY:` comment explaining why it is sound, and a mention in the changelog entry.
6. No heap allocation per frame in hot paths (simulation tick, extract, render submission). Reuse buffers.
7. Never read GPU results back to the CPU within the same frame; it stalls the pipeline.
8. Anything that affects world state must be deterministic: same seed and same inputs give the same result on every machine. World generation runs on the CPU. GPU results never feed back into world state.
9. `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` must pass before any commit.

## Conventions

- **Language:** Rust stable, edition 2024.
- **Units:** metres, seconds, kilograms, radians.
- **Coordinates:** right-handed, Y-up, matching glTF. The Blender import step does the conversion.
- **World positions:** a tile index (i32 pair) plus a local f32 offset. Rendering is camera-relative, so precision holds at the edge of a 15 × 15 km world.
- **Time:** the simulation runs on a fixed 60 Hz tick, separate from the frame rate. One game day lasts 45 real minutes by default (a tunable constant). Sleep fast-forwards by running the coarse ecology tiers only.
- **Platforms:** Windows (primary dev machine) and Steam Deck. No Deck is available yet. Always label Deck numbers "estimated", never "measured".
- **Low-end test laptop:** Ryzen 3 7320U, Radeon 610M. It is available only through benchmark logs (`--benchmark`, zipped by `tools/harness/package_benchmark.ps1`). Estimate Deck GPU time as half the laptop's GPU time at 960×600. Runs on battery count: that is the slowest and most common case, so the estimate is a cautious one.
- **WSL:** Linux compatibility and determinism checks only. It renders on the CPU, so never report its timings against a budget or tune for it.

## Crate layout

```
crates/
  platform/     window, input (winit, gilrs), GPU device (wgpu)
  jobs/         thread pool and task helpers (rayon)
  ecs/          world setup and schedules (bevy_ecs)
  assets/       loading, hot reload, asset handles
  profiler/     Tracy zones, budget table, alarms, on-screen graph
  render/       culling, passes, terrain, foliage, lighting, post
  sim/          fixed-step loop, physics (Rapier), ecology tiers
  audio/        kira wrapper
  debug_ui/     egui tuning panels
  game/         everything specific to this game
tools/
  baker/        elevation data and Blender glTF to engine formats, LOD and impostor baking
  harness/      benchmarks, determinism checks, settings parity test
assets/         finished data files that ship inside the game
```

The frame order is input → simulate (fixed step) → extract → render. Extract copies only render-ready data, so simulation of the next frame can overlap rendering of this one.

## Performance budgets

Measured on two machines. **Reference:** Ryzen 7 5800X3D, RX 6600 XT, 1080p, 60 fps (16.6 ms). **Floor:** Steam Deck, 1280×800 output rendered near 960×600 and upscaled, 30 fps (33.3 ms).

| GPU stage | Floor ms | Reference ms |
| --- | --- | --- |
| Culling and indirect setup | 1.0 | 0.5 |
| Terrain | 2.0 | 1.0 |
| Trees and foliage | 8.0 | 4.0 |
| Shadows | 5.0 | 2.5 |
| Lighting, sky, fog | 4.0 | 2.0 |
| Wildlife and characters | 2.0 | 1.0 |
| Water and particles | 2.0 | 1.0 |
| Post-processing and upscaling | 3.5 | 1.5 |
| UI | 0.5 | 0.3 |
| Reserve | 5.3 | 2.8 |

| CPU stage (critical path, reference) | ms |
| --- | --- |
| Input and game logic | 1.0 |
| Physics | 2.0 |
| Wildlife AI, full-detail tier | 2.5 |
| Ecology, spread across frames | 1.0 |
| Animation | 1.5 |
| Render prep and submission | 1.0 |
| Audio | 0.5 |
| Reserve | 7.1 |

Memory caps: **VRAM** 2.0 GB floor / 6.0 GB reference. **Game process RAM** 4.0 GB floor / 8.0 GB reference. The per-pool split is in `docs/DESIGN.md`. Background generation and streaming use at most 2 cores and stay off the critical path.

Every stage has a Tracy zone and an entry in the profiler's budget table. Going over budget turns its alarm red on screen.

## Definition of done

A change is done when all of these are true:

1. It builds, and fmt, clippy and tests pass.
2. New behaviour has a test; determinism-sensitive code has a same-seed test.
3. Timing was measured, and the affected stages are reported against budget (with numbers).
4. A changelog entry is written (format below).
5. It is committed on a branch, with a message saying what changed and why.

## Teaching

Ales is learning Rust and engine programming through this project. With each change:

- Explain what was built in plain language first, then walk through the important code: what each part does and why it is shaped that way.
- Introduce one or two Rust or graphics concepts per change, tied to the code just written. Don't lecture on everything at once.
- Define a term the first time it appears, then add it to `docs/GLOSSARY.md`.
- When there were real alternatives, say which one was picked and why.
- Point out anything Ales should test by hand, and what "working" looks like on screen or in Tracy.

## Changelog format

Append to `docs/CHANGELOG.md`:

```
## YYYY-MM-DD: <short title> (branch name)
What changed: <plain language>
Why: <reason>
Measured: <stage: ms vs budget, on which machine>
Concepts: <terms introduced>
Unsafe / new dependencies: <none, or list>
```

## Session routine

1. Read this file, `docs/STATUS.md`, `docs/ARCHITECTURE.md`, `docs/DESIGN.md` and the latest changelog entries.
2. Restate the task and say which crates it touches. If it crosses a layer boundary or a budget, say so before starting.
3. Work in small steps, building and testing after each one.
4. Finish with the teaching explanation, measurements, changelog entry and commit. Bring `docs/STATUS.md` up to date, and `docs/ARCHITECTURE.md` if the change makes something in it wrong.

## Current phase

**P2: forest renderer.** Tree generator, GPU culling, levels of detail for foliage, wind. Exit test: 200,000 trees in view range render in 4.0 ms (reference) and 8.0 ms (Steam Deck), and VRAM stays within budget. P1 (ground) has met its exit test.
