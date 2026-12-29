# Where things stand, and the to-do list

Updated on 2026-12-28. Read it after `CLAUDE.md`. **This is the one list of what is open.** Other documents explain the details, and where they disagree with this list about what is open, this list counts. Delete a line when it is done; the changelog keeps the history.

- [Decide](#decide): questions only Ales can answer
- [Test](#test): things to look at or run
- [Build next](#build-next): work in the agreed order
- [Someday](#someday): agreed or suggested, but not scheduled

## In short

- **P1 (ground):** its exit test is met.
- **P2 (forest):** in progress. Eight species cover the whole world: about 4 million trees in the canopy, and smaller ones below them around the camera, shaped by wind and light. Without shadows they take about 3 ms of the 4.0 ms for foliage at 1080p on the reference PC, seen from inside the forest. Soft shadows are on when the game starts.
- **Denser forest merged into `main` on 2026-12-26,** by Ales's decision, although two things are still missing: see step 5 of [Build next](#build-next).
- **Merged into `main` on 2026-12-27:** `feat/slope-trunks`, with `feat/plant-cover`, `feat/crooked-sticks` and `feat/rough-trunks` below it.
- **Merged into `main` on 2026-12-26:** `feat/tonight`, with everything that was finished. Not in it: `feat/rock-kinds` with `feat/moss-ground` inside it (another session).
- **Merged into `main` on 2026-12-28:** `feat/daylight`, with everything of the plant lab below it.
- **Merged into `main` on 2026-12-28, too:** `feat/shadow-parity`: the quality chooses the shadows, and "Slow" and "Fast" look like "Real sun". And `feat/skip-hidden-trees` below it: the GPU leaves out trees and branches that are behind others. Foliage is within its budget at the full 1920 x 1080 in all ten places measured.
- **Merged into `main` on 2026-12-28, too:** `feat/hemlock-twigs`: western hemlocks with Ales's twig, and one test program for the laptop.
- **The game as one program:** `tools/harness/package_benchmark.ps1 game` makes it, for PCs without the source code.
- **Merged into `main` on 2026-12-27, too:** `feat/lab-firs-in-forest`. The living Douglas-firs of the forest have twigs from the lab.

## For a new session

**Start here: `main`.** `feat/daylight` was merged into it on 2026-12-28, with `feat/plant-lab`, `feat/shared-branch-lists`, `feat/branch-light` and `feat/litter-blanket` inside. So it has the new light, the shrubs from the plant lab, and 20 more species in the lab. Make a new branch for the next change.

**The picture size is 100% of the window** since 2026-12-28, as Ales decided. One question from then is still open: are the pictures on plants and trees (textures) meant to get sharper, too?

Ales has judged and likes: sword ferns with their normal maps, walking and crouching, the smooth reflections of low plants, and far trees. Not judged yet: the blanket of litter (off by default).

**Next, in the order Ales chose:**
1. **The other plants from the plant lab into the game.** **All of them are in since 2026-12-28**, thinleaf huckleberry last. Berries are still missing. For another plant from the lab, `tools/baker/src/shrubs.rs` grows salal as the lab does, and is the pattern to follow: single leaves outside, cards with many leaves inside. `sprays.rs` is the pattern for many small leaves in two rows, `grape.rs` for leaves made of leaflets with lobes, and `huckleberry.rs` for a few thousand leaves on side twigs, in several forms that share pictures.
2. **Western hemlock in the forest, with Ales's twig:** in `main` since 2026-12-28, with its file (21 MB). Ales: good for a first draft (2026-12-29). Next is silver fir, whose old branches stand out most now. The renderer has no room for a third species: [why](TREES.md#the-next-species-with-lab-twigs).
3. Noted for later: one layer of dirt on everything (`GROUND.md`), and proper rocks and rivers, which Ales looks forward to.

**One tree species stood out as wrong** when Ales flew over the forest on 2026-12-27. Ales doesn't know which one it is. To find out, stand next to one and look at "Trees" in the debug panels, or show Ales pictures of all eight.

**Good to know:**

- **When a recipe arrives:** replace the part "twig" (or "tree") in `tools/twig_lab/recipes/<species>_tree.json`, and the same text in `KINDS` in `tools/twig_lab/index.html`. Then open the page through a local web server with `#check` and with `#treecheck` at the end of the address: `data-check` on the page must say "all fine".
- **The plant lab tests itself, too:** open `tools/plant_lab/index.html#check`. When a recipe arrives, put it into `tools/plant_lab/recipes/<plant>.json` and make it the first starting point in `KINDS`. The check compares those files only when the page comes from a local web server. **It has one remark today:** "Average: Fronds is 24", because Ales's fern has one more than the measured averages of 11 to 23. Anything else is new.
- **`floor.trees` has to be baked again** after changes to ferns or anything else on the floor: `cargo run --release -p baker floor <another folder>`, then replace the link in `assets/experiments`. An older file doesn't fit the game on `feat/plant-lab`, because models were added.
- **The forest floor has 72 models, of at most 84** (`MAX_MODELS` in `crates/render/src/trees.rs`). A tree has room for numbers up to 127, but more than 84 cost 0.1 ms of culling. `feat/rock-kinds` still has the old limit of 64 and the old layout of `look`: take the shaders and `tree_bytes` from `feat/plant-lab` when merging. A test compares the shaders with the limit.
- **Files in `assets/experiments/` may be hard links:** worktrees share them with the main folder, so writing into one changes it everywhere. Delete the link in the worktree first, or bake into another folder.
- **Only one of those files is in the repository:** `douglas_firs_twigs.branches`. Each new version adds about 28 MB to the history for good, so commit it only when a species is finished, and ask Ales first.
- **To bake it, use the right lab file:** `C:\dev\understory-handoff\branch-light\lab_twigs.branches` (100 MB). The one in `assets/experiments` (69 MB) is older and has no light pictures: with it, close twigs lose their light and shade, and nothing warns you. That happened once on 2026-12-27. Copy the right one into an empty folder and run `baker branches <that folder>`. The result must be about 27.8 MB, not 26.9. Both lab files come from the button in the lab's "Whole tree" and are only on Ales's PC.
- **Helper scripts** are in `C:\dev\understory-handoff\kit`, not in the repository. `fast-check.sh` runs all checks at once, `quick-bench.sh` measures the young firs in a minute, `memory-and-pictures.ps1` shows memory and saves pictures, and `sum4.py` puts benchmark logs side by side. `kit\pictures` takes pictures from fixed places and compares them, with a `README.md`. `HANDOFF.md` beside it is about the work of 2026-12-26, and is used up.
- **Foliage at the full 1920 x 1080, with hidden trees left out** (in `main`; RX 6600 XT, soft shadows, budget 4.0 ms): 3.45 among young firs, 3.66 to 3.74 at salal in the sun, which is the worst of ten views. Before: 4.8 and up to 5.4. **CPU render prep is still close to its limit,** 0.95 to 0.98 of 1.0. Report misses, and never change the budget.
- **The parity test** fails 15 of 126 comparisons: nine of "No shadows", and six where one person is hidden or not ("Better", "Potato", "usual PC", 960 x 600, and twice the weak PC). More than that is new. Settings with other shadows may differ by 15 steps per block, all others by 10 (Ales, 2026-12-28).
- **Leave alone:** `git stash` (code to remove the forest roads), `assets/tree_images/`, `assets/leaf_colors.txt`, and `feat/rock-kinds`, which another session works on.

## Decide

These hold up the most work:

| Question | Suggested | What waits for it |
| --- | --- | --- |
| How dark is the shade? Shadows belong to the quality since 2026-12-28, as you decided: Best has "Real sun", Better "Fast", Potato "Slow" | As it is | The settings for the Deck |
| How should every tree species look? **This comes first**, as Ales decided on 2026-12-26. Both labs have the species in a list at the top: see [Test](#test) | Western hemlock's twig is done and in the forest. Next silver fir: with Douglas-fir those are most of our forest | Their final recipes and bark, and putting them into the forest |
| May the Deck leave out the largest size of every tree picture? Ales wants good shade there more than the newest effects | Yes | Memory on the Deck |
| How should the shrubs look? The plant lab has four, see [Test](#test). All are in the game, with Ales's recipes | Ales's judgement in the game | New models of shrubs |
| Do the six lab conifers go once their needles and branch angles are used for the real models? | Yes | Cleaning up |

**Forest floor** (background in `GROUND.md`)
- Does the new ground stay? It is always on, and costs 0.29 to 0.38 of 1.0 ms without shadows. Suggested: yes. Its green is gone since 2026-12-27, as you asked.
- Are the shares and patches of the 15 low plants right? Suggested: keep them until you have walked through. See `GROUND_PLANTS.md`.
- Colours of dead wood: nearly white when dry, dark grey when wet. Right like this?
- **The blanket of litter** (`feat/litter-blanket`): does it look right, and should it be on by default? See "A blanket of litter" in `GROUND.md`.
- Do logs and boulders block the player? Large ones do, and wet ones are slippery (Ales, 2026-12-27). Small ones: suggested no. They need shapes for physics, and trails need gaps.
- Today's plants, or evolved ones? Suggested: today's.

**Light and settings**
- **How bright, how contrasty, how green?** (`feat/daylight`) The sliders are in the panels "Exposure" and "Shadows". Claude chose all their values from pictures.
- **All strengths of light and shade are at 1, and all shadow maps have 1024 pixels** (Ales, 2026-12-28).
- **Foliage is within its budget at the full 1920 x 1080** since hidden trees are left out (in `main`): 3.74 of 4.0 ms at worst. So the game draws at 100% of the window again. The numbers in this paragraph and the table are from before that: 4.71 among young firs, and 3.91 at 85% size. **CPU render prep is close to its limit:** 0.96 to 0.98 of 1.0 ms. The first two rows below are done. What each way to save foliage brought before that, on average over those four places, in ms:

  | What | Foliage | What one sees |
  | --- | --- | --- |
  | Floor plants in two passes, depths first (`depth_first` in `floor.rs`) | -0.74 | Nothing: as different as two runs of the same game |
  | 85% of the pixels each way, with smooth edges | -0.74 | Slightly softer |
  | 75% | -1.21 | Softer |
  | "Potato" branches on young firs | -0.31, and -1.0 among young firs | Coarser branches from closer by |
  | No shade below plants on anything | -0.23 | No dark below plants |
  | Simpler floor plants from 8 m instead of 13, gone from 45 m instead of 65 | -0.16 | Plants change closer by |
  | Every twig up to 15 m instead of 30 | 0 | |

  All plants and things on the floor together cost 1.4, young trees below the canopy 0.2, large trees 3.0.
- **The sky lights the forest now** (`feat/sky-light`). Ales compared 1, 1.5 and 2 for "light of the sky" and keeps 1.
- **Leaves, wood and stones reflect the sky now** (`feat/sky-reflection`), as Ales wanted: in photos of the area, the tops of things that see the sky are markedly paler. The strength is 1 now; it was 2.4 before the new light. The ground is still matt.
- Smooth edges take 20% of the new picture where things move. 30% is sharper, but shows dots in trees that fade. Suggested: keep 20%.
- The parity test finds 15 of 126 comparisons outside its limits. "No shadows" fails everywhere, because the forest gets far too light. "Fast" and "Slow" pass since they have the twigs of near trees: see [PARITY.md](PARITY.md).

**Trees**
- Which shapes from Van Pelt's guide come first? Suggested in `TREES.md`: a real age for every tree, then tufts of branches on bare trunks, then vigour, then an ancient redcedar.
- May the denser forest and the giants (steps 5 and 6 of [Build next](#build-next)) come before the leaf pictures? They don't depend on them.

**Story and world**
- Which vault sites and which power station are the real ones? `cargo run --release -p game -- --sites` prints the list, and the "Vault sites" panel flies to each. The letters changed several times, so older notes about them are void.
- Are the 33 added species confirmed? The [story document](https://claude.ai/artifact/AdKFPMVDBX4XggxumoJfzo) marks them "Decided", but older notes say they wait for a yes or no.
- The premise and the dates of the scout waves: to be discussed once the technical work is done down to shrubs. The story document has 11 open questions, many rows marked "Suggested", and an empty table of the eight waves. Its first two questions affect the most: what sets the viable vault apart, and what varies about the vaults between games?

**Project**
- Move "Current phase" in `CLAUDE.md` from P1 to P2?

**Decided on 2026-12-26**
- **Shadows:** always on while testing, and soft, unless there is a good reason. "Off" is only for tests that need it, such as measuring what shadows cost.
- **Mist:** on when testing mornings or very humid air, about 1000 m of visibility. Otherwise off, until there is weather.
- **Darker ground:** fine for now.
- **Denser forest:** yes, about 440 living trees per hectare. Merged on 2026-12-26. Small hemlocks and silver firs still need bare lower trunks, and shadows have to fit. Simpler models may start closer to the camera to pay for it, because they stand out less among so many trees.
- **Plant cover:** 27% on average instead of 52%, as in the eight measured plots. In `main`. The dead material on the ground follows how much the plants around it shed.
- **Shadows belong to the quality:** "Real sun" to Best, "Fast" to Better, "Slow" to Potato (Ales, 2026-12-28; `shadows::of_quality`). Best is over the foliage budget of the reference PC, which it isn't meant for: 4.57 of 4.0 ms among young firs and 4.44 beside a young hemlock (`--quality-benchmark`, 2026-12-28). The 4.03 ms that Ales decided with were "Real sun" with the branches of Better. The budget stays.

## Test

**In the game**
- [x] **Far plants** (`feat/daylight`): Ales, 2026-12-28: 85% size looks good (82% since then, at the request of Ales), blobs match, and ferns 20 to 35 m away look good enough for now.
- [ ] **The new light** (`feat/daylight`): walk from an open slope into dense forest and back. Does the picture get brighter evenly, without a jump? Look below salal, ferns and young firs: is it dark enough? Look towards the sun through ferns and branches: do they glow, but not too much? Does the shade below plants show an edge about 17 m away? The switch in the panel "Exposure" shows light as it is.
- [ ] **Smooth edges:** the checkbox in the panel "Camera". Leaves in the wind should be sharp now. Walk and turn: does anything smear, flicker or show dots?
- [ ] **Light shafts:** turn on shadows, then the checkbox in the panel "Mist", and look towards the sun. Try 1000 m of visibility.
- [ ] **Flared bases** on slopes and on level ground, and the crooked limbs of the oldest firs.
- [ ] **Douglas-firs with lab twigs in the forest** (in `main`): walk up to firs of all sizes. "Quality" in "Trees" switches between Best, Better and Potato, now for the real forest too. To compare: "All sizes", then "Lab twigs", "Own twigs" and "Old firs".
- [ ] **Dense stands** (`feat/branch-light`): walk through young firs. Do branches change too visibly 2 m away? The slider "m of detail in the densest stands" in "Trees" moves it. In sunlight, long branches look blurry there.
- [ ] **Blanket of litter** (`feat/litter-blanket`): `cargo run --release -p game -- --litter`, then turn on "Stones, logs and plants" in the panel "Forest floor". Do mounds look natural, and does it look like twigs and not like a printed carpet? Watch for a visible edge about 30 m away.
- [ ] **Fuller cards of the western hemlocks** (`fix/fuller-branch-cards`): Ales, 2026-12-29: good for a first draft, but the cards of whole branches looked bare. They are fuller now. Look at hemlocks 5 to 30 m away: full enough, and do needles still look like needles? "Potato" shows the cards closest. The Douglas-firs could get the same: see `thicker` in `SHARED`.
- [x] **Shadows** of Best, Better and Potato: approved by Ales on 2026-12-28.
- [ ] **Sword ferns** (`feat/plant-lab`): turn on "Stones, logs and plants" in the panel "Forest floor" and walk. Are there enough large ones in old, wet forest, and too many anywhere? Are giants (up to 2 m high) rare enough? Do half ferns sit on trunks and rocks, or float? Shares are in `fern` in `crates/game/src/floor.rs`, shapes in the recipes.
- [x] **Far trees** (`feat/plant-lab`): Ales flew over them on 2026-12-27: "very close to seamless". One species still needs work, mostly on its foliage, which is Ales's part. How strong the shade is: `STRENGTH` in `crates/render/src/self_shade.rs`, then bake `douglas_firs_twigs.branches` again.
- [ ] **Walking and low plants** (`feat/plant-lab`): F walks or flies, C crouches, lies down and stands up. Do the heights and speeds feel right (`Posture` in `crates/game/src/fly_camera.rs`)? Do salal, huckleberry and oxalis look better without hard bright triangles, or is oxalis too pale at a low angle?
- [ ] **Sharp ferns** (`feat/plant-lab`): press F to walk and C to crouch beside a sword fern. Do you still see polygons? Then walk back to about 15 m: does the change to the simpler fern show? How strong the groove is: `leans` in `paint` in `tools/baker/src/ferns.rs`. If you like it, the other plants can get the same.
- [ ] **Salal in the game** (`feat/plant-lab`): walk (F) to 6825, 6828 for a sunny patch or 11256, 3737 for big thickets. Since 2026-12-28, cards are only deep inside big thickets: are any still visible? Are there too many or too few thickets (4% of all plants)?
- [ ] **Reflections that things hide** (`feat/daylight`): walk through salal and ferns. Is the grey veil gone, and is there still enough sheen on leaves that see the sky? Does the sheen change visibly about 14 to 19 m away? Slider: "reflections of the sky" in "Shadows".
- [ ] **Wind at the forest floor** (`feat/daylight`): is a fifth of the trees' wind calm enough? The slider is in the panel "Forest floor"; `WIND_BELOW` in `crates/game/src/floor.rs` is where it starts.
- [ ] **Oregon grape** (`feat/daylight`): walk to 7008, 8315 or 2264, 6714. Do leaves look right, also on upright stems? Four numbers are Claude's: more lobes and sweep towards the tip, yellow points, and how much the number of leaflets differs. Foliage at "Salal in the sun" is 4.09 ms with it, over the budget of 4.0 (3.99 before).
- [ ] **Red huckleberry** (`feat/daylight`): walk to 14270, 6719 for one on the ground, and 14304, 11202 for one on a log. Do the sheets sag and tilt enough (second recipe: "Sheets sag" 21, "Sheets tilt differently" 16)? Is the green right in shade? Are there too many or too few?
- [ ] **Shine of salal and sword ferns** (`feat/daylight`): walk to 829, 2214 and look down at both in patches of sun. Are 0.5 for salal and 0.41 for ferns right, and does it matter that the shine ends about 13 m away?
- [ ] **Edges of salal leaves** (`feat/daylight`): press F to walk and C to crouch beside salal, at 6825, 6828 for example. Do the edges catch the light, and are the waves calm enough? The edge, its line and the waves have sliders in the plant lab, in "Broad leaf".
- [ ] **20 new plants in the plant lab** (`feat/daylight`): open `tools/plant_lab/index.html` and go through them. The recipes are Claude's first versions. Change what is wrong and send the recipe, as with the shrubs. Only finished ones go into the game.
- [ ] **Thinleaf huckleberry** (`feat/daylight`): walk to 6997, 8315 for the usual form, 7006, 8487 for full sun and 7005, 8393 for deep shade. Are there too many of one form? Is the green too blue in shade? In the lab, look at "Full sun" and "Full shade": their numbers are Claude's, on top of Ales's new recipe.
- [ ] **The plant lab** (`feat/plant-lab`): open `tools/plant_lab/index.html` in a browser, and pick a plant at the top. Are stems, leaves and colours right? Send the text from "Recipe" when one is. What it can't do yet is in [UNDERGROWTH_SPECIES.md](UNDERGROWTH_SPECIES.md#the-plant-lab).
- [ ] **Species in the labs:** open `tools/twig_lab/index.html` and `tools/texture_lab/index.html` in a browser, and pick a species at the top. Changes stay in that browser until you save a file. Limits: trees of at most 12 m, and no redcedar, red alder or vine maple in the branch lab.
- [ ] **Six draft conifers in the game:** "Trees", in the list beside "from the tree lab". Facts are in `SPECIES.md`.
- [ ] **Forest floor:** turn on "Stones, logs and plants" in the panel "Forest floor". New: 15 real low plants, dead wood as in measured forests, fallen limbs, and moss on stones only where it is wet. Is it enough, or too much?
- [ ] **Crooked sticks** (`feat/crooked-sticks`): crouch beside a pile of branches and look at it from the side. Are they bent enough, or too much? `BEND` in `tools/baker/src/floor.rs`.
- [ ] **Bumps on trunks** (`feat/rough-trunks`): look up along a thick trunk with the sky behind it. Is it uneven enough? `BUMP_TILT` and `BUMP_LONG` in `tools/baker/src/trees.rs`, and `LUMPS` for the small interruptions.
- [ ] **Bellies and dirt** (`feat/slope-trunks`): on a steep slope, look at a fir of 15 to 25 m from the side. Is the belly at the right height, and large enough now? Does the russet climb high enough? `BELLY`, `DIRT_HIGH` and `DIRT` in `crates/render/src/trees.wgsl`. Firs with buttresses have none, as Ales has seen on real ones.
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
- [x] **All benchmarks in one program:** done on 2026-12-29, on battery (commit 95fd29f, log in `understory-handoff\kept`). For the next one, `tools/harness/package_benchmark.ps1` makes `understory-laptop-test-<commit>.exe`.

What it says about a Steam Deck, all estimated, at 960 x 600:
- **Potato with "Slow" shadows fits the frame:** 21.5 to 29.6 of 33.3 ms on the GPU in four views. Better needs 35 to 41 ms, Best 39 to 46.
- **Foliage is over its budget anyway:** 9.9 to 16.0 of 8.0 ms with Potato. Everything on the forest floor is 3.3 to 6.3 of that. Without it, 6.6 to 9.7 are left.
- **Potato hardly helps in ordinary forest:** in "Low forest", foliage takes 16.0 ms with it and 16.2 with Better. It only makes trees nearby simpler.
- **Shadows are slightly over:** 5.3 to 6.2 of 5.0 ms with "Slow". "Fast" takes 14 to 16.
- Terrain (up to 2.7 of 2.0) and culling (up to 1.7 of 1.0) are over in some views.
- Leaves can stay cards: solid ones are 1.3 ms cheaper on the laptop inside the forest, and no cheaper over the treetops.
- Far hills seen from above the treetops cost 18.5 ms of foliage, so a flying camera would need a canopy layer. Players on the ground rarely see that.
- The laptop was slower during some views: the same work after drawing took 4.3 ms in one and 6.4 in another. So the numbers for "Low forest" and the stream are rather too high.

**Ales's own work: pictures and colours of leaves**
- [ ] Colours of the other seven species. Douglas-fir is set: 77 104 58 near the branch and 81 131 112 at the tips.
- [ ] Edited pictures. Steps are in `TREES.md`, "Pictures and colours of leaves". They go in `assets/tree_images/<species>/`, which doesn't exist until the first one is saved. Exported copies are in `assets/experiments/tree_images`, which git ignores.
- Then `cargo run --release -p baker trees assets`, and commit the `.trees` files with them, because the pictures end up there.
- "Save all species" in the "Leaf colours" panel overwrites `assets/leaf_colors.txt`, also from an old game that is still open.

## Build next

**Undergrowth by place:** built on `feat/undergrowth-map`, waits for Ales to judge it. Next: gaps between crowns and past fires instead of noise. See `UNDERGROWTH.md`.

**Trees, in the agreed order**

1. **27% plant cover:** in `main`, and Ales can still judge it. Still missing: broadleaf trees and shrubs that shed leaves of their own, and less undergrowth in deep shade.
2. **The ten Douglas-firs in the forest:** in `main` since 2026-12-27, with their file. Still open: delete the lab fir.
3. **The other species** with shared branches and lab twigs. Western hemlock is in `main` (2026-12-28). Then silver fir, then noble fir and mountain hemlock. Redcedar needs a twig of scales, and broadleaf trees need leaves of their own: the lab can't make either yet.
4. **Far-away pictures** made from the middle model instead of the near one. Trees with shared branches already make theirs from their closest level.
5. **What the denser forest still needs.** It is in `main`, with its sources in [FOREST_STRUCTURE.md](FOREST_STRUCTURE.md). Shadows take 3.4 to 3.8 of 2.5 ms with "Soft", so they need to get cheaper. Small hemlocks and silver firs need models that grew in shade, without branches near the ground.
6. **Giants:** 15 to 20 Douglas-firs near 16 ft (4.9 m) across on the whole map, on low, moist, deep soil that hasn't burned for long.
7. **Wind from the land:** often calm, strong on ridges, weak in valleys. `exposure` in `forest.rs` is a start. The wind that moves trees is the same everywhere now, from the southwest.

**Asked for by Ales, without a place in that order**
- **A bit of dirt on everything:** one layer for plants, trees and rocks, after they are placed and before the web of twigs. The memo is in [GROUND.md](GROUND.md#planned-a-bit-of-dirt-on-everything).
- **Big nurse logs:** built. Still missing: young hemlocks in rows on them, and a softer edge of the moss, which follows the triangles of the model.
- **Moss:** stones follow the wetness of the place now. Old logs still have the same moss everywhere, which needs models of dry logs.
- **Outlines of moss:** still smooth. Next: a ragged strip along mossy limbs that turns to the camera, and then small tufts on logs and stones, near the camera only.
- **Rain** should darken all dead wood, once there is weather.
- **More old trees.** This changes the world.
- **More litter under old trees:** soil and leaning debris at the trunks are there now (2026-12-26), as part of "Stones, logs and plants". Still missing: more fallen branches and shed bark under the whole crown of old trees, and mounds in the test stands of "Trees", which only the real forest has.
- **Moss and lichen that hang** from old dead branches: built, for the ten Douglas-firs with lab twigs. Still open: moss is very dark in shade, and mats of different thickness make steps. The slider "Moss and lichen" in "Trees" shows wetter places.

**Over budget**
- **"Real sun" in two full spots:** foliage 4.29 and 4.14 of 4.0 ms, and terrain 1.06 of 1.0 ms at one of them. Slightly over is accepted for foliage there. Stopping early in full shade was tried, and either adds grain or costs more than it saves: see the changelog of 2026-12-26. Simpler edges from 30 m on save 0.24 ms per frame in low forest (`feat/cheaper-real-sun`). The two spots weren't measured again since.
- **Shadows in a dense stand on the Deck:** an estimated 14 ms of 5.0 with "Soft". "Slow" takes 29% of that on the reference PC, which would be about 4 ms. The laptop has to confirm it: P2 ends with a decision about Deck performance.
- **Best** is over the foliage budget right beside an 18 m fir on the reference PC (4.53 of 4.0 ms). It is meant for faster PCs. Idea: leave out twigs by the spray and not only by the limb, before the vertex shader.

**Whole branches as pictures cost too much up close:** cut their cards to the outline of what they show, and draw the nearest first. Without that, less detail in dense stands doesn't save time: see `TREES.md`, step 8 of the plan for shared branches.

**Memory that could be saved** (from the new list in benchmark logs): "chosen trees" takes 46 MB, because every tree of the world has a place in the list of each of its three levels. A pool like the one for branches would need a small part of that.

**What the parity test found:** 960 x 600 hides one person more or less, probably because trees change to pictures sooner. See `PARITY.md`. Run it after every change to trees, plants, shadows or settings.

**Small, without a decision**
- Tops of small trees that sway sideways still smear a little with smooth edges.
- Low plants on slopes float a little, and queencup beadlily and deer fern look stiff: see `GROUND_PLANTS.md`.
- A finer picture of moss on stones: its strands are too large up close.
- Logs and rubble by the age of the stand.
- Red alder's last height from 1,080 to about 1,000 m. This changes the world.
- Umbrella-shaped young hemlocks and silver firs under 2 m in deep shade.
- More hemlock seedlings along fallen logs, once logs are part of the world.

**Known gaps:** young trees show small gaps along the trunk; old trees lean as much as young ones; far-away pictures can't lean towards the viewer; whole branches of the largest shared firs cover up to 23% less than their twigs; things on the ground end 77 m away, so far slopes look bare; the near models of the largest hemlocks are close to the limit of 16,000 triangles, which must not be raised.

## Someday

- **Finer debris on the ground,** after the undergrowth plants (Ales, 2026-12-28).

**After the big trees**
- More species: the list is in `TREES.md`, and the suggested order in `SPECIES.md`. Bigleaf maple is the largest gap.
- More shrubs, and water that can be seen.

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
