# Low plants

The herbs, small ferns and creeping stems of an old forest in the western Cascades of Oregon, between 500 and 1600 m: what the sources say, what the models show, and what is a guess. Written on 2026-12-26.

Since 2026-12-29, all but deer fern grow from the "Usual" recipes of the plant lab, in `tools/plant_lab/recipes`. **Those are Claude's first versions, and nobody has checked them.** Models and pictures are in `tools/baker/src/ground_plants.rs`. Where each plant grows is in `crates/game/src/low_plants.rs`. How much of the ground has low plants at all is decided in `floor.rs`, see [GROUND.md](GROUND.md).

To see them: `cargo run --release -p baker floor assets/experiments`, start the game, press F1, choose "Foliage and debris", and turn on "Stones, logs and plants".

## What they look like

Sizes without another number come from Dyrness and Acker [1]. "Drawn" is what the models use.

| Plant | Real size | How it grows | Drawn |
| --- | --- | --- | --- |
| Twinflower, *Linnaea borealis* | Leaves 7 to 25 mm long and 5 to 15 mm wide, in pairs. Upright shoots below 10 cm | Slender woody stems creep over the ground and root at their joints: a loose mat | Mat 1.4 m wide and 1 to 4 cm high, shoots to 9 cm. Leaves 9 to 17 mm. Two models |
| Bunchberry, *Cornus canadensis* | 5 to 20 cm tall. 4 to 7 leaves of 2 to 8 cm in one whorl on top. Veins follow the edge | Rhizomes: dense patches, also on rotten wood | 118 stems, 5 to 15 cm tall, whorls 9 to 14 cm wide. Two models |
| Vanilla leaf, *Achlys triphylla* | Leaf 5 to 20 cm wide on a stalk of 10 to 30 cm. Three fans with a few coarse waves, the middle one smaller [2] | No stem: every leaf comes from a rhizome on its own. Dense colonies | 74 leaves, 12 to 20 cm wide, 9 to 29 cm up, held flat. Two models |
| Oregon oxalis, *Oxalis oregana* | Leaflets up to 4.5 cm wide, three hearts to a leaf. Stalks 3 to 20 cm | Scaly rhizomes: carpets | Leaves 7 to 9 cm wide in two layers, 5 to 15 cm up. Two models |
| Cutleaf goldthread, *Coptis laciniata* | Below 20 cm. Three leaflets of 2 to 5 cm, each cut into three and toothed. Evergreen | Thin rhizomes: loose patches | Leaves 7 to 11 cm wide in groups of three, shining, 4 to 12 cm up |
| Inside-out flower, *Vancouveria hexandra* | 20 to 40 cm. Leaves of nine or more leaflets, each with three blunt lobes [3] | Rhizomes. Wiry stalks: an airy layer that one can see through | Leaves 17 to 24 cm wide, 12 to 32 cm up |
| Deer fern, *Struthiopteris (Blechnum) spicant* | Fronds without spores 20 to 100 cm, 35 to 70 pairs of leaflets of 1 to 5.5 cm. Those with spores are longer, with very narrow leaflets | One tuft. The first kind lies out flat, the second stands up in the middle [4] | From Ales's recipe: 20 fronds of about 40 cm lying out, 5 of about 50 cm upright, with fewer and very narrow leaflets on dark brown stalks |
| Foamflower or coolwort, *Tiarella trifoliata* and *unifoliata* | Leaves 1.5 to 7 cm long and up to 9 cm wide (12 for the second kind), on stalks two to three times as long | Leaves from the ground around short rootstocks: small clumps | 18 clumps of six leaves, 7 to 11 cm wide. Half have three leaflets, half have five lobes |
| Western trillium, *Trillium ovatum* | 10 to 40 cm tall. Three leaves of 5 to 15 cm, often as wide as long | Hardly spreads, mostly from seed: alone or a few together | Three stems of 13, 22 and 29 cm |
| Prince's pine, *Chimaphila umbellata* | 10 to 30 cm. Leathery leaves 3 to 7 cm long and 0.5 to 2.5 cm wide, sharp teeth, in whorls | Rhizomes, slowly: scattered stems | 40 stems of 9 to 23 cm with one to three whorls, dark and shining |
| Queencup beadlily, *Clintonia uniflora* | Two or three leaves of 7 to 15 cm, a third as wide | Rhizomes: patches | 28 plants with leaves of 11 to 18 cm that lean outwards |
| Evergreen violet, *Viola sempervirens* | Heart-shaped leaves of 1 to 3 cm [5]. Thin runners | Mat | Mat 1 m wide, 2 to 7 cm high |
| Starry Solomon's seal, *Maianthemum (Smilacina) stellatum* | 20 to 70 cm. Leaves 5 to 17 cm long and 1.5 to 5 cm wide in two rows. Stem bends at each leaf | Rhizomes: open groups | 34 arching stems, 28 to 50 cm long |
| Trailing blackberry, *Rubus ursinus* | Stems to 6 m. Three leaflets of 3 to 10 cm with two sizes of teeth | Runs over the ground, wood and stones, roots at its tip | Six stems of 1.4 m side by side |
| Beargrass, *Xerophyllum tenax* | Leaves 30 to 100 cm long and 2 to 6 mm wide, tough and olive green [6] | Dense tussocks | One tussock of about 440 leaves, 40 to 75 cm long, 50 cm high |

