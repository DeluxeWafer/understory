# How the program fits together

What exists in the code today, and where to find it. Checked against the code on 2026-12-29.

- `DESIGN.md` says what the finished game should be. This file only describes what is built.
- `STATUS.md` says what is open. The topic documents (`TREES.md`, `GROUND.md`, `LIGHT.md` and others) say why things look the way they do.
- **Keep it true:** a change to the order of a frame, a file format, a hash, a limit or a step of baking changes this file in the same commit. It names files and functions, not line numbers, because those go out of date.

Contents: [Built or planned](#built-or-planned) · [Crates](#crates) · [From start to forest](#from-start-to-forest) · [One frame](#one-frame) · [Shaders](#shaders) · [Values that must match](#values-that-must-match) · [Hashes](#hashes-of-the-world) · [Files](#files-the-game-reads) · [Baking](#from-a-lab-to-the-game) · [To change something](#to-change-something) · [Commands](#commands)

## Built or planned

`CLAUDE.md` and `DESIGN.md` describe some things that don't exist yet:

| Planned | Today |
| --- | --- |
| An "extract" step, so that simulation overlaps rendering | None. `update` and then `draw` run one after the other on the main thread. `draw` borrows what it needs in a `Scene` |
| Physics (Rapier), ecology, animals | None. `Simulation` runs its 60 Hz ticks, but only a clock moves |
| `assets` crate: loading, hot reload | Empty. The game embeds files or reads them itself: see [Files](#files-the-game-reads) |
| `audio` crate (kira) | Empty |
| Controllers (gilrs) | None. Keyboard and mouse only |
| Tile streaming | None. The heights of the whole world are in memory. Only small trees and the forest floor follow the camera |
| Upscaling with FSR | None. A smaller picture is stretched |
| Saves | None |

## Crates

| Crate | Uses, of ours | What is in it |
| --- | --- | --- |
| `platform` | | Window, event loop, GPU device, and the `App` trait that a program implements |
| `jobs` | | Thread pools. `jobs::background()` has 2 threads, for everything longer than a frame |
| `ecs` | | `WorldPosition` (tile and offset), and the order of systems |
| `profiler` | `platform` | Budgets (`budget.rs`), GPU timers, the table on screen, Tracy |
| `debug_ui` | `platform`, `profiler` | Draws egui panels. What is in them is in `game` |
| `sim` | `ecs`, `jobs` | Fixed ticks, `HeightMap`, `GroundMaps`. Whole-number maths |
| `render` | `ecs`, `jobs`, `platform`, `profiler` | All drawing, and the formats of tree files |
| `game` | all but `assets` and `audio` | Species, placement, settings, panels, benchmarks, parity test |
| `tools/baker` | `game`, `render`, `sim` | Makes the files that the game reads |
| `tools/harness` | `ecs`, `jobs`, `sim` | Measures entities and jobs. The scripts beside it package and test the game |

The baker uses `game` so that both have the same rock and the same `Random`. `render` knows nothing about species: it gets models, places and colours.

**Three programs implement `App` and build a `Scene`:** `Game` in `crates/game/src/lib.rs`, `Benchmark` in `benchmark.rs` and `Test` in `parity.rs`. A new field in `Scene` needs a value in all three.

### Inside `render`

The modules of `crates/render/src` use each other from top to bottom only. The test in `crates/render/tests/module_circles.rs` fails if a circle appears, because the compiler would allow it. If two modules need the same thing, it belongs into one below both.

| From top to bottom | Modules |
| --- | --- |
| The whole picture | `read_back` (for the parity test), `scene` |
| What draws one kind of thing | `trees`, `branches` (trees with shared branches), `terrain`, `blanket`, `shadows`, `canopy`, `overhead`, `sky`, `mist`, `smooth`, `exposure`, `furthest`, `ground_pictures` (binds the `mosaic`), `mosaic` (the ground lab's pictures), `clear` |
| A forest as the GPU wants it | `forest_data` |
| What a forest is made of, and its limits | `forest`: `Tree`, `TreeModel`, wind, colours of leaves, `MAX_MODELS`, `LEVELS` |
| Files | `branch_file`, `tree_file` |
| Pictures made on the CPU | `impostor`, `self_shade`, `lying`, `outline` |
| Shared by many | `view` (what an eye sees, and how many eyes there are), `resources` (images and groups of buffers on the GPU), `target` (what passes draw to, `NEAR`), `heights`, `mesh`, `materials`, `pixels`, `compress`, `sun`, `camera`, `ground` |

The rows are for finding things, and are only roughly the order: `forest_data` uses `branches` and `canopy`, and `shadows` uses `forest_data`.

## From start to forest

Everything here runs on the background threads while the window already responds.

1. **Land:** `World::start` in `world.rs`. `HeightMap::from_survey` turns measured heights into the ground. Then come `ground::make` (rock, wetness, sunlight, soil for every patch of 16 m), `undergrowth::make` (how well shrubs and herbs grow), `floor::from_afar` (colours of far plants) and `sites::find` (vaults).
2. **Canopy:** as soon as there is land, `PlantedTrees::plant` in `tree_panel.rs` starts `Grown::plant` in `trees.rs`. `forest::grow` decides on every tree of the canopy in the world. `ForestData` in `render` is the result in the form that the GPU wants.
3. **Around the camera, again and again:**

| What | Where | How far | Planted anew after |
| --- | --- | --- | --- |
| Trees below the canopy | `low_trees.rs`, `forest::undergrowth` | 640 m | 64 m |
| Stones, logs and plants | `floor.rs`: `grow` near, `grow_far` further away | 88 m for `grow` | 8 m |

With `--lab-ground`, `Layers` in `floor/layers.rs` plants the floor instead. It works out the `Conditions` of the area first: dampness, history and the trees nearby with their species. Everything after that reads them, and `floor/litterfall.rs` works out from them what falls, what has rotted and what is left as litter. At the end `floor/moss.rs` says how much moss every rock and log has (`set_moss`), and how well it does on the ground, which `Litter::grow_moss` turns into a map for the blanket.

The game starts without the forest floor. It is the checkbox "Stones, logs and plants" in the menu, under "Foliage and debris".

The renderer sends finished data to the GPU in parts of at most 1 MB (`Part` in `forest_data.rs`), so a new forest appears a few frames after it is ready. Forests with the same models share them (`Shapes`).

## One frame

`Gpu::draw_frame` in `crates/platform/src/gpu.rs`: wait for the screen → `App::update` → `App::draw` → finish, submit and present.

- **`update`** is the profiler's "game logic": ticks, camera, and collecting finished background work.
- **`draw`** until the submit is "render prep". That is the CPU budget closest to its limit, about 0.8 of 1.0 ms with Better.

### Drawing order

`SceneRenderer::draw` in `crates/render/src/scene.rs` calls one function for each part: `send` (step 1), `draw_shadows` (2 to 4), `draw_world` (5 to 10, with `draw_forests` for 6 to 8) and `finish` (11 to 13). There are three forests, all drawn by the same `Trees` type, always in this order: **floor**, **undergrowth** (trees below the canopy), **trees** (the canopy). What is closest comes first, because it hides the others.

| | Step | Code | Budget stage |
| --- | --- | --- | --- |
| 1 | Send new data: ground, plants, forests | `load`, `plant` | |
| 2 | How much light the crowns let through, for every 4 m | `canopy.rs` | Shadows |
| 3 | Floor and undergrowth from straight above, for the shade below plants. Only when needed | `overhead.rs` | Shadows |
| 4 | Up to 4 shadow maps (`MAX_MAPS`). For each: choose what the sun sees, then draw the depths of ground and forests | `shadows.rs`, `Trees::choose`, `draw_depths` | Shadows |
| 5 | The ground, and the blanket of litter in the same pass | `terrain.rs`, `blanket.rs` | Terrain |
| 6 | Choose for the camera: all of the floor, and only what is near of the other two | `Trees::find` with `Turn::All`, `Turn::Near` | Culling |
| 7 | Draw the floor, then undergrowth and trees | `Trees::draw`, `draw_in` | Foliage |
| 8 | Make a map of the furthest depths from what is drawn so far, choose the rest that isn't hidden, and draw it | `furthest.rs`, `Turn::Rest` | Culling, Foliage |
| 9 | The sky, where nothing else is | `sky.rs` | Lighting |
| 10 | Mist, if it is on | `mist.rs` | Lighting |
| 11 | Exposure: one brightness for the picture, worked out on the CPU | `exposure.rs` | |
| 12 | Smooth edges, if they are on: blend with the picture before | `smooth.rs` | Post-processing |
| 13 | Stretch the scene over the window | `stretch`, `upscale.wgsl` | Post-processing |

The game then draws the profiler's table and the menu on top, at the window's own size.

- Step 8 only happens with `Scene::skip_hidden`. Without it, step 6 chooses everything.
- Depths are reversed: 1 is close and 0 is infinitely far. See `NEAR` in `target.rs`.
- An "eye" is a point of view: 0 is the camera, 1 to 4 are shadow maps, and 5 is the view from above.

### How a tree gets on the screen

The CPU never learns which trees were drawn.

1. `choose_trees.wgsl`: `choose_blocks` drops blocks of 64 trees that are out of view, then `choose` sorts single trees into lists, one for each model and level.
2. There are three levels (`LEVELS`): every twig, a simpler mesh, and a picture from the nearest of several sides (`impostor.rs`).
3. **Trees with shared branches** are different: the living Douglas-firs and western hemlocks. Near ones are lists of places for a few kinds of branches. `choose_branches.wgsl` chooses a level for every branch: twigs on small cards, groups, sprays, or the whole branch as a picture. `branches.rs` draws them. Far ones are pictures like all others: from 3.6 times their height on, and a little sooner if the picture has fewer than 1080 rows (`picture_distance` in `forest_data.rs`).
4. Each list is one indirect draw call: the GPU fills in how many there are. **Release builds on Vulkan don't check those numbers** (`skips_call_checks` in the platform's `gpu.rs`), because that costs the CPU up to 0.2 ms. So a shader must never leave a count that is larger than its list. If pictures flicker or the driver crashes after a change here, try `WGPU_VALIDATION_INDIRECT_CALL=1`, or a debug build.

`Quality` in the game's `trees.rs` (Best, Better, Potato) changes the distances for branches, and `shadows::of_quality` chooses the shadows: "Real sun", "Fast" and "Slow". The game starts with Better.

## Shaders

WGSL has no includes. The Rust code joins files with `concat!` in a fixed order, and a file can use everything before it. **After changing which files are joined, change the list in the test `shaders_are_correct` in `crates/render/src/lib.rs` too.** It checks every combination without a GPU.

| Shader | Joined from, in this order | In |
| --- | --- | --- |
| Ground | `shared`, `shadows`, `ground`, `terrain`, `blanket` | `terrain.rs` |
| Trees | `shared`, `shadows`, `ground`, `tree_data`, `trees` | `trees.rs` |
| Branches | `shared`, `shadows`, `ground`, `tree_data`, `trees`, `branch_data`, `branches` | `branches.rs` |
| Choosing trees | `shared`, `tree_data`, then `nothing_hidden` or `furthest_data` + `hidden`, then `choose_trees` | `trees.rs` |
| Choosing branches | the same, with `branch_data`, `choose_branches` at the end | `branches.rs` |
| Furthest depths | `furthest_data`, `furthest` | `furthest.rs` |
| Mist | `shared`, `shadows`, `mist` | `mist.rs` |
| `canopy`, `sky`, `smooth`, `upscale`, `read_back` | alone | the file of the same name, but `upscale` in `scene.rs` |

`nothing_hidden` and `hidden` have the same functions. The first always says "visible", for shadows and for what is drawn first.

**Bind groups** of what is drawn in the scene:

| Group | Ground | Trees and branches |
| --- | --- | --- |
| 0 | View, heights, normals, overlay, plants | View, forest, trees, materials, pictures, barks |
| 1 | Blanket of litter | Branches (`branches.wgsl`) |
| 2 | Shadows (`shadows.wgsl`) | The same |
| 3 | Pictures of the ground (`ground.wgsl`) | The same |

Shaders that choose have their own group 0, and the map of furthest depths in group 1. Shadow maps of the ground are drawn with group 0 only, and a test guards that.

## Values that must match

About 130 comments say "Must match". Find them all with:

```powershell
rg "[Mm]ust match" crates tools
```

**A test fails if these drift apart:**

- Sizes in bytes of `Forest`, `Shadows`, `View`, `Mist`, `Sky`, `BranchSettings` and `Kind`. Only the size: two fields that swap places are not noticed.
- `MAX_MODELS` and the number of lists, in three shaders.
- The sun's direction and light, the colours of the sky, what leaves and needles reflect, the numbers of the mist, of the furthest depths and of the view from above.
- Numbers of trees, branches, the canopy, the blanket, the ground and its pictures, pictures of trees, and the smoothing of edges. These tests are called `the_shaders_have_the_same_numbers` or something like it. They read the shader's text with `constant` in the tests of the renderer's `lib.rs`.
- The order of the models on the floor, and which recipe belongs to each: `kind` in the game's `floor.rs`, `named_shapes` in the baker's.
- Which models share branches, and in which file: `BRANCHED` in the game's `trees.rs`, `SHARED` in the baker's `shared_branches.rs`.

The baker takes some numbers straight from the game, so they can't differ: the size of logs (`LOG_METRES`), the trunks that mounds are made for (`MOUND_TRUNKS`) and the tallest low plant (`LOW_TALLEST`).

**These tests compare source code with source code.** They can't tell whether `floor.trees` or a `.branches` file was baked before a change. Bake again after one: see [From a lab to the game](#from-a-lab-to-the-game).

**No test compares these with the other side. A mistake gives a wrong picture, and nothing warns you:**

| What | Places |
| --- | --- |
| Where something was in the picture before | `before` in `smooth.wgsl` and in the tests of `smooth.rs` |
| Random numbers and bumps of the ground | `luck` and `bumps` in `ground.wgsl` and `ground.rs` |
| How green a colour is, and which bark comes next | `leaf_share` in `trees.wgsl` and `forest.rs`, `older` in `impostor.rs` |
| How damp a tree stands | `how_damp` in `branches.rs`, `choose_branches.wgsl` |
| Where detail fades out | `shares` and `picture_share` in `tree_data.wgsl`, and in tests of the game's `floor.rs` |
| Light and brown needles on branches | `branches.wgsl`, `open_sky`, `browned` and `leaf_corner` in the baker's `trees.rs` |
| Order of fields in a struct | Every struct that Rust fills for a shader |
| Whatever the labs draw | `tools/plant_lab`, `tools/twig_lab`, and the baker's file for each plant |
| How a stiff rod comes to rest | `rest` in `floor/sticks.rs` and in `tools/ground_lab` (there only for painted twigs, and as the start for 3D sticks, which then fall with physics) |

Most of these are formulas, not single numbers, so comparing text wouldn't show that they give the same results.

After changing one of these, look at the picture.

## Hashes of the world

A test fails if the world changes, on this or any other machine. Change a hash only when the world is meant to change, and say so in the changelog. All are constants called `EXPECTED_HASH`, but for one.

| What | File in `crates/game/src` |
| --- | --- |
| Heights. Also in every benchmark log, because logs of different worlds can't be compared | `benchmark.rs` |
| Trees of the canopy | `forest.rs` |
| Trees below it, around one place (`EXPECTED_UNDERGROWTH_HASH`) | `forest.rs` |
| How well shrubs and herbs grow | `undergrowth.rs` |
| Things on the forest floor, around one place | `floor.rs` |

They depend on each other in this order: heights → ground maps → undergrowth map and trees → floor. So a change to the land changes most of them.

## Files the game reads

**Inside the program** (`include_bytes!`), all in `assets/` and in the repository:

| File | What | Read by |
| --- | --- | --- |
| `old_cascades.heights` | u16, low byte first, in steps of 1/16 m. One every 8 m, rows from north to south | `Survey` in `sim` |
| `old_cascades.geology` | Names of the rock units, one per line, and an empty line. Then one byte per patch of 16 m (944 x 944) for the unit at the surface, and as many for the solid one beneath | `ground.rs` |
| `old_cascades.slides` | One bit per patch: is there a landslide today? | `sites.rs` |
| `<species>.trees` | Eight species | `Species::read` in `render` |
| `leaf_colors.txt` | Colours of leaves. Ales edits it | `leaf_colors.rs` |

**While it runs,** from `assets/experiments/`, or packed into the program, or from a folder `data` beside it (`read_experiment` in the game's `trees.rs`):

| File | In the repository | Without it |
| --- | --- | --- |
| `douglas_firs_twigs.branches` | Yes, 28 MB | Firs have their older, simpler models |
| `western_hemlocks_twigs.branches` | Yes, 21 MB | The same for hemlocks |
| `floor.trees` | **No.** Bake it: see below | Nothing on the forest floor |
| All others | No | Only trees from the twig lab, in the menu under "Foliage and debris", are missing |

**`.trees`** (`tree_file.rs`) begins with `TREES 04`, or `TREES 05` if its large pictures are leaves and not bark, as in `floor.trees`. Then:

1. Six u32: number of shapes, images and barks, side of the images, width and height of the barks
2. The images, compressed as BC1 or BC3
3. For every shape its height and radius, and two meshes: with every twig, and simpler

**`.branches`** (`branch_file.rs`) begins with `BRANCH08` from the baker, or `BRANCH03` from the twig lab. The two have different layouts, and older versions can still be read. The baker's has:

1. Sizes and counts, when branches change their level, and how cards look
2. Kinds of branches, then twigs
3. All pictures
4. For every tree its trunk, the places of its branches, its tufts of moss and lichen, and its pictures from far away

`write` in each file is the exact order. **When a layout changes,** raise the number at the start, or old files are read wrongly.

**Limits:** 96 models in a forest (`MAX_MODELS`; the floor has 84, and 92 with `--lab-ground`; at most 85 can have pictures for far away, and those without take no memory for them), 16 trees that share branches (`MOST_SHARING`; 15 are used), 256 pictures in one array. The last two are why a third species with shared branches doesn't fit yet: see `TREES.md`.

## From a lab to the game

The labs in `tools/` are web pages. Ales shapes something there and sends a recipe or a file.

```
plant lab  → recipe in tools/plant_lab/recipes → baker floor    → floor.trees
twig lab   → "Whole tree" saves a .branches    → baker branches → <species>_twigs.branches
Ales's edited pictures of leaves               → baker trees    → <species>.trees
ground lab → recipe in tools/ground_lab/recipes → export.ps1 → baker ground → ground_lab.mosaic and .trees
lidar, geological maps → fetch scripts → tools/baker/data → baker evolve → old_cascades.*
```

**Plants:** the baker grows each plant again in Rust, from the same recipe: `ferns.rs` (sword, lady and deer fern), `shrubs.rs` (salal), `grape.rs`, `sprays.rs` (red huckleberry) `huckleberry.rs` (thinleaf and oval-leaf), `rhododendron.rs`, `devils_club.rs`, `vine_maple.rs` and `ground_plants.rs` (all low plants but deer fern). `leaves.rs` paints small leaves of any shape from a recipe, so another low plant needs only a recipe and a line in `ground_plants.rs`. Vine maple grows like a shrub, but the game plants it as a tree, so it is in `vine_maple.trees`. `veins.rs` grows leaves like a hand and their nets of veins, exactly as the lab does. Other new kinds of plants need code in the baker and not only a recipe.

**Ground:** `tools/ground_lab` has soil, sticks and other bits for seven places. `export.ps1` has headless Chrome save each on three slopes (fine red debris and the ground below broad leaves only on level ground), and loose leaves, bark and cones by themselves, and `ground_lab.rs` in the baker makes pictures and single sticks of them. In the game they are a prototype behind `--lab-ground`: `floor/lab_ground.rs` chooses the place for every metre, `floor/layers.rs` builds the floor with it, and `mosaic.rs` in the renderer holds the pictures. The map of the blanket has two numbers for each point: how thick it is, and how much red debris covers it. **Normal maps for wood:** pictures at the end of `floor.trees` come in pairs, wood and then its normal map; `BUMPY` in `floor.rs` counts them, and `bumpy_wood` in `trees.wgsl` uses them. See [GROUND.md](GROUND.md#the-forest-floor-in-layers-a-prototype).

**Trees:** trunks and limbs come from the baker (`trees.rs`, `species.rs`). `shared_branches.rs` cuts them into kinds of branches and puts the lab's twigs on those. It looks for the lab's file in the folder that it writes to: `lab_twigs.branches` for Douglas-fir and `western_hemlock.branches` for hemlock. Which `lab_twigs.branches` is the right one is in `STATUS.md`.

| Changed | Bake again |
| --- | --- |
| Anything on the floor: `floor.rs`, `floor_images.rs`, `ground_plants.rs`, a plant's file or recipe | `baker floor <folder>` |
| `trees.rs`, `species.rs`, `vine_maple.rs` or its recipe, `bark.rs`, `tree_images.rs`, pictures in `assets/tree_images` | `baker trees assets`, **and then** `baker branches <folder>`, which cuts the same trees |
| `shared_branches.rs`, `epiphytes.rs`, twigs from the lab, or in `render`: `impostor.rs`, `lying.rs`, `self_shade.rs`, `pixels.rs` | `baker branches <folder>` |
| `evolve.rs`, or the rock in the game's `ground.rs` | `baker evolve`: the full command is at the top of `evolve.rs`. This changes the world |
| A place in the ground lab, or `ground_lab.rs` in the baker | `tools/ground_lab/export.ps1`, then `baker ground assets/experiments/ground_lab assets/experiments` |
| Only shaders, placement or settings | Nothing |

**Bake into another folder and then replace the file.** Worktrees can share files in `assets/experiments` as hard links, so writing into one changes it for all.

## To change something

| To change | Start with |
| --- | --- |
| Which trees grow where, how dense, how old | `forest.rs`, `FOREST_STRUCTURE.md` |
| Which plant grows where, and how many | `PLANTS` and `Planter` in the game's `floor.rs`, `low_plants.rs` for the lowest, `undergrowth.rs` for the map below both |
| The shape of a tree | `tools/baker/src/trees.rs`, `species.rs` |
| Lean, bend, wind, bellies and dirt of trees | `tree_data.wgsl`, `trees.wgsl` |
| How far away detail begins | `Quality::change` in the game's `trees.rs`; `NEAR_PIXELS` and `MIDDLE_PIXELS` in the renderer's `forest.rs` |
| Colour and light of leaves and ground | `lit` in `shadows.wgsl`, `LIGHT.md` |
| A kind of shadow | `WAYS` in the game's `shadows.rs`, `shadows.rs` in `render` |
| Moss and lichen on trees | `epiphytes.rs` in the baker, `damp.rs`, `EPIPHYTES.md` |
| What bare ground looks like | `SOIL` and `ROCK` in `ground.wgsl` |
| How damp the ground is, what fires left, which trees are near (prototype) | `floor/conditions.rs` and `damp.rs` in the game. Read them through `Planter::conditions`, and don't ask the ground maps again |
| How many logs there are by age, how they break and roll (prototype) | `floor/logs.rs` in the game; the shapes of pieces are in the baker's `floor.rs` |
| What makes room for what on the forest floor (prototype) | `floor/room.rs` and `floor/layers.rs` in the game |
| What falls, how fast it rots and what the litter is made of (prototype) | `floor/litterfall.rs` in the game. `floor/survey.rs` counts what lies on top |
| How much moss lies on rocks, logs and the ground (prototype) | `floor/moss.rs` in the game, with one number for all of it. Drawn by `with_moss` in `trees.wgsl` and `moss_at` in `ground.wgsl` |
| Where the ground lab's places lie (prototype) | `floor/lab_ground.rs` in the game |
| A colour map of the ground | `Layers`, `LAYERS` and `colors` in the game's `ground.rs` |
| A slider or checkbox | `controls` in the file of the feature, `tree_panel.rs` or `panels.rs`. `menu.rs` decides on which tab it is. `window_test.ps1` counts Tab presses, so it may need new numbers |
| A key | `fly_camera.rs`, and `lib.rs` in `debug_ui` for opening the menu |
| A view or setting of a benchmark | `benchmark.rs`. New numbers can't be compared with old logs |
| What the parity test compares | `parity.rs`, `compare.rs`, `PARITY.md` |

**A new model on the forest floor:** give it a name in `kind` in the game, add it with that name to `named_shapes` in the baker at the same place (a test compares them), bake `floor.trees`, plant it in `floor.rs`, and update the floor's hash.

**A new constant on both sides:** add it to the test that compares the others.

**A new number for a shader:** add it to the struct in Rust and in WGSL in the same order, update the constant with its size (a uniform block grows in steps of 16 bytes), and run `cargo test -p render`.

**A new pass:** time it with the `profiler` that `draw` gets, under one of the stages in `budget.rs`. Without that, its time shows up nowhere.

## Commands

```powershell
cargo run --release -p game
```

```powershell
cargo test --release --workspace
```

Options go after `--`, as in `cargo run --release -p game -- --sites`:

| Option | What it does |
| --- | --- |
| `--benchmark`, `--tree-benchmark`, `--shadow-benchmark`, `--branch-benchmark`, `--quality-benchmark` | One benchmark each, with a log beside the program |
| `--laptop-test` | All of them in a row, about half an hour |
| `--parity-test` | Compares all settings: see `PARITY.md` |
| `--sites` | Prints where vaults could be. Needs no window |
| `--lab-ground` | Starts with the forest floor in layers and the ground lab's pictures, a prototype. Also works after the option of a test |
| `--pack <option> <new program>` | Makes one program with its files. `tools/harness/package_benchmark.ps1` uses it |

`cargo run --release -p baker` without anything else lists what the baker can do. `WGPU_BACKEND=vulkan` or `dx12` chooses the graphics interface, `WGPU_VALIDATION=1` turns on the driver's checks, and `RUST_LOG=game=debug` shows more messages.
