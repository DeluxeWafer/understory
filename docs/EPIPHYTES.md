# Moss and lichen on trees

What was measured in old Douglas-fir forests, and what the baker makes of it (`tools/baker/src/epiphytes.rs`). Plants and lichens that live on trees without feeding on them are called epiphytes. Moss on stones and logs is in `GROUND.md`.

## The rule

Moss only grows on hard surfaces such as large wood, and large moss and leafy lichen are rare except in very wet places. **Hanging lichen is different** (Ales, 2026-12-30): it grows in every old forest, in long strands high up and short tufts on dead branches lower down, more of it the higher a place is above the sea, and hardly any on young trees. **Sticks on damp ground** may have fluffy moss too, from 14 mm on (Ales, 2026-12-30): see [GROUND.md](GROUND.md#the-look-of-the-floor). These are decisions for the game. Real old forests of this area have more than that on average: see "How much".

**For moss on rocks and logs on the ground, this rule is to be replaced** (Ales, 2026-12-31) by one that counts every factor: see [FLOOR_PLAN.md](FLOOR_PLAN.md). Thin, patchy moss may grow on litter, too. Moss on trees keeps the rule.

## How much

Tonnes per hectare, from three stands (McCune 1993 [1]). The oldest is in the H.J. Andrews Forest, in the same mountains as our map, at 915 m:

| | 95 years | 145 years | Over 400 years |
| --- | --- | --- | --- |
| Leafy lichens that take nitrogen from the air, mostly *Lobaria oregana* | 0 | 0 | 1.14 |
| Hanging hair lichens, *Alectoria* and *Bryoria* | 0.03 | 0.12 | 0.18 |
| Other lichens | 0.92 | 0.75 | 0.55 |
| Mosses and liverworts | 0.18 | 0.01 | 0.78 |

- Branches hold 10 to 100 times as much as trunks [1].
- **Used:** the share at each age, compared to 400 years, in between on a straight line. Nothing before 50 years is a guess. Moss was lower at 145 years than at 95, which says more about those two stands than about age, so both use the average of 0.12.
- **Not used:** the total weight. No picture shows grams, so the number of tufts for each metre of limb is a guess, judged by eye.

## Is hanging lichen everywhere?

Looked up on 2026-12-30, because Ales asked whether beard lichen grows in every part of the forest. From abstracts and summaries, not from reading the new papers in full:

- **In nearly all old forest, yes, but mostly high up.** Hair lichens lead in the upper crowns, and *Usnea*, the real beard lichen, is most common near the tops [2]. The table below has hair lichens at 22 m on average.
- **Age matters most.** All lichens together: about 4.7 tons per hectare in a forest of 510 years, and 0.2 in young ones [9].
- **Wetness of the place matters little for the total:** 117 stands in the Blue River area had about as much beside streams as on slopes. Beside streams there are more lichens that take nitrogen from the air [10].
- **Altitude matters:** hair lichens are among those that lead from 950 to 1,470 m, those with nitrogen from 470 to 950 m [10].
- Most of it here is *Alectoria sarmentosa*, witch's hair, and not *Usnea*.

So hanging lichen has a rule of its own now: see "The rule".

## How high up

From the top down: other lichens, hair lichens, leafy lichens, mosses [1]. Zones move up as a forest gets older or where it is wetter. McCune calls that the similar gradient hypothesis. In a very old, wet forest, leafy lichens reached almost to the tops [2].

Limits at the Wind River canopy crane, where the canopy is 50 to 60 m tall, with the standard deviation in brackets [2]:

| | From | To |
| --- | --- | --- |
| Mosses | The ground | 28 m (6) |
| Leafy lichens | 9 m (6) | 34 m (6) |
| Hair lichens | 22 m (11) | The top |

**Used:** these limits as parts of a canopy of 57 m. *Bryoria* begins higher than *Alectoria*, at 36 m, which is a guess. How far zones move with moisture is a guess as well.

## Where on a limb

- Leafy lichens lie on the upper side of limbs, in "large lettuce-like wads 20 cm or more across" [3].
- Mosses are thick mats on the upper side, within 1 to 2 m of the trunk [3].
- Hair lichens hang from thin branches [3], and most of all from the inner part that has lost its needles [5].
- **Used:** a dead limb began to be bare when the crown moved up past it, which follows from the height curve in `GROWTH.md`. For dead limbs inside the crown that is a guess of 5 to 70 years. The inner part of a living limb became bare when the baker's own rule for needles says so. The longer wood has been bare, the more there is: 63% of the most after 30 years for hair, 50 for moss and 60 for leafy lichen. Those three are guesses. Moss needs 21 years or more to form mats [8].
- Moss only grows on limbs thicker than 5 cm. The number is a guess that follows from the rule above.

## How long

- *Alectoria* gets up to 110 cm long, and 30 to 50 cm is more typical. *Bryoria fremontii* reaches 20 to 40 cm, *B. pseudofuscescens* less than 15 [5].
- Pieces that break off keep their length in check: half of what *Bryoria* grows in a year falls down [5]. Clumps in one study tripled their weight in 7 years [6].
- Lobes of *Lobaria oregana* grow up to 9.4 mm a year [7].

**Used:** something that grows at a steady speed and breaks at a chance that is always the same has lengths with an exponential distribution: many short ones and few long ones.

```
length = min(growth * years bare, -usual * ln(random))
```

| | Growth in a year | Usual length | Longest |
| --- | --- | --- | --- |
| *Alectoria* | 2 cm | 14 cm in the open, 34 in shelter | 110 cm |
| *Bryoria* | 1 cm | 7 cm in the open, 15 in shelter | 40 cm |
| *Lobaria*, whole wad | 1.2 cm | 10 cm, and 6 on top | 36 cm |
| Fringe of moss | 4 mm | 7 cm | 22 cm |

Growth in centimetres and the usual lengths are guesses that fit the numbers above. That shelter makes strands longer is a guess too: wind breaks them.

## How damp

The map has a wetness for every place. The game turns it into a number from 0 to 1 (`crates/game/src/damp.rs`). Half of our map is below 0.38, and a tenth is above 0.85. The typical place is 0.4. Land beside open water counts as at least 0.85, which is a guess. **This value is for trees only.** The floor in layers has its own, which also counts sun, soil and small hollows: see [GROUND.md](GROUND.md#conditions-what-a-place-is-like).

Each tuft has the least dampness that it needs. How many grow at a dampness *d*, compared to a very wet place, is a guess that follows the rule:

| | Rises with | At 0.4 |
| --- | --- | --- |
| Moss | d⁵ | 1% |
| Leafy lichen | d⁴ | 3% |

Hanging lichen follows the altitude *a* instead, from 0 at 450 m to 1 at 1,450 m. Our map goes from 497 to 1,676 m. How steeply it rises is a guess:

| | Rises with | At 950 m |
| --- | --- | --- |
| *Alectoria* | 0.35 + 0.65 a | 68% |
| *Bryoria* | 0.12 + 0.5 a | 37% |

Far below the crown there is a quarter of the *Alectoria* that is up there, and it is about a third as long. Both are guesses. Its strands are pale and get more light than wood does, or nobody could see them between needles. They are drawn from 2.5 pixels on and up to 90 m away, other tufts from 7.

**On the faces of trunks** (Ales, 2026-12-30: "hanging off of tree faces in some places"): up to 15 patches with 34 short strands each, from 1.6 to 14 m, more of them low. Almost half of the patches grow everywhere, the others only further up in the mountains, and none on trunks thinner than 50 cm. They have a picture of their own with ragged tops. All numbers are guesses.

Where it is only just damp or high enough, lichens have 45% of their size. They have all of it where the place is damper by 0.35 than they need. Both are guesses. Moss always has its full size: its pieces have to meet around the limb, and smaller ones leave bare wood between them.

## Sources

Read in full or in the parts that matter:

1. McCune 1993, *Gradients in epiphyte biomass in three Pseudotsuga-Tsuga forests of different ages in western Oregon and Washington*, Bryologist 96:405. [PDF](https://andrewsforest.oregonstate.edu/pubs/pdf/pub1516.pdf)
2. McCune and others 1997, *Vertical profile of epiphytes in a Pacific Northwest old-growth forest*, Northwest Science 71:145. [PDF](https://andrewsforest.oregonstate.edu/sites/default/files/lter/pubs/pdf/pub3457.pdf)
3. Pike and others 1975, on epiphytes of a 450-year-old forest. [PDF](https://andrewsforest.oregonstate.edu/pubs/pdf/pub1958.pdf)
4. Sillett and Rambo 2000, Northwest Science 74:44: moss rules the whole canopy in wetter forests. [Page](https://hdl.handle.net/2376/1069)
5. *The manna effect*, a review of what decides how many hair lichens there are for caribou in Canada, The Lichenologist 2024. [Page](https://www.cambridge.org/core/product/45DFC1C026A040AFBBA6F5502902F2D5/core-reader)
6. Stevenson and Coxson, on hair lichens in British Columbia, Rangifer. [PDF](https://septentrio.uit.no/index.php/rangifer/article/download/342/333/1305)

Only the abstract or a summary by a search engine:

7. Rhoades 1977, growth of *Lobaria oregana*. [Page](https://andrewsforest.oregonstate.edu/node/12437)
8. Peck and Muir 2001, how fast moss mats grow back.
9. Neitlich 1993, *Lichen abundance and biodiversity along a chronosequence from young managed stands to ancient forest*, thesis, University of Vermont. [PDF](https://andrewsforest.oregonstate.edu/sites/default/files/lter/pubs/pdf/pub1504.pdf)
10. Berryman and McCune 2006, on lichens, forest management and topography in the Blue River area. [Data](https://andrewsforest.oregonstate.edu/data/datacatalog/SA021)