**Darker and bluer** (Ales, 2026-12-31): all plants on the ground reflect about 40% less light than their models say, with a hue closer to blue, except Oregon grape and rhododendron. That includes ferns, huckleberries, salal and oxalis. `floor/plant_colors.rs` multiplies the green parts, near and far, on both floors. The recipes and the models stay as they are.

No plant has flowers or fruit, because the game has no seasons for them yet.

All 15 are in the plant list of [1], so no species of the first plan was dropped or swapped.

## Where they grow

**79 real plots on our map say where this is wrong:** see [GROUND_PLOTS.md](GROUND_PLOTS.md). Since 2026-12-31, all of the heights and strengths below follow them, and wetness where they are clear about it. The words in "What the source says" are from before.

Dyrness and Acker [1] name the plant associations in which each species has most cover. The Pacific silver fir zone begins at about 900 m (3,000 feet) and ends at about 1500 m [7]. In the table, "best" is the range in which a plant reaches its full strength in the game. Wetness goes from 0 for a dry ridge to 240 for soaked ground.

| Plant | What the source says | Best height, m | Best wetness | Strength |
| --- | --- | --- | --- | --- |
| Twinflower | More than 25% cover with Oregon grape, salal and rhododendron. Moderately dry to moist | up to 650 | 20 to 160 | 95 |
| Prince's pine | The dry end, up to 28% cover. Not on the driest ground | 300 to 1150 | 0 to 90 | 78 |
| Goldthread | About 5% with rhododendron and Oregon grape. Moist soil | up to 1000 | 50 to 130 | 70 |
| Evergreen violet | With twinflower, trillium and sword fern. 30 to 1400 m [5] | up to 1000 | 80 to 170 | 42 |
| Trailing blackberry | Small amounts in old forest, dry to wet, less with height, up to 2000 m | up to 800 | 0 to 200 | 38 |
| Oxalis | Over 75% cover in some stands, with sword fern. Warm and very wet ground | up to 600 | 230 to 240 | 120 |
| Inside-out flower | 4 to 6% with oxalis, sword fern and vanilla leaf. Very moist | 1150 to 1650 | 180 to 230, fading slowly | 105 |
| Foamflower | 3 to 12%. Cool, moist to very moist | 200 to 1500 | 200 to 240, fading slowly | 62 |
| Vanilla leaf | Common everywhere, most in the silver fir zone on moist ground. Up to about 1500 m [2] | 600 to 1400 | 105 to 230 | 80 |
| Bunchberry | 13% in two associations of the silver fir zone. Moist to very moist | 950 to 1650 | 90 to 220 | 83 |
| Queencup beadlily | Most in the silver fir zone. Up to about 1500 m | 950 to 1450 | 80 to 200 | 72 |
| Starry Solomon's seal | 22 to 25% in two associations of the silver fir zone | 950 to 1550 | 85 to 230 | 45 |
| Beargrass | Named together with Pacific silver fir and big huckleberry [7] | from 1400 | 0 to 130 | 180 |
| Trillium | 1% or less, but in half of all plots | up to 1000 | 60 to 220 | 8 of 100 plants |
| Deer fern | Very moist to wet, typical of old forest | up to 1400 | 160 to 240 | 3 of 100 plants |

