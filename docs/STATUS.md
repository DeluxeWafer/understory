# Where things stand, and the to-do list

Updated on 2026-12-25. Read it after `CLAUDE.md`. **This is the one list of what is open.** Other documents explain the details, and where they disagree with this list about what is open, this list counts. Delete a line when it is done; the changelog keeps the history.

- [Decide](#decide): questions only Ales can answer
- [Test](#test): things to look at or run
- [Build next](#build-next): work in the agreed order
- [Someday](#someday): agreed or suggested, but not scheduled

## In short

- **P1 (ground):** its exit test is met.
- **P2 (forest):** in progress. Eight species cover the whole world: about 2.3 million trees, shaped by wind and light. Without shadows they take about 2.0 ms of the 4.0 ms for foliage at 1080p on the reference PC, seen from inside the forest. Ground cover and shadows exist, but are off by default.
- **Not merged:** `feat/ground-cover`, which contains `feat/root-soil`, `feat/slow-shadows`, `feat/antialiasing`, `feat/twig-tree-set` and with them all newer tree branches (`blended-trees`, `benchmark-package`, `branch-ages`, `branch-growth`, `tree-plan`), and `feat/story-docs`.

## Decide

These hold up the most work:

| Question | Suggested | What waits for it |
| --- | --- | --- |
| Which shadows, and how dark is the shade? | Soft on the PC, Slow on the Deck | Shadows on by default |
| Do the ten Douglas-firs with lab twigs look right? See [Test](#test) | | Putting them into the forest, and deleting the lab fir |
| Which of the six draft conifers look right, and what should change? | Start with western hemlock and silver fir: with Douglas-fir they are most of our forest | Their final recipes and bark |
| Do the six lab conifers go once their needles and branch angles are used for the real models? | Yes | Cleaning up |
| Merge `feat/ground-cover`? It includes `feat/root-soil`, `feat/slow-shadows`, `feat/antialiasing` and `feat/twig-tree-set` | After judging the firs | A `main` that is up to date |

**Forest floor** (background in `GROUND.md`)
- Does the new ground stay? It is always on, and costs up to 0.46 of 1.0 ms. Suggested: yes.
- Is the undergrowth as dense as you want it? Suggested: keep it as in surveys, about 48% of the ground. In a game that means slow walking.
- Do logs and boulders block the player? Suggested: large ones yes, small ones no. Then they need shapes for physics, and trails need gaps.
- Today's plants, or evolved ones? Suggested: today's.

**Trees**
- Which shapes from Van Pelt's guide come first? Suggested in `TREES.md`: a real age for every tree, then tufts of branches on bare trunks, then vigour, then an ancient redcedar.
- May the denser forest and the giants (steps 5 and 6 of [Build next](#build-next)) come before the leaf pictures? They don't depend on them.

**Story and world**
- Which vault sites and which power station are the real ones? `cargo run --release -p game -- --sites` prints the list, and the "Vault sites" panel flies to each. The letters changed several times, so older notes about them are void.
- Are the 33 added species confirmed? The [story document](https://claude.ai/artifact/AdKFPMVDBX4XggxumoJfzo) marks them "Decided", but older notes say they wait for a yes or no.
- The premise and the dates of the scout waves: to be discussed once the technical work is done down to shrubs. The story document has 11 open questions, many rows marked "Suggested", and an empty table of the eight waves. Its first two questions affect the most: what sets the viable vault apart, and what varies about the vaults between games?
- What happens to `feat/story-docs`? It adds `docs/STORY.md` and changes `DESIGN.md` and `CLAUDE.md`. It is partly out of date, so refresh it after the talk about the premise. Expect small conflicts.

**Project**
- Move "Current phase" in `CLAUDE.md` from P1 to P2?

## Test

**In the game**
- [ ] **Smooth edges:** the checkbox in the panel "Camera". Walk and turn: do any leaves smear or flicker?
- [ ] **Flared bases** on slopes and on level ground, and the crooked limbs of the oldest firs.
- [ ] **Douglas-firs with lab twigs:** "Trees", then "All sizes", and compare "Lab twigs", "Own twigs" and "As now". "Detail" switches between Best, Better and Potato.
- [ ] **Shadows:** the five versions in the panel "Shadows". Compare "Slow" with "Soft" while walking and turning. "Shade of crowns" sets how much a dense forest dims the light.
- [ ] **Six draft conifers:** "Trees", in the list beside "from the tree lab". Facts are in `SPECIES.md`.
- [ ] **Forest floor:** turn on "Stones, logs and plants" in the panel "Forest floor". New: soil around the roots, debris on some trunks, low plants, twigs and piles of branches. Is it enough, or too much?
- [ ] **Bark of Douglas-fir:** does the pale lichen repeat too visibly, every 8 m?
- [ ] **Overlapping branches at the trunk:** are they good enough up close?
- [ ] **Newest shapes.** Each has a number to turn. The [levers page](https://claude.ai/artifact/XwgWVHLsekgPdPWsHra1wo) has sliders for many others.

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

**On the laptop**
- [ ] **Shadow benchmark:** run the newest `understory-shadow-benchmark` in `understory-builds`, one .exe. Older ones lack "Slow" shadows and the dense stand. It says which shadows and how much forest floor a Steam Deck can afford.
- [ ] **Tree benchmark:** decides whether leaves stay cards on weak hardware, and whether far hills need a canopy layer. Make a new one with `package_benchmark.ps1 tree`.

The branch benchmark is done (2026-12-25): Potato is low enough for foliage on the Deck, Better isn't.

**Ales's own work: pictures and colours of leaves**
- [ ] Colours of the other seven species. Douglas-fir is set: 77 104 58 near the branch and 81 131 112 at the tips.
- [ ] Edited pictures. Steps are in `TREES.md`, "Pictures and colours of leaves". They go in `assets/tree_images/<species>/`, which doesn't exist until the first one is saved. Exported copies are in `assets/experiments/tree_images`, which git ignores.
- Then `cargo run --release -p baker trees assets`, and commit the `.trees` files with them, because the pictures end up there.
- "Save all species" in the "Leaf colours" panel overwrites `assets/leaf_colors.txt`, also from an old game that is still open.

## Build next

**Trees, in the agreed order**

1. **Finish the crooked limbs and the roots on slopes** that aren't committed yet.
2. **Put the ten Douglas-firs into the forest**, once Ales has judged them. The renderer can't draw them next to other species and dead trees yet, and doesn't bend their branches by wind and shade (`pull`). Their files become part of the `.trees` files. Then delete the lab fir.
3. **The other species** with shared branches and lab twigs. Suggested order: western hemlock and silver fir, then noble fir and mountain hemlock. Redcedar needs a twig of scales, and broadleaf trees need leaves of their own: the lab can't make either yet.
4. **Far-away pictures** made from the middle model instead of the near one. Trees with shared branches already make theirs from their closest level.
5. **A denser forest.** Now there is one tree at most per 8 x 8 m, about 100 per hectare. Idea: 0 to 4 per square, in clumps, some very close together. Things that depend on one per square: `Around` and `shade` in `forest.rs`, the blocks of 64 trees, `MAX_TREES`, and the test that trunks never touch.
6. **Giants:** 15 to 20 Douglas-firs near 16 ft (4.9 m) across on the whole map, on low, moist, deep soil that hasn't burned for long.
7. **Wind from the land:** often calm, strong on ridges, weak in valleys. `exposure` in `forest.rs` is a start. The wind that moves trees is the same everywhere now, from the southwest.

**Asked for by Ales, without a place in that order**
- **Moss only on stones and large wood**, and large moss and lichen only in very wet places. The ground still has moss on soil. This answers "more or less moss?" in `GROUND.md`. Planned by Claude: on a branch of its own, before step 2.
- **More old trees.** This changes the world.
- **More litter under old trees:** soil and leaning debris at the trunks are there now (2026-12-26), as part of "Stones, logs and plants". Still missing: more fallen branches and shed bark under the whole crown of old trees, and mounds in the test stands of "Trees", which only the real forest has.
- **Moss and lichen that hang** from old dead branches, by the same rule as above.
- **Light shafts**, through the shadow maps. In `DESIGN.md` for P4.

**Over budget**
- **Shadows in a dense stand on the Deck:** an estimated 14 ms of 5.0 with "Soft". "Slow" takes 29% of that on the reference PC, which would be about 4 ms. The laptop has to confirm it: P2 ends with a decision about Deck performance.
- **Best** is over the foliage budget right beside an 18 m fir on the reference PC (4.53 of 4.0 ms). It is meant for faster PCs. Idea: leave out twigs by the spray and not only by the limb, before the vertex shader.
- **Render preparation with shadows on:** single frames take up to 1.35 of 1.0 ms of CPU time. The average is 0.8.

**Missing from P2:** the settings parity test. `DESIGN.md` has it as a must from P2 on: fixed viewpoints at every setting, compared automatically.

**Small, without a decision**
- Branches that sway right in front of the camera look smeared with smooth edges. The blend has to be told how the wind moves them.
- A finer picture of moss on stones: its strands are too large up close.
- Logs and rubble by the age of the stand.
- Red alder's last height from 1,080 to about 1,000 m. This changes the world.
- Umbrella-shaped young hemlocks and silver firs under 2 m in deep shade.
- More hemlock seedlings along fallen logs, once logs are part of the world.

**Known gaps:** young trees show small gaps along the trunk; old trees lean as much as young ones; far-away pictures can't lean towards the viewer; whole branches of the largest shared firs cover up to 23% less than their twigs; things on the ground end 77 m away, so far slopes look bare; the near models of the largest hemlocks are close to the limit of 16,000 triangles, which must not be raised.

## Someday

**After the big trees**
- More species: the list is in `TREES.md`, and the suggested order in `SPECIES.md`. Bigleaf maple is the largest gap.
- Shrubs and ground plants, water that can be seen, and ground textures.

**Trees**
- Shapes from Van Pelt's guide: the table is in `TREES.md`.
- Bark: light that follows its height map, a worn side on trees that lean, moss and charcoal by height, and bark of their own for the other species.
- A canopy layer for far hills, if the laptop needs it.
- Welded branches for big maples.

**Ideas without a place in the plan**
- Game trails and clear, level ground, made once from the map. There is a prototype picture: `C:\dev\understory-maps\trails-preview.png`.
- Snowfall, if it can be clean and cheap.
- One quality number that gives faster PCs the clearest picture. "Pixels may appear" is a start.

**Later phases:** P3 (full world) to P7 (release) are in `DESIGN.md`, "Roadmap" and "Feature list". The questions at its end are mostly answered right below them. Still open there: the final title.

## Good to know

- `git stash` holds an unfinished removal of the forest roads. Ales decided to keep the roads. Don't apply it, and don't drop it without asking.
- Start the game with `cargo run --release -p game`. Without `-p game`, cargo doesn't know which program to run.
- If a large push ends with "the remote end hung up" or 401 although `gh auth status` is fine, this worked: `git -c http.postBuffer=209715200 push origin main`.
- The game can't be rebuilt in `target` while it is open. Set `CARGO_TARGET_DIR` to another folder to build next to a running game.
- Ales edits files too, so check `git diff` before committing.
- In WSL, run the crates `render`, `game`, `sim` and `baker`.
