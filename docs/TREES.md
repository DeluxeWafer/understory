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
