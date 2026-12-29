# Trees

What was decided for the tree generator and the forest renderer (P2). Based on Ales's "Procedural tree generation notes" and agreed on 2026-12-23.

## Decided

- **Grown ahead of time.** `baker trees assets` grows the trees and paints bark and twigs into one file per species. The game loads it and makes the far-away pictures while it plants. Wind needs no data from the file.
- **Leaves are cards** for now: flat shapes with a picture of a twig. Solid leaves stay possible, if the laptop turns out to draw them much faster.
- **They look like today's trees.** One or two evolved species may come later.
- **Plain generated bark and twigs** stand in until Ales's own art exists.
- **About 36 models** of the big trees, reused with their own turn, size, tint, moss and wetness.
- **Overlapping tubes** where branches meet the trunk. Welding waits for big maples.
- **Sapling Tree Gen** (Blender) gives ideas only: as far as we know it is GPL.

## Species

Names from the 2018 species list of Opal Creek, the wilderness next to our map. Where each one stands is general knowledge, to be checked before planting. The Forest Service puts the silver fir zone at about 900 to 1,500 m, and about 70% of our map lies that high.

- **Low forest:** Douglas-fir, western hemlock, western redcedar.
- **High forest:** Pacific silver fir, noble fir, western white pine, and Alaska yellow-cedar on wet ground.
- **Highest ridges:** mountain hemlock, some subalpine fir and lodgepole pine.
- **Streams, landslides, open ground:** red alder, bigleaf maple, black cottonwood, and Sitka alder in high, snowy gullies.
- **Small trees under the others:** vine maple, Pacific yew, Pacific dogwood, cascara, Douglas maple.
- **Rare:** Pacific madrone on dry, sunny slopes.

## Steps

1. Stress test with crude trees, in four ways of drawing leaves. Done, except on the laptop.
2. Generator, with Douglas-fir. Done: eight trees from a 5 m sapling to a 74 m giant that lost its top, and a dead one. Try them with "Trees" in the debug panels.
3. Detail levels and far-away pictures from real trees. Done: levels fade into each other, and pictures exist from three heights.
4. More species: western hemlock, Pacific silver fir and redcedar; then noble fir, mountain hemlock, red alder and vine maple. Done, to be judged by Ales. The rest will follow.
5. Placement from the ground maps. Done for the big trees: see `crates/game/src/forest.rs`.
6. Wind, a canopy layer for far hills, and the full benchmark. Wind is done, and the benchmark measures the whole forest. The canopy layer waits for the laptop: the reference PC draws all trees one by one in half of the budget.

## Pictures and colours of leaves

The baker draws the pictures of bark and leaves itself, in `tools/baker/src/tree_images.rs`. They end up inside `assets/<species>.trees`. To change one by hand:

1. `cargo run --release -p baker images assets/experiments/tree_images` writes all of them as TGA files, 512 x 512 pixels with transparent parts.
2. Change one, and save it as a TGA file with 32 bits in `assets/tree_images/<species>/`, with the same name. Only the changed ones should be there, because those are used instead of what the baker draws.
3. `cargo run --release -p baker trees assets`, and then start the game.

`twig` and `other_twig` are the cards on every branch, `rough_twig` the ones on old trees. `branch` and `rough_branch` are whole branches, for trees further away. Twigs grow from the lower edge of the picture upwards. Leaves have to stay greener than red: that is how the game tells them from wood when it colours them.

