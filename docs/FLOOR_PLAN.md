# The next forest floor: plan and numbers

Written on 2026-12-31. **Steps 1 to 4, broken logs, conditions, litter from fall and rot, and moss, are built and in `main`.** Ales walked through all of it on 2026-12-31: "looks exceptionally good overall". Next is step 5, once there is a calendar. Ales approved the structure below, and the data and decisions to begin with are here. Photos are still to come. What the game does today is in [GROUND.md](GROUND.md).

## Start here

For the session that turns this into models and rules. Every decision and every number is on this page or in the tables below.

**What it has to look like,** as an average over ordinary old forest, with a lot of variation from place to place:

| | Aim | How sure |
| --- | --- | --- |
| Ground that shows litter | about 55% | Measured, Wind River |
| Wood and bark from 5 mm | about 16%, of which logs are about 6 | Measured, Wind River |
| Moss, thin and patchy on litter, thick on rock and wood | 14%, from 3% to 25% in most places | Measured there. Ales expects more here: see [Moss](#moss) |
| Lichen on the ground | 1 to 2%, a little on nearly every square metre | Measured, Wind River |
| Bare soil and rock | 1 to 2%, only for a reason | Measured, Wind River |
| Large and low plants above it | 58% | Decided, from [our own plots](GROUND_PLOTS.md) |
| Volume of logs | about 185 m³ per hectare instead of 294, from 45 to 360 | "Fewer" is Ales's decision. The number is Claude's suggestion, the middle of two forests |
| Logs from 50 cm thick | about 30 per hectare, mostly pieces | Measured, two forests |
| Fresh fall | Needles July to November, twigs and cones December to March | Measured, Wind River |

**Tables to work with** are in [floor_data](floor_data/README.md): every square, plot and log, and the months. The notes on what they mean are under [What the NEON data says](#what-the-neon-data-says).

**Suggested order,** each step to be judged by eye before the next:

1. **Broken logs.** Built on 2026-12-31, and good for this first layer (Ales, the same day): see [GROUND.md](GROUND.md#broken-logs). Slabs of bark and stubs of branches in the gaps are missing, and breaks don't look for rocks or other logs.
2. **Conditions:** one dampness, history, species of the trees nearby. Built on 2026-12-31, and approved by Ales: see [GROUND.md](GROUND.md#conditions-what-a-place-is-like). Logs follow history. The litter reads the species, and plants still follow the map's wetness. Seven of them were refitted to the real plots the same day: see [GROUND_PLOTS.md](GROUND_PLOTS.md#wet-and-dry-ground).
3. **Litter from fall and rot,** with needles as most of what one sees. Built on 2026-12-31, and approved by Ales: see [GROUND.md](GROUND.md#litter-from-fall-and-rot). Before moss, litter covered 76% of old forest, wood and bark 19.5%, moss 2.5%, soil and rock 2%.
4. **Moss,** on rock and wood first, then thin on litter. Built on 2026-12-31, and approved by Ales: see [GROUND.md](GROUND.md#moss). It covers 13.9% of old forest, litter 65.4%, wood and bark 18.9%, soil and rock 1.8%. One number, `MUCH` in `floor/moss.rs`, makes it more or less.
5. **Fresh fall by season,** once there is a calendar. Snow and trails after that.

**Mind these:**

- Foliage is already over budget at the densest places, and the floor in layers uses 92 of 96 models. Ales has agreed to raise the limit, not the budget. Raising it from 84 to 96 cost about 0.02 ms of culling. Models without a picture for far away (`Pictures::none`) take no memory for one.
- Pieces lie by a fixed rule and seed, never by a physics run while playing, or two machines would differ.
- `--lab-ground` is what this builds on. It is in `main` since 2026-12-31, and off by default.

## The idea

What lies on the ground follows from two numbers for each material, and not from placing things by hand:

- **how fast it falls,** which depends on the trees and shrubs nearby
- **how fast it rots,** which depends on the material, its size, and how damp the place is

Where both have been steady for long enough, the amount is fall divided by rot. That holds for needles and twigs. Logs take centuries, so they follow the history of the place instead.

## Conditions, worked out first

They are invisible. Everything below reads the same ones, so that things in one place agree with each other.

**Built on 2026-12-31** in `floor/conditions.rs`. The last column says what was planned, and what came of it.

| | Before | Changed |
| --- | --- | --- |
| **Land** | Wetness, sunlight, slope, rock, soil depth in centimetres, for every 16 m | Nothing. Soil depth is already here |
| **Dampness** | `damp.rs` serves moss on trees and on sticks. Stones and the choice of ground read raw wetness | One value for everything on the ground but plants, which also counts sun, shade, small hollows and soil depth: deep soil holds water in summer. Trees keep theirs |
| **History** | `forest.rs` knows the age of a stand and where weaker fires burned, but only living trees use it | Logs use it, too. Litter can: `Conditions::history` |
| **Trees nearby** | The floor gets position, thickness and reach of low branches (`Trunk`) | **Also the species.** `Conditions::at` gives how much each species sheds at a place, for the litter to follow |

## Layers, from bottom to top

1. **Disturbance** (new): game trails, uprooted trees. First, because everything else avoids them.
2. **Rocks** (exists).
3. **Logs** (exists, broken since 2026-12-31): amount and decay follow history since 2026-12-31, and the measured averages stay as the check. Species doesn't count yet.
4. **Moss on rocks and logs** (exists).
5. **Large plants** (exists).
6. **Blanket of litter** (exists): fall, rot, storms, sliding and piling up are there, and what it is made of. Moss catching more of it is missing.
7. **Branches, then sticks** (exists): they rest on the litter, which fills the space between them.
8. **Fine red debris** (exists): becomes "what rot leaves behind", with shed bark.
9. **Low plants** (exists), and **small ferns that root in moss** (new).
10. **Fresh fall** (new): a thin scatter on everything, moss included. The season shows here, and fallen lichen lies here.

Lichen on trees stays separate: see [EPIPHYTES.md](EPIPHYTES.md). Moss comes before litter, so that neither has to wait for the other.

## What Ales decided on 2026-12-31

- **The conditions and layers above,** even if much of the floor has to be rearranged.
- **Moss on rocks and logs follows every factor that matters,** including how well the surface holds water and everything else that keeps a place moist. This replaces "large moss is rare, except where it is very wet" for rocks and logs. Moss on trees was not part of it.
- **Game trails have much more fine red debris in many areas:** half-rotten wood gets crushed to red powder and mulch. It also coats the lowest bark and rough plant matter nearby, most of all where rain splashes it up and it cakes on. This is from Ales's own experience.
- **The limit of 84 models will be raised** (96 since 2026-12-31). The most convincing forest possible is the point of the project. What more models cost in memory and time has to be measured first.
- **Weaker hardware** will probably get cards for most things: flat cards for sticks, simpler lichen, a coarser ground.
- **Seasons** are planned, and probably an important part of the game.
- **A year has 180 days.** See [below](#how-long-is-a-year).
- **Snow lies.** How deep, where, and what it does to walking is open.
- **Fewer and more broken logs.** Pieces of one log still lie in a more or less straight line on level ground. On slopes some have rolled downhill a bit. See [How logs break](#how-logs-break).
- **Thin, patchy moss may grow on the ground,** most of all where the ground is likely to stay undisturbed. Thick moss stays on rock and wood. This replaces "hard surfaces only".
- **More moss and lichen than in the two measured forests** is what Ales expects for our map. See [Moss](#moss) for what speaks for and against it.

## Ground that changes during play (Ales's idea, not decided)

Ground that the player uses heavily becomes something like "flattened by traffic": more than about 20 passes along one line, or picking up a significant amount of dead or living plants. Clearing sticks helps to make a path. Ground cover is meant to limit how well one moves.

**A way to build it (Claude's suggestion):**

- **No ID has to be stored.** The place is the ID: a square of 50 cm is named by its position. Only squares that changed are saved, as the rest of the world is. All of the map would be 900 million squares, but 10 km of path 1 m wide is about 40,000. With one byte each, and their positions stored by tile, that is some tens of kilobytes. The budget is 1 MB for each hour of play.
- **Wear is a number that rises,** and not a switch at 20 passes: first bent plants, then broken sticks, then red mulch, then bare soil. It falls again slowly while nobody walks there.
- **Game trails use the same number.** They are squares that begin worn when the world is made. So one set of rules draws both, and an animal trail and the player's own path look alike.
- **Things that were picked up** need a list of what is gone, like felled trees: see [DESIGN.md](DESIGN.md#building-and-digging).
- **To solve:** the floor is planted anew every 8 m and that already costs one longer frame. Wear has to show without planting everything again. It has to come from the simulation and not from the picture, or two machines would differ.

**How many passes it really takes** [1]. Dry Douglas-fir forest with low shrubs at 760 m, east of the Washington Cascades, on lanes 50 cm wide. One pass is one person walking once:

| | Low shrubs under Douglas-fir | Soft leafy plants, subalpine |
| --- | --- | --- |
| Plants left after 25 passes | Not clearly fewer | Less than half |
| After 75 | 81% | |
| After 500 | 55% | 2% |
| A path is obvious after | 200 | 75 |
| One year later, where 500 had passed | 36%: it got worse | 66%: it grew back |

So 20 passes is about where soft plants visibly suffer, and early for shrubs. Tough shrubs hold out longer but don't recover, and soft plants do the opposite. Our kind of wet forest was not tested.

## How long is a year?

**180 days** (Ales, 2026-12-31), as a number that can be tuned like the length of a day. One day is 45 real minutes. Without skipping any of it:

| Days in a year | Hours of play for a year | For one season |
| --- | --- | --- |
| 365 | 274 | 68 |
| 180 | 135 | 34 |
| 120 | 90 | 22 |

Whoever sleeps through a third of every day needs a third less. With 365 many players would never see a second season. Growth, rot and litter then have to count in parts of a year and not in days, while hunger and thirst stay with the day.

**Still open:** whether the ground changes gradually or in steps, and how snow comes and goes. Today the floor is worked out as if time stood still, so this shapes the structure more than anything else.

## Numbers that were looked up

### Rot

*k* is the part that is lost in a year. Half is gone after about 0.69 / k years, which is worked out here and not from the sources. For branches and cones, the study itself expects longer: 10 to 25 years.

| Material | k | Half gone after | Where |
| --- | --- | --- | --- |
| Douglas-fir needles, first two years | 0.22 to 0.31 | 2 to 3 years | Andrews Forest [2] |
| The whole forest floor, old bits included | 0.105 | 7 years | Wind River [3] |
| Fine wood on the ground | 0.064 | 11 years | Wind River [3] |
| Fine wood off the ground | 0.050 | 14 years | Wind River [3] |
| Douglas-fir branches, about 1 cm thick | 0.059 to 0.089 | 8 to 12 years | Andrews Forest [2] |
| Douglas-fir cones | 0.047 to 0.083 | 8 to 15 years | Andrews Forest [2] |
| Douglas-fir bark | 0.005 to 0.040 | 17 to 140 years | Andrews Forest [2] |
| Logs: red alder | 0.055 to 0.083 | 8 to 13 years | [4] |
| Logs: Pacific silver fir | 0.051 | 14 years | Andrews Forest [4] |
| Logs: noble fir | 0.023 to 0.030 | 23 to 30 years | [4] |
| Logs: western hemlock | 0.016 to 0.026 | 27 to 43 years | [4] |
| Logs: Douglas-fir | 0.007 to 0.016 | 43 to 99 years | [4] |
| Logs: western redcedar | 0.009 | 77 years | Andrews Forest [4] |
| The last red-brown remains of logs | 0.007 | 99 years | Wind River [3] |

**What it means:**

- **Silver fir logs vanish three times as fast as Douglas-fir ones.** So high silver fir forest should have fewer old, mossy logs than its trees suggest.
- **Red remains last about as long as the log did.** That is where so much red debris comes from.
- **Bark outlasts the needles by far,** so flakes of bark should collect around old firs.
- **Being off the ground slows thin wood only by about a fifth here.** That is less than Claude said at first. Standing dead trees even rot faster than logs in the same study: 0.021 against 0.014 for Douglas-fir. In that rainy climate, a log on the ground may be too wet.
- **Branches rotted faster on wetter sites, but only by eye:** the study found no clear link. Needles did depend on how dry the summer is.

### Fall

- **5.9 tonnes per hectare in a year,** in 450-year-old Douglas-fir forest of the Andrews Forest, 47% of it wood and other things that aren't leaves [5]. One year of measuring, 1970 to 1971.
- **When:** needles mostly in autumn, less in winter. Cones and wood mostly in winter. Most of the whole weight comes down in winter, with the snow [5].
- **At Wind River** a third (32%) of the fine litter is wood [3].

### Moss

In four conifer forests of 65 to 170 years in southwestern Washington [6]:

- Moss covers **6.8 to 22.5%** of the ground on average, and from 0.1 to 66% in single plots. The mossiest forest is the wettest and least steep, with silver fir, at 850 to 1,035 m.
- **Most of it grew on fine litter,** simply because that is 75 to 92% of the ground. Only in the mossiest forest was it more common on rotten logs.
- **Steeper ground has less.** Slope and plants explain only 18% of how much there is, so much of it is chance, or something nobody measured.
**So thin moss on litter is right** (Ales, 2026-12-31). It lies where litter stays put long enough. Suggested signs of still ground: gentle slope, away from trails, streams and the foot of steep banks, not below the thickest fall of needles, little sun, old forest.
- **Is our map mossier?** Ales expects so. *For it:* the mossiest forest in this study is the highest, with silver fir, and much of our map is like that. *Against it:* our map gets less rain, about 3.7 mm a day against 5.1 at Wind River and 4.7 at Abby Road [13]. That is a coarse model, but all three come from the same one. Within Wind River, moss falls slightly with altitude (-0.3). So begin at the measured 14%, let dampness spread it, and let photos of our area decide.

### Snow

Worked out from 20 years of daily depths at public weather stations in the Oregon Cascades, October 2005 to September 2025 [7]. They stand in clearings: under trees there is less.

| Station | Altitude | Days a year with 5 cm or more | In the worst and best year | Deepest of a year, on average |
| --- | --- | --- | --- | --- |
| Marion Forks | 789 m | 120 | 19 to 219 | 90 cm |
| Clackamas Lake | 1,036 m | 148 | 51 to 187 | 116 cm |
| Peavine Ridge | 1,042 m | 151 | 47 to 202 | 123 cm |
| Daly Lake | 1,124 m | 135 | 17 to 212 | 135 cm |
| Santiam Junction | 1,139 m | 142 | 32 to 194 | 140 cm |
| Red Hill | 1,344 m | 212 | 116 to 249 | 307 cm |

Our map goes from 497 to 1,676 m. So **about half of it lies under snow for four to seven months,** while the lowest valleys see it come and go. In the Andrews Forest the line between the two is at about 800 m [8]. Snow does lie in the game (Ales, 2026-12-31), so it hides the forest floor for much of the year.

## What the NEON data says

Worked out by Claude on 2026-12-31 from four downloads [9 to 12]. **Wind River** (33 to 40 plots, 309 to 994 m) is natural forest and the closer match. **Abby Road** is managed for timber, with clearings, so only its forest plots are used here. Neither is on our map. The scripts are in `C:\dev\understory-handoff\kept\neon-scripts`.

### What one sees when looking down

Percent of the ground, whatever lies on top, at Wind River. Plants are counted separately, because they hang over the rest.

| | Average | Most plots (10th to 90th of 100) | Squares of 1 m that have any |
| --- | --- | --- | --- |
| **Litter:** needles, leaves, twigs under 5 mm | 55 | 37 to 68 | 100% |
| **Wood** from 5 mm, with bark and logs | 16 | 8 to 24 | 99% |
| **Moss** | 14 | 3 to 25, one has 55 | 98% |
| Lichen | 1.6 | 0.9 to 2.5 | 98% |
| **Bare soil** | 1.2 | 0.2 to 3.4 | 49% |
| Rock | 0.3 | 0 to 0.7 | 14% |

The forest plots of Abby Road are much the same: 56, 10, 11, 0.6, 1.1 and 0.4.

- **Bare soil and rock hardly show.** Litter is the floor, and everything else interrupts it. Bare soil needs a reason: a trail, a root plate, a steep bank.
- **Every square metre has a little of everything.** Moss, wood and lichen are missing from almost none, but only every fifth square is a quarter moss.
- **At least half of the moss isn't on logs.** Logs cover 6.6% of the ground, so even if all were green they couldn't make up 14%. Crews write down a mossy log as moss, so the exact share isn't known.
- **Where there is more moss, there is less litter to see** (correlation -0.71 between plots). Moss covers litter, or litter smothers moss.
- **Plants below 3 m cover about 30%** at Wind River, if they overlap by chance, against 58% on the [79 plots of our map](GROUND_PLOTS.md). Another way of measuring in another forest, so no reason to change that.

### Logs

Each log that was counted stands for 15 m³ per hectare. Logs too thick for the length of the transects were given more weight, which adds 2% at Wind River and 16% at Abby Road.

| | Wind River | Abby Road, forest | The game |
| --- | --- | --- | --- |
| Volume, m³ per hectare | 177 (± 17) | 193 (± 32) | 294, in layers 171 |
| Ground below logs | 6.6% | 5.2% | not compared |
| Logs from 50 cm thick, per hectare | 28 | 37 | in layers 39 |
| Of those, stages 1 to 5 in percent | 0, 7, 43, 32, 18 | 0, 1, 35, 53, 11 | 2.5, 6, 34, 37, 20.5 |

- **The guessed stages (`DECAYS`) hold up well.** Only fresh logs may be too common.
- **The game may have too much volume.** It follows a survey of old forest with 219 to 324. Single plots here go from 45 to about 360, so the variation matters more than the average.
- **Real logs are mostly pieces.** Of those from 50 cm thick, about 4 of 10 are shorter than 5 m, and only 2 of 10 are 13 m or longer. Those few hold more than half of the volume. The usual floor's shortest is about 12 m. For broken logs only the largest piece was measured.
- **Stages are a matter of opinion.** Of 345 logs seen more than once, 196 kept their stage, 69 moved on, and 80 were called *fresher* later. So nothing about speed of rot can be read from them.

What a log looks like, from 152 logs of both sites that were cut [12]. They were chosen by the crews, so this says nothing about how many there are:

| Stage | Bark left | In our models | Still has twigs | Breaks by hand | Keeps its shape | Water, times dry weight |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 94% | 100% | 100% | 0% | 100% | 1.1 |
| 2 | 86% | 85% | 50% | 0% | 100% | 0.9 |
| 3 | 35% | 35% | 0% | 6% | 96% | 1.5 |
| 4 | 6% | 5% | 0% | 59% | 81% | 2.1 |
| 5 | 5% | 0% | 0% | 91% | 14% | 2.2 |

Needles are gone by stage 2: 12 of 13 fresh logs had leaves or needles, then 1 of 38. The water is from November to June, and says nothing about dry summers.

### How logs break

They fall as whole trees and end as short pieces. Shares of logs from 50 cm thick, by number, at Wind River and in the forest of Abby Road:

| Stage | Logs counted | 20 m or longer | Shorter than 6 m |
| --- | --- | --- | --- |
| 1 and 2 | 41 and 11 | 44% and 62% | 40% and 22% |
| 3 | 122 and 129 | 15% and 5% | 51% and 42% |
| 4 | 81 and 209 | 6% and 4% | 41% and 42% |
| 5 | 27 and 22 | 0% and 1% | 67% and 82% |

So stage and length belong together: a mossy, sunken log 30 m long is a rarity, and a fresh one is usually whole.

**A rule to begin with (Claude's suggestion, after what Ales described).** What was built from it is in [GROUND.md](GROUND.md#broken-logs). The survey doesn't say how pieces lie to each other, so photos should check it.

- **One tree makes one line.** Place the whole tree as today, then cut it by its stage: none or one break in stages 1 and 2, two to four in stage 3, more after that. It breaks where it crosses a dip, a rock or another log, and more often towards the thin end.
- **On level ground** pieces stay in that line, with gaps from nothing to about a metre, each turned by a few degrees and tilted by its own ground.
- **On slopes it depends on how the tree fell.** Pieces lying across the slope can roll, and did so by a few metres until a trunk, a rock or level ground stopped them. Pieces pointing downhill hardly move, or slide a little along their line.
- **Rot stops it.** From stage 4 on, a piece is too flat to roll and stays where it was in stage 3.
- **Rubble in the gaps:** red crumbs, slabs of bark, stubs of branches.

### What falls, and when

Grams on a square metre in a month, caught in baskets at Wind River, 2018 to 2024. "Wood" is twigs, bark and cones. "Unsorted" was too fine or too mixed.

| | Jan | Feb | Mar | Apr | May | Jun | Jul | Aug | Sep | Oct | Nov | Dec |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Needles | 3 | 2 | 3 | 3 | 6 | 9 | 15 | 17 | 21 | 22 | 13 | 4 |
| Wood | 7 | 8 | 6 | 4 | 4 | 2 | 2 | 2 | 3 | 4 | 4 | 6 |
| Unsorted | 3 | 3 | 3 | 3 | 4 | 6 | 8 | 8 | 6 | 9 | 7 | 4 |

- **Needles fall all summer,** and not only in autumn: three quarters between July and November, most in September and October.
- **Twigs, bark and cones are the opposite:** half of them between December and March, about four times as much in February as in June.
- **In a year** 2.5 tonnes per hectare in the baskets, 1.2 of them needles, and 0.3 of longer twigs on the ground. Abby Road has 1.6 and 0.3. Anything over 2 cm thick isn't counted, so this is less than the 5.9 of the Andrews Forest.
- **Leaves** are 1% at Wind River and 11% at Abby Road, most of it in October and November.
- **Winter is less certain:** traps were snowed in at times, and some hung for months.

## Still missing

**From people who live there.** For 20 to 30 varied places, dull and bare ones included:

1. A photo straight down with a ruler in it, and one at eye level
2. The trees overhead, slope and which way it faces, wet or dry, the date, and the place as exactly as they like
3. How deep the litter is, and rough shares of needles, leaves, twigs, wood, moss and bare soil
4. Moss: what it grows on, on which side, and what similar surfaces nearby have none
5. Trails: how wide, how far the red mulch spreads, and how high it is splashed onto bark
6. Rotting wood of each main tree, wet and dry
7. Broken logs, on level ground and on slopes: how far apart the pieces lie, and how far they rolled

Ask for the right to use the photos as a reference, and as textures only if they agree to that, too.

**From data.** The plots in [GROUND_PLOTS.md](GROUND_PLOTS.md) say nothing about needles, moss, dead wood or bare soil. These do. All are from NEON, for the sites **WREF** (Wind River) and **ABBY** (Abby Road) in southern Washington. **Ales downloaded all of them on 2026-12-31,** to `C:\dev\NEON_*`: see [What the NEON data says](#what-the-neon-data-says). Since June 2026 a download needs a free account.

| What | WREF | Link |
| --- | --- | --- |
| **Ground cover and plants in percent,** squares of 1 m. The most useful one | 2016 to 2025 | [DP1.10058.001](https://data.neonscience.org/data-products/DP1.10058.001) |
| Litterfall by kind, over the year | 2018 to 2026 | [DP1.10033.001](https://data.neonscience.org/data-products/DP1.10033.001) |
| Dead wood on the ground, from 2 cm thick | 2019 to 2025 | [DP1.10010.001](https://data.neonscience.org/data-products/DP1.10010.001) |

**Not found:**

- how high rain splashes dirt onto bark (only "several decimetres" sideways)
- rot of maple leaves on land
- how deep litter is in centimetres. Data set TD028 of the Andrews Forest has it, by layer
- moss by kind of bark and rock, and how much of it grows on litter, on twigs and on soil
- how much less snow lies under trees

## Sources

Numbers were taken from the tables or the text of the papers, except where it says otherwise.

1. Cole 1993, *Trampling effects on mountain vegetation in Washington, Colorado, New Hampshire, and North Carolina*, USDA Forest Service, INT-464. [PDF](https://www.archive.org/download/tramplingeffects464cole/tramplingeffects464cole.pdf)
2. Fogel and Cromack 1977, *Effect of habitat and substrate quality on Douglas fir litter decomposition in western Oregon*, Canadian Journal of Botany. [PDF](https://andrewsforest.oregonstate.edu/pubs/pdf/pub524.pdf)
3. Harmon and others 2004, *Production, respiration, and overall carbon balance in an old-growth Pseudotsuga-Tsuga forest ecosystem*, Ecosystems 7:498, table 3. The rows had slipped in the text of the PDF, and were put back with the help of its sums. [PDF](https://www.esf.edu/quest/documents/Harmonetal.2004..pdf)
4. Harmon and others, decomposition of dead trees in the western United States, tables 4, 5, 6 and 9, with older studies. [Tables](https://andrewsforest.oregonstate.edu/pubs/webdocs/reports/decomp/tables.htm). Read through a summary by a program.
5. Abee and Lavender 1972, *Nutrient cycling in throughfall and litterfall in 450-year-old Douglas-fir stands*. [PDF](https://andrewsforest.oregonstate.edu/pubs/pdf/pub1662.pdf)
6. Evans, Halpern and McKenzie 2012, *The contributions of forest structure and substrate to bryophyte diversity and abundance in mature coniferous forests of the Pacific Northwest*, Bryologist 115:278. [Page](https://research.fs.usda.gov/treesearch/42490)
7. USDA Natural Resources Conservation Service, SNOTEL stations 614, 398, 687, 434, 733 and 712. [Reports](https://wcc.sc.egov.usda.gov/reportGenerator/). Years with more than 330 days of data.
8. Attias 2025, *Linking snowpack dynamics and summer streamflow in transient and seasonal snow zones of the Western Cascades*, thesis, Oregon State University. [PDF](https://andrewsforest.oregonstate.edu/pubs/pdf/pub5446.pdf)
9. NEON (National Ecological Observatory Network). Plant presence and percent cover (DP1.10058.001), RELEASE-2026. https://doi.org/10.48443/9g4s-hq52. Dataset accessed from https://data.neonscience.org/data-products/DP1.10058.001/RELEASE-2026 on December 31, 2026.
10. NEON (National Ecological Observatory Network). Coarse downed wood log survey (DP1.10010.001), RELEASE-2026. https://doi.org/10.48443/7ph9-ca59. Dataset accessed from https://data.neonscience.org/data-products/DP1.10010.001/RELEASE-2026 on December 31, 2026.
11. NEON (National Ecological Observatory Network). Litterfall and fine woody debris production and chemistry (DP1.10033.001), RELEASE-2026. https://doi.org/10.48443/9n0j-9844. Dataset accessed from https://data.neonscience.org/data-products/DP1.10033.001/RELEASE-2026 on December 31, 2026.
12. NEON (National Ecological Observatory Network). Coarse downed wood bulk density sampling (DP1.10014.001), RELEASE-2026. https://doi.org/10.48443/jhmy-0f52. Dataset accessed from https://data.neonscience.org/data-products/DP1.10014.001/RELEASE-2026 on December 31, 2026.
13. NASA POWER, average rain and snow 2001 to 2025 at 44.94, -122.17 (Bagby), 45.82, -121.95 and 45.76, -122.33. [Service](https://power.larc.nasa.gov/). A grid of about 50 km. The river gauge near our map has 2.3 m a year, much more than its 1.3 m, so only the comparison is of use.
