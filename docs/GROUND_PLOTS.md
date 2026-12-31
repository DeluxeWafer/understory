# What 79 real plots say

Written on 2026-12-31. The Forest Service measured the plants on 38,560 plots of mature forest in Washington, Oregon and California, and published them with coordinates [1]. Ales downloaded them. 79 lie on our map, at least 100 m from its edge. This page compares them with the game. **Since the same day, all plants of the game follow them.** The tables below show the game as it was before: [what changed](#what-changed) is at the end.

- **The plots:** `tools/baker/data/plots.txt`, made by `tools/baker/fetch_plots.py`. The whole data set (430 MB) is not in the repository; on Ales's PC it is in `C:\dev\RDS-2024-0035`.
- **What is in it:** a position, and for each plant the percent of the ground it covers. No height, slope or moisture, and nothing about needles, moss, dead wood or bare soil.
- **Where the rest comes from:** height, slope, wetness, soil and sunlight are the game's own, from the land of today and not the worn-down land of the game.

## How far to trust it

- **Height is solid.** Slope and wetness are not: the plots may be some way off their coordinates, and wetness changes a lot within 50 m. Three plots seem to stand in a stream.
- **Few plots:** 28 below 800 m, 21 up to 1000 m, 14 up to 1200 m, and 16 above. A plant that is missing in 14 plots may still be there.
- **The plots lie lower than the map:** half are below 880 m, but half of the map is below 1050 m.
- **They are of today,** and of mature forest. Who chose the places, and how, isn't in the files. Cover is probably estimated by eye.
- 0 percent is read as "a trace", and counted as 0.2.

## The game's wetness is about right

Six plants of moist ground (goldthread, foamflower, vanilla leaf, bunchberry, beadlily, Solomon's seal) follow the middle wetness within 50 m, with height taken out: rank correlations of 0.28 to 0.37. By chance, one plant gets above 0.22 only once in 20 times. The wettest third of the plots has 3.9 of the six, the driest third 1.8. A test in `ground.rs` keeps it that way.

The wetness of the single patch of 16 m says less (0.17 to 0.25), probably because of the coordinates. Slope alone says little, and soil depth almost nothing.

**Sunlight matters as much, and the choice of low plants used it only through wetness.** Bunchberry, goldthread and Solomon's seal keep to the shady side of a mountain (-0.30 to -0.35), and so do devil's club and oval-leaf huckleberry (-0.42 and -0.40). Prince's pine likes the sunny side (0.38).

## Low plants by height

First the part of all plots that has the plant, then the percent of ground it covers on average. "Game" is the share of low plants that the game would put on the same plots. A share isn't a cover: compare how the numbers rise and fall, not how large they are.

| Plant | below 800 m | to 1000 m | to 1200 m | above | Game, % of low plants | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| **Oxalis** | 0 | 0 | 0 | 6%, 0.1 | 14, 10, 0, 0 | **Wrong.** In 1 plot of 79 |
| Twinflower | 92%, 6.9 | 76%, 4.0 | 50%, 1.1 | 18%, 0.3 | 21, 17, 15, 16 | Too much high up |
| Prince's pine | 75%, 2.0 | 80%, 4.5 | 28%, 6.1 | 37%, 1.3 | 10, 7, 4, 12 | Too much above 1200 m |
| Goldthread | 35%, 5.2 | 38%, 4.3 | 71%, 2.4 | 37%, 0.8 | 13, 10, 2, 0 | Should go higher |
| Violet | 82%, 2.3 | 52%, 1.2 | 14%, 0.2 | 18%, 0.2 | 8, 6, 3, 0 | Fits |
| Blackberry | 53%, 1.5 | 57%, 1.7 | 21%, 0.3 | 0 | 5, 2, 1, 2 | Fits, but none high up |
| **Inside-out flower** | 28%, 0.7 | 33%, 0.7 | 42%, 5.9 | 56%, 4.6 | 5, 4, 1, 0 | **Upside down** |
| Foamflower | 39%, 0.9 | 47%, 1.0 | 57%, 2.8 | 56%, 3.4 | 4, 4, 6, 3 | Fits, a little more high up |
| Vanilla leaf | 46%, 0.9 | 61%, 5.0 | 71%, 6.4 | 62%, 5.9 | 11, 10, 17, 9 | Fits, less low down |
| Bunchberry | 21%, 2.2 | 57%, 3.2 | 85%, 4.9 | 68%, 7.8 | 2, 8, 16, 13 | Fits |
| Beadlily | 32%, 1.3 | 38%, 4.2 | 64%, 2.9 | 75%, 3.1 | 2, 8, 14, 12 | Fits |
| Solomon's seal | 21%, 0.5 | 28%, 0.5 | 57%, 2.9 | 56%, 1.0 | 2, 10, 15, 13 | Fits, but too much of it |
| Beargrass | 3%, 0.1 | 38%, 2.2 | 28%, 2.0 | 50%, 13.1 | 0, 0, 2, 17 | Fits, but begins lower |
| Trillium | 64%, 0.9 | 61%, 0.9 | 64%, 1.1 | 31%, 0.4 | 2, 2, 1, 1 | Fits |
| Deer fern | 7% | 0 | 7% | 6% | 2, 2, 2, 1 | Too much: in 4 plots of 79 |

**Oxalis** is a plant of the lower, wetter west. Among the 225 plots 10 to 30 km from the map and not east of it, 30% have it. Within 10 km it is 6%, and on the map 1%.

## Larger plants

| Plant | below 800 m | to 1000 m | to 1200 m | above |
| --- | --- | --- | --- | --- |
| Oregon grape | 100%, 19.6 | 100%, 14.4 | 42%, 7.4 | 31%, 4.6 |
| Rhododendron | 67%, 20.5 | 90%, 16.3 | 57%, 10.1 | 43%, 3.0 |
| Salal | 64%, 16.6 | 33%, 6.7 | 7%, 0.1 | 0 |
| Vine maple | 85%, 15.1 | 76%, 10.7 | 42%, 4.2 | 31%, 8.3 |
| Oval-leaf huckleberry | 28%, 0.8 | 38%, 6.3 | 85%, 16.0 | 43%, 3.8 |
| Thinleaf huckleberry | 14%, 0.2 | 38%, 1.1 | 71%, 1.8 | 93%, 12.6 |
| Red huckleberry | 67%, 2.9 | 90%, 5.2 | 42%, 0.7 | 0 |
| Devil's club | 0 | 4%, 0.1 | 35%, 9.4 | 37%, 4.7 |
| Sword fern | 25%, 0.9 | 28%, 0.7 | 0 | 25%, 0.4 |

The heights fit the game's rules well for salal and the three huckleberries. **Sword fern is rare here:** it covers 0.6% on average, and at most 10%. The 34% in [GROUND.md](GROUND.md#plants) are from places where it rules. **Devil's club** stands higher than in the game, which has it from the lowest valleys on, best up to 1050 m. In the plots it begins near 1000 m.

The map of shrubs in [UNDERGROWTH.md](UNDERGROWTH.md) agrees weakly with the shrubs in the plots (0.27), and the one of herbs with the herbs (0.19, which can be chance).

## How much is covered

The plots are much greener than the game. If plants overlap by chance, those of the game's species that are on this page, without vine maple, cover **58%** of a plot on average, and between 30 and 85% in 8 of 10 plots. Ales chose 27% on 2026-12-26, from eight measured plots elsewhere in the western Cascades.

Part of this is the method. An estimate by eye usually counts everything inside the outline of a plant, with the holes between its leaves. So 58% isn't directly comparable, but the difference is large.

## Common here, and missing in the game

| Plant | Plots of 79 | Cover on average |
| --- | --- | --- |
| Dwarf bramble, *Rubus lasiococcus* | 26, most of them above 1000 m | 1.2% |
| Columbian windflower, *Anemone deltoidea* | 33 | 1.7% |
| Rattlesnake plantain, *Goodyera oblongifolia* | 44 | 0.8% |
| Baldhip rose, *Rosa gymnocarpa* | 38 | 1.2% |
| Little prince's pine, *Chimaphila menziesii* | 36 | 1.4% |

## What changed

Ales decided on 2026-12-31: "All should be as the Plots will it." So every plant follows them now, the ferns too, and the cover went from 27% towards their 58%. The test `plants_grow_where_real_plots_have_them` in `floor.rs` prints this table. Percent of the ground on the same 79 plots, below 800 m, up to 1000 m, up to 1200 m, and above:

| Plant | Plots | All | Game | All |
| --- | --- | --- | --- | --- |
| Sword fern | 0.9, 0.7, 0.0, 0.4 | 0.6 | 0.9, 0.8, 0.3, 0.0 | 0.6 |
| Salal | 16.6, 6.7, 0.1, 0.0 | 7.7 | 16.0, 7.2, 0.0, 0.0 | 7.6 |
| Oregon grape | 19.6, 14.4, 7.4, 4.6 | 13.0 | 17.7, 16.5, 11.0, 2.4 | 13.1 |
| Rhododendron | 20.5, 16.3, 10.1, 3.0 | 14.0 | 17.3, 15.9, 12.5, 6.8 | 14.0 |
| Thinleaf huckleberry | 0.2, 1.1, 1.8, 12.6 | 3.2 | 0.0, 0.1, 5.8, 10.5 | 3.2 |
| Red huckleberry | 2.9, 5.2, 0.7, 0.0 | 2.5 | 3.9, 3.8, 1.2, 0.0 | 2.6 |
| Lady fern | 0.1, 0.0, 1.2, 0.6 | 0.4 | 0.3, 0.5, 0.5, 0.3 | 0.4 |
| Oval-leaf huckleberry | 0.8, 6.3, 16.0, 3.8 | 5.6 | 1.2, 7.0, 13.6, 6.0 | 5.9 |
| Devil's club | 0.0, 0.1, 9.4, 4.7 | 2.7 | 0.0, 1.4, 7.9, 4.3 | 2.6 |
| Oxalis | 0.0, 0.0, 0.0, 0.1 | 0.0 | 0.6, 0.0, 0.0, 0.0 | 0.2 |
| Twinflower | 6.9, 4.0, 1.1, 0.3 | 3.8 | 7.0, 4.2, 0.3, 0.0 | 3.7 |
| Prince's pine | 2.0, 4.5, 6.1, 1.3 | 3.3 | 3.6, 4.9, 1.6, 1.5 | 3.1 |
| Goldthread | 5.2, 4.3, 2.4, 0.8 | 3.6 | 4.2, 3.4, 2.8, 1.1 | 3.1 |
| Violet | 2.3, 1.2, 0.2, 0.2 | 1.2 | 1.3, 1.2, 0.3, 0.0 | 0.9 |
| Blackberry | 1.5, 1.7, 0.3, 0.0 | 1.0 | 1.5, 0.8, 0.0, 0.0 | 0.8 |
| Inside-out flower | 0.7, 0.7, 5.9, 4.6 | 2.4 | 0.2, 1.6, 5.1, 3.8 | 2.2 |
| Foamflower | 0.9, 1.0, 2.8, 3.4 | 1.8 | 2.4, 1.4, 1.3, 1.2 | 1.7 |
| Vanilla leaf | 0.9, 5.0, 6.4, 5.9 | 4.0 | 4.2, 4.7, 4.2, 2.4 | 4.0 |
| Bunchberry | 2.2, 3.2, 4.9, 7.8 | 4.1 | 1.3, 4.9, 6.3, 4.2 | 3.7 |
| Beadlily | 1.3, 4.2, 2.9, 3.1 | 2.7 | 0.8, 3.5, 4.8, 3.8 | 2.8 |
| Solomon's seal | 0.5, 0.5, 2.9, 1.0 | 1.0 | 0.2, 1.1, 1.4, 1.1 | 0.8 |
| Beargrass | 0.1, 2.2, 2.0, 13.1 | 3.6 | 0.0, 0.4, 4.0, 10.0 | 2.8 |
| Trillium | 0.9, 0.9, 1.1, 0.4 | 0.8 | 0.7, 0.9, 0.8, 0.4 | 0.7 |
| Deer fern | 0.1, 0.0, 0.1, 0.0 | 0.1 | 0.1, 0.1, 0.2, 0.1 | 0.1 |

Plants of one kind that overlap count once in both.

- **All plants together** cover 54% of the ground on average over the whole map, and 49% on the floor in layers, where some find no room between trees, logs and each other. Letting them stand closer there gave only 2% more, and too many things to draw.
- **Why not 58%:** the 58% assume that different plants overlap by chance, and the map lies higher than the plots, where shrubs are fewer. More low plants would also hide too many twigs: a test compares those with real forests.
- **The barest parts of the forest** have a third of the usual shrubs now, and not none.

**Still different:**
- **Devil's club** still likes wet ground more than in the plots: see the next part.
- **Oval-leaf huckleberry, bunchberry and inside-out flower** are most common at slightly other heights.
- **Ferns that hold on to trunks, logs and rocks** are left as they were. The plots don't tell where a fern stands.
- **Plants the game doesn't have** are in the table above. They need models first.

## Wet and dry ground

Until the evening of 2026-12-31, how much wetness each plant likes was a judgement: words such as "moist" in a book, turned into numbers. Cover, height and sun already followed the plots. Ales decided that wetness should follow the data, too. Percent of the ground on the driest, middle and wettest third of the 79 plots, for the plants whose rule changed:

| Plant | Plots | Game before | Game now |
| --- | --- | --- | --- |
| Sword fern | 1.1, 0.3, 0.3 | 0.1, 0.5, 1.1 | 0.5, 0.6, 0.7 |
| Oregon grape | 14.3, 14.2, 10.4 | 15.8, 13.8, 9.5 | 14.6, 13.9, 10.8 |
| Devil's club | 1.3, 5.1, 1.5 | 0.0, 1.2, 7.6 | 0.9, 3.1, 3.8 |
| Twinflower | 2.4, 2.9, 6.0 | 5.3, 3.5, 2.7 | 4.1, 3.5, 3.4 |
| Prince's pine | 5.9, 1.3, 2.7 | 6.2, 2.5, 1.3 | 4.9, 2.6, 1.9 |
| Inside-out flower | 1.7, 2.1, 3.4 | 0.2, 2.2, 4.8 | 1.1, 2.1, 3.3 |
| Foamflower | 1.5, 1.9, 2.0 | 0.2, 1.3, 4.0 | 0.7, 1.5, 2.9 |

"Before" has the level of the plots, so only the shape differs. The test `plants_are_no_choosier_about_wetness_than_in_real_plots` prints all 24 plants and keeps these seven from drifting away.

**The pattern:** the book made plants too choosy. In the plots, plants of wet ground also grow on middling ground, and plants of dry ground don't stop where it gets moist. Part of that is blur: the plots are some way off their coordinates, which mixes wet and dry places. The game's numbers are averages over 100 m around each plot, which makes up for some of it.

**How a change was chosen:** each plant's rule was refitted, and tried on plots that were held back from the fit. Refitting wetness brought the error on those down by about 5% on average, compared with only correcting the amounts. Refitting height as well made it worse: with 79 plots, that learns their quirks. The final numbers were then chosen by hand near those fits, with all plots in view, so they are not a blind result.

- **Clear on held-back plots:** devil's club, foamflower, inside-out flower, twinflower and sword fern.
- **Weaker, so changed only a little:** Oregon grape and prince's pine. They fit all plots better, with 95% or more of resampled sets of plots agreeing, but held-back plots showed no gain.
- **Left as they were, because the plots don't decide it:** salal and rhododendron. Both have most cover on the *middle* third of the plots, and no other rule that was tried fits clearly better. The same goes for the other plants.
- **Devil's club is a compromise.** The plots show no liking for wet ground at all, while every book calls it a plant of wet places. In the game it starts on drier ground than before and still grows about twice as densely on wet ground as elsewhere.

## Would it work for a new area?

**Partly, and this can't be tested yet.** The rules use only things that can be worked out for any land: height, slope, wetness, sun. But they were fitted to the same 79 plots they are compared with. On plots that were held back, the best rules were only about 6% better than using the average of each plant everywhere. So the averages of an area come out well, and single places much less so.

- **What would test it:** land and plots of a neighbouring square. The data set has about 119 plots on the square to the east of ours, 97 to the north, and 701 within 30 km. `fetch_terrain.ps1` can fetch another square of the same lidar (about 58 MB each), if the lidar covers it.
- **What would be missing further away:** climate. Oxalis shows it: 30% of the plots 10 to 30 km to the west have it, and 1% of those on our map. Height stands in for snow and warmth here, but not between the wet west and the dry east.

## Source

1. Hochhalter, Patricia A.; Simpson, Michael. 2024. Standardized vegetation cover data from mature forests on federal lands of Washington, Oregon, and California. Fort Collins, CO: Forest Service Research Data Archive. https://doi.org/10.2737/RDS-2024-0035