A changed `old_bark` counts for every species except living Douglas-firs, which have six barks of their own: see [Bark of Douglas-fir](#bark-of-douglas-fir).

Colours can also be tuned while the game runs, with "Leaf colours" in the debug panels. "Save all species" writes them to `assets/leaf_colors.txt`. A colour there is what the average leaf gets, before light and haze, and before every tree's own slight tint.

**Twigs to play with:** open `tools/twig_lab/index.html` in a browser, and pick one of seven conifers at the top. It grows a twig year by year with real needles, moss and lichen, and shows the same twig as cards. "Pictures of the whole twig" saves a `twig.tga` for the steps above. "Pictures of the blocks" saves four flat cards that any twig can be put together from: a plain piece, a tip, and both with one half sparse. They are photographed from above from a straight piece of the same twig, so its sliders change them too. Add `#check` to the address to run its tests. Shapes and sizes come from general knowledge of the species, not from measurements.

**The whole tree to play with:** press "Whole tree" in the same page. It grows a tree from the twig and shows it as small cards, groups, whole branches or one picture. Pick two stages with "Side by side" or "Blink" and a distance, then use "Match the stages" to make their size and light equal. "Recipe" holds the twig and the tree. "Save this tree for the game" makes a file for `assets/experiments`, which "Trees", then "Douglas-firs from the tree lab" plants. Add `#treecheck` to the address to run its tests.


## Bark of Douglas-fir

In the game since 2026-12-24. The best source is Robert Van Pelt, "Identifying Mature and Old Forests in Western Washington" (Washington DNR, free PDF: dnr.wa.gov/publications/lm_hcp_west_oldgrowth_guide_full_lowres.pdf), pages 53 to 66. Bark is on pages 53 to 57.

**Basic patterns.** The guide's rating on page 66 has three of these for the lowest 6 m of a trunk. The first and last come from its text; blisters are general knowledge.

| Pattern | When | Looks |
| --- | --- | --- |
| Smooth | young trees, and high up | thin, grey, with resin blisters |
| Hard, small cracks | first 100 to 200 years | "hard and boney", brown to grey, shallow upright cracks |
| Hard, deep cracks | later in that time | the same hard ridges, further apart |
| Flaky, deep cracks | old trees | soft, papery and colourful, up to 35 cm thick |
| Worn smooth | upper side of an old tree that leans | falling twigs have rubbed the ridges off; the sheltered side stays thick |

**Several on one trunk.** Flaky bark begins at the foot and climbs over centuries. A tree of 280 years still has hard bark along most of its height.

**On top of any pattern:** charcoal from old fires, pale lichen crusts or moss, small scars in rings where branches were, and a skirt of shed bark around the foot of old trees. Moss is a matter of wetness, shade and height: strongest near the ground.

**Maps exist.** `cargo run --release -p baker bark assets/experiments/bark_from_lab` grows seven, each with a height map, colours, and all of them in one picture, `all.tga`. The code is `tools/baker/src/bark.rs`.

**One rule decides crack width and colour**, instead of a drawing for each pattern:

- New bark forms beneath the old. A layer keeps the size that the trunk had when it was made, so later it covers only a part of the way around, and the rest is crack.
- Small cracks come first. From year 245 on, only the 12 large ones around the trunk grow.
- Each year adds 0.27 mm to an upright trunk that is 2 m thick at 600 years, and more to one that grows faster. A sheltered side keeps 0.46 mm. So a giant has 35 cm there, the most the guide names, and 15 cm on its worn side.
- Bark made after year 200 is soft. High up that begins later: 5 years for every metre. From then on, tops of ridges fall off in chunks.
- Colour is age: red-brown when new, grey when old. The outermost bark of a young tree is grey after 5 years, a fallen spot after 10, and the walls of cracks from the bottom up.

The input is only age, thickness, height on the trunk and wear. The numbers to turn are at the top of the file. They are those of the recipe that Ales tuned by eye, except for the sheltered side and what comes with height.

**To play with it:** open `tools/texture_lab/index.html` in a browser, and pick one of the eight species at the top. It grows the same kind of bark live, with sliders, other noises, and other skins such as mud and lava. "For the game" saves an `old_bark.tga` that the baker accepts, see "Pictures and colours of leaves". "Old Douglas-fir" there and `bark.rs` are the same bark, down to the random numbers. After a change in one, the other has to follow.

**In the game:** six barks, of 12, 30, 85, 190, 360 and 600 years (`FOR_GAME` in `bark.rs`). Wood is younger higher up, so a living Douglas-fir goes through them from old to young along its trunk, by how thick it is at each height. Between two barks the shader blends: dark cracks change first, grey plates last. An image is 1024 x 2048 pixels, 8 m tall, and goes around the trunk twice. In the game the red-brown is 40% greyer than in the lab (`GREYER`), and branches are as grey as the plates of trunks (`PLATES`). Dead trunks and the other species keep their small images. After a change in `bark.rs`, run `cargo run --release -p baker trees assets`.

**What is still missing:** light that follows the height map (cracks are darkened in the images for now), a lean that says which side is worn, and moss and charcoal by height.

## What the guide says about shapes

Same guide, compared with our models on 2026-12-24. Nothing here is built or decided yet. Numbers read off its drawings are rough. It is about western Washington, and our map is in the Oregon Cascades, so ages and heights may differ. The PDF's own page numbers are 2 higher than the printed ones used here.

| Finding | Pages | Ours now | Use |
| --- | --- | --- | --- |
| Douglas-fir at 4 ages, from most to least vigorous (A to D): 40, 54, 70 and 81 m for A | 60 to 63 | Close to B. The guide's A trees are 10 to 30% wider, and we have no thin D trees | Make vigour a number of its own, beside `age` |
| Epicormic branches: tufts from the bare trunk after about 150 years, in any direction, even along the trunk | 40 to 42, 58 to 60 | None, only dead branches there | The largest gap. Needs a new kind of branch |
| Oldest trees: lopsided crowns, broken tops, side trunks on huge branches | 59 to 63 | Weak side, gaps, folded and broken tops, one new top | Add side trunks |
| How much sky a crown hides: 77% when healthy, 16% when dying | 64, 65 | Not measured | A test for every model |
| Stubs along the trunk, later rings of scars, later nothing | 57, 58, 66 | Stubs, no scars | Scars on bark |
| Velvet top fungus rots the heart of trees over 250 to 300 years. They look healthy, then snap near the foot, or tip over with a small root plate | 67, 68 | Hollow, jagged stumps already fit | Fallen trunks beside the stumps, and small root plates |
| Skirt of shed bark around old trunks, with young hemlocks on it | 85 to 88 | None | Mound at the foot, and hemlocks close to old firs |
| Redcedar: simple up to about 300 years, then many dead tops that stay (candelabra) | 97, 98 | Simple tops only | One or two ancient models |
| Hemlock and silver fir in deep shade: umbrellas under 2 m, up to 200 years old | 89, 99, 100 | None | Small models under the canopy |
| Hemlock: branches over 10 cm thick only on old trees; brooms from mistletoe | 90 to 93 | Thickness follows measured growth: 8 to 9 cm on the largest | Add brooms |
| Noble fir: even crown into its second century, hardly any new branches after damage, rare after 400 years | 82 | Same rules as the others | Less uneven when young, no tufts |
| Silver fir: smooth bark with white lichen, flaky and purplish when very old | 100, 101 | Plain bark | Colours |
| Stages of a stand from fire to old forest, with sizes and gaps | 29 to 47 | Age of stands since the last fire | Check the placement in `forest.rs` against it |

Suggested order: a real age in years for every tree, because bark, tufts and rot all depend on it. Then epicormic tufts, then vigour, then the ancient redcedar.

## Better conifers

Agreed on 2026-12-24, after Ales looked at the first forest: conifers need more volume, above all young ones.

1. **Volume.** Four ways, each to be judged on its own, on a 5 m and an 18 m Douglas-fir. All four were built and compared. B gave way to the new limbs. A is on in the whole forest now. C and D were removed on 2026-12-25, because the trees from the lab made them unnecessary.
   - A: trees keep their near model to at least 30 m, whatever their size.
   - B: twigs are made of crossed cards, and some grow up and down from the branch.
   - C: every branch is lit like a rounded thing, with a dark underside and a dark inner crown.
   - D: dark, ragged cards around the trunk close the holes in the crown.
   Old trees can keep simple cards, because their crowns begin 25 m or more above the player.
   Ales then asked for better shapes before more work on light. Agreed order:
   - Limbs: done, in the forest for all conifers. Flat twigs hang down on both sides of a branch in a steep ^ shape, with stray ones on top, foliage by age, thick grey branches, and dead ones below old crowns, four in five broken off. An upright card along each branch was tried too, and Ales liked the trees without it better.
   - Asymmetrical trees: done. A weaker side, gaps, crooked trunks.
   - Trees shaped by wind and light: done. Each tree has a "pull" from the wind that usually blows, its neighbours, the slope and the sun: see `pull` in `forest.rs`. The GPU bends the tree, so every species has it.
   - A Douglas-fir with a short crown, where trees stand close: done.
2. **The rest of the young conifers**, and far-away pictures made from the middle model instead of the near one.
3. More trees where it is dense, some of them very close to each other, and **giants**: 15 to 20 Douglas-firs near 16 ft (4.9 m) across on the whole map, about as thick as the record. They stand on low, moist, deep soil that hasn't burned for a long time.
4. **Wind** from the world's seed and the game time: often fully calm, changing over hours, strong on ridges and weak in valleys and under trees. On calm days a light breeze goes up the slopes by day and down at night.

Sizes to aim for: ten old stands in the Oregon Coast Range had 47 to 126 trees per hectare over 50 cm thick, and the thickest tree in each was 1.3 to 2.25 m. Young stands that nobody thinned had 223 to 600 trees per hectare (Tappeiner and others, 1997, Canadian Journal of Forest Research 27). The thickest known Douglas-fir is 4.85 m (conifers.org).

### The tree from the lab in the game

"Save this tree for the game" in the lab writes `fir.branches`. The game reads it itself, without the baker (`crates/render/src/branch_file.rs` says what is in it).

- **Shared branches:** a tree is a list of 207 places, and at each is one of 18 branches. All trees use the same 18, so a hundred trees need no more memory than one.
- **Choosing:** `choose_branches.wgsl` runs for every branch of every near tree. It works out how many pixels would appear if the branch changed now, and compares that with the number from the slider.
- **Drawing:** `branches.wgsl` has one small program for each stage. During a change two stages are drawn, and noise decides pixel by pixel which one shows.

| Distance to the trunk | Trees and foliage, RX 6600 XT, 600 pixels |
| --- | --- |
| 10 m | 0.43 ms |
| 3 m | 1.09 ms |
| 1.3 m | 2.93 ms |
| 0.6 m | 3.26 ms |

### The forest's own trees with shared branches

`cargo run --release -p baker branches assets/experiments` makes `douglas_fir_5m.branches` and `douglas_fir_18m.branches` from the models of the forest, and "Trees", then "Shared" plants them. "Now" plants the same trees in the same places as they are in the forest. The code is `tools/baker/src/shared_branches.rs`.

- **Cutting:** the baker grows the tree as always, but keeps every living branch apart. Trunk and dead wood stay one mesh.
- **Choosing:** 16 branches stand in for all 80 or 175. The baker picks those that differ least from the others in length, steepness, and size and number of twigs. Each place gets the one that fits best, made larger or smaller.
- **Closest level:** the same twig cards as in the model. One is about 1 m long, so they are what the lab calls groups.
- **Whole branch:** two pictures that lean against each other like a roof, as the limbs do. Each shows what is on its side.
- **Whole tree:** eight sides from three heights, made from the closest level. It takes over where the tree is about as tall as its picture: 25 m away for the small one, 65 m for the other.
- **Light, bark and leaf colours** follow the rules of the forest's trees, not those of the lab.

Outlines, from below, level and above, from eight sides each. "Same place" is how much of what is covered is in the same squares of 8 x 8 pixels. The simpler meshes that the forest has now only have to reach 72%.

| | Size | Same place |
| --- | --- | --- |
| Closest level, compared to the model | 98 to 103% | 95 to 97% |
| Whole branches, compared to the closest level | 89 to 101% | 80 to 96% |

### Twigs from the lab on the forest's trees

The same command also makes `douglas_fir_5m_twigs.branches` and `douglas_fir_18m_twigs.branches`, if `lab_twigs.branches` is in the same folder. That is a tree from the twig lab: load `tools/twig_lab/recipes/douglas_fir_twigs.json` there, save the tree for the game, and give the file that name. The recipe is Ales's. "Trees", then "Lab twigs" plants them.

- **Limbs stay:** trunk, places, lengths and the steep ^ are those of the forest's tree. Where a limb has a twig card, a whole branch from the lab lies now, as long as that card. The lab has them from 0.2 to 1.5 m, so needles hardly change their size.
- **Wood:** as thick as twigs of that length get in the recipe, and never thicker than the limb. Limbs grow as measured on real trees: see `GROWTH.md`.
- **Leaf colours** are those of the recipe, not of the palette.
- **Levels:** single twigs, groups of about 10 cm, sprays, whole branches, whole trees. A spray is new: one flat picture of a whole branch from the lab. Without it, groups had to reach until 10 m, and the 18 m tree has 370,000 of them. That took 11 ms.
- **Skipping:** a limb is sorted as a whole, so one that is close brings thousands of twigs that are too far away to show. The vertex shader looks at the distance first and does nothing more for those.

| Setting | Single twigs up to | Groups up to | Whole branches from | For |
| --- | --- | --- | --- | --- |
| Best | 0.4 to 1.1 m | 2.5 to 4 m | at most 15 m | faster PCs than the reference |
| Better | 0.3 to 0.5 m | 1.2 to 2 m | at most 10 m | the reference PC |
| Potato | never | never | at most 8 m | the Deck, if the laptop agrees |

`cargo run --release -p game -- --branch-benchmark` compares all of them in a stand with a tree every 4 m, with soft shadows. RX 6600 XT, 1920 x 1080, foliage in ms, of 4.0:

| | 6 m from the trunk ahead | 1.3 m | 0.6 m | 20 m outside the stand |
| --- | --- | --- | --- | --- |
| 5 m now | 0.39 | 0.54 | 0.57 | 0.15 |
| 5 m shared | 0.33 | 0.47 | 0.55 | 0.10 |
| 5 m lab twigs, Best | 0.36 | 1.47 | 2.49 | 0.10 |
| 5 m lab twigs, Better | 0.33 | 1.17 | 1.77 | 0.10 |
| 5 m lab twigs, Potato | 0.33 | 0.39 | 0.43 | 0.10 |
| 18 m now | 2.08 | 1.81 | 1.77 | 1.01 |
| 18 m shared | 1.74 | 1.60 | 1.48 | 0.73 |
| 18 m lab twigs, Best | 2.03 | **5.46** | **4.60** | 0.78 |
| 18 m lab twigs, Better | 1.34 | 3.60 | 3.58 | 0.76 |
| 18 m lab twigs, Potato | 1.30 | 0.89 | 0.93 | 0.78 |

Shadows take 1.5 ms with shared branches of any kind, and 2.0 to 2.1 now, of 2.5.

**Trimmed cards** (`crates/render/src/outline.rs`): every picture of a group or spray gets a polygon with 3 to 8 corners around what is in it. Empty pixels cost time, but corners do too. So a corner has to cut off at least 3% of the picture. That was measured on the 18 m trees, foliage in ms:

| A corner has to cut off | Shared, 6 m | Better, 1.3 m | Potato, 1.3 m |
| --- | --- | --- | --- |
| Plain rectangles | 2.21 | 5.23 | 1.01 |
| Nothing, as many as allowed | 1.78 | 4.96 | 0.89 |
| 1% | 1.78 | 4.85 | 0.89 |
| **3%** | 1.73 | 4.80 | 0.89 |
| 6% | 1.76 | 4.90 | 0.90 |
| 12% | 1.83 | 4.88 | 0.94 |

Those of Better are from before far twigs were skipped.

### Memory and light of shared branches

Agreed with Ales on 2026-12-27, before the next species. In this order:

1. **Lists: built** (`feat/shared-branch-lists`). Lists of chosen branches took 52.5 MB, and take 7.1 MB now. They had room for 1,024 near trees of each model, but the densest young stand needs about 2,000 of 4.7 million places for details, and 88,000 of 1.2 million for whole branches. Now all kinds and models share one pool, and the GPU packs the lists in every frame (`pack_lists` in `choose_branches.wgsl`). More kinds or species need no more room. If there are too many branches, the nearest keep their details. Benchmark logs list the GPU's memory by name now. The firs' own share was 151 MB: pictures 79, lists 52.5, cards and triangles 19. Where the rest of the 260 MB came from was not traced.
2. **64 kinds of branches: built, and the default** since 2026-12-27 (`feat/branch-light`). `baker branches <folder> many` still makes 128. Decided by Ales: only branches that a player can get close to need variety. So kinds for limbs within 3 m of the ground fit better, and a limb never gets a kind whose size is off by more than 35%. In pictures, no repeats stand out. **Wider limits:** with 64, six firs from 45 m on (45, 50, 53, 62, 64 and 74 m) missed the outline test by up to 5 points at their closest level. Ales agreed to wider limits for the largest firs. Those from 40 m on now have the last column below.
3. **Light in the close pictures: built** (`feat/branch-light`). Groups, sprays and whole branches each have a second picture, half as wide, that says which way needles face: how far they lean along the twig and to its side. The part up from the card is always 1, so BC1 with two of its three colours is enough. The lab saves it for groups in `BRANCH03`, and the baker makes the others (`crates/render/src/lying.rs`). Older files still work, without it. `lab_twigs.branches` in `assets/experiments` is still the old version. The new one, saved from the lab with the same twigs, is in `C:\dev\understory-handoff\branch-light`, with the baked file of 64 kinds, a program to try it, and pictures.
4. **Depth, for shade: built** with step 3. The third colour says how much of the sky a pixel sees past what is around it on the same card. The average of every picture is 1, so nothing gets darker as a whole, and far away the difference fades. Needles never see less than 35%, because light also comes through them. The depth of pixels isn't moved in the shader: that would make the GPU skip fewer hidden pixels. Measure it as an extra for "Best" later.
5. **Steam Deck: pictures made, not built.** Ales wants good shade on the Deck more than the newest effects. Without the largest size of every tree picture, the views at Deck settings look nearly the same, and the graphics card holds 434 MB in the first view instead of 564. Only long branches right in front of the camera get blurry, most of all where step 8 shows them as pictures. Ales judges the look.
6. **RAM:** the game unpacks the pictures of a file and compresses them again. Pictures with all their sizes in the file could go almost straight to the GPU, for a file about a third larger.
7. **Only if needed:** load only species that grow near the player.
8. **Less detail in dense stands: built** (`feat/branch-light`), asked for by Ales on 2026-12-27. Where trees stand as crowded as they get, 7 on 100 m², close-up detail ends 2 m from the camera, and beyond that every branch is a picture. At half of that, the limit has moved nearly as far. Below, detail quickly comes back, and up to 0.7 trees on 100 m² all of it is there. Branches longer than 4 m keep detail a bit further, as they do elsewhere. The curve is in `crates/game/src/crowded.rs`, the 2 m are `CROWDED_METRES` in `trees.rs`, and "Trees" has a slider for them. Trees below the canopy don't follow this rule. **It rarely saves time:** pictures of whole branches are large and mostly empty, so the GPU works on many pixels for nothing. Among the densest young firs foliage stays the same, because the costly detail there is closer than 2 m. Six metres from 5 m firs it is up to 0.09 ms faster, but at 18 m firs up to 0.8 ms slower. **Ideas:** cut the cards of whole branches to the outline of what they show, as those of groups are, and draw the nearest first. The order matters: when far branches came first by accident, foliage took 0.17 ms more.

### The next species with lab twigs

Western hemlock was the second species, on 2026-12-28 (`feat/hemlock-twigs`). How to add another one:

1. **Make the library of twigs:** in the lab, choose the species, "Original", "Whole tree", "Save this tree for the game". The file goes to `assets/experiments`. Its last part is the recipe, so it is easy to check which one it was made from.
2. **Baker:** add the species to `SHARED` in `shared_branches.rs`: its models, and the names of both files. `baker branches assets/experiments western_hemlocks` bakes only one species, in about 20 seconds. The tests there run for every species in the list, but outlines need a test of their own, as for hemlock.
3. **Game:** add it to `BRANCHED` in `trees.rs`. Everything else follows from that list: which models lose their old branches, the numbers of their materials, and which files benchmarks need. A species whose file is missing keeps its old branches, and the log says so.
4. **Renderer:** all species are one library, joined while loading (`BranchedTrees::with`). A kind of branch knows the colour and bark of its wood and its pictures of needles (`Kind` in `branch_data.wgsl`). All species change from one level of detail to the next at the same distances.

**A third species doesn't fit yet.** Two times 64 kinds have 256 pictures of whole branches, the most that some GPUs can have on top of each other. And 15 models share branches, of 16 at most (`MOST_SHARING`). Ways out, not decided: put four pictures of branches on each layer, as groups already have 64, and raise `MOST_SHARING`.

**The CPU pays for every kind:** each has a few draw calls, which wgpu checks one by one. The hemlocks brought 185 more, and 0.02 to 0.04 ms.

### The whole set of living Douglas-firs

This is the newest version, and replaces the four files above. `cargo run --release -p baker branches assets/experiments` now writes two files: `douglas_firs_twigs.branches` with twigs from the lab, and `douglas_firs.branches` with the forest's own twigs, to compare. "Trees" has a list with "All sizes" or one of them, and the buttons "Lab twigs", "Own twigs" and "Old firs".

**In the real forest:** if `assets/experiments/douglas_firs_twigs.branches` exists, the living Douglas-firs of the forest have these branches, below the canopy too. Trunks, places and all other species stay. Without the file, the forest has the old firs, and the log says so. How that works:

- **Every model has its own distances** at which it gets simpler (`changes` in `tree_data.wgsl`). Trees with shared branches follow "Quality", the others the size in the picture as before.
- **Every tree with branches knows its number among all models** of the forest (the last number of `settings.places`), because there are 57 models and only ten have branches.
- **Trees below the canopy share the pictures and shapes** of the branches with the canopy, and only have lists of their own.
- **One draw call per level** draws all kinds of branches, and one all models of trees. Before, each kind and each model had its own. Every call says where in the list it begins, which needs `INDIRECT_FIRST_INSTANCE`. GPUs without that get one call for each, as before.

- **Ten trees:** 5, 18, 33, 46, 53, 64 and 74 m, and three whose top has folded over. The dead ones stay as they are.
- **One library:** all ten share 64 kinds of branches, at most 63 per tree. Each tree adds only its trunk, a list of places, and pictures for far away.
- **Lab twigs are stored once**, and a kind of branch is a list of where they go. Copying them into every branch would have needed far more memory.
- **Long twigs of old trees** are up to 4.4 m, but the lab's longest is 1.5 m. So several lab twigs sit along a thin branch of their own. None is stretched by more than 25%.
- **Brown needles** belong to the place, not to the branch, so the same branch can be green on one tree and half brown on another.
- **Folded tops** are the same branches, turned over with the trunk.
- **A knee in long limbs:** from 4 m on, the pictures of a whole branch bend halfway, so that they follow a crooked limb. That takes two more cards but no more pictures.
- **Bumps on trunks:** in the near model, trunks from 25 cm on have soft bumps and hollows up to 10 m high, each 0.5 to 2 m long and tilted by 0.5 to 5 degrees on average, as Ales asked. Short ones are at the foot. About two small lumps per metre of trunk interrupt it, such as old knots; on each side, one every 3 m or so is at the outline. Every side of a trunk is different, and some trees are rougher.
- **Bellies:** a conifer without buttresses bulges out downhill, most at 1 m above the ground and up to 3.5 m high. The steeper the slope, the larger: 0.55 m for each metre that the ground falls on 1 m, at most, and trees differ. Trunks up to 40 cm have all of it, and from 80 cm on there is none, because the baker gives those buttresses. The GPU moves the trunk (`belly` in `trees.wgsl`). A tree's slope and belly are in the last 8 bits of its height above the sea, which had no use for them: see `tree_bytes` in `trees.rs`.
- **Dirt:** up to 90 cm above the ground, bark takes on the russet of the needles there: first in its cracks, and near the ground on the plates too (`with_dirt` in `trees.wgsl`).
- **On slopes**, the game turns every tree so that its strong buttresses are uphill, up to 28 degrees off (`turn_on_slope` in `forest.rs`). On level ground any side can be anywhere.
- **Whole branches** become pictures further away the longer they are, because a picture of an 8 m limb has fewer pixels for every metre.

Outlines, compared as above. The two small trees keep the limits they had. The large ones have wider limits of their own, since their few long limbs are harder to replace by two flat pictures:

| | Size, 5 and 18 m | Size, 33 m | Same place, 33 m | From 40 m on |
| --- | --- | --- | --- | --- |
| Closest level, compared to the model | 95 to 106% | 93 to 114% | over 84% | 87 to 115%, over 79% |
| Whole branches, compared to the closest level | 87 to 106% | 78 to 118% | over 70% | 78 to 118%, over 70% |

Foliage in ms of 4.0, RX 6600 XT, 1920 x 1080, soft shadows. "All sizes" is a stand of 260 trees on 2 hectares, and its trunk views are at a sapling:

| | 6 m from the trunk ahead | 1.3 m | 0.6 m | 20 m outside | Up into the crowns |
| --- | --- | --- | --- | --- | --- |
| 18 m now | 1.93 | 1.62 | 1.58 | 0.92 | |
| 18 m Best | 1.71 | 3.90 | **4.53** | 0.77 | |
| 18 m Better | 1.20 | 3.08 | 2.90 | 0.77 | |
| 18 m Potato | 1.17 | 0.72 | 0.69 | 0.78 | |
| All sizes now | | 0.45 | 0.39 | 0.38 | 1.01 |
| All sizes, Best | | 3.76 | 3.88 | 0.38 | 0.92 |
| All sizes, Better | | 2.37 | 3.07 | 0.38 | 0.90 |
| All sizes, Potato | | 0.37 | 0.34 | 0.38 | 0.90 |

**On the laptop** (Radeon 610M, 960 x 600, on battery, 2026-12-25), with the 5 and 18 m trees before this set. Foliage in ms at 6, 1.3 and 0.6 m. The estimate for the Deck is half of it, and its budget is 8.0, so 16 here:

| | 5 m | 18 m |
| --- | --- | --- |
| Now | 3.8, 4.9, 5.2 | **17.5**, 12.9, 12.3 |
| Best | 2.7, 14.2, **22.7** | **17.4**, **59.3**, **59.4** |
| Better | 2.4, 9.4, 15.0 | 10.8, **35.2**, **36.8** |
| Potato | 2.3, 3.1, 3.3 | 9.9, 6.2, 7.1 |

So Potato is the setting for the Deck. Shadows of the 18 m stand are over budget there in every setting: 27 to 29 ms with shared branches and 39 to 41 now, of 10. That is an estimated 14 ms on the Deck, of 5.0.

### Moss and lichen on them

The firs with twigs from the lab carry hanging lichen, leafy lichen and moss on limbs that are old and bare enough. `EPIPHYTES.md` has the measurements and the guesses.

- **One model for all places.** Every tuft has the least dampness that it needs. The game gives each tree the dampness of its place, and the graphics card leaves out what doesn't grow there.
- **Slider "Moss and lichen"** in "Trees": 0 is dry, 1 is very wet. The default is 0.4, a typical place on our map.
- **Up to 60 m away**, and only while a tuft is at least 7 pixels large. Tufts throw no shadows, and pictures of far trees don't have them.

### What needles cost

Measured on 2026-12-25 on the RX 6600 XT at 1920 x 1080, in a stand of 11.5 m lab firs with soft shadows. Trees and foliage may take 4.0 ms.

| Version | 6 m to the trunk | 1.3 m | 0.6 m |
| --- | --- | --- | --- |
| Single twigs up close, as built | 2.1 ms | 5.9 ms | 5.2 ms |
| Groups of twigs are the closest level | 2.1 ms | 3.0 ms | 3.7 ms |
| Only pictures of whole branches | 0.6 ms | 0.8 ms | 0.8 ms |
| Solid cards, only to test the speed | 0.7 ms | 1.1 ms | 1.3 ms |
| The forest's own firs, of 5, 18 and 64 m | 1.7 ms | 1.4 ms | 1.1 ms |

Groups still look good at 1.3 m and are blurry at 0.6 m. Whole branches look fine from a few metres and smear up close. So groups become the closest level, and single twigs an extra for fast PCs. The plan is step 2 of "Build next" in `STATUS.md`.