**Sun and shade.** Sunlight comes from how steep a slope is and which way it faces. Goldthread, bunchberry and Solomon's seal like shady slopes most, then beadlily, foamflower, vanilla leaf and inside-out flower. Prince's pine likes sunny ones. On the shadiest slopes a plant can be up to twice as strong. The order follows the plots, and how strong the effect is was judged from them.

**How one is chosen.** Creeping plants make patches of a single species, several metres wide. So each species has its own smooth noise. At every place the strength from the table is multiplied by the noise, and the plant with the highest result wins. A little luck lets patches grow into each other at their edges. Trillium and deer fern don't creep: they stand between the others with a fixed chance. The number of low plants is the same as before.

## What still looks wrong

- **Flat on slopes.** A model tilts along one direction only, and isn't bent. On steep ground, one side of a patch or of a beargrass tussock floats a little, and the other goes into the soil.
- **Ends of patches.** Low plants fade out 30 to 40 m away. The ground there is bare. The tall ones (beargrass, Solomon's seal, deer fern) could be seen from further.
- **Inside-out flower:** its leaflets overlap so much that three look like a "C". The recipe has them too close together or too large.
- **Trailing blackberry** and evergreen violet are hard to see from eye height.
- **All leaves are perfect:** no holes, no brown edges, no old leaves, no wet shine.
- **Light doesn't come through leaves**, so patches in the sun look a bit solid.
- **Plants ignore each other:** a patch can grow through a log or into a sword fern.

## What is a guess

- **All strengths.** They follow the order of the covers in the source, not their exact numbers. The winner takes the whole place, so rare plants are rarer than their number says.
- **Wetness.** The source only has words such as "moist". Turning them into numbers is a judgement. Four of the low plants follow real plots instead since 2026-12-31: twinflower, prince's pine, inside-out flower and foamflower. See [GROUND_PLOTS.md](GROUND_PLOTS.md#wet-and-dry-ground).
- **Where each range fades out.** The source gives zones, not exact limits.
- **How wide patches are** (4 to 8 m), and how far shoots are apart in them.
- **How many leaves** deer fern and beargrass have. No count was found.
- **How far leaves are apart on a blackberry stem**: 11.5 cm.
- **Colours.** From photographs, compared by eye. Light in photographs varies a lot. Since 2026-12-30, the leaves of the 14 plants from "Usual" recipes, except oxalis, are darker and a little bluer, as Ales asked after a walk: red x 0.68, green x 0.70, blue x 0.82 of the colours before, as they are written in the recipes.

## Sources

1. Dyrness, C. T., Acker, S. A. 2010. [Ecology of common understory plants in northwestern Oregon and southwestern Washington forests](https://andrewsforest.oregonstate.edu/pubs/pdf/pub4949.pdf). H. J. Andrews Experimental Forest, publication 4949. Its measurements of leaves come from Hitchcock and others, *Vascular Plants of the Pacific Northwest*.
2. [Achlys triphylla, Wikipedia](https://en.wikipedia.org/wiki/Achlys_triphylla) and [Useful Temperate Plants](https://temperate.theferns.info/plant/Achlys+triphylla).
3. [Vancouveria hexandra, Oregon State University](https://landscapeplants.oregonstate.edu/plants/vancouveria-hexandra). Sources differ on the number of leaflets: from 9 to 15 in most.
4. [Blechnum spicant, North Carolina State University](https://plants.ces.ncsu.edu/plants/blechnum-spicant/) and [hard fern, Woodland Trust](https://woodlandtrust.org.uk/trees-woods-and-wildlife/plants/ferns/hard-fern/). Only summaries of both were read.
5. [Viola sempervirens, Wikipedia](https://en.wikipedia.org/wiki/Viola_sempervirens) for leaves, and [Useful Temperate Plants](https://temperate.theferns.info/plant/Viola+sempervirens) for heights above the sea.
6. [Xerophyllum tenax, Wikipedia](https://en.wikipedia.org/wiki/Xerophyllum_tenax).
7. Pacific silver fir zone of the Mt. Hood National Forest, from summaries of the Forest Service guide of Hemstrom and others 1982. The guide itself was not read.

Outlines of leaves were compared with one photograph each from Wikipedia of vanilla leaf, prince's pine, goldthread, bunchberry, twinflower, oxalis, deer fern, foamflower, trillium and inside-out flower. For beadlily, violet, Solomon's seal, blackberry and beargrass there was no photograph, only descriptions. The Fire Effects Information System, Jepson eFlora and Flora of North America refuse automatic readers, so they weren't used.
