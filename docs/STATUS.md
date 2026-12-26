# Where things stand

Written on 2026-12-24, updated on 2026-12-25. Read it after `CLAUDE.md`. Update or delete lines as they get done. Details are in `TREES.md`, `CHANGELOG.md` and `DESIGN.md`.

## In short

- **P1 (ground):** its exit test is met. `CLAUDE.md` still names P1 as the current phase. Changing that is up to Ales.
- **P2 (forest):** in progress. Eight species cover the whole world: about 2.3 million trees, shaped by wind and light. They take about 1.6 ms of the 4.0 ms for foliage at 1080p on the reference PC. Ground cover and shadows exist, but are off by default: see "Waiting for Ales".
- Everything except `feat/story-docs` was merged into `main` and pushed on 2026-12-25.

## Being worked on

**Ales: pictures and colours of leaves.** Steps are in `TREES.md`, "Pictures and colours of leaves".
- Douglas-fir is set: 77 104 58 near the branch and 81 131 112 at the tips. The other seven species still have the colours of the baker's own pictures.
- Edited pictures go in `assets/tree_images/<species>/`, which doesn't exist until the first one is saved. Exported copies are in `assets/experiments/tree_images`, which git ignores.
- Then `cargo run --release -p baker trees assets`. Pictures end up in the `.trees` files, so those have to be committed with them.
- "Save all species" in the "Leaf colours" panel overwrites `assets/leaf_colors.txt`, also from an old game that is still open.

**To look at in the game:** the newest shapes, which Ales hasn't judged yet. Each has a number to turn:

| What | Where |
| --- | --- |
| How far trees lean (4.5% of their height at most) | `lean` in `crates/render/src/trees.wgsl`, and `LEAN` in `forest_data.rs`, which must match |
| How one-sided branches are (up to 30% longer, 60% shorter) | `reach` in `trees.wgsl`; the 0.3 is in `blocks` in `forest_data.rs` too |
| How much wind, neighbours, slope and sun count | `pull` and `exposure` in `crates/game/src/forest.rs` |
| How many firs have a short crown (31% of the canopy) | `CROWDED` in `forest.rs` |
| Turn of the twigs (5 degrees at most) | `ROLL` in `tools/baker/src/trees.rs` |
| Grey of the branches (104, and 116 for dead ones) | `shape` in `tools/baker/src/trees.rs` |
| Weak sides and gaps | `Sides` in `tools/baker/src/trees.rs` |

Changes in the baker need a new bake. Changes to `pull`, `exposure` or `CROWDED` change the world, so `EXPECTED_HASH` in `forest.rs` changes too: only on purpose, and say so in the changelog.

## Next for the trees, in the agreed order

1. **Blended detail levels for the real trees.** Half done, on `feat/blended-trees`. The lab fir was only there to test blending, so its method moves to the trees of the forest, and then it goes:
   - Done: `baker branches assets/experiments` cuts the 5 m and 18 m Douglas-firs into 16 shared branches each. All levels come from those, and a test compares their outlines from 24 directions. See "The forest's own trees with shared branches" in `TREES.md`.
   - Done: the same two trees with twigs from the tree lab on their own limbs, in three settings: Best, Better and Potato. Better and Potato stay within budget on the reference PC. Best doesn't on the 18 m tree. See "Twigs from the lab on the forest's trees" in `TREES.md`.
   - **Ales judges them now:** "Trees", then "Lab twigs", "Own twigs" and "As now" for the same trees in the same places. "Detail" switches between the settings.
   - Branches are as thick as their age and growth make them, on all conifers: new on 2026-12-25, from studies in `GROWTH.md`. Crowns, brown needles, buttresses and roots followed on 2026-12-25.
   - Done, on `feat/twig-tree-set`: all ten living Douglas-firs, 5 to 74 m and with folded tops, in one file with shared branches and lab twigs. "Trees", then "All sizes" and "Lab twigs". See "The whole set of living Douglas-firs" in `TREES.md`.
   - The laptop says that Potato is low enough for foliage on the Deck, and Better isn't. Shadows in a dense stand are over budget there in every setting: about three times. Nobody has worked on that yet.
   - Next: put them into the forest. The renderer can draw many such models at once now, but not yet next to the other species and dead trees, and it doesn't bend their branches by wind and shade (`pull`). Then the files become part of the `.trees` files.
   - Then the other species.
   - Ideas if Best should get faster: leave out twigs by the spray and not only by the limb, before the vertex shader.
   - Delete the lab fir once those trees look right and stay within budget. They do stay within it.
   - Not answered by Ales: do the six other lab conifers go too? Suggested: use their needles and branch angles for the real models, then delete them.
