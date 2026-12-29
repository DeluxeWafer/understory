# Audit: where time and memory go, and what to do about it

Made on 2026-12-29 from `main` at 7191064. No game code was changed: all measuring code is removed again. What to build is for Ales to decide. Once something here is built or refused, its line in [STATUS.md](STATUS.md) counts, not this file.

**Built since then:** findings 1 and 2 (`feat/deck-pictures`), and 3 (`feat/skip-indirect-check`). Finding 1 follows the resolution only by 30%, because with that the parity test finds nothing new. See the changelog.

## In short

- **The Deck and the reference PC have different problems.** At 1920 x 1080, foliage mostly pays for **pixels**. At the Deck's 960 x 600, it mostly pays for **corners of triangles** (vertices): about 50 to 70% of its time doesn't depend on the number of pixels. Tests on the reference PC at 1080p therefore point to the wrong savings for the Deck.
- **Potato has a gap.** Trees with shared branches (Douglas-firs, hemlocks) turn into a single picture at the same distance with every quality and every resolution. Closing that gap takes 7 to 24% off the Deck's foliage.
- **All cheap steps for the Deck together** take 24 to 41% off foliage and 53 to 63% off shadows. Shadows get well within their budget and the whole frame gets about 30% shorter, but **foliage stays over in three of four views** (7.6 to 10.5 of 8.0 ms, estimated).
- **CPU render prep** gets 0.15 to 0.20 ms cheaper by switching off a check in wgpu.
- **Start-up** is over its 20 s and can be halved, because planting uses 2 of 16 threads while nothing else happens.
- **Three ideas that looked best from the code failed when measured:** cutting cards to outlines, drawing the floor in one pass, and more detail thresholds for trees without shared branches. See [Looked at and dropped](#looked-at-and-dropped).

## How it was measured

- **Reference PC:** RX 6600 XT, Ryzen 7 5800X3D, Vulkan, four views of the real forest from `--quality-benchmark`, averages. Foliage and shadows repeated within 0.01 ms, apart from one run with 0.03. Post-processing moved by up to 0.09 ms with what else was on the screen, so it isn't compared.
- **Deck's resolution on the reference PC:** the same views at 960 x 600. The laptop's log from battery is 19.7 to 23.2 times slower for foliage and 20.8 to 21.5 times slower for shadows in all four views. So a share saved here is a fair guess for the Deck.
- **Deck numbers are estimated:** half of the laptop's time, times the share saved on the reference PC. Nothing in this audit ran on the laptop.
- **M** means measured on the reference PC, **E** estimated from the code or from other measurements, **G** a guess.
- CPU times differ by up to 0.25 ms between runs of the same program, depending on what else the PC does. Only runs made right after each other are compared.

**How sure is "corners, not pixels"?** Two independent tests agree. Foliage at three resolutions lies on a straight line that starts at 0.5 to 0.9 ms for no pixels at all. And with drawing limited to a single pixel, 56 to 75% of the time at 960 x 600 was left. The second one is slightly too high, because nothing hides anything then.

## Ranked findings

Times in ms. "Ref." is 1920 x 1080. Lines are those of 7191064.

| # | What | Where | Reference | Deck, estimated | Effort | Risk | How to check |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Shared-branch trees become pictures at 3.6 times their height, whatever the resolution and quality | `crates/render/src/forest_data.rs:375`, `crates/game/src/trees.rs:253`, `tools/baker/src/shared_branches.rs:208` | None at 1080 rows, by design | **Foliage −7 to −24%** (16.0 → 12.2 in the worst view), shadows −6 to −23% (M at 960 x 600) | Small | Some: 5 new misses in the parity test (20 instead of 15): two people, each counted twice, and light once | Parity test, benchmark, laptop |
| 2 | "Slow" shadows draw whole tree meshes into the second map; pictures would do | `crates/game/src/shadows.rs:48` | Shadows −0.11 to −0.24, only with Potato (M) | **Shadows −20 to −42%**: from 5.3 to 6.2 down to 3.2 to 4.3 of 5.0 (M at 960 x 600) | Small | Low: the parity test fails the same 15 as before | Parity test, eyes |
| 3 | wgpu checks every indirect draw call | `crates/platform/src/gpu.rs:246` | **Render prep −0.15 (Potato) to −0.20 (Better, Best)**, −8 MB (M) | G: 0.3 to 0.5 of CPU time | Small | No looks. Wrong arguments would no longer be caught. Vulkan only: on DirectX 12 the same switch breaks `instance_index` | Without code: `WGPU_VALIDATION_INDIRECT_CALL=0` |
| 4 | Planting uses 2 threads while loading | `crates/jobs/src/lib.rs:19`, `crates/game/src/trees.rs:289` | **24.3 → 12.1 s** with 6 threads and finding 10 (M), so about 13.3 without that (E) | G: about half as well | Small | None: the forest's hash stays the same with 6 threads | The log's "trees ready after", and the hash |
| 5 | Meshes of plants on the floor reach far for a small picture | `crates/game/src/floor.rs:43` | Foliage −0.17, shadows −0.10 at half the distance (M) | **Foliage −13 to −15%** (M at 960 x 600) | Small | **Visible.** Simple shapes from 6.5 m, end or picture from 32 m. Ales judges; parity test for cover | Eyes, parity test |
| 6 | Order of triangles, and corners stored twice | written by `tools/baker/src/floor.rs` and `trees.rs`; can be done in `forest_data.rs` while loading | Foliage −0.01 to −0.07, shadows −0.02 (M) | Foliage −2 to −5%, shadows −2 to −3% (M at 960 x 600) | Small | None: the same triangles. Files need a new bake, or loading does it | Same picture, pixel for pixel, apart from triangles that touch |
| 7 | Every new patch of floor costs one slow frame | `crates/render/src/trees.rs:547`, planted anew every 8 m (`floor.rs:40`) | **+2.3 on one frame** every 8 m walked (M) | G: 5 to 10 on one frame | Medium | None | Walk, slowest frames in the log |
| 8 | Light on needles | `crates/render/src/shadows.wgsl:187` and `:321`, `trees.wgsl:260`, `branches.wgsl:455` | Foliage −1.0 if all of it were free (M, upper limit); crowns' light −0.13, sun's shadow −0.24 | Up to −37% if free (M at 960 x 600) | Medium to large | Changes looks | Ablation as here, eyes |
| 9 | "Chosen trees" has a place for every tree of the world, three times | `crates/render/src/trees.rs:599` | −40 MB VRAM (E) | −40 of 128 MB for that pool (E) | Medium | If the pool is too small, trees vanish: needs a rule for that | Memory list in the log |
| 10 | `hypot` for 4 million trees | `crates/render/src/canopy.rs:86` | Planting −1.2 s (M) | G: −2 to −4 s | Tiny | The light below crowns can change in its last digit. `sqrt` is exact on every machine, `hypot` isn't | Test of the canopy light |
| 11 | No optimization when linking (LTO) | `Cargo.toml` | Planting −2.4 s, program 172 → 61 MB, **render prep unchanged** (M) | E: the same share | Tiny | Release builds take 2:45 instead of about 1 min | Only for packages |

## The top ones

### 1. Trees become pictures too late on the Deck

The baker sets 3.6 heights as "about where a tree is as tall as its picture". That is right for a picture of 1080 rows. With 600 rows, a tree at the same distance is only 56% as tall in pixels, so its mesh is finer than anything the screen can show. The rule that means the same thing there is 2.0 heights.

Other species don't have this problem: their limits are in pixels (`trees.rs:224`), so they follow the resolution. `Quality::change` keeps the distance of the file for all three qualities. That explains a riddle in STATUS: "Potato hardly helps in ordinary forest". Potato only simplifies trees nearby, while much of the time goes into those further away.

**Proposal:** multiply `picture_heights` and `picture` by rows / 1080, at most 1. That doesn't change anything on a PC with 1080 rows or more.

| 960 x 600, Potato | Young firs | Low forest | Stream | Young hemlock |
| --- | --- | --- | --- | --- |
| Foliage now, reference PC | 1.01 | 1.38 | 1.26 | 1.32 |
| With the rule | 0.93 | 1.05 | 1.10 | 1.22 |
| Deck now, estimated | 9.9 | 16.0 | 14.2 | 13.9 |
| Deck then, estimated | 9.2 | 12.2 | 12.4 | 12.9 |

Going further (1.26 heights) gives 0.82, 0.96, 1.01 and 1.16. Potato could do that on purpose, but then it is a question of looks.

**The price,** from the parity test with exactly this rule: 20 of 126 comparisons fail instead of 15. All five new ones are at 960 x 600. Four come from two people that a tree now hides, each counted for "960 x 600" and for "weak PC". In the fifth, light in blocks differs by 10.2 of 10 steps. That is no surprise: pictures don't fit the models exactly, and PARITY.md suspects the same for the misses it has already. Side by side, the pictures look nearly the same. **A middle way** is 2.7 heights, which keeps about two thirds of the gain (−4 to −17%). Tested since then: 17 of 126 fail. Better pictures (STATUS, "Far-away pictures made from the middle model") would help here, too.

### 2. Simpler shadows for Potato

"Slow" has two maps, up to 8 m and up to 30 m. In the second, trees and undergrowth are still drawn as models. With pictures there, and the first map as it is:

| 960 x 600, Potato | Young firs | Low forest | Stream | Young hemlock | Budget |
| --- | --- | --- | --- | --- | --- |
| Shadows now, reference PC | 0.60 | 0.50 | 0.57 | 0.51 | |
| With pictures | 0.39 | 0.40 | 0.40 | 0.30 | |
| Deck now, estimated | 6.2 | 5.3 | 6.1 | 5.5 | 5.0 |
| Deck then, estimated | 4.0 | 4.3 | 4.3 | 3.2 | 5.0 |

The parity test fails the same 15 comparisons as without it. Blocks of light differ by up to 12.6 steps instead of 11.7, of 15. The near map has to keep its twigs: leaving them out once made sun patches differ, and saves nothing.

Smaller maps are the other way: 512 instead of 768 pixels saves 15 to 25%, but every sun patch gets coarser, and in the benchmark it adds less on top of this one.

### 3. wgpu's checks of indirect calls

wgpu copies and checks the arguments of every indirect draw call, on every draw. Measured twice in this project now, with the same result. This is the only change found that brings render prep clearly below its limit: 0.84 → 0.69 with Potato, 1.00 → 0.80 with Better.

The check protects against wrong arguments. Ours are written only by our own compute shaders, from counts that start at zero and index ranges that Rust writes. A bug there could then crash the graphics driver instead of drawing nothing. So: switch it off in release builds on Vulkan only, keep it on in debug builds and tests. On DirectX 12, wgpu's own documentation says that `instance_index` is wrong without it.

### 4. Loading

| Step | 2 threads | 6 threads, with `sqrt` |
| --- | --- | --- |
| Growing the forest | 7.8 s | 3.6 s |
| Hash, reading branches | 0.8 | 0.8 |
| Models and pictures | 4.9 | 2.1 |
| Data for the GPU | 2.3 | 0.9 |
| Light below crowns (one thread) | 3.6 | 2.4 |
| Density of stands | 0.5 | 0.3 |
| Branches of every tree | 4.5 | 2.0 |
| **Together** | **24.3** | **12.1** |

- "At most 2 cores" in `DESIGN.md` protects frames while playing. While the first forest loads there are no such frames, so a larger pool only for start-up keeps the reason for the rule. **It still needs Ales's yes.**
- The steps run one after the other, though several don't need each other: growing the trees and making the pictures, for example.
- After planting, about 700 MB go to the GPU at 3 MB per frame (`trees.rs:283`): some 240 frames, so 4 s at 60 fps and 8 s at 30 (E). While nothing is on screen, that can be far more per frame.
- **Bigger step, needs a decision:** every player gets the same forest, so it only has to be grown once. The game could write the planted trees to a file on the first start, about 60 to 100 MB, and read it after that (E: 1 to 3 s). Together with the hash it already has, a wrong file is easy to notice.

### 5 to 7. The forest floor

The floor is 0.7 to 1.4 million of the corners in a frame, counted once. It is drawn twice, for depths and for colours, so it counts double. That is still right on the Deck: see the dropped ideas.

- **Distances:** floor plants are full models up to 13 m, simpler ones up to 65 m, on every PC. Half of that takes 13 to 15% off the Deck's foliage. A third, much simpler model between 20 and 65 m would do the same with less to see, but needs the baker (E).
- **Order of triangles:** GPUs remember the last few corners. Nothing in the baker sorts triangles for that. Sorting them (Tipsify, 2007, about 50 lines and no crate) lowers the work from 1.37 to 1.20 corners per triangle. In addition, 15% of the corners in `floor.trees` are exact copies.
- **Slow frame:** each time the floor is planted anew, buffers and bind groups are made from scratch, in the frame that needs them. Keeping two sets and changing between them would avoid that (E). At walking speed that is one frame in 5 s, while sprinting one in about 1.5 s. The rule in `DESIGN.md` is "no frame over 1.5× its budget while sprinting", so on the Deck it matters.

### 8. Light

On the reference PC, light is 43% of foliage, so for "Best" (up to 4.55 of 4.0 ms) it is the largest single cost. It has no single expensive part: the shadow of the sun is about a quarter of it, the light below crowns an eighth. The rest is spread over many small steps that are already written for speed. One thing is worth a try: working out the light below crowns per corner instead of per pixel, since it changes over metres. The most it can give is 0.13 ms.

## The Deck with everything

Findings 1, 2, 3, 5 and 6 together, with maps of 512 pixels and trees of other species simplified sooner, with Potato at 960 x 600:

| | Young firs | Low forest | Stream | Young hemlock | Budget |
| --- | --- | --- | --- | --- | --- |
| Foliage now, estimated | 9.9 | 16.0 | 14.2 | 13.9 | 8.0 |
| Foliage then, estimated | 7.6 | 9.4 | 8.8 | 10.5 | 8.0 |
| Shadows now, estimated | 6.2 | 5.3 | 6.1 | 5.5 | 5.0 |
| Shadows then, estimated | 2.3 | 2.5 | 2.3 | 2.0 | 5.0 |
| Whole GPU now, estimated | 21.5 | 29.6 | 28.9 | 25.4 | 33.3 |
| Whole GPU then, estimated | 15.3 | 19.8 | 19.2 | 18.7 | 33.3 |

Not all of this will survive a look at the pictures. What is left after it has to come from fewer corners: a third model for the floor, and whole branches with fewer cards.

**Culling and terrain** are over in some of the laptop's views (up to 1.7 of 1.0 and 2.7 of 2.0 ms). Nothing large was found in either. Culling gets about 10% cheaper with the steps above, because there is less to choose.

## Memory

- **VRAM:** 870 to 882 MB on the reference PC, 830 at 960 x 600, of 6.0 and 2.0 GB. The total isn't a problem, but two pools of the Deck are. Pictures of trees take about 250 MB (budget for impostors: 128), two thirds of that for plants on the floor. Trees and lists of what to draw nearly fill their 128 MB.
- **Tree pictures without their largest size** (TREES.md, step 5) would save about 130 MB on the Deck. It waits for Ales, and finding 1 makes it more useful to look at both together.
- **RAM:** about 1.0 GB while running, of 4.0. During planting up to 1.4 GB were seen. Copies of what is on the GPU stay in RAM; not worth changing now.
- **Third species with shared branches:** memory isn't what stops it. Two fixed numbers do: 256 layers for pictures of whole branches, and 15 of 16 places in `MOST_SHARING` (`branch_file.rs:24`). Raising the second is small. Four pictures per layer solve the first, as groups do already.
- **Heights** (76 MB) in 16 bits would save 38 MB. Steps would be 2 cm over 1,200 m, which may show in smooth light (G). Not needed now.

## Later phases

| Plan | What today's code means for it |
| --- | --- |
| Day and night (P4) | The sun is a constant in the shaders, in `canopy.rs` and in how shadow maps are turned. Light below crowns takes half a second to work out for a fixed sun, and has to follow a moving one. "One map per frame" for shadows relies on the sun standing still. Make the sun a value before building more on it |
| Streaming (P3) | The forest is one block of 4 million trees that is made anew as a whole. Fine for a fixed map, and simpler than tiles: don't build streaming of trees without a need. Finding 7 is the small version of the problem that streaming brings |
| Physics (P3) and animals (P5) | Update and draw run one after the other on one thread. Today both take 1.0 ms together, so there is no hurry. An "extract" step gets useful when game logic, physics and AI take several ms |
| Ecology (P5) | It would share the 2 background threads with planting the floor and small trees, which takes them for about 0.1 to 0.2 s every 8 m. It needs a place in the queue behind those |
| Animals (P5) | Their 2.0 ms on the Deck fit only because the whole frame does. Foliage that is over its budget uses that up first |

**Would be wasted now:** recording render passes on several threads (wgpu's own work at the end is most of render prep, and stays on one), fewer trees on the CPU (nothing is per tree there), and a denser format for trees in memory.

**Rule 6 (no memory requests per frame):** our own code makes none. wgpu makes about 136 per frame, 92 kB, which can't be avoided from outside.

## Looked at and dropped

| Idea | Result |
| --- | --- |
| Cut the cards of whole branches to an outline (idea in TREES.md, step 8) | **Doesn't pay.** 79% of those cards is empty. But 8 corners that cover 40% less area change foliage by −0.01 ms and make shadows 0.03 slower: the extra corners cost what the pixels save. Four slanted corners (20% less area) save 0.04 of 2.33 ms, and 1% on the Deck's resolution. Empty pixels are cheap |
| Draw the nearest first | Foliage with all depths already there takes 1.09 ms instead of 2.33, so order matters in theory. But to know the depths, everything has to be drawn once, which costs the corners again: this was tried for branches and was slower. Sorting only gets part of it |
| Floor in one pass on the Deck | Suspected, because two passes double its corners and were never measured there. **Wrong: one pass is 5 to 17% slower at 960 x 600**, too |
| Earlier change to simpler models for trees without shared branches (`NEAR_PIXELS`, `NEAR_METRES`) | `NEAR_METRES` alone does nothing. Four times the limits in pixels: −3% on average, −8% beside the stream. Too little for what it shows. Part of "everything" above, not of the list |
| No single twigs in shadow maps | Nothing to gain, and it brought differences in the parity test before |
| LTO to speed up render prep | 0.82 → 0.81 ms: noise |
| Recording fewer calls | Recording is 0.17 of 0.84 ms. Each shadow map with its choosing costs 0.14, and "Slow" draws only one already |

Not repeated here, because the changelog has them already: depth first for branches, more than 84 models, fewer looks for "Real sun", drawing last frame's hidden trees first, multisampling, solid leaves, and less detail in dense stands.

## Suggested order

1. **Findings 1 and 2** (pictures sooner on the Deck, for trees and in shadows): small, and both only change what a weak PC draws. Finding 1 also belongs **before silver fir**: every species that gets shared branches gets this gap as well. Ales looks at the pictures and says whether the hidden people of finding 1 are fine, or whether it should be the middle way.
2. **Finding 3** (wgpu's check): a few lines, and render prep is within its budget again.
3. **Finding 6**, then **one new benchmark on the laptop**. All Deck numbers here are estimates, so that test decides how much more is needed.
4. **Silver fir,** as STATUS has it, with more room in `MOST_SHARING` and the layers.
5. **Findings 4 and 10** (loading): any time. They save about 13 s on every start, also while testing.
6. **Findings 5 and 7** (the floor) with the next undergrowth plants, since the baker changes then anyway.
7. Finding 9 before the next increase in trees, and the sun as a value at the start of P4.

So the question "cheaper foliage on the Deck or silver fir?" has a middle way: steps 1 to 3 are small, and silver fir comes right after them.

## Not measured

- Anything on the laptop or a Deck. DirectX 12.
- Sprinting, and slow frames on the Deck.
- Views from above the treetops, mist, and other places than the four views.
- The effect of findings 5 and 6 on looks. Only findings 1 and 2 went through the parity test, each on its own.
