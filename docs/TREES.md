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

## Bark of Douglas-fir

A proposal, not decided yet. The best source is Robert Van Pelt, "Identifying Mature and Old Forests in Western Washington" (Washington DNR, free PDF: dnr.wa.gov/publications/lm_hcp_west_oldgrowth_guide_full_lowres.pdf), pages 53 to 66. Bark is on pages 53 to 57.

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

**Rough maps exist.** `cargo run --release -p baker bark assets/experiments/bark` grows seven, each with a height map, colours, and all of them in one picture, `all.tga`. The code is `tools/baker/src/bark.rs`. They aren't in the game yet.

**One rule decides crack width and colour**, instead of a drawing for each pattern:

- New bark forms beneath the old. A layer from when the trunk was half as thick now reaches only half of the way around, and the rest is crack. So cracks get as wide as the trunk has grown since.
- There are always 32 large cracks around a trunk. They only get further apart.
- Each year adds 0.6 mm, so the age gives the depth: 3 cm after 50 years, up to 36 cm after 600.
- Bark made after year 200 is soft. High up that begins later: 5 years for every metre. Soft bark lets go of the hard bark on top of it, and what falls on the trunk wears it off.
- Colour shows only where a flake came off and soft bark lies beneath. It fades to grey-brown.

So young trees and high parts stay grey, and colour begins at the foot. A leaning tree gets a rough, grey lower side and a smooth, colourful upper side. The input is only age, thickness, height on the trunk and wear. The numbers to turn are at the top of the file: `PER_YEAR`, `FIRST_CRACKS`, `CRACKS_AROUND`, `SOFT_FROM`, `SOFT_LATER`, and `FACETS` for the colours. The 32, the 200 and the 5 are guesses that fit the guide.

**To play with it:** open `tools/texture_lab/index.html` in a browser. It grows the same kind of bark live, with sliders, other noises, and other skins such as mud and lava. "For the game" saves an `old_bark.tga` that the baker accepts, see "Pictures and colours of leaves". It began with the rule of `bark.rs`, and is ahead of it since Ales judged the first version: small cracks come first and stop getting deeper after about 90 years (a guess), 12 large ridges around the trunk take over, ridges form a net with cracks like lenses in it, every layer keeps the size the trunk had when it was made, ridge tops break off when they are too high for their width, ridges run straight and meet a neighbour now and then (large ones about every 20 widths, small ones every 17 in the recipe Ales tuned), small ridges sit on the large ridge they belong to, crack walls show layers and narrow to a line at the bottom, ridges break across and pull apart, their tops fall off in whole pieces and turn grey again over about 20 years in shades of 5 years, and colour follows how long a layer has weathered, thin flakes follow the ridges, and lichen turns brown bark grey. `bark.rs` should get the same once the look is settled.

**Into the game:** bake about five of these for the trunk's age and height, and let the shader blend two of them ridge by ridge. Moss, lichen and charcoal come on top, by height. First needed: an age for every tree, a lean that says which side is worn, and light that follows the height map.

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
| Hemlock: branches over 10 cm thick only on old trees; brooms from mistletoe | 90 to 93 | Thickness grows with length and age | Check the thickness, add brooms |
| Noble fir: even crown into its second century, hardly any new branches after damage, rare after 400 years | 82 | Same rules as the others | Less uneven when young, no tufts |
| Silver fir: smooth bark with white lichen, flaky and purplish when very old | 100, 101 | Plain bark | Colours |
| Stages of a stand from fire to old forest, with sizes and gaps | 29 to 47 | Age of stands since the last fire | Check the placement in `forest.rs` against it |

Suggested order: a real age in years for every tree, because bark, tufts and rot all depend on it. Then epicormic tufts, then vigour, then the ancient redcedar.

## Better conifers

Agreed on 2026-12-24, after Ales looked at the first forest: conifers need more volume, above all young ones.

1. **Volume.** Four ways, each to be judged on its own, on a 5 m and an 18 m Douglas-fir. All four were built and compared. B gave way to the new limbs. A is on in the whole forest now. C and D are still a switch for the test trees: see "Trees" in the debug panels, and `STATUS.md` for what comes next.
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
