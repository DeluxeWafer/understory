# The forest floor

What lies and grows on the ground: what the sources say, what the game does with it, and what is a guess. Written on 2026-12-25. Everything here is a test on `feat/forest-floor` until Ales has judged it.

To see it: `cargo run --release -p baker floor assets/experiments`, start the game, press F1, choose "Foliage and debris", and turn on "Stones, logs and plants". The new look of the bare ground is always on.

Numbers in brackets like [1] are the sources at the end. Rules are in `crates/game/src/floor.rs`, shapes in `tools/baker/src/floor.rs`, pictures in `tools/baker/src/floor_images.rs`, and the bare ground in `crates/render/src/ground.wgsl`.

## Fallen logs

| | Young forest | Mature | Old | In the game |
| --- | --- | --- | --- | --- |
| Volume of logs, m³ per hectare [1] | 223 | 124 | 266 (likely 219 to 324) | 294 everywhere. On the floor in layers about 154, 101 and 196, by age |
| Of that, decay stage 2 | 2.0 | 8.3 | 16 | about the old share |
| Dead standing trees, m³ per hectare | 132 | 85 | 159 | placed with the forest, volume not compared |

Young forests have so many logs because the old ones were left over from before the fire. The usual floor has the numbers of old forest everywhere. On the floor in layers logs follow the age of the forest since 2026-12-31: see [Logs by age](#logs-by-age).

The five stages [2], and what the models show:

1. Just fallen: bark, branches and twigs still on.
2. Bark still on, the outer wood starts to rot. The large one has its root plate.
3. Bark falls off, but the log still carries its own weight.
4. It sinks to the ground, mostly without bark, with moss and seedlings.
5. A low, broken mound of red-brown crumbs.

**A guess:** how many logs are in stages 1, 3, 4 and 5 (`DECAYS`). Only stage 2 comes from a source. Two real forests in Washington come close to it: see [FLOOR_PLAN.md](FLOOR_PLAN.md#logs).

**Fewer and broken** (Ales, 2026-12-31): on the [floor in layers](#the-forest-floor-in-layers-a-prototype) there are fewer logs, and most are in pieces. See [Broken logs](#broken-logs). The usual floor still has its whole ones.

**Sizes** (since 2026-12-26). Small logs are about 13 m long and 0.55 m thick. Large ones go from 19 m long and 0.7 m thick to 37 m and 1.4 m, because old firs here are 1.2 to 1.4 m thick, and they fall too. About 3 per hectare are over 1.1 m. How many there are of each size is a guess: only the volume of all together is measured. At Bagby, 33 Douglas-firs died on one hectare in 39 years, 18 of them over 80 cm thick (data set TV010 of the Andrews Forest, see `FOREST_STRUCTURE.md` on `feat/denser-forest`).

A log lies only where the ground is within 0.75 m of a straight line below it, tilts with the slope, bridges small dips, and never goes through a trunk.

**How long they last.** Old Douglas-fir logs lie for up to nearly 200 years. No hemlock or redcedar logs older than 100 were found [2], so long-dead logs in the game should mostly be Douglas-fir.

**Nurse logs.** In the Hoh rain forest, seedlings stood 4.6 times as densely on logs as on the ground [3]. Western hemlock is known for it [4]. Moss covers 53 to 78% of logs, but only 11 to 14% of the forest floor in one survey of the Cascades [5]. Since 2026-12-26 the green of the ground is low leafy plants and not moss.

### Broken logs

Since 2026-12-31, on the floor in layers only. The survey behind it is under [How logs break](FLOOR_PLAN.md#how-logs-break), the code in `crates/game/src/floor/logs.rs`. How pieces lie to each other is **not measured anywhere**: it follows what Ales described, and photos should check it.

1. **A whole tree falls first,** by the same rules as before. How many there are changes over about 100 m, so that some places have many and some few.
2. **Its stage cuts it into one line of pieces.** In stages 1 and 2 most are whole, or broke once. In stage 3 pieces are often about ten times as long as thick, some much longer and many shorter. In stage 5 nearly all are short. Thin tops stay long. It breaks a little sooner where the ground bends below it, but doesn't look for rocks or other logs yet.
3. **On level ground** they stay in that line, with gaps of 0.3 m at most when fresh and up to 1.2 m when rotten, a few degrees of turn, and each tilted by its own ground.
4. **On slopes from 10 degrees on** pieces of stage 3 and later that lie across have rolled downhill, up to 6.5 m. A trunk, an outcrop, a log that never moved, water, or ground below 6 degrees stops them. If one end meets something, the other swings around it. Pieces that point downhill stay.
5. **What crosses makes room,** as in every layer: a stronger log keeps its place, and about a third of the wood is lost, mostly that way.

What comes of it, from a sample of 50 places. Lengths are of logs from 50 cm thick, the survey is in brackets:

| Stage | 20 m or longer | Shorter than 6 m |
| --- | --- | --- |
| 2 | 38% (44 and 62) | 31% (40 and 22) |
| 3 | 8% (15 and 5) | 42% (51 and 42) |
| 4 | 4% (6 and 4) | 41% (41 and 42) |
| 5 | 0% (0 and 1) | 71% (67 and 82) |

- **Volume:** 170 m³ per hectare over forests of all ages, and from 95 to 249 in 8 of 10 places. The aim was about 185. More trees would bring it closer, but there are already 40 thick logs per hectare against 28 and 37 in the survey.
- **The models** are eight: stages 2 to 5, each about 4 and 10 times as long as thick, with splintered or hollow ends, and rounded ones for stage 5. The longest runs use the models of whole logs. No piece has a picture for far away, so they stay meshes.
- **Moss, huckleberries, litter and sticks** follow the pieces. Fine red debris gathers at the ends of rotten ones. Slabs of bark and stubs of branches in the gaps are missing.

### Logs by age

Since 2026-12-31, on the floor in layers only: `HISTORIES` in `floor/logs.rs`. There are two kinds of fallen trees. Some are **left** from the forest before the last great fire, and some fell **since**. How many of each there are changes evenly between five ages:

| Years since the fire | What lies there | In the game, m³ per hectare | Compared to old forest (real [1]) |
| --- | --- | --- | --- |
| up to 80 | Many large, rotten logs that are older than the trees around them. Few large fresh ones | 154 | 78% (84%) |
| 80 to 200 | What was left is nearly gone, and few large trees have died yet. The fewest logs | 101 | 51% (47%) |
| over 200 | Logs of all stages, from trees that died one by one | 196 | 100% |

- **Where a weaker fire burned** 100 to 200 years ago, some old logs of the last stages are from the trees it killed.
- In young forest a trunk may stand in the line of an old log, where a piece of it is gone. Otherwise the dense trunks leave no room for most of them.
- **Guesses:** which part is left from before, and how the stages are divided. Only the volumes, and that young forest has hardly any wood of stage 2, are from the source.
- **Not yet:** which species a log was. It belongs to rot, the next step.

## Rock and rubble

- **Shape.** Stones break along cracks that were there before. Andesite makes flat slabs: the shortest side is about 0.26 of the longest. Basalt is chunkier, 0.36. Lengths are about twice the distance between cracks [6]. Our andesite lava splits into plates [7], so outcrops are stacks of flat blocks.
- **How they are made.** A stone is what is left between a few flat cuts, with the edges rounded by one number, from 40 (just broken) to 4 (river cobble). The same recipe gives slabs, boulders and cobbles.
- **Size.** Many small and few large ones [6].
- **Where.** Outcrops need a steep slope, little soil and hard rock, all from the geological map. Rubble and boulders lie below them. Streams get cobbles.
- **How steep loose rock can lie.** Crushed stone holds to about 45 degrees, natural gravel with sand 25 to 30 [8]. No scree slopes are built yet.
- **On our map** very rocky ground is rare: about 5% of andesite and 8% of basalt. Outcrops are something one finds now and then.

**On the floor in layers, moss on rocks and logs follows other rules** since 2026-12-31: see [Moss](#moss). The usual floor still does this:

**Moss on stones** follows the wetness of the place (2026-12-26): 3 of 100 stones on the driest ground, 85 on the wettest, and 60 in streams, where floods scour some of them. Before, about half of all stones had it everywhere. The rule is Ales's: large moss is rare, except where it is very wet. It stays (Ales, 2026-12-29). The numbers are a guess. For comparison, within about 50 m of streams in the H.J. Andrews Forest, mosses and liverworts cover 32% of valley floors and 45% of slopes, on all surfaces together [12].

## Plants

Two sources say how much of the ground is below plants. One survey of old Douglas-fir forests has 52% (likely 43 to 62%), of which herbs are 6% and shrubs that lose their leaves 12% [1]. Eight measured plots in the western Cascades have 27% on average, and 8 to 52% each [10]. From 2026-12-26 on, the game followed the second. Since 2026-12-31 it follows [79 plots on our own map](GROUND_PLOTS.md), which have about 58%, as Ales decided.

| Plant | Size | Where in the sources | Rule in the game |
| --- | --- | --- | --- |
| Sword fern | Fronds 50 to 180 cm; 11 to 23 per plant in redwood forests | Moist, rich soil, up to 2,200 m. Covers 34% on average where it rules, up to 80% | Moist, best below 750 m, none above 1,200. Rare since 2026-12-31, as in the plots: 0.6% of the ground |
| Salal | 0.4 to 3 m, leaves 5 to 10 cm | Up to about 800 m | Dry, best below 700 m, none above 1,000. A few large patches on fertile ground |
| Oregon grape | 10 to 60 cm; in the game about 36 cm high and 1.1 m wide | Up to 1,829 m, stands deep shade | Medium, best below 1,050 m, none above 1,400 |
| Oregon oxalis | A low carpet | Moist ground | Only the wettest places below 800 m |
| Pacific rhododendron | 1 to 5 m, leaves 8 to 20 cm | Ridges with thin, rocky soil; open and tree-like in shade | Dry, 550 to 1,250 m. Larger and denser on fertile ground, with thickets about 100 m wide |
| Red huckleberry | 1.2 to 3 m | Up to about 1,200 m near Mount Hood; often on dead wood | Medium, best below 900 m, none above 1,250; also on rotten logs |
| Oval-leaf huckleberry | 0.4 to 4 m; in the game about 1.4 m | From the sea to the tree line, most common at middle heights | Shady slopes, middling to moist, best from 1,080 to 1,200 m |
| Huckleberry | 30 to 120 cm; in the game about 60 to 90 cm | High ground (thinleaf huckleberry) | Best from 1,450 to 1,650 m, none below 950 |

Sizes and heights come from the Forest Service's plant reviews [9]. The upper limits in the game are lower than the highest finds on purpose, because plants get rare long before they stop. How they are divided by wetness is a judgement.

What each of these looks like, and what is wrong with our models, is in [UNDERGROWTH_SPECIES.md](UNDERGROWTH_SPECIES.md).

**Missing:** vine maple as real thickets (it covers a lot, but the game plants it singly, as a small tree), and mushrooms.

### From far away

| Metres | Ferns and shrubs | Low plants |
| --- | --- | --- |
| up to 13 | Every leaf | Every leaf |
| up to 12, and 12 more for each metre of height | A simpler mesh | A simpler mesh up to about 33 m |
| up to 140, or 40 and 120 more for each metre of height | A picture that turns towards the camera | Blobs of colour on the ground |
| from about 100 to 155 on | Blobs of colour on the ground | Blobs |

The blobs follow the same maps as the plants: a texture says for every patch of 16 m how much of the ground large plants cover, in which colour, and how well low ones grow. The shapes of low blobs are those of the real patches. Large ones are only as many, and not in the same places. Logs, stones and branches still end at 65 m. A carpet of oxalis has no picture, so it is missing between about 33 and 100 m.

## More than half plants, the rest dead material

Decided by Ales on 2026-12-31: about 58% of the ground is below plants, as in the [79 real plots on our map](GROUND_PLOTS.md). Until then it was 27%, after eight plots elsewhere. Dead material follows how much the plants around a place shed.

**Plants.** Counted once where they overlap, 54% of the ground is below a plant, and 49% on the [floor in layers](#the-forest-floor-in-layers-a-prototype), where some plants find no room. Of 100 places on the map, 90 have between 37 and 72%. Two things make these differences: a map of how well shrubs and herbs grow ([UNDERGROWTH.md](UNDERGROWTH.md)), and `lushness` in `crates/render/src/ground.rs`, patches of 64 m where plants grow well or badly. The size of those is a guess. Low plants of 3 to 15 cm grow where the ground itself is green: `low_plants` in the same file gives the same patches as the shader.

**Dead wood by thickness.** These eight plots were measured with all their branches [10]. The game has as much, and a test compares them:

| Thickness | Weight in the plots, tons per acre | That is, in metres of wood per m² | In the game |
| --- | --- | --- | --- |
| Up to 6 mm | 0.50 (0.3 to 0.8) | about 30 | 5.7 as models, the rest is in the picture of the ground |
| 6 to 25 mm | 1.41 (0.6 to 2.3) | 4.5 | 4.2 |
| 25 to 76 mm | 2.25 (0.8 to 3.3) | 0.9 | 0.91 |
| 76 to 229 mm | 5.9 (1.0 to 10.4) | 0.25 | 0.28 |

From weight to metres: 1 ton per acre is 0.224 kg per m². A round piece of 1 m weighs pi / 4 x thickness² x density. Used are 3.1, 13.7, 42 and 140 mm, and 480, 480, 400 and 350 kg per m³. The first three thicknesses and all densities are the averages in Brown's handbook [11], with the last density between sound and rotten wood; the last thickness is a guess. The last class was missing in the game until now.

**Where it lies.** Every tree sheds as much as its trunk has area, and it comes down within 10 m, most of it close by (`shed` in `floor.rs`). In a forest of longleaf pine, the area of the trunks within about 8 m predicted the leaves that fall on a place, and spreading them out by distance predicted it better [15]. That this is true for our trees, and for branches, is a guess. Storms are the second part: random patches, because branches come down together. Both multiplied give piles, then twigs with bark, then only fine twigs and cones, and in gaps without trees often nothing. Of the 100 places, the 20 where most is shed have 3.4 times as many branches as the 20 where least is. Trees of all kinds shed alike, and shrubs shed nothing yet.

**Colour.** Dry wood without bark is nearly white, wet wood dark grey, and wood that has lain for long is dark, lumpy and has crusts of lichen (Ales). Whether a piece is wet follows from where it is: wood on the ground stays wet, and above about 10 cm the air dries it from all sides. Old low piles are mostly wet, new high ones mostly dry, and moist ground has more wet twigs. The 10 cm and the shares are guesses. Weather doesn't change it yet: when it rains, all of it should turn dark.

A low plant is one of 15 species, each where it grows in real forests: see [GROUND_PLANTS.md](GROUND_PLANTS.md). They end 30 to 40 m away. Beyond that the ground is plain: it has no green of its own since 2026-12-27.

## The bare ground

**The ground is one solid brown, and grey where it is too steep for soil** (Ales, 2026-12-30: the picture of soil "is doing no good", and a solid colour shows where something is still missing). All green comes from plants and moss that are things of their own. Whatever looks like ground is on top: see [the forest floor in layers](#the-forest-floor-in-layers-a-prototype).

Until that day the game made a picture of crumbs of soil and one of dead twigs when it started. They took 3.4 s and 16 MB. The code is in the history before that date (`crates/game/src/ground_pictures.rs`).

**How fine pictures of the ground have to be.** At 1920 x 1080, a pixel covers about 1 mm of the ground for each metre of distance. Someone standing is 1.7 m from the ground at their feet, so they see 1.7 mm at best. On flat ground a pixel is much longer than wide: 5 mm at 3 m, 15 mm at 5 m, 59 mm at 10 m. The lab's pictures have 2 mm for each pixel.

### Planned: ground that follows the ground maps

Ales, 2026-12-29: **the ground of `feat/rock-kinds` looks better than the one in `main`,** without its moss, and its bare rock isn't right yet. It comes together with finer debris on the ground, not before. The code is `forest_floor` in `terrain.wgsl` on that branch.

**How it works.** The graphics card gets the ground maps as a small picture with one pixel for every 16 m: how wet it is, how much is bare rock, and how deep the soil is. It was 944 x 944 pixels and 3.6 MB.

- **Dry ground** is lighter, and **wet ground** darker. Water collects in small hollows, and soaked ones have black muck: rotten leaves and wood.
- **Bare rock** covers as much of a patch as the map says. In `main`, only steepness decides. The branch draws straight cracks (joints) that keep their direction everywhere, as in cooled lava. **Only a placeholder:** all kinds of rock have one colour, it doesn't match the loose stones, and cliffs stretch the pattern.
- **Moss: leave it out** (Ales, 2026-12-29). The branch has moss on the rock of the ground. It also has needles on nearly all of the soil. Ales wants those after all: see [the look of the floor](#the-look-of-the-floor).

**To solve then:** `main` has other things in the same place, which stay: a map of plants for the colour of far ground, the blanket of litter, and the close picture of soil. That only makes a place brighter or darker than the average, so it may fit over the new colours. **Cost:** on 2026-12-25, terrain took 0.51 to 0.65 of 1.0 ms with it and 0.48 to 0.57 without, on the reference PC with forest, floor and soft shadows. That was before the pictures and the blanket, so it has to be measured again.

## The forest floor in layers (a prototype)

**The next version is planned in [FLOOR_PLAN.md](FLOOR_PLAN.md)** (Ales, 2026-12-31): shared conditions first, then ten layers, with rot, history and the species of trees.

Since 2026-12-30, on `feat/lab-ground`. **It is off by default.** `--lab-ground` starts with it, and the checkbox "Ground from the lab (prototype)" under "Foliage and debris" changes between it and the usual floor. The order is Ales's: each layer makes room for those before it. The code is `floor/layers.rs` in the game, with `room.rs` (who makes room), `sticks.rs` (how a stick lies) and `lab_ground.rs` (which place of the lab is where).

1. **Trees** stay where they are.
2. **Rocks and logs** go away if they touch a trunk. Of two that cross, the stronger stays: outcrops, then thick logs, thin logs, what leans on trunks, boulders, stones. What grows on a log goes with it.
3. **Large plants** move up to 1.5 m to get around trunks, low branches, rocks and logs, or go away. Then of two that are too close, the larger one stays. Thickets may grow through each other. About 70% of the large plants are left.
4. **Sticks,** first limbs, then from thick to thin. 14 models from the lab, each turned, tilted and scaled. How many depends on what the trees around shed and on the place of the lab, and how thick they are on the thickest trunk within 10 m. Each touches whatever is below on both sides of its middle: litter, logs, rocks, earlier sticks. So piles form by themselves. About one in six is meant to stand up instead, with one end in the litter, and goes away where it has no room.
5. **The blanket of litter** lies over the ground, against rocks, trunks and logs, and fills much of the space between sticks. It shows the lab's pictures.
6. **Low plants** grow on top of the blanket, tilted like it.

**It is the same from everywhere.** A thing only gives way to what is stronger and close, whether that stays in the end or not. So nobody has to know the whole forest, but now and then something goes away for a thing that isn't there either.

### Conditions: what a place is like

Since 2026-12-31, step 2 of [the plan](FLOOR_PLAN.md). Before anything lies or grows, the game works out three things for the whole area, and everything on this floor reads the same ones. The code is `floor/conditions.rs`. In the code of the floor, `Planter::conditions` has them.

**1. Dampness of the ground,** from 0 (dry ridge) to 1 (stream), every 4 m and evenly in between:

| Counts | How much |
| --- | --- |
| Wetness of the map | All of it: 0 to 1 |
| Sun and shade of the slope | Up to 0.3 damper without any sun, drier with more than flat ground gets |
| Depth of soil | 0.1 drier without soil, 0.09 damper from 150 cm on. 80 cm changes nothing |
| Small hollows and humps | 0.12 for each metre lower or higher than the ground 8 m around, and 0.12 at most |
| Few trees above | Up to 0.15 drier in full sun, a little more on the sunniest slopes |
| Water beside it | At least 0.85 |

It decides how much [moss](#moss) there is on rocks, logs and the ground, moss on sticks, small ferns on trunks and rocks, and where the wet hollow and the dry ridge of the lab lie. Half of all ground is below 0.42.

- **Where the numbers are from:** plants of moist ground on the [79 real plots](GROUND_PLOTS.md) follow wetness with sun and soil better than wetness alone (rank correlation 0.44 instead of 0.38, with height taken out). That is a modest gain. Hollows and open ground are guesses.
- **Two things don't read it, on purpose.** Moss and lichen on trees keep Ales's own rules and their own value: see [EPIPHYTES.md](EPIPHYTES.md#how-damp). On average the two are 0.09 apart. **Large and low plants** still follow the map's wetness and sun one by one, because that is how they were compared with the plots. Real plants follow the two about equally, so changing over would gain little: see [GROUND_PLOTS.md](GROUND_PLOTS.md#wet-and-dry-ground).

**2. History:** years since the last great fire, and how much a weaker fire has changed since, for every 16 m. They are the same ones that the trees grew with. [Logs](#logs-by-age) follow them.

**3. Trees nearby, with species:** how much each of the eight species sheds at a place, from the living trees within 10 m. The closer and the thicker, the more. The [litter](#litter-from-fall-and-rot) reads it.

**To see them:** F1, "World", "Maps of the ground". With the floor in layers, three lines say what it follows below the camera. Three colour maps show dampness, age and trees over the whole land, and the litter is hidden meanwhile. They have one colour for each 16 m, so they leave out hollows and gaps between trees, and the map of trees shows the mix to expect there and not the trees that stand there. The lines are exact. During the first half minute after the start, the maps wait for the forest.

### Litter from fall and rot

Since 2026-12-31, step 3 of [the plan](FLOOR_PLAN.md), in `main`. What lies at a place is what falls there in a year, divided by the part that rots in a year. The code is `floor/litterfall.rs`: `Fall::at` says what falls, and `Fall::steady` what lies there in the end.

| | Falls in a year, at a usual place | The part that rots in a year, dry to damp | A gram hides |
| --- | --- | --- | --- |
| Needles | 117 g/m² (measured) | 0.22 to 0.31 (measured) | 55 cm² (guess) |
| Leaves | 300 g/m² below closed alder, 130 below vine maple (guesses) | 0.6 to 0.9 (guess) | 175 cm² (guess) |
| Bark | 100 g/m² right at a Douglas-fir of 1 m, none from 3 m on (guess) | 0.005 to 0.04 (measured) | 4 cm² (guess) |
| Cones | 10 g/m² (guess: cones, bark and other wood were weighed together) | 0.047 to 0.083 (measured) | 2.6 cm² (guess) |
| Twigs | 27 g/m² (measured) | 0.059 to 0.089 (measured) | 3 cm² (guess) |

- **That dampness decides where in its range a rate lies is a guess.** The study found it for needles and dry summers, and not clearly for branches.
- **Which tree sheds what** is in `TREES`: how much foliage for the area of its trunk, and how many of its cones land whole. All guesses. Twigs and cones also follow storms, needles and leaves don't. Wind carries 12% of the usual needles into every gap (guess).
- **Check:** in old forest the game sheds 98 g of needles, 30 of twigs, and 17 of bark and cones together. The baskets at Wind River caught 117, 27 and 24. A test keeps it near that.

**What it changes on the floor:**

- **Thickness** of the blanket: needles, leaves, cones and twigs by the room that they take. So it is up to a fifth thicker where it is dry, and thinner where it is damp. How many centimetres that is wasn't found: a usual place has as much as before.
- **Sticks:** a fifth more on the driest ground than on typical ground, and a fifth fewer on the dampest.
- **What one sees.** From how much ground each material hides, every cell of the mosaic gets its share of leaves, bark and cones. Needles are what the pictures show anyway.
  - Below alder and vine maple, level cells show the lab's "Under alder and vine maple" instead of its other places (`LEAFY`).
  - Any cell can have **loose pieces** strewn over it: one kind of leaves, bark or cones, as many as belong there. They lie on slopes, too. Loose bark is greyer than the flakes in the lab's other pictures, because the ground around old firs turned red with those.

**What lies on top, counted as in the survey** (`floor/survey.rs`, a test): it looks straight down on about 1000 points at each of 34 places, and counts the 29 in forest from 200 years on. Plants are left out, as in the survey.

| Percent of the ground | Before | With this litter | Aim |
| --- | --- | --- | --- |
| Litter | 75.4 | 75.9 | 55 |
| Wood and bark from 5 mm | 17.1 | 19.5 | 16 |
| Moss | 2.6 | 2.5 | 14 |
| Bare soil and rock | 4.9 | 2.1 | 1 to 2 |

**Litter is above its aim because moss was missing.** With [moss](#moss) it is 65%.

### Moss

Since 2026-12-31, step 4 of [the plan](FLOOR_PLAN.md), in `main`. Moss grows where it can, and is lost where something buries or disturbs it. The code is `floor/moss.rs`.

**One number for more or less of it: `MUCH`.** With 1, moss covers 13.9% of old forest, as measured (14). With 0.7 it is 8.8%, with 1.4 19.8%.

**On the ground** the rule is: how well it grows, divided by how much is lost in the same time. Where that is above 1 there is moss, and it covers 1 - 1 / that. So it is thin and patchy, and never everywhere.

| | What counts | Numbers |
| --- | --- | --- |
| Grows | [Dampness](#conditions-what-a-place-is-like) | 2.6 times as fast on the dampest ground as on the driest (`GROWS`) |
| | Years since the last great fire | Half as much after 30 years (`YEARS_GROUND`). A weaker fire burned up to 35% (`BURNED`) |
| | Chance, in patches from 64 m down to 50 cm | Mostly from half to twice as well (`CHANCE`, and `TUFTS` in `litter.rs`) |
| Lost | To needles that fall on it | 0.75 where the usual amount falls (`BURIES`) |
| | To broad leaves, which lie flat and shut out the light | 3.2 below closed alder |
| | To ground that slides | Nothing up to 8 degrees, up to 1.3 at 34 degrees (`SLIDES`, `SLIDING`) |
| | Always | 0.25 |
| | In deep litter against logs and trunks | Less from 10 cm on, none from 20 cm on (`BURIED`) |
| | On fine red debris | 70% less |

**On logs** it follows the stage of rot first, because rotten wood holds water: 0, 10, 46, 84 and 88% from fresh to sunken, on typical ground. Half as much where it is driest, a third more where it is dampest. Falling leaves and needles count little, because logs are round.

**On rocks** dampness counts far more, because rock holds no water: about 3% on dry ground and up to all of it on damp ground. Small stones have less, because litter buries them. Worn ones have more, rubble that still moves half as much, and those in streams 45%, because floods scour them. Moss takes about 60 years to get halfway.

**Which numbers are guesses: nearly all.** Measured are only the 14% of the ground as a whole, how much water wood holds at each stage of rot, that moss covers 53 to 78% of logs, and that the known factors explain little: slope and plants together explain 18%, so the rest is chance here. `GROWS` was set so that the count below fits.

**What lies on top now,** counted at the same places as above:

| Percent of the ground | Before | Now | Aim |
| --- | --- | --- | --- |
| Litter | 75.9 | 65.4 | 55 |
| Wood and bark from 5 mm | 19.5 | 18.9 | 16 |
| Moss | 2.5 | 13.9 | 14 |
| Bare soil and rock | 2.1 | 1.8 | 1 to 2 |

- **The aims add up to 86,** and the game's numbers to 100, because the game has nothing to count for the rest. Shared out, 55% would be 64.
- **Between places:** moss 3 to 29% in 8 of 10 places (3 to 25 in the survey), litter 57 to 72 (37 to 68).
- **Damp and dry:** 20.6% moss in the dampest third of these places, 6.9% in the driest. Litter 63 and 70%.
- **By age,** a few of these places with only the years changed: 6.8% moss 30 years after a great fire, 13.0% after 100 and 14.9% after 500.

**How it is drawn.** No new models, and none of the old ones changed.

- **Rocks and logs** each say how much moss they have, in 31 steps. The shader takes away the moss that the model was baked with, and puts it back in patches: on top first, and down the sides the more there is. So two logs of the same model look different.
- **The ground** has one more picture, moss everywhere, which the baker makes without the lab (`Square::moss` in `soil.rs`). Every pixel of it knows which part of the picture is higher than itself. To cover 20%, the shader shows the highest 20%, so cushions come first and stems reach over the edge. Loose leaves, bark and cones lie on top of moss.

**Not in it:** moss that catches litter, small ferns that root in it, trails, and logs that shed their moss with their bark. How much moss there is changes at once where one 16 m patch has another fire history than the next.

### The look of the floor

What Ales asked for on 2026-12-30, after walking through the first version: much of the cover in the rich red of rotten wood, dark patches of deep soil where it is especially bare, a floor of mostly needles, branches sticking out of it, and dark bark on part of some branches. Pale wood is fine, but on fewer branches, and mostly on those that stand up and are off the ground.

- **Needles** are back. They had been taken out on 2026-12-29 by mistake: Ales had taken the white sticks painted on the soil for needles. They are brown, 1 to 3 cm long, and 14,000 to 42,000 are thrown on each square metre. Fewer stay where red wood or bare soil is. **Dry patches are paler** (Ales, 2026-12-30; the first version was too pale, and is about half as pale now): the drier a spot, the more its needles have bleached to straw, in patches with soft edges.
- **Red ground is rare** (Ales, 2026-12-30, after seeing it cover 15 to 50% of a place). It is a picture of its own, "Fine red debris", a little less red than before, and lies where small things gather on level ground: against trunks, along rotten logs (60%), and between plants on stalks such as ferns (48% for each plant, and more where two are close). All of it stays up to 7 degrees and none from 17 on, **except at trunks**: they have extra, on slopes too, and most of it on their lower side (Ales, 2026-12-30). On steep ground it reaches 2.7 times as far there as on level ground, and little lies above (`DEBRIS_BELOW` and `DEBRIS_ABOVE` in `litter.rs`). It hides most of the bare soil that thin litter shows there. In a sample of 50 places it covers 6.5% of the ground. `gather_debris` in `layers.rs` decides where, and `Litter::gather` how much. In the other pictures only a few red crumbs are left.
- **Deep soil:** dark spots only on bare ground: 5% of a dry ridge, and wherever the litter is thin. None on slopes (Ales, 2026-12-30).
- **Sticks** come in five kinds (`LAB_WOODS`): dark bark all over, bark in torn pieces with pale wood between them, and only pale wood. Of those meant to stand, 59% are to be pale, and 7% of those that lie (`PALE`), unless there is no pale model of that size. In a sample of 25 places, sticks that reach up out of the litter are pale three times as often as others. The fourth has crusts of grey-green lichen and wisps of beard lichen. Of the sticks that stand up, 18% are meant to have it in the lowest forests and 47% in the highest, and 2 to 6% of those that lie (`LICHEN`). The fifth has moss.
- **Moss on sticks:** a sleeve on the upper side with gaps, and about 230 tufts for each metre that stand up 2 to 4 cm. Only on sticks from 14 mm on that lie on damp ground: none in dry places, and about one in five where it is damp. This goes further than the rule that moss grows on large wood only, because Ales asked for it.
- **Twisted, uneven sticks:** close up, each stick has a ring of corners every 3 cm. The rings wind around the middle, turn, get thicker and thinner, and have knots, and broken ends are ragged. Beyond that distance the simple pipe is enough. Bark and wood have normal maps, so grooves catch the light.

All of these numbers are guesses, to be judged by eye.

### Where the ground meets trunks

Ales, 2026-12-31: the hue of the ground should match at the border to a trunk, and moss should go on up it, more on older trunks with deeper ridges. The code is `foot_of_trunk` and `with_foot` in `trees.wgsl`.

- **The same ground on both sides.** The lowest part of a trunk shows the very same pictures as the ground right beside it, as if folded up along the bark, and gets the same light. Before, all trunks had one lighter, sandy brown. Beyond the blanket, 35 m away, and on the usual floor they still do.
- **Dirt climbs in grains** (Ales, 2026-12-31: twice as high, grainy and uneven, like an inverse square). Single grains of 4 mm to 2 cm stick to the bark or don't, in cracks first. How many do falls with the inverse square of the height: about a sixth is left at 80 cm on average, and nothing at 2 m. Some places catch three times as much as others. Before, it was an even fade within 40 cm. From some metres away, where grains are smaller than a pixel, they become an even tint.
- **Higher on the side that faces uphill,** where dirt piles up against the trunk, and lower on the other (Ales, 2026-12-31): twice and half as high on a slope of 45 degrees, 1.4 times and 0.7 times at 27 degrees. Only near the camera, on the layered floor.
- **Moss** begins in the cracks and has the green of the ground's moss. How high it gets follows from the bark: about 20 cm for the youngest and up to 1.8 m for the oldest, less on dry ground and up to a third more on damp ground. In fact it mostly ends well below that, because it thins out on the way. Douglas-firs know the age of their bark. Other trees count as old as they are tall, from 12 to 52 m.
- **All these numbers are guesses, by eye.** It ends where the blanket does. The moss of [EPIPHYTES.md](EPIPHYTES.md) is something else: that one hangs or stands out from the bark, and has its own rules.

### The blanket

Ales wants a nearly solid layer of dead twigs over the whole forest: 3 cm at least, and up to 45 cm where it mounds up. It is a mesh a little above the soil that covers 35 m around the camera. Beyond, the ground is brown. `litter.rs` works out how thick it is every 25 cm:

- 4 cm, and more where more falls and rots slowly: see [above](#litter-from-fall-and-rot).
- Mounds over limbs, against logs and rocks, and around thick trunks. Thick logs always show.
- **On slopes** litter slides down and stops above whatever lies across: up to half as high again and almost twice as wide there, and nearly nothing right below, for up to 2 m below the widest things. A log that lies straight down the slope holds up nothing. From 3 degrees on, and all of it from 29 degrees on. Loose sticks follow the thickness of the litter, so they collect in the same places.
- **Thin litter shows soil:** below 5.5 cm crumbs of dark soil come through between the needles, and below 1.2 cm there is only soil. The picture is the one that all ground had until 2026-12-30, without its pale twigs (`soil.rs` in the baker).
- **Steep ground follows Ales's recipe** (`recipes/steep_slope.json`): litter there is 15 cm thick and almost even, with more thick sticks and without needles or red wood. It begins at 8 degrees and is complete at 45. The pictures change at about 17 and 33 degrees, a little differently in every cell.
- None in streams, with a ragged edge, and none on slopes steeper than about 53 degrees.
- 60% of the average height that sticks have above it, so it climbs into piles. Its points are too far apart to wrap single sticks.

All of these numbers are guesses, to be judged by eye.

**Missing:** it casts no shadow, nobody walks on it yet, and in streams nothing has been swept together. A few bleached threads of hanging lichen lie in the pictures.

**Walking, as Ales knows it:** large logs carry you, and are slippery. The layer between them gives way with a crunch, in places up to the thigh, although the false floor was 60 cm above the real one. There are hollows under logs, some with stinging nettles.

## The ground lab

`tools/ground_lab/index.html`, since 2026-12-30: a square of 2 m of ground, with sliders for soil, sticks, other bits and how they pile up. It has seven places: under old firs, dry ridge, wet hollow with muck, foot of a large trunk, storm pile, fine red debris, and under alder and vine maple (since 2026-12-31, with leaves of both). **The game can show it as a prototype, see [above](#the-forest-floor-in-layers-a-prototype), and all of its numbers and colours are Claude's guesses** until Ales has judged them. Moss is missing on purpose.

**How it is made.** As in the game's pictures, thousands of pieces fall on a map of heights and come to rest on what lies there. Sticks from 15 mm on (a slider) are real 3D shapes, and thinner ones are part of the surface. "Show 3D sticks" colours the first kind. The game has to make the same division, because few models are free and foliage has hardly any budget left.

**Physics for the 3D sticks** (since 2026-12-30, Ales's decision): painted twigs keep the simple check above. 3D sticks start above everything without touching, then fall, roll and wedge until they lie still. Each one is a stiff body made of rods with round ends, side twigs included, so what may not overlap is what is drawn. Half of them fall before the litter, which then buries them, and half on top of everything. If two are wedged through each other for good, the lighter one falls again. "Loose" says how far side twigs stand out, and how deep sticks lie in the litter. The solver is about 150 lines in the page, because Rapier isn't in the project yet and the lab uses no downloads.

Limits: twigs are stiff and never break, so a storm pile is airy, with tips up to about 1 m high. 3D sticks may still press a few millimetres into litter, cones and painted twigs. With hundreds of 3D sticks the physics ends early, and the table then says that some hang in the air.

**What the lab adds to the game's pictures:**
- Sticks are counted in metres for each square metre, in the four classes of the surveys above, and a table compares them. Ales wants more than the surveys have, so most places have more.
- Litter has a depth, up to 45 cm, and climbs up on thick sticks and on a log.
- A stick is dry and pale when it is about 10 cm above the litter, and more likely wet below that.
- Muck fills the deepest hollows up to one level.
- Everything repeats every 2 m without a seam, except with a trunk or a log.

**Slope** (a slider, 0 to 45 degrees): the steeper it is, the more every place turns into Ales's recipe for 45 degrees, colours included, and needles, red wood and dark spots fade out. What a place has more of in sticks, it keeps. 3D sticks roll and slide downhill while they fall. The lower edge of the picture is downhill.

**What it can't show:** where each kind of ground lies on the map, and what it costs.

## The lab's ground in the game (a prototype)

What the [floor in layers](#the-forest-floor-in-layers-a-prototype) shows comes from the lab: 20 pictures for the blanket (five places on three slopes each, made at 0, 26 and 42 degrees, then on level ground fine red debris, the ground below broad leaves, and loose leaves, bark and cones with gaps between them), two from the baker (bare soil, and [moss](#moss)), and 17 single sticks as models. Until 2026-12-30 there were whole piles of sticks. Ales saw them repeat, and they went through logs and plants.

**Which place is where:**

| Place | Where | Numbers in `floor/lab_ground.rs` |
| --- | --- | --- |
| Foot of a large trunk | Up to 56 cm from the bark of a thick trunk | `FOOT` |
| Storm pile | Where the map of fallen wood says that most came down | `STORM` |
| Wet hollow | More and more from a [dampness](#conditions-what-a-place-is-like) of 0.63 to 0.9, and beside streams | `shares` |
| Dry ridge | More and more where it is dry, or where rock is close below | `shares` |
| Fine red debris | Where small things gather, see [above](#the-look-of-the-floor) | `gather_debris` in `layers.rs` |
| Under alder and vine maple | On level ground, more and more from 30% leaves in what one sees up to 75% | `LEAFY` |
| Loose leaves, bark, cones | On any cell, as many as [fall and rot](#litter-from-fall-and-rot) say | `strewn` |
| Under old firs | Everywhere else | |

Medium ground begins at 15 degrees and steep ground at 30, some metres earlier or later (`STEEPER`, `VARIED`). Above about 55 degrees the bare rock shows, as before. All of these are guesses.

**How they blend, and why nothing repeats.** The ground is a mosaic of cells about 1 m wide with crooked edges. Each cell shows its own part of a picture 2 m wide, turned so that its downhill side points down the real slope, or turned at random where it is flat. Where two cells meet, the higher of the two shows: sticks of one reach over the soil of the other. Two places mix by having some cells of each, so a dry ridge breaks up into single patches and doesn't end at a line.

**What stays as it was:** the models of stones, boulders, logs and limbs. The lab has only small stones yet.

**Wet ground** (Ales, 2026-12-31): the pictures of the wet hollow are about twice as bright as in the lab, because the top of debris always seems to be dry, even if the layer right below is soaked. So the baker brightens the highest parts 2.5 times and the deepest gaps only 1.2 times (`DRIES` in `ground_lab.rs`). Where the [dampness](#conditions-what-a-place-is-like) goes above 0.8, water begins to stand in the lowest gaps, and it mirrors the sky and the sun. Only level ground has it, and so do the beds of streams, in patches (`waterlogged` and `water_at` in `ground.wgsl`). From where on it does, how level the ground has to be and how much darker it is below the water are guesses.

**Not there yet:** players' PCs don't simulate anything: sticks only come to rest by the simple rule above.

**To make the files again** after a change in the lab (about a minute and a half in total; both files are made and not in the repository):

```powershell
powershell -ExecutionPolicy Bypass -File tools/ground_lab/export.ps1
```

```powershell
cargo run --release -p baker ground assets/experiments/ground_lab assets/experiments
```

**Memory:** 44 MB for all 22 pictures (42 before moss, and 34 before leaves, bark and cones). This document said before that five places with two pictures each would take 40 MB from 8 MB for one. That was wrong: it would be 80. These pictures are smaller because they are compressed, with 2 mm for each pixel.

## Planned: a bit of dirt on everything

Memo from Ales, 2026-12-27. Not built yet. **One layer adds dirt to everything that stands or lies on the ground,** instead of every plant, trunk and rock bringing its own. It began with sword fern, which should stand on a small mound.

**Its place in the order:**

1. Plants, trees and rocks are placed.
2. **Dirt:** small mounds at their feet, and some dirt on their lowest parts.
3. The web of dead twigs (the blanket of litter) goes over it, and follows the mounds.

**Splashed dirt** (Ales, 2026-12-31): fine red debris coats the lowest bark and rough plant matter nearby, most of all beside game trails and where rain splashes it up and it cakes on. How high is not known yet.

**What exists already, and could move into it:**

- Mounds of soil at thick trunks: models of their own, in two sizes (`mound` in `tools/baker/src/floor.rs`).
- Russet dirt in the bark, up to 1.8 m high since 2026-12-31, and thinning out with the inverse square of the height (`with_dirt` in `trees.wgsl`).
- The blanket already works out a height every 25 cm from the things around it (`litter.rs`). Mounds of dirt could use the same way, but a small fern may need finer steps.

**To find out:** how high and wide mounds are for each kind of thing, whether dirt gathers on the uphill side as at trunks, how to put dirt on rocks and stems without drawing them twice, and what it costs. It counts as terrain: 1.0 ms on the reference PC and 2.0 on the Deck.

**Until then:** plants from the plant lab get no mound of their own.

## Riverbanks (an idea)

Ales, 2026-12-31, after walking the floor in layers with broken logs: logs, the patterns of ground debris, rocks and the way plants stand already make riverbanks look very natural, even where there are no rocks. So banks may need only two things, and not much else:

- **Deeper soil:** some slight erosion.
- **Little or no soil:** solid stone.

Not decided, and nothing is built. The ground maps already know the depth of soil for every 16 m, which could choose between the two (Claude's suggestion).

## Stone, a project of its own

Ales, 2026-12-25: plain rocks that make no sense are a pet peeve. A rock has to look like it belongs where it lies. Its place, colour, moss and lichen, and the soil and plants around it should follow from what happened there.

**Decided on 2026-12-29:** the stones in `main` are good enough as placeholders, and so is their rule for moss (see "Rock and rubble"). When proper formations are built, **the set of shapes grows slightly.** Until then, `feat/rock-kinds` isn't merged. It stays as a source: it has six kinds of rock from the geological map, their pictures, and a file of recipes.

**Room for models:** the floor uses 84 of 96, and 92 with `--lab-ground`. The branch has 44 models of rock where `main` has 9, which would make 119. So take fewer shapes for each kind, or raise `MAX_MODELS` in `forest.rs` again and measure what that costs. More than 128 is impossible, and at most 85 can have pictures for far away.

**Seen in the area by Ales:** rocks come in a wide range of sizes, and most have some soil and dead leaves piled up on the uphill side.

| What decides | What the game knows | What it should change |
| --- | --- | --- |
| Kind of rock | Yes, nine kinds, six of them solid | Shape, colour, how it breaks |
| Wetness | Yes | Dark, wet stone; moss |
| Standing water | Only streams, and wet ground in general. Not how much of the ground has puddles | Lines of dirt and algae, bare stone below them |
| Place: height, sun, shade | Yes | Which lichen, how much moss, cracks from frost higher up |
| Erosion | Speed of streams and steepness. Not how fast a slope creeps | Round or sharp edges, how deep a rock sits, what has slid against it |
| Kind of soil | Only its depth, and the rock under it | Colour of dirt on the rock, and how much piles up |

**Order, as Ales wants it (2026-12-25):**

1. **Kinds of rock,** with shapes from the geological map, for loose rocks and outcrops.
2. **Ales's numbers and pictures** instead of the guesses below.
3. **The bare ground in the same colours** as the rocks on it. Best after 2, so that it follows the final pictures.
4. **Where rocks come from:** below cliffs, from slides, glaciers and streams, each with its own sizes and spread, in groups and not evenly.
5. **Moss and lichen by side:** moss on top and in the shade, crusts of lichen on dry faces in the sun.

Soil on the uphill side may become part of "a bit of dirt on everything", above. Plants around rocks come after it.

**Which kind lies where,** as the branch does it: outcrops and what broke off them are the rock of the map. On landslides, till and gravel, stones are of the first solid rock further up the slope. Half of those that ice or water carried are a mix from further away, mostly andesite (a guess).

**How each kind breaks and looks.** Only the proportions of loose andesite and basalt come from a source [6]. **Everything else is a guess, for Ales to correct.** Loose stones are length : width : thickness. Blocks of outcrops are in centimetres. Sharpness goes from 40 (just broken) to 4 (rolled in a river), and the second number is for old, weathered blocks.

| Kind | Loose stones | Blocks | Sharp | Look |
| --- | --- | --- | --- | --- |
| Andesite | 100 : 60 : 26 | 150 x 110 x 55 | 26, 13 | Grey and fine-grained, small pits where crystals weathered out |
| Basalt | 100 : 64 : 36 | 90 x 85 x 95 | 30, 16 | Darker, with round holes from gas in some places |
| Lava rubble | 100 : 82 : 66 | 110 x 100 x 80 | 10, 6 | Broken crust between two flows: red and brown from rust, full of holes |
| Mudflow rock | 100 : 80 : 62 | 260 x 220 x 170 | 9, 5 | Stones of several lavas and all sizes in hard, sandy mud |
| Welded tuff | 100 : 72 : 42 | 170 x 140 x 130 | 17, 9 | Pale, with dark, flat lenses that were pumice. Their direction should follow the tilt on the map |
| Intrusion | 100 : 80 : 64 | 190 x 160 x 140 | 14, 6 | Pale, with crystals large enough to see |

All of them get rust, cracks and crusts of pale lichen in different amounts.

**For editing them,** the branch has `assets/rocks.txt` with these numbers, `baker rocks <folder>` to write its pictures as files, and `assets/rock_images` for edited ones. In the game, one can show all kinds side by side and read the file again without closing it. Worth taking over with step 1. One picture is 1.3 m wide. Its left and right edges have to fit together, and so do top and bottom (a tiling picture). In photos, even out light and shadow first, because the game adds its own.

**What would help:** Ales's photos of rocks in the area, with the place if possible.

## Next, without a decision

- A finer picture of moss on stones: its strands are too large up close.
- Done on 2026-12-26: a mound of soil and needles at the foot of trunks, which also hides the hard edge there. More shed bark could still lie on it.
- Logs and rubble by the age of the stand.

## Decisions for Ales

1. **Does the new ground stay?** Answered: until finer debris is built. Then it gets the look of `feat/rock-kinds`: see "Planned: ground that follows the ground maps".
2. **More or less moss?** Answered: moss only on stone and large wood. The ground has low plants now.
3. **Is the undergrowth as dense as you want it?** Answered: about 58% on average, as in the real plots.
4. **Do logs and boulders block the player?** If they do, they need shapes for physics, and trails need gaps in them. Then they are part of the world and not only decoration.
5. **Today's plants, or evolved ones?** 300,000 years are long for people and short for ferns, so today's plants are the cautious choice.
6. **Shadows first?** Without them everything seems to float a little. They have a budget of 2.5 ms, and nothing uses it yet.

## Sources

1. Spies, T. A., Franklin, J. F. 1991. The structure of natural young, mature, and old-growth Douglas-fir forests in Oregon and Washington. USDA Forest Service, PNW-GTR-285.
2. Sollins, P., and others. 1987. Patterns of log decay in old-growth Douglas-fir forests. *Canadian Journal of Forest Research* 17, 1585-1595.
3. Seedlings on nurse logs in the Hoh rain forest. *Ecology and Evolution*, doi 10.1002/ece3.7786. Only a summary was read, not the paper.
4. *Silvics of North America*, USDA Forest Service: western hemlock.
5. Roles of bryophytes in forest sustainability. 2024. *Sustainability* 16(6), 2359. It is not always clear which survey its numbers come from.
6. Verdian, J. P., and others. 2021. *Earth Surface Dynamics* 9, 1073, table 2.
7. Oregon Department of Geology and Mineral Industries, open-file report O-76-05: Geology of the Breitenbush Hot Springs quadrangle.
8. Wikipedia, "Angle of repose".
9. Fire Effects Information System, USDA Forest Service: reviews of sword fern, salal, Oregon grape, Pacific rhododendron and thinleaf huckleberry.
10. Wright, C. S., and others. 2012. [Photo series for quantifying natural fuels, volume XI](https://research.fs.usda.gov/treesearch/43073). USDA Forest Service, PNW-GTR-878. Plots SONH 04 to 06 and 09 to 13.
11. Brown, J. K. 1974. [Handbook for inventorying downed woody material](https://research.fs.usda.gov/treesearch/28647). USDA Forest Service, INT-16, table 2 and page 16.
12. Jonsson, B. G. 1997. [Riparian bryophytes of the H.J. Andrews Experimental Forest](https://andrewsforest.oregonstate.edu/node/14152). *Canadian Journal of Botany* 75, table 2.
13. Flora of North America, text as shown in the [NEON Biorepository](https://biorepo.neonscience.org/portal/taxa/index.php?tid=28478): needles of Douglas-fir. Read through a search summary.
14. Go Botany, Native Plant Trust: [twinflower](https://gobotany.nativeplanttrust.org/species/linnaea/borealis/). Read through a search summary.
15. Blaydes, Cannon and Aubrey 2023. [Modeling spatial patterns of longleaf pine needle dispersal using long-term data](https://link.springer.com/10.1186/s42408-023-00209-z). *Fire Ecology*. Read through a search summary.