2. **Far-away pictures** made from the middle model instead of the near one. Trees with shared branches make theirs from their closest level.
3. **A denser forest.** Now there is one tree at most per 8 x 8 m, about 100 per hectare. Idea: 0 to 4 per square, in clumps, some very close together. Things that depend on one per square: `Around` and `shade` in `forest.rs`, the blocks of 64 trees, `MAX_TREES`, and the test that trunks never touch.
4. **Giants:** 15 to 20 Douglas-firs near 16 ft (4.9 m) across on the whole map, on low, moist, deep soil that hasn't burned for long.
5. **Wind from the land:** often calm, strong on ridges, weak in valleys. `exposure` in `forest.rs` is a start. The wind that moves trees is the same everywhere now, from the southwest.

Steps 3 and 4 don't depend on Ales's pictures, so they can come first if Ales agrees.

Asked for by Ales on 2026-12-25 and not built: moss only on stones and large wood, and large moss and lichen only in very wet places (the ground still has moss on soil), more old trees (changes the world), and dead branches, shed bark and litter on the ground below them.

Known gaps: young trees show small gaps along the trunk; old trees lean as much as young ones; far-away pictures can't lean towards the viewer; the near models of the largest hemlocks are close to the limit of 16,000 triangles, which must not be raised.

## Waiting for Ales

- **Forest floor** (merged): ground with moss and litter, always on, and stones, logs and plants as a test, off by default ("Forest floor" in the debug panels). Six questions are at the end of `GROUND.md`.
- **Shadows** (merged): four versions in the panel "Shadows", off by default. Which one, how dark may the shade be, and is it steady while walking? A laptop log from the shadow benchmark (`package_benchmark.ps1 -OnlyShadows`) would show which of them a Steam Deck can afford.
- **Six more conifers** (merged): draft recipes, to be judged in the game with "Trees", "from the tree lab". Which are right, and what to change? `SPECIES.md` has the facts and a suggested order.

- **Laptop:** a log from the shadow benchmark. The zip is `understory-shadow-benchmark-4f46748c7a9c.zip` in `understory-builds`, with a .bat to start it. It gives the Steam Deck estimate for shadows and the forest floor. Its lab fir views no longer matter. The tree benchmark is still needed to decide whether leaves stay cards on weak hardware, and whether far hills need a canopy layer.
- **The six other lab conifers:** keep them, or only use their settings? See step 1 above.
- **Bark of Douglas-fir:** the recipe of Ales is on the living trunks in the game. It gets younger towards the top, and branches have the same grey. To judge by eye: pale lichen that repeats every 8 m. What is missing: see "Bark of Douglas-fir" in `TREES.md`.
- **Shapes from Van Pelt's guide:** a table in `TREES.md` with what we lack. Which come first?
- **Sites:** which vault sites and which power station are the real ones. `cargo run --release -p game -- --sites` prints the list, and the "Vault sites" panel flies to each. The letters changed several times, so older notes about them are void.
- **`feat/story-docs`:** the only branch that isn't merged. It adds `docs/STORY.md` and changes `DESIGN.md` and `CLAUDE.md`. It is older than the tree work, so expect small conflicts in the changelog.
- **Story:** yes or no to the 33 proposed species. The premise and the dates of the scout waves are to be discussed once the technical work is done down to shrubs.

## After the big trees

More tree species (list in `TREES.md`), then shrubs and ground plants, water that can be seen, and ground textures. Ideas without a place in the plan: snowfall and game trails.

## Good to know

- `git stash` holds an unfinished removal of the forest roads. Ales decided to keep the roads. Don't apply it, and don't drop it without asking.
- Start the game with `cargo run --release -p game`. Without `-p game`, cargo doesn't know which program to run.
- If a large push ends with "the remote end hung up" or 401 although `gh auth status` is fine, this worked: `git -c http.postBuffer=209715200 push origin main`.
- The game can't be rebuilt in `target` while it is open. Set `CARGO_TARGET_DIR` to another folder to build next to a running game.
- Ales edits files too, so check `git diff` before committing.
- In WSL, run the crates `render`, `game`, `sim` and `baker`.
