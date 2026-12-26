# How many trees a forest has, how thick they are and where they stand

What was measured in real Douglas-fir and western hemlock forests, and how `crates/game/src/forest.rs` uses it. Written on 2026-12-26. "Thick" is always the diameter of the trunk at breast height, 1.37 m above the ground.

## In short

- A real forest here has about **450 living trees per hectare** over 5 cm thick once it is older than 80 years, and about 900 before. The game had 100.
- An old one has about 60 Douglas-firs per hectare that are 1.2 to 1.4 m thick, about 40 other giants, some 170 to 190 middle trees and about as many small ones.
- Big trees keep apart. Small ones stand in clumps, and avoid the big ones.
- Most of our forest should be old: in the part of the Cascades that was studied, 84% of stands had firs of over 400 years.

## Trees per hectare, by the age of the stand

**Spies and Franklin 1991**, [The structure of natural young, mature, and old-growth Douglas-fir forests in Oregon and Washington](https://andrewsforest.oregonstate.edu/sites/default/files/lter/pubs/pdf/pub1244.pdf), table 2: 196 stands of 40 to 900 years. Trees over 5 cm. In brackets are the limits between which the true average lies with 95% certainty. The averages were worked out in a way that keeps them from adding up exactly.

| Per hectare | Young, 40 to 80 years | Mature, 80 to 195 | Old, over 195 |
| --- | --- | --- | --- |
| All trees | 935 (758 to 1,154) | 452 (373 to 548) | 448 (394 to 511) |
| Those that need light | 490 (333 to 719) | 243 (171 to 346) | 63 (49 to 79) |
| Those that bear shade | 277 (165 to 416) | 132 (64 to 223) | 270 (199 to 353) |
| Douglas-firs over 1 m thick | 0.5 | 2.5 | 19 (16 to 23) |
| Average thickness, cm | 21 (19 to 25) | 34 (30 to 39) | 31 (28 to 34) |
| How much two of three are off, cm | 12 | 22 | 32 |
| Dead ones over 50 cm thick | 25 | 14 | 24 |
| of those over 5 m tall | 5.6 | 6.1 | 12 |
| Dead ones 5 to 15 m tall | 80 | 60 | 12 |

**Tepley, Swanson and Spies 2013**, [Fire-mediated pathways of stand development in Douglas-fir/western hemlock forests](https://andrewsforest.oregonstate.edu/sites/default/files/lter/pubs/pdf/pub4839.pdf), table 1: 124 stands in the central western Cascades of Oregon, south of our map. Trees over 15 cm. The game follows this one for old stands, because it is closest.

| Per hectare | Never burned since 1470 to 1610 | A weaker fire, young firs since | A great fire after 1780 |
| --- | --- | --- | --- |
| Stands | 18 | 33 | 15 |
| All trees | 274 | 397 | 452 |
| Those that need light | 62 | 152 | 234 |
| of those over 1 m thick | 52 | 44 | 15 |
| Those that bear shade | 212 | 230 | 213 |
| of those over 80 cm thick | 39 | 16 | 11 |
| Thickness of those that need light, cm | 124, two of three within 22 | 83, within 44 | 63, within 15 |
| Thickness of those that bear shade, cm | 50, within 31 | 36, within 17 | 31, within 13 |
| Young trees and shrubs, 1.5 to 15 cm | 1,947 | 705 | 1,285 |

The rows of thickness were put back in order from the text of the PDF, whose labels had slipped. They fit the counts of large trees.

**Wind River**, southern Washington, about 500 years old, every tree over 5 cm on 12 hectares ([North and others 2004](https://northlab.faculty.ucdavis.edu/wp-content/uploads/sites/195/2016/02/Forest-Stand-Structure-and-Pattern-of-Old-Growth-Western-HemlockDouglasFir-and-Mixed-Conifer-Forests-North-2004-1.pdf), table 1): 520 trees per hectare.

| | Per hectare | Thickness in cm, and how much two of three are off |
| --- | --- | --- |
| Western hemlock | 256 | 31, 27 |
| Pacific yew | 113 | 14, 8 |
| Douglas-fir | 63 | 92, 29 |
| Pacific silver fir | 55 | 14, 14 |
| Western redcedar | 16 | 60, 46 |

[Shaw and others 2004](https://research.fs.usda.gov/treesearch/24798) counted 427 conifers per hectare on the 4 hectares around the crane there: firs are 52 m tall on average, hemlocks 19 m.

**Bagby itself**: stand BRNA in the Bagby Research Natural Area, at about 44.942 N, 122.173 W, inside our map. 16 plots of 625 m2, exactly one hectare together, begun in 1977. Every tree over 5 cm was measured eight times up to 2016 ([Franklin and others 2026](https://doi.org/10.6073/pasta/c8b0d6c4aeab713111039bdeedd12cb9), data set TV010, CC BY 4.0). Worked out from the tables of single trees and plots.

| Living trees per hectare | 1977 | 2016 | of those 5 to 15 cm | 15 to 51 | 51 to 100 | over 100 |
| --- | --- | --- | --- | --- | --- | --- |
| All | 412 | 367 | 116 | 125 | 74 | 52 |
| Western hemlock | 266 | 257 | 114 | 119 | 22 | 2 |
| Douglas-fir | 127 | 94 | 0 | 1 | 46 | 47 |
| Western redcedar | 16 | 13 | 0 | 4 | 6 | 3 |
| Pacific silver fir | 2 | 2 | 1 | 1 | 0 | 0 |
| Pacific yew | 1 | 1 | 1 | 0 | 0 | 0 |

- **Thickness in 2016**, and how much two of three are off: all 45 cm, 39. Firs 100 cm, 19, up to 140. Hemlocks 24 cm, 19. In 1977 the firs had 87 cm, 16.
- 7 of the 412 trees of 1977 were just under 5 cm.
- **Changes:** 101 trees died and 56 grew past 5 cm in 39 years.
- **Bare lower trunks:** in 1995, the last time all crowns were judged, hemlocks of 5 to 15 cm had living branches on only 15% of their height, and those of 15 to 50 cm on 25% (medians of 102 and 135 trees). Small ones that had just grown past 5 cm in 2016 had 50%.
- **How far to trust it:** it is one hectare. From how the 16 plots differ, chance alone allows about 340 to 390 trees in 2016. Many plots of this study were placed by choice, in even forest. Other stands of a hectare or more in it have 186 to 794, at different ages and heights.

**Photo series of owl habitat**, [Wright and others 2012](https://research.fs.usda.gov/treesearch/43073) (PNW-GTR-878), the places between 43 and 47 degrees north. Living trees, turned from stems per acre into trees per hectare. Every place is one plot, so they differ a lot.

| Place | Height | under 10 cm | 10 to 23 | 23 to 51 | 51 to 102 | over 102 |
| --- | --- | --- | --- | --- | --- | --- |
| Gifford Pinchot, PS16 | 597 m | 415 | 72 | 124 | 64 | 64 |
| Gifford Pinchot, PS17 | 1,033 m | 3,316 | 492 | 84 | 217 | 119 |
| Umpqua, PS13 | 863 m | 1,077 | 124 | 82 | 240 | 37 |
| H.J. Andrews, PS15 (young) | 852 m | 166 | 516 | 625 | 22 | 7 |
| Willamette, PS14 | 1,463 m | 1,327 | 383 | 143 | 69 | 0 |
| Siuslaw, PS03 (Coast Range) | 180 m | 581 | 59 | 77 | 74 | 52 |

Seedlings under 1.37 m aren't in here: there are hundreds to hundreds of thousands per hectare. They belong to the forest floor.

Which species: at 600 m hemlock 65%, Douglas-fir 24%, yew and redcedar. At 1,030 m hemlock 52%, silver fir 40%, Douglas-fir 8%. At 1,460 m silver fir 51%, mountain hemlock 23%, Douglas-fir 19%, white pine 7%.

**Not read:** Van Pelt and Nadkarni 2004 (its PDF is gone from the web, and no copy with the tables was found), Franklin and others 2002 (its file couldn't be downloaded), and the single reference stands of the H.J. Andrews Forest, which are in the same data set as Bagby. Tepley's stands lie in and around that forest.

## Where they stand

- **Big trees keep apart.** At Wind River, trees over 76 cm are spaced regularly up to 15 m, and in clumps beyond 20 m (North and others 2004).
- **All trees together stand in clumps**, at every distance that was looked at (the same study). Those that need light and those that bear shade avoid each other: significantly from 20 to 110 m.
- **Hemlocks lose their clumps as they grow.** On Vancouver Island, seedlings and small saplings stood in clumps of up to 3 m on even ground and up to 10 m on uneven ground. Trees over 15 cm stood anywhere, but kept at least about 1.5 m apart. Under big firs there were fewer seedlings ([Getzin and others 2008](https://lichtenbergkolleg.uni-goettingen.de/de/document/download/86c5771352966ee95ac3f3160303ad9b.pdf/Getzin%20et%20al.%202008.pdf)).
- **Why:** in young forests, trees die where they are crowded, so the rest gets more even. In old ones, trees die in no such pattern, which leaves gaps ([Larson and others 2015](https://andrewsforest.oregonstate.edu/pubs/pdf/pub4944.pdf)).

## Fire, and how old stands are

From Tepley and others 2013, in the central western Cascades:

- 84% of stands had Douglas-firs of over 400 years, at 30 or more per hectare in 89% of those.
- In 73% of those stands, weaker fires had burned since. They killed most thin-barked trees, and left the old firs.
- 27% of all stands had an old and a young generation of firs, and 10% three or more. 12% began with a great fire after 1780.
- Whether a stand is at the foot, middle or top of a slope explains, with the area it lies in, only 2 to 15% of how it differs from others. When its trees came, after which fires, explains 13 to 65%.

Shaw and others name 300 to 650 years between great fires. Then a tenth to a quarter of the land would have burned less than 80 years ago, if fires come by chance.

## What the game does

1. **The age of the stand** comes from wide patches of noise. Dry and sunny ground burns more often, wet ground less. That gives 8% young forest, 14% mature, and 78% over 195 years.
2. **A second noise** says where weaker fires have burned: 29% of the land has young firs between old ones.
3. **Five measured stands** (`STANDS` and `PARTLY_BURNED`) say how many trees each of three layers has, how many of them need light, and how thick they are. Between two ages, all numbers change evenly.
4. **Layer by layer**, every square of 4 x 4 m may get a tree. The ground decides how many squares do, and which species.
   - Big trees: of two that are too close, the one with the higher number wins. How close is too close is luck, between 2 and 8 m, and less in young stands. So most stand apart, and some are twins.
   - Middle and small trees: fewer within 8 m of a big one, more where big ones have fallen, and in clumps of 5 to 10 m if they bear shade.
5. **Its thickness decides a tree's shape and size**, from the trunks of the models.

**What comes out**, on ordinary ground, against the sources:

| | Game | Measured |
| --- | --- | --- |
| Young: all, and average thickness | 820, 22 cm | 935 (758 to 1,154), 21 cm |
| Mature | 516, 32 cm | 452 (373 to 548), 34 cm |
| Old | 468, 42 cm | 448 (394 to 511), 31 cm |
| Never burned: firs over 1 m | 44 | 52 |
| Never burned: firs, thickness | 128 cm | 124 to 143 cm |
| Never burned: shade trees over 15 cm, thickness | 224, 50 cm | 212, 50 cm |
| Partly burned: trees over 15 cm that need light, or bear shade | 132, 215 | 152, 230 |
| Pairs of trees over 76 cm, compared to standing anywhere: up to 3, 8 and 15 m | 0.11, 0.82, 0.98 | below 1 up to 15 m |
| Pairs of small trees up to 5 m | 1.30 | above 1 |

Tests in `forest.rs` check these. Old stands are thicker on average than those of Spies and Franklin, because Tepley's firs are: more giants, and more like the land around our map.

**Against Bagby:** old forest in the game has 468 trees per hectare, Bagby 367. The firs of the game's never burned forest are thicker (128 cm, Bagby 100 cm), with about as many over 1 m (44, Bagby 47). Nothing was changed for this: one hectare is too little to thin the whole map. Proposed, not built: about 370 trees around the hot springs, with more and thinner firs.

**Guesses, and what is missing:** how much small trees avoid big ones, how wide gaps are, and how many of each age stand on bad ground. The layers are ours: studies only name thickness. There is no yew in the game yet, although it is a fifth of all trees at Wind River: small hemlocks and cedars take its place. Trees under 5 cm are missing. Hemlocks don't stand in rows on fallen logs, because logs are planted after the trees.

## Which trees are where the camera can't see them

The whole world would have about 11 million trees, and the renderer has room for 4.19 million. Even with room, drawing small ones on far hills would cost time for nothing: big ones hide them. So there are two groups, and both follow the same rules:

- **The canopy**, 174 per hectare, is planted in the whole world: big trees, middle ones that need light, and all middle ones in young stands.
- **The undergrowth**, everything below, is planted up to 640 m around the camera, on another thread. See `undergrowth.rs`.

`DENSITY` in `forest.rs` lowers the number of all trees at once, if a forest like this is too slow. It is at 100%: every tree that was measured.
