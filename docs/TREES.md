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

Colours can also be tuned while the game runs, with "Leaf colours" in the debug panels. "Save all species" writes them to `assets/leaf_colors.txt`. A colour there is what the average leaf gets, before light and haze, and before every tree's own slight tint.

## Better conifers

Agreed on 2026-12-24, after Ales looked at the first forest: conifers need more volume, above all young ones.

1. **Volume.** Four ways, each to be judged on its own, on a 5 m and an 18 m Douglas-fir. All four were built and compared. B gave way to the new limbs. A, C and D are still switches for the test trees: see "Trees" in the debug panels, and `STATUS.md` for what comes next.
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
   - Then light again, C and D.
2. **The rest of the young conifers**, and far-away pictures made from the middle model instead of the near one.
3. More trees where it is dense, some of them very close to each other, and **giants**: 15 to 20 Douglas-firs near 16 ft (4.9 m) across on the whole map, about as thick as the record. They stand on low, moist, deep soil that hasn't burned for a long time.
4. **Wind** from the world's seed and the game time: often fully calm, changing over hours, strong on ridges and weak in valleys and under trees. On calm days a light breeze goes up the slopes by day and down at night.

Sizes to aim for: ten old stands in the Oregon Coast Range had 47 to 126 trees per hectare over 50 cm thick, and the thickest tree in each was 1.3 to 2.25 m. Young stands that nobody thinned had 223 to 600 trees per hectare (Tappeiner and others, 1997, Canadian Journal of Forest Research 27). The thickest known Douglas-fir is 4.85 m (conifers.org).
