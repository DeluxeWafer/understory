# Where things stand, and the to-do list

Updated on 2026-12-31. Read it after `CLAUDE.md`. **This is the one list of what is open.** Other documents explain the details, and where they disagree with this list about what is open, this list counts. Delete a line when it is done; the changelog keeps the history. How the program fits together is in [ARCHITECTURE.md](ARCHITECTURE.md).

- [For a new session](#for-a-new-session): what to know before starting
- [Decide](#decide): questions only Ales can answer
- [Test](#test): things to look at or run
- [Build next](#build-next): work in the agreed order
- [Someday](#someday): agreed or suggested, but not scheduled

## In short

- **P1 (ground):** its exit test is met.
- **P2 (forest):** in progress. Eight species cover the whole world: about 4 million trees in the canopy, and smaller ones below them around the camera. Douglas-firs and western hemlocks have twigs from the lab. All shrubs from Ales's recipes are in.
- **Reference PC:** foliage is within its budget in the benchmark with Better, 3.62 of 4.0 ms at worst at 1920 x 1080. **At the densest places it is over:** 4.41 at (14341, 3826), and 4.08 and 4.21 at two others. With the layered floor it was so before the plants of 2026-12-31 too: 4.46, 3.96 and 4.02. With broken logs (`feat/broken-logs`) the densest view is 4.08, and was 4.05 the same hour without them. Why that is less than the 4.41 of earlier is not known. With conditions (`feat/floor-conditions`) it is 4.07, and was 4.04 the same hour without them. With seven plants refitted to wet and dry ground (same branch) it is 4.11, and was 4.05. With moss (`feat/floor-moss`) it is 4.13 to 4.15, and was 4.12 to 4.13 without. **Terrain is over with Better, too, since moss:** 1.02 of 1.0 ms beside a stream (0.95 before) and among hemlock logs (0.94), and with Best 1.49 beside a stream (1.39). CPU render prep is 0.81 to 0.83 of 1.0 ms with Better (in the benchmark 1.03 to 1.04 since the afternoon of 2026-12-31, also with older versions: measure again after a restart of the PC), without wgpu's checks of indirect draw calls.
- **Steam Deck, estimated:** the whole frame fits with Potato, but foliage alone is over its budget. See [What the laptop says](#what-the-laptop-says-about-a-steam-deck).
- **Everything is in `main`,** also `feat/lab-ground` with the floor in layers, its new twig files and the plan for the next floor since 2026-12-31, except `feat/rock-kinds` with `feat/moss-ground` inside it, which stays unmerged as a source for later.

## For a new session

Start from `main`, with a new branch.

**Next, in the order Ales chose (2026-12-29):**
1. **Ground plants:** every species of the plant lab is in the game since 2026-12-29. **Vine maple** has Ales's recipe. **The 14 low plants** have the lab's "Usual" ones, which are Claude's first versions: Ales walked through on 2026-12-30, had all but oxalis made 30% darker and a little bluer, and finds them sufficient for now. He wants a botanist to look at them. A better recipe replaces the file in `tools/plant_lab/recipes`, and then `baker floor` makes the models again, without new code. Berries and flowers are missing. `shrubs.rs`, `sprays.rs`, `grape.rs`, `huckleberry.rs`, `rhododendron.rs` and `devils_club.rs` in the baker are patterns to follow. **Mind the room:** the forest floor uses 76 of 84 models (`MAX_MODELS` in `crates/render/src/forest.rs`), and debris and rocks need some, too. No recipe is waiting.
2. **Ground debris:** the forest floor is built anew **in layers, as a prototype that is off by default** (`feat/lab-ground`, which contains `feat/stick-physics`): `--lab-ground`, or the checkbox under "Foliage and debris". Trees, rocks and logs, large plants, sticks, blanket of litter, low plants: each layer makes room for those before it. The usual ground is one solid brown on purpose. Ales walks through it next. After that: hanging lichen, larger stones, tuning the seven places in the lab, and making it the usual floor. See [GROUND.md](GROUND.md#the-forest-floor-in-layers-a-prototype). **Ales is cataloguing real ground cover** by altitude, slope, moisture and depth of soil (since 2026-12-30). Wait for that before tuning where each kind of ground lies. **The next version is planned and approved, and its data is together** (2026-12-31): begin with [FLOOR_PLAN.md, "Start here"](FLOOR_PLAN.md#start-here). Its first step, broken logs, is built on `feat/broken-logs`. Ales finds it good for this first layer (2026-12-31), and it waits to be merged. After merging, bake `floor.trees` again: `cargo run --release -p baker floor assets/experiments`. Its second step, [conditions](GROUND.md#conditions-what-a-place-is-like), is built on `feat/floor-conditions`, which starts from there: one dampness for everything but plants and trees, history, and the species of trees nearby. Its third step, [litter from fall and rot](GROUND.md#litter-from-fall-and-rot), is built on `feat/litter-fall-and-rot`, which starts from there. Ales hasn't judged those two yet. It needs `tools/ground_lab/export.ps1` and `baker ground` on every PC, and older versions of the game can't read the new file. Next: moss on still ground, which takes its share from litter and wood.
3. **Pacific silver fir,** whose old branches stand out most now. The renderer has no room for a third species with shared branches yet: [why](TREES.md#the-next-species-with-lab-twigs).
4. Later: one layer of dirt on everything ([GROUND.md](GROUND.md#planned-a-bit-of-dirt-on-everything)), and proper rocks and rivers, which Ales looks forward to. Riverbanks may need little: see [GROUND.md](GROUND.md#riverbanks-an-idea).

**Leave alone:** `git stash` (code to remove the forest roads, which Ales decided to keep: don't apply it, and don't drop it without asking), `assets/tree_images/`, `assets/leaf_colors.txt`, and `feat/rock-kinds`. Ales edits files too, so check `git diff` before committing.

**When a recipe arrives:**
- **Twig lab:** replace the part "twig" (or "tree") in `tools/twig_lab/recipes/<species>_tree.json`, and the same text in `KINDS` in `tools/twig_lab/index.html`. Open the page through a local web server with `#check` and with `#treecheck` at the end of the address: `data-check` on the page must say "all fine".
- **Plant lab:** put it into `tools/plant_lab/recipes/<plant>.json`, and make it the first starting point in `KINDS`. Then open `index.html#check` the same way: only through a web server does it compare the files. It has one remark today, "Average: Fronds is 24". Anything else is new.

- **Ground lab:** put it into `tools/ground_lab/recipes/<place>.json`, and the same numbers in `KINDS` in `index.html`. Then open it with `#check` through a web server. It must say "all fine, with 8 files". That takes minutes; `#check=0` to `#check=6` test one place each and can run side by side.

**Baking.** What to bake after which change is in [ARCHITECTURE.md](ARCHITECTURE.md#from-a-lab-to-the-game).
- **Use the right lab file for Douglas-firs:** `C:\dev\understory-handoff\branch-light\lab_twigs.branches` (100 MB). The one in `assets/experiments` (69 MB) is older and has no light pictures: with it, close twigs lose their light and shade, and nothing warns you. Copy the right one into an empty folder and run `baker branches <that folder> douglas_firs`. The result must be about 28.2 MB. **For western hemlocks** it is `western_hemlock_lab_twigs.branches` in the same folder (66 MB), copied as `western_hemlock.branches`, and the result has 21.6 MB, not 22.2. These lab files are only on Ales's PC.
- **The two `_twigs.branches` files are in the repository,** and every new version stays in its history for good. Commit one only when a species is finished, and ask Ales first.
- **Taking something from `feat/rock-kinds`:** copy single parts by hand, don't merge it. It still has the old limit of 64 models and the old layout of `look`. In the renderer of today, `Ground` is in `heights.rs`, `View` in `view.rs`, `MAX_MODELS` and `tree_bytes` in `forest.rs`. Bake `floor.trees` again afterwards.

**What is normal:** the parity test fails 15 to 17 of 126 comparisons: nine of "No shadows", six where one person is hidden or not, and up to two that are right at their limit (light in blocks, at 960 x 600 beside a stream and with the weak PC among the lab firs). Anything else is new. See [PARITY.md](PARITY.md).

**Helper scripts** are in `C:\dev\understory-handoff\kit`, not in the repository. `fast-check.sh` runs all checks at once, `quick-bench.sh` measures the young firs in a minute, `memory-and-pictures.ps1` shows memory and saves pictures, and `sum4.py` puts benchmark logs side by side. `kit\pictures` takes pictures from fixed places and compares them, with a `README.md`.

**Building:**
- The game can't be rebuilt in `target` while it is open. Set `CARGO_TARGET_DIR` to another folder to build next to a running game.
- `tools/harness/window_test.ps1` fails six or seven checks per run on `main` too: it expects the flat green sky of the first version, and a game that has nothing to do when minimised. Its checks of the menu pass. It has to be brought up to date.
- In WSL, run the crates `render`, `game`, `sim` and `baker`.
- If a large push ends with "the remote end hung up" or 401 although `gh auth status` is fine, this worked: `git -c http.postBuffer=209715200 push origin main`.

## Decide

These hold up the most work:

| Question | Suggested | What waits for it |
| --- | --- | --- |
| What comes first: less foliage on the Deck, or silver fir? Foliage takes up to twice its budget there (estimated) | The first step for the Deck and render prep without wgpu's check are built. Silver fir comes after ground plants and debris: see [AUDIT.md](AUDIT.md#suggested-order) | The order of the next work |
| May trees become pictures even sooner on the Deck? `FOLLOWS_ROWS` in `forest_data.rs` is 0.3. At 0.6, "Low forest" gets another 8% of foliage cheaper, and one person among the lab firs gets hidden | Look at both, then decide | Foliage on the Deck |
| May start-up use more than 2 threads? That nearly halves planting, 24 to about 13 s. The rule of 2 is meant for playing | Yes, only while the first forest loads | Faster starts |
| How should every tree species look? Both labs have the species in a list at the top | Silver fir first: with Douglas-fir and hemlock those are most of our forest | Final recipes and bark, and putting them into the forest |
| May the Deck leave out the largest size of every tree picture? Ales wants good shade there more than the newest effects | Yes | Memory on the Deck |
| Are the shrubs right, now that all are in the game? | Ales's judgement | New models of shrubs |
| Do the six lab conifers go once their needles and branch angles are used for the real models? The lab fir goes too | Yes | Cleaning up |

**Forest floor** (background in `GROUND.md`)
- **How does snow lie?** That it does is decided. Open: how deep, whether it hides the floor for months as in reality, and how it slows walking. See [FLOOR_PLAN.md](FLOOR_PLAN.md#snow).
- **Which 5 to 10 photos of ordinary forest are the target?** The new floor gets compared with them.
- Colours of dead wood: nearly white when dry, dark grey when wet. Right like this?
- Do logs and boulders block the player? Large ones do, and wet ones are slippery (Ales, 2026-12-27). Small ones: suggested no. They need shapes for physics, and trails need gaps.
- Today's plants, or evolved ones? Suggested: today's.
- Pictures of the floor: all plants of `main` stay. May the six pictures of rock from `feat/rock-kinds` wait for the formations? Suggested: yes, because the stones of `main` use only one, and more would cost memory for nothing.

**Light and settings**
- How bright, how contrasty, how green? The sliders are in the menu under "Lighting". Claude chose their values from pictures.
- Are the pictures on plants and trees (textures) meant to get sharper, too, now that the game draws at 100% of the window?
- Smooth edges take 20% of the new picture where things move. 30% is sharper, but shows dots in trees that fade. Suggested: keep 20%.

**Trees**
- Which shapes from Van Pelt's guide come first? Suggested in `TREES.md`: a real age for every tree, then tufts of branches on bare trunks, then vigour, then an ancient redcedar.
- May the denser forest and the giants (steps 5 and 6 of [Build next](#build-next)) come before the leaf pictures? They don't depend on them.

**Story and world**
- Which vault sites and which power station are the real ones? `cargo run --release -p game -- --sites` prints the list, and "Vault sites" in the menu under "World" flies to each. The letters changed several times, so older notes about them are void.
- Are the 33 added species confirmed? The [story document](https://claude.ai/artifact/AdKFPMVDBX4XggxumoJfzo) marks them "Decided", but older notes say they wait for a yes or no.
- The premise and the dates of the scout waves: to be discussed once the technical work is done down to shrubs. The story document has 11 open questions, many rows marked "Suggested", and an empty table of the eight waves. Its first two questions affect the most: what sets the viable vault apart, and what varies about the vaults between games?

**Already decided, and still in force**
- **`feat/rock-kinds` isn't merged as a whole** (Ales, 2026-12-29). The stones and their rule for moss stay as in `main`, and so do the benchmarks and the menu. The look of its bare ground is preferred, without moss, and comes with finer debris. Its notes are in [GROUND.md](GROUND.md#stone-a-project-of-its-own).
- **Quality chooses the shadows:** "Real sun" for Best, "Fast" for Better, "Slow" for Potato (Ales, 2026-12-28). Best may be over the foliage budget of the reference PC (4.57 of 4.0 ms among young firs), because it is meant for faster ones. The budget stays.
- **Shadows** are always on while testing, unless a test needs them off, such as measuring what they cost.
- **All strengths of light and shade are 1,** and all shadow maps have 1024 pixels (Ales, 2026-12-28). So are the sky's light and its reflections.
- **Mist:** on when testing mornings or very humid air, about 1000 m of visibility. Otherwise off, until there is weather.
- **Denser forest:** about 440 living trees per hectare. Simpler models may start closer to the camera to pay for it.
- **The next forest floor** (Ales, 2026-12-31): a year of 180 days, snow that lies, fewer and more broken logs, and thin, patchy moss on still ground. See [FLOOR_PLAN.md](FLOOR_PLAN.md#start-here).
- **Plant cover:** about 58%, as in the 79 real plots on our map (Ales, 2026-12-31). The game reaches 54%, and 49% on the floor in layers. Every kind of plant follows the plots, ferns too.

## Test

- [ ] **Potato at 960 x 600** (`feat/deck-pictures`): set both in the video settings and walk through ordinary forest. Do trees change too visibly into pictures, now at 3.1 times their height? Do sun patches 8 to 30 m away look right?
- [ ] **The new menu:** press F1 or backtick. Is every setting where you look for it, and is anything missing that you used?

**Trees**
- [ ] **One species stood out as wrong** when Ales flew over the forest on 2026-12-27, and it isn't known which. Stand next to one and compare it with F1, "Foliage and debris", "Look at one species", or ask Claude for pictures of all eight.
- [ ] **Fuller cards of the western hemlocks:** look at hemlocks 5 to 30 m away. Are they full enough, and do needles still look like needles? "Potato" shows the cards closest. The Douglas-firs could get the same: see `thicker` in `SHARED` in `shared_branches.rs`.
- [ ] **Douglas-firs with lab twigs:** walk up to firs of all sizes. "Quality" in the video settings switches between Best, Better and Potato.
- [ ] **Dense stands:** walk through young firs. Do branches change too visibly 2 m away? The slider "detail in the densest stands" in the video settings moves it. In sunlight, long branches look blurry there.
- [ ] **Flared bases** on slopes and on level ground, and the crooked limbs of the oldest firs.
- [ ] **Bumps on trunks:** look up along a thick trunk with the sky behind it. Is it uneven enough? `BUMP_TILT` and `BUMP_LONG` in `tools/baker/src/trees.rs`, and `LUMPS` for the small interruptions.
- [ ] **Bellies and dirt:** on a steep slope, look at a fir of 15 to 25 m from the side. It is widest right at the ground since 2026-12-30: is it large enough? Does the russet climb high enough? `BELLY` in `tree_data.wgsl`, `DIRT_HIGH` and `DIRT` in `trees.wgsl`. Firs with buttresses have none, as Ales has seen on real ones.
- [ ] **Bark of Douglas-fir:** does the pale lichen repeat too visibly, every 8 m?
- [ ] **Overlapping branches at the trunk:** are they good enough up close?
- [ ] **Six draft conifers in the game:** F1, "Foliage and debris", "Look at one species", the list beside "From the twig lab". Facts are in `SPECIES.md`.
- [ ] **Newest shapes.** Each has a number to turn. The [levers page](https://claude.ai/artifact/XwgWVHLsekgPdPWsHra1wo) has sliders for many others.

| What | Where |
| --- | --- |
| How far trees lean (4.5% of their height at most) | `lean` in `crates/render/src/tree_data.wgsl`, and `LEAN` in `forest_data.rs`, which must match |
| How one-sided branches are (up to 30% longer, 60% shorter) | `reach` in `tree_data.wgsl`; the 0.3 is in `blocks` in `forest_data.rs` too |
| How much wind, neighbours, slope and sun count | `pull` and `exposure` in `crates/game/src/forest.rs` |
| How many firs have a short crown (31% of the canopy) | `CROWDED` in `forest.rs` |
| Turn of the twigs (5 degrees at most) | `ROLL` in `tools/baker/src/trees.rs` |
| Grey of the branches (104, and 116 for dead ones) | `shape` in `tools/baker/src/trees.rs` |
| Weak sides and gaps | `Sides` in `tools/baker/src/trees.rs` |

Changes in the baker need a new bake. Changes to `pull`, `exposure` or `CROWDED` change the world and its [hash](ARCHITECTURE.md#hashes-of-the-world).

**Conditions of the forest floor** (`feat/floor-conditions`, 2026-12-31). Start with `--lab-ground`, turn on "Stones, logs and plants", and keep "World", "Maps of the ground" open: it says how damp it is, how old the forest is, and which trees shed there.
- [ ] **Damp and dry, both old forest:** (13320, 4770) and (7240, 4200). Do the moss on stones and sticks, and the ground, fit the place?
- [ ] **Young, middle and old:** (12940, 7430), (8950, 4200) and (12560, 7430). Large rotten logs among young trees, few logs, and logs of all ages. A weaker fire: (10850, 1160).
- [ ] **Plants on wet and dry ground,** also on the usual floor: twinflower and Oregon grape should reach further onto moist ground, and foamflower, inside-out flower and devil's club grow on middling ground too, not only in wet hollows.
- [ ] **Mixes of trees,** only to check the numbers in the menu: alder (6860, 7050), western hemlock (9900, 6100), silver fir (3630, 3060), mountain hemlock (12750, 10090), redcedar (10090, 5530), noble fir (12750, 7050).

**Forest floor.** Turn on "Stones, logs and plants" in the menu under "Foliage and debris". F walks or flies, C crouches, lies down and stands up. Numbers are places in the world.
- [ ] **Everything together:** 15 low plants, dead wood as in measured forests, fallen limbs, and moss on stones only where it is wet. Is it enough, or too much?
- [ ] **Walking and low plants:** do heights and speeds feel right (`Posture` in `crates/game/src/fly_camera.rs`)? Do salal, huckleberry and oxalis look better without hard bright triangles, or is oxalis too pale at a low angle?
- [ ] **Sword ferns:** are there enough large ones in old, wet forest, and too many anywhere? Are giants (up to 2 m high) rare enough? Do half ferns sit on trunks and rocks, or float? Shares are in `fern` in `crates/game/src/floor.rs`, shapes in the recipes.
- [ ] **Sharp ferns:** crouch beside one. Do you still see polygons? Walk back to about 15 m: does the change to the simpler fern show? How strong the groove is: `leans` in `paint` in `tools/baker/src/ferns.rs`. If you like it, the other plants can get the same.
- [ ] **Rhododendron:** 6855, 8270 or 9766, 11393 for thickets, 11369, 8260 for single ones. Are thickets dense enough, too common (14 of 100 places) or too rare? Do small ones on poor ground look right? The form "Thicket" in the lab is Claude's. Numbers: `Thickets` of `PLANTS` in `crates/game/src/floor.rs`, where a lower `range` makes more of them.
- [ ] **Large patches of salal:** 14296, 782 or 14345, 3752. Are 3 of 100 places enough, and are they large enough? Same numbers, for `SALAL`. Below the leaves it is almost black: too dark?
- [ ] **Lady fern:** 2336, 8306 or 11292, 8284. Is its green too blue beside the other plants? Are there enough on wet ground, and too many anywhere? How many: the last line of `PLANTS` in `crates/game/src/floor.rs`.
- [ ] **Oval-leaf huckleberry:** 14380, 11350 or 8289, 11294. Is the bush full enough, and are there too many or too few? Where it grows is the last entry of `PLANTS` in `crates/game/src/floor.rs`. The foliage budget has hardly any room left at its densest places.
- [ ] **Deer fern:** 14308, 3764. Do its leaflets roll down enough, and are the stalks with spores dark enough? "Leaflets on those" in the lab (0.7) is Claude's guess for "a bit less".
- [ ] **Salal:** 6825, 6828 for a sunny patch, 11256, 3737 for big thickets. Cards are only deep inside those: are any still visible? Are there too many or too few thickets (4% of all plants)? Do the edges of leaves catch the light, and are the waves calm enough?
- [ ] **Oregon grape:** 7008, 8315 or 2264, 6714. Do leaves look right, also on upright stems? Four numbers are Claude's: more lobes and sweep towards the tip, yellow points, and how much the number of leaflets differs.
- [ ] **Red huckleberry:** 14270, 6719 for one on the ground, 14304, 11202 for one on a log. Do the sheets sag and tilt enough (second recipe: "Sheets sag" 21, "Sheets tilt differently" 16)? Is the green right in shade? Are there too many or too few?
- [ ] **Thinleaf huckleberry:** 6997, 8315 for the usual form, 7006, 8487 for full sun, 7005, 8393 for deep shade. Are there too many of one form? Is the green too blue in shade? In the lab, the numbers of "Full sun" and "Full shade" are Claude's.
- [ ] **Shine of salal and sword ferns:** at 829, 2214, look down at both in patches of sun. Are 0.5 for salal and 0.41 for ferns right, and does it matter that the shine ends about 13 m away?
- [ ] **Reflections that things hide:** walk through salal and ferns. Is the grey veil gone, and is there still enough sheen on leaves that see the sky? Does the sheen change visibly about 14 to 19 m away? Slider: "reflections of the sky" under "Lighting", "Light of sky, shade and leaves".
- [ ] **Wind at the forest floor:** is a fifth of the trees' wind calm enough? The slider is under "Foliage and debris"; `WIND_BELOW` in `crates/game/src/floor.rs` is where it starts.
- [ ] **Crooked sticks:** crouch beside a pile of branches and look at it from the side. Are they bent enough, or too much? `BEND` in `tools/baker/src/floor.rs`.

**Light**
- [ ] **The new light:** walk from an open slope into dense forest and back. Does the picture get brighter evenly, without a jump? Look below salal, ferns and young firs: is it dark enough? Look towards the sun through ferns and branches: do they glow, but not too much? Does the shade below plants show an edge about 17 m away? The switch "Used to the light" under "Lighting" shows light as it is.
- [ ] **Smooth edges:** the checkbox in the video settings. Walk and turn: does anything smear, flicker or show dots?
- [ ] **Light shafts:** the checkbox under "Lighting", with shadows on. Look towards the sun. Try 1000 m of visibility.

**Devil's club** (`feat/devils-club`; bake `floor.trees` again after merging)
- [ ] Go to (11752, 4546) and look north, or to (14776, 3166). Are the leaves, their veins and the spines like in the lab? Stand close to a leaf and look across it: it should bend smoothly.
- [ ] Is it common enough? It grows only on the wettest 2% of the ground, about 530 plants for each hectare there, and in thickets at the best springs. All of that is a guess.

**Vine maple and low plants** (on another PC, bake `floor.trees` again)
- [ ] **Vine maple:** go to (12350, 2582) and look north. Does it have the shape that you made in the lab? The game has two plants of your recipe, 2.6 and 3.8 m high. More recipes would give more variety.
- [ ] **Low plants, unchecked recipes:** bunchberry (4041, 1350), vanilla leaf (5097, 2742), foamflower (12651, 7560), Solomon's seal (11655, 13242), beadlily (3081, 4416), twinflower (13143, 9576), prince's pine (7929, 4386), trillium (7695, 10101), beargrass (11769, 13800), inside-out flower (2775, 10026). A botanist should look first at inside-out flower, whose leaflets overlap into a "C", in the lab as well.

**In the labs** (open the page in a browser and pick a species at the top; changes stay in that browser until you save a file)
- [ ] **Moss, with logs and litter** (branch `feat/floor-moss`, `--lab-ground`; run `baker ground` again on another PC). Damp and old: 12800, 2300 and 13320, 4770. Dry and old: 7240, 4200. Young: 12940, 7430. Alder: 6860, 7050. Hemlock with thick logs: 9900, 6100. Steep: 5907, 7657. Rocks on dry ground: 2300, 12800, and at a stream: 6968, 8354. Is it too much or too little (`MUCH` in `floor/moss.rs`)? Does it lie in the right places? Is it too green next to the plants (`MOSS` in the baker's `ground_lab.rs`, `MOSS_TINT` in `trees.wgsl`)?
- [ ] **Litter from fall and rot** (branch `feat/litter-fall-and-rot`, `--lab-ground`; export and bake the ground lab again on another PC). Leaves under alder: 6860, 7050 and 7253, 6940. Needles under conifers: 9900, 6100 (hemlock) and 3630, 3060 (silver fir). Old firs, damp 13320, 4770 and dry 7240, 4200, with flakes of bark within 3 m of thick trunks. Steep: 5907, 7657. Are the leaves right in shape, colour and number? Are flakes of bark too red or too many (`FALLS_BARK` and `hides` in `litterfall.rs`)? Their colour is in `LOOSE` in the lab, and needs export and bake.
- [ ] **The new look of the floor** (same branch and option as the next one): are dry patches right now, after being too pale? Is there enough red at trunks, and below them on slopes: 5222, 8449 (trunk and rotten log), 5173, 6950 (trunk on a slope)? `AT_TRUNKS`, `AT_LOGS`, `AT_STALKS` and `LEVEL` in `layers.rs`, `DEBRIS_BELOW` in `litter.rs`. Colours are in the ground lab ("Needles, damp", "Needles, dry", red wood) and need export and bake.
- [ ] **Twisted sticks and moss on them:** 5222, 8449 looking at sticks that stand, and 7243, 6948 for moss. Too twisted, or not enough? Is the moss fluffy enough, and on enough sticks? `TWIST`, `WINDS`, `UNEVEN`, `MOSS_HIGH` and `TUFTS` in the baker's `ground_lab.rs` need `baker ground`, `MOSSY` in `lab_ground.rs` does not.
- [ ] **Steep slopes** (`--lab-ground`): 5907, 7657 and 5173, 6950. Is this your recipe, and does it begin at the right steepness? `STEEPER` in `lab_ground.rs` for the pictures, `ON_SLOPES` in `litter.rs` for the thickness. Bare ground below obstacles is good (Ales, 2026-12-30).
- [ ] **Lichen on sticks and trunks:** 5222, 8449 for both. Enough, too much, the right colour? `LICHEN` in `lab_ground.rs` for sticks, `FACES` in `epiphytes.rs` for trunks, which needs a bake.
- [ ] **Hanging lichen:** fly up into an old crown (the new twig files are in `main` since 2026-12-31). Enough strands, the right colour? From the ground it is subtle. `HAIR_TUFTS`, `LOW_HAIR` and `pictures` in `epiphytes.rs` need a bake, `HANGING_PIXELS` in `branches.wgsl` does not.
- [ ] **The forest floor in layers** (branch `feat/lab-ground`): `cargo run --release -p game -- --lab-ground`, and compare with the checkbox under "Foliage and debris". Does anything still go through something else? Do you see repeats? Are there too many or too few sticks and large plants (about 70% are left)? Does the blanket end where it should? Plain brown means that something is still missing there. Good places: 5842, 6944 (old firs), 5874, 7714 and 5907, 7657 (dry ridge), 7253, 6940 (wet hollow), 5217, 8443 (foot of a trunk), 7243, 6948 and 5173, 6950 (storm piles), 6968, 8354 (edge of a stream), 14341, 3826 (densest).
- [ ] **Sticks with physics** in the ground lab (branch `feat/stick-physics`): do the thick sticks lie naturally? Is the storm pile too airy, about 1 m at its highest tip?
- [ ] **Ground lab,** `tools/ground_lab/index.html`: does each of the seven places look like the real one? All numbers and colours are Claude's guesses. Send the text from "Recipe". Look with "Standing" and "Crouching" too, because that is how players see it.
- [ ] **Branching veins** (`feat/devils-club-veins`): in the plant lab, open "Devil's club" and "One leaf". The sliders are in "Branching veins", and those for side veins in "Broad leaf" work with them. Are three octaves right, and is the leaf quilted enough ("Bulges between side veins")? The front lobe has two small side lobes, and the next lobe on each side has one, away from the front. Larger veins end in them: are those the right size, place (0.75) and number ("Lobes with small side lobes" in "Hands and fans")? Vine maple has them too. Other broad leaves can: set "Octaves of branches" above 0. The game has these nets since devil's club: `veins.rs` in the baker.
- [ ] **Leaflets closer together towards the tip or the base** (`feat/leaflet-density`): three new sliders under "Frond" in the plant lab. Two are for the spacing of leaflets and of the small ones on them: 0.67 looks equally dense everywhere, and 1 is denser at the tip. "Angle of the small ones" turns them forward or backward. Is 1 dense enough? The strength is in `spacing`, in the lab and in `ferns.rs`.
- [ ] **Plants,** `tools/plant_lab/index.html`: the 14 low plants still have Claude's first recipes, and the game now shows exactly those. Change what is wrong and send the text from "Recipe". What the lab can't do yet is in [UNDERGROWTH_SPECIES.md](UNDERGROWTH_SPECIES.md#the-plant-lab).
- [ ] **Trees and bark,** `tools/twig_lab/index.html` and `tools/texture_lab/index.html`. Limits: trees of at most 12 m, and no redcedar, red alder or vine maple in the branch lab.

**Ales's own work: pictures and colours of leaves**
- [ ] Colours of the other seven species. Douglas-fir is set: 77 104 58 near the branch and 81 131 112 at the tips.
- [ ] Edited pictures. Steps are in `TREES.md`, "Pictures and colours of leaves". They go in `assets/tree_images/<species>/`, which doesn't exist until the first one is saved. Exported copies are in `assets/experiments/tree_images`, which git ignores.
- Then `cargo run --release -p baker trees assets`, and commit the `.trees` files with them, because the pictures end up there.
- "Save all species" under "Leaf colours" overwrites `assets/leaf_colors.txt`, also from an old game that is still open.

### What the laptop says about a Steam Deck

From all benchmarks on battery on 2026-12-29 (commit 95fd29f, log in `understory-handoff\kept`). All estimated, at 960 x 600. For the next test, `tools/harness/package_benchmark.ps1` makes one program.

- **Potato with "Slow" shadows fits the frame:** 21.5 to 29.6 of 33.3 ms on the GPU in four views. Better needs 35 to 41 ms, Best 39 to 46.
- **Foliage is over its budget anyway:** 9.9 to 16.0 of 8.0 ms with Potato. Everything on the forest floor is 3.3 to 6.3 of that. Without it, 6.6 to 9.7 are left.
- **Potato hardly helps in ordinary forest:** in "Low forest", foliage takes 16.0 ms with it and 16.2 with Better. It only makes trees nearby simpler.
- **Shadows were slightly over:** 5.3 to 6.2 of 5.0 ms with "Slow". "Fast" takes 14 to 16. Since then, "Slow" has pictures in its second map: 3.2 to 4.3 ms, estimated from the reference PC. Trees also become pictures a bit sooner: 9.8 to 14.5 ms of foliage. **Both need a new benchmark on the laptop.**
- Terrain (up to 2.7 of 2.0) and culling (up to 1.7 of 1.0) are over in some views.
- Leaves can stay cards: solid ones are 1.3 ms cheaper on the laptop inside the forest, and no cheaper over the treetops.
- Far hills seen from above the treetops cost 18.5 ms of foliage, so a flying camera would need a canopy layer. Players on the ground rarely see that.
- The laptop was slower during some views: the same work after drawing took 4.3 ms in one and 6.4 in another. So the numbers for "Low forest" and the stream are rather too high.

## Build next

**Trees, in the agreed order**

1. **Plant cover:** still missing are broadleaf trees and shrubs that shed leaves of their own, and less undergrowth in deep shade.
2. **Douglas-firs with lab twigs:** done. Still open: delete the lab fir.
3. **The other species** with shared branches and lab twigs: silver fir, then noble fir and mountain hemlock. Redcedar needs a twig of scales, and broadleaf trees need leaves of their own: the lab can't make either yet.
4. **Far-away pictures** made from the middle model instead of the near one. Trees with shared branches already make theirs from their closest level.
5. **What the denser forest still needs.** Small hemlocks and silver firs need models that grew in shade, without branches near the ground. Sources are in [FOREST_STRUCTURE.md](FOREST_STRUCTURE.md).
6. **Giants:** 15 to 20 Douglas-firs near 16 ft (4.9 m) across on the whole map, on low, moist, deep soil that hasn't burned for long.
7. **Wind from the land:** often calm, strong on ridges, weak in valleys. `exposure` in `forest.rs` is a start. The wind that moves trees is the same everywhere now, from the southwest.

**Undergrowth by place:** built, waits for Ales to judge it. Next: gaps between crowns and past fires instead of noise. See `UNDERGROWTH.md`.

**Asked for by Ales, without a place in that order**
- **A bit of dirt on everything:** one layer for plants, trees and rocks, after they are placed and before the web of twigs. The memo is in [GROUND.md](GROUND.md#planned-a-bit-of-dirt-on-everything).
- **Big nurse logs:** young hemlocks in rows on them, and a softer edge of the moss, which follows the triangles of the model.
- **Moss:** on the usual floor, old logs still have the same moss everywhere. The floor in layers has its own rules since 2026-12-31.
- **Outlines of moss:** still smooth. Next: a ragged strip along mossy limbs that turns to the camera, and then small tufts on logs and stones, near the camera only.
- **Rain** should darken all dead wood, once there is weather.
- **More old trees.** This changes the world.
- **More litter under old trees:** more fallen branches and shed bark under the whole crown, and mounds in the test stands in the benchmarks, which only the real forest has.
- **Moss and lichen that hang** from old dead branches: moss is very dark in shade, and mats of different thickness make steps. The slider "Moss and lichen" in the menu shows wetter places.

**Over budget**
- **The Deck:** see [above](#what-the-laptop-says-about-a-steam-deck).
- **Start-up:** 28 s of 20 on the reference PC. See [AUDIT.md](AUDIT.md#4-loading).
- **Parity test:** two comparisons are right at their limit, so 15 to 17 of 126 fail. See the end of [PARITY.md](PARITY.md).
- **Walking:** one frame every 8 m takes 2.3 ms longer, when the forest floor is planted anew. Finding 7 in [AUDIT.md](AUDIT.md).
- **"Real sun" in two full spots:** foliage 4.29 and 4.14 of 4.0 ms, and terrain 1.06 of 1.0 ms at one of them. Measured on 2026-12-26, before hidden trees were left out. Slightly over is accepted for foliage there.
- **Best** right beside an 18 m fir (4.53 of 4.0 ms). Idea: leave out twigs by the spray and not only by the limb, before the vertex shader.

**Whole branches as pictures cost too much up close:** cutting their cards to the outline of what they show was tried in the audit, and saves next to nothing. Less detail in dense stands doesn't save time either: see `TREES.md`, step 8 of the plan for shared branches.

**Memory that could be saved:** "chosen trees" takes 46 MB, because every tree of the world has a place in the list of each of its three levels. A pool like the one for branches would need a small part of that.

**What the parity test found:** 960 x 600 hides one person more or less, probably because trees change to pictures sooner. Run the test after every change to trees, plants, shadows or settings.

**Small, without a decision**
- Salal grows towards a sun that is 41° high (`SUN` in the baker's `shrubs.rs`), but the renderer's is 32° high. The direction is the same. Changing it means baking `floor.trees` again.
- Tops of small trees that sway sideways still smear a little with smooth edges.
- The ground is still matt, while leaves, wood and stones reflect the sky.
- Low plants on slopes float a little: see `GROUND_PLANTS.md`.
- A finer picture of moss on stones: its strands are too large up close.
- Rubble by the age of the stand. Logs follow it since 2026-12-31, on the floor in layers.
- Try the rules for plants on a square they never saw, with its own land and real plots: see `GROUND_PLOTS.md`, "Would it work for a new area?". Needs a download of about 58 MB for each square, and Ales's yes.
- One person beside a stream, 10 m away, is hidden with "Best" and not with "Better" or "Potato": see the end of `PARITY.md`. Some plant there hides less in its simpler form.
- Large and low plants could follow the shared dampness of the floor instead of the map's wetness. Real plants follow both about equally, so it gains little.
- Broken logs: slabs of bark and stubs of branches in the gaps, and breaks where a log lies on a rock or another log.
- Red alder's last height from 1,080 to about 1,000 m. This changes the world.
- Umbrella-shaped young hemlocks and silver firs under 2 m in deep shade.
- More hemlock seedlings along fallen logs, once logs are part of the world.

**Known gaps:** young trees show small gaps along the trunk; old trees lean as much as young ones; far-away pictures can't lean towards the viewer; whole branches of the largest shared firs cover up to 23% less than their twigs; things on the ground end 77 m away, so far slopes look bare; the near models of the largest hemlocks are close to the limit of 16,000 triangles, which must not be raised.

## Someday

- **Proper rock formations,** with slightly more shapes of rock than now (Ales, 2026-12-29), and bare rock done properly. See [GROUND.md](GROUND.md#stone-a-project-of-its-own).
- **More species:** the list is in `TREES.md`, and the suggested order in `SPECIES.md`. Bigleaf maple is the largest gap.
- **More shrubs,** and water that can be seen.
- **Shapes from Van Pelt's guide:** the table is in `TREES.md`.
- **Bark:** light that follows its height map, a worn side on trees that lean, moss and charcoal by height, and bark of their own for the other species.
- **A canopy layer for far hills,** if a camera ever flies above the trees on the Deck.
- **Welded branches** for big maples.

**Ideas without a place in the plan**
- Single needles as real shapes on twigs within about 30 cm of the camera, only with Best (Ales, 2026-12-29). Best is meant to be the prettiest, and may go beyond what the reference PC can do. Start with one Douglas-fir twig.
- Building and digging are for P6, but have rules to keep in mind now: see [DESIGN.md](DESIGN.md#building-and-digging).
- Game trails and clear, level ground, made once from the map. There is a prototype picture: `C:\dev\understory-maps\trails-preview.png`. They are the first layer of [FLOOR_PLAN.md](FLOOR_PLAN.md), with much fine red debris (Ales, 2026-12-31).
- Thickets that slow you down (Claude, 2026-12-29). Now you can walk straight through a rhododendron that you can hardly see through.
- Flowers on rhododendrons, once there are seasons (Ales, 2026-12-29).
- **Gardening, farming, or both** (Ales, 2026-12-30). The player learns and gets plants from random gardening records that they find, from transplanting, and from collecting seeds. No other rules yet; open: where the records lie and what they teach. It touches the calories in [Building and digging](DESIGN.md#building-and-digging), seasons, and the maps of soil, wetness and sunlight that exist already.
- Pacific dogwood as a scattered small tree below about 1500 m (Ales asked, 2026-12-30). Claude suggests it after silver fir or with seasons, because its large white bracts in spring are what people know it for. See [SPECIES.md](SPECIES.md).
- Snowfall, if it can be clean and cheap.
- One quality number that gives faster PCs the clearest picture. "Pixels may appear" is a start.

**Later phases:** P3 (full world) to P7 (release) are in `DESIGN.md`, "Roadmap" and "Feature list". The questions at its end are mostly answered right below them. Still open there: whether seasons pass within one playthrough, and the final title.
