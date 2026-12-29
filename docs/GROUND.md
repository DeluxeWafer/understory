# The forest floor

What lies and grows on the ground: what the sources say, what the game does with it, and what is a guess. Written on 2026-12-25. Everything here is a test on `feat/forest-floor` until Ales has judged it.

To see it: `cargo run --release -p baker floor assets/experiments`, start the game, press F1, choose "Foliage and debris", and turn on "Stones, logs and plants". The new look of the bare ground is always on.

Numbers in brackets like [1] are the sources at the end. Rules are in `crates/game/src/floor.rs`, shapes in `tools/baker/src/floor.rs`, pictures in `tools/baker/src/floor_images.rs`, and the bare ground in `crates/render/src/ground.wgsl`.

## Fallen logs

| | Young forest | Mature | Old | In the game |
| --- | --- | --- | --- | --- |
| Volume of logs, m³ per hectare [1] | 223 | 124 | 266 (likely 219 to 324) | 294 |
| Of that, decay stage 2 | 2.0 | 8.3 | 16 | about the old share |
| Dead standing trees, m³ per hectare | 132 | 85 | 159 | placed with the forest, volume not compared |

Young forests have so many logs because the old ones were left over from before the fire. The game uses the numbers of old forest everywhere. It doesn't look at the age of a stand yet.

The five stages [2], and what the models show:

1. Just fallen: bark, branches and twigs still on.
2. Bark still on, the outer wood starts to rot. The large one has its root plate.
3. Bark falls off, but the log still carries its own weight.
4. It sinks to the ground, mostly without bark, with moss and seedlings.
5. A low, broken mound of red-brown crumbs.

**A guess:** how many logs are in stages 1, 3, 4 and 5 (`DECAYS`). Only stage 2 comes from a source.

**Sizes** (since 2026-12-26). Small logs are about 13 m long and 0.55 m thick. Large ones go from 19 m long and 0.7 m thick to 37 m and 1.4 m, because old firs here are 1.2 to 1.4 m thick, and they fall too. About 3 per hectare are over 1.1 m. How many there are of each size is a guess: only the volume of all together is measured. At Bagby, 33 Douglas-firs died on one hectare in 39 years, 18 of them over 80 cm thick (data set TV010 of the Andrews Forest, see `FOREST_STRUCTURE.md` on `feat/denser-forest`).

A log lies only where the ground is within 0.75 m of a straight line below it, tilts with the slope, bridges small dips, and never goes through a trunk.

**How long they last.** Old Douglas-fir logs lie for up to nearly 200 years. No hemlock or redcedar logs older than 100 were found [2], so long-dead logs in the game should mostly be Douglas-fir.

**Nurse logs.** In the Hoh rain forest, seedlings stood 4.6 times as densely on logs as on the ground [3]. Western hemlock is known for it [4]. Moss covers 53 to 78% of logs, but only 11 to 14% of the forest floor in one survey of the Cascades [5]. Since 2026-12-26 the green of the ground is low leafy plants and not moss.

## Rock and rubble

- **Shape.** Stones break along cracks that were there before. Andesite makes flat slabs: the shortest side is about 0.26 of the longest. Basalt is chunkier, 0.36. Lengths are about twice the distance between cracks [6]. Our andesite lava splits into plates [7], so outcrops are stacks of flat blocks.
- **How they are made.** A stone is what is left between a few flat cuts, with the edges rounded by one number, from 40 (just broken) to 4 (river cobble). The same recipe gives slabs, boulders and cobbles.
- **Size.** Many small and few large ones [6].
- **Where.** Outcrops need a steep slope, little soil and hard rock, all from the geological map. Rubble and boulders lie below them. Streams get cobbles.
- **How steep loose rock can lie.** Crushed stone holds to about 45 degrees, natural gravel with sand 25 to 30 [8]. No scree slopes are built yet.
- **On our map** very rocky ground is rare: about 5% of andesite and 8% of basalt. Outcrops are something one finds now and then.

**Moss on stones** follows the wetness of the place (2026-12-26): 3 of 100 stones on the driest ground, 85 on the wettest, and 60 in streams, where floods scour some of them. Before, about half of all stones had it everywhere. The rule is Ales's: large moss is rare, except where it is very wet. The numbers are a guess. For comparison, within about 50 m of streams in the H.J. Andrews Forest, mosses and liverworts cover 32% of valley floors and 45% of slopes, on all surfaces together [12].

## Plants

Two sources say how much of the ground is below plants. One survey of old Douglas-fir forests has 52% (likely 43 to 62%), of which herbs are 6% and shrubs that lose their leaves 12% [1]. Eight measured plots in the western Cascades have 27% on average, and 8 to 52% each [10]. The game follows the second since 2026-12-26, as Ales decided. The larger plants of this table have 21%, and the low plants below come on top of that.

| Plant | Size | Where in the sources | Rule in the game |
| --- | --- | --- | --- |
| Sword fern | Fronds 50 to 180 cm; 11 to 23 per plant in redwood forests | Moist, rich soil, up to 2,200 m. Covers 34% on average where it rules, up to 80% | Moist, best below 750 m, none above 1,200 |
| Salal | 0.4 to 3 m, leaves 5 to 10 cm | Up to about 800 m | Dry, best below 700 m, none above 1,000 |
| Oregon grape | 10 to 60 cm; in the game about 36 cm high and 1.1 m wide | Up to 1,829 m, stands deep shade | Medium, best below 1,050 m, none above 1,400 |
| Oregon oxalis | A low carpet | Moist ground | Moist, best below 650 m, none above 950 |
| Pacific rhododendron | 1 to 5 m, leaves 8 to 20 cm | Ridges with thin, rocky soil; open and tree-like in shade | Dry, 550 to 1,250 m |
| Red huckleberry | 1.2 to 3 m | Up to about 1,200 m near Mount Hood; often on dead wood | Medium, best below 900 m, none above 1,250; also on rotten logs |
| Huckleberry | 30 to 120 cm; in the game about 60 to 90 cm | High ground (thinleaf huckleberry) | 800 to 1,650 m |

Sizes and heights come from the Forest Service's plant reviews [9]. The upper limits in the game are lower than the highest finds on purpose, because plants get rare long before they stop. How they are divided by wetness is a judgement.

What each of these looks like, and what is wrong with our models, is in [UNDERGROWTH_SPECIES.md](UNDERGROWTH_SPECIES.md).

**Missing:** vine maple as real thickets (it covers a lot, but the game has it as a rare tree), devil's club at streams, and mushrooms.

### From far away

| Metres | Ferns and shrubs | Low plants |
| --- | --- | --- |
| up to 13 | Every leaf | Every leaf |
| up to 12, and 12 more for each metre of height | A simpler mesh | A simpler mesh up to about 33 m |
| up to 140, or 40 and 120 more for each metre of height | A picture that turns towards the camera | Blobs of colour on the ground |
| from about 100 to 155 on | Blobs of colour on the ground | Blobs |

The blobs follow the same maps as the plants: a texture says for every patch of 16 m how much of the ground large plants cover, in which colour, and how well low ones grow. The shapes of low blobs are those of the real patches. Large ones are only as many, and not in the same places. Logs, stones and branches still end at 65 m. A carpet of oxalis has no picture, so it is missing between about 33 and 100 m.

## A quarter plants, the rest dead material

Decided by Ales on 2026-12-26: 27% of the ground is below plants on average, and dead material follows how much the plants around a place shed.

**Plants.** Counted once where they overlap, 27% of the ground is below a plant. Of 100 places on the map, 90 have between 9 and 56%. Two things make these differences: a map of how well shrubs and herbs grow ([UNDERGROWTH.md](UNDERGROWTH.md)), and `lushness` in `crates/render/src/ground.rs`, patches of 64 m where plants grow well or badly. The size of those is a guess. Low plants of 3 to 15 cm grow where the ground itself is green: `low_plants` in the same file gives the same patches as the shader.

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

Since 2026-12-26, the ground close to the camera is drawn with two pictures: needles and soil. Until 2026-12-27 there was a third with small leaves, on green patches. **Ales wants the ground itself to be plain dirt**, so all green comes from plants and moss that are things of their own. The game makes them when it starts, in `crates/game/src/ground_pictures.rs`.

**How they are made.** Thousands of simple shapes fall on a square of 1.6 m, one after the other. Each comes to rest like a stiff rod: it touches what is below it on both sides of its middle, so it can bridge a hollow. The result is a map of heights. How much sky every place sees, and which way it faces, follow from that. The square goes on at its other side, so copies show no line.

| | In the pictures | From |
| --- | --- | --- |
| Douglas-fir needles | 15 to 30 mm long, 1 to 1.5 mm wide | [13] |
| Hemlock needles | 8 to 15 mm long, 1.4 to 2 mm wide | Ales's description, width a guess |
| Layers of needles | Three years, about 1.1 times the ground each, more in some patches | A guess: humus shows in a few places |
| Press of a winter | Hollows lose 45% of their depth | A guess |
| Twigs, scales of cones, flakes of bark | 160, 80 and 200 on a square metre, before others fall on them | A guess |
| Crumbs of soil | 1.6 to 13 mm, many small and few large ones | A guess |

**The colours further away have not changed.** A picture only says how much brighter or darker than the average a place is, for red, green and blue. So hills look the same, and nobody has to match two sets of colours.

**Which one is where.** Needles where the ground isn't too steep for them, and else soil. Where both meet, the higher one is on top, so needles stay between crumbs of soil. The pictures are moved by another distance in every one of many winding patches, so nobody sees them repeat.

**How fine they have to be.** At 1920 x 1080, a pixel covers about 1 mm of the ground for each metre of distance. Someone standing is 1.7 m from the ground at their feet, so they see 1.7 mm at best.

| Distance | A pixel covers, across | And along flat ground |
| --- | --- | --- |
| 1.7 m (feet) | 1.7 mm | 1.7 mm |
| 3 m | 3 mm | 5 mm |
| 5 m | 5 mm | 15 mm |
| 10 m | 10 mm | 59 mm |

- 2048 x 2048 pixels on 1.6 m are 0.78 mm each. That shows needles, and is only looked at in full when crouching, on slopes, or on a screen with more than 1080 lines. The next smaller size, 1.6 mm, is what a standing player sees at their feet.
- From 2 mm on, pictures get blurred faster than pixels grow: 8 times for pixels that are 4 times as large (`BLUR_FROM` and `BLUR_FASTER`). They fade out between 10 and 28 mm (`PICTURES_END`), which is 8 to 14 m away on flat ground. Then only the wide colours are left.
- Reading up to 4 times where a pixel is long (anisotropic filtering) is right for flat ground up to 7 m away. Without it, ground would be blurry from 3 m on.
- **Memory, calculated:** a picture has one byte per pixel for colour and height, and half a byte for slopes. With all smaller sizes, that is 8 MB for each, **16 MB** for both. The finest size alone is 12 of those. The Steam Deck could leave it out: its pixels cover 3 mm at one's feet, so nobody would see it. GPUs that can't read compressed pictures leave it out already, and need about 21 MB.

**Why the game makes them and not the baker.** The finished pictures have 16 MB, and compressed blocks hardly get smaller in a file. That is more than the limit of 10 MB. Making them took 5.4 s on two background threads when there were three, while the world is being made anyway. The ground is ready 0.7 s later for it, and the forest 0.5 to 1.0 s. Until then, the ground has only its wide colours. They are the same on every computer, although nothing depends on that.

The layer of needles and humus is 14 to 21 mm thick in the survey [1], so nothing needs to be modelled for it.

## A blanket of litter (prototype)

Ales wants a nearly solid layer of dead twigs and branches over the whole forest: 3 cm at least, and up to 45 cm where it mounds up over branches and logs. That is more than the surveys above have, and his description wins. It is off by default: a checkbox in the menu under "Foliage and debris", or the option `--litter`.

**A surface, not a heap.** Twig models are flat cards with holes, and the GPU draws every layer of them. The blanket is a mesh a little above the soil, with a picture of dead twigs on it, so most pixels are drawn once and the soil below isn't drawn at all. It covers 35 m around the camera. Beyond, the ground has its colour.

**How thick it is** (`crates/game/src/litter.rs`), for a point every 25 cm:

- 4 cm, and more where the trees around a place shed more and where storms bring branches down.
- Mounds over fallen limbs, and against logs. Thick logs always show. Thin ones, up to 36 cm, may vanish in places.
- None in streams and on slopes steeper than about 48 degrees, less on rocky ground, and a bare ring around trunks.

All of these numbers are guesses, to be judged by eye.

**What stands on it.** Plants, piles and fallen limbs are lifted by most of its height. Two thirds of the loose twig models are gone, because the picture shows them.

**Missing:** it casts no shadow, nobody walks on it yet, and in streams nothing has been swept together.

**Walking, as Ales knows it:** large logs carry you, and are slippery. The layer between them gives way with a crunch, in places up to the thigh, although the false floor was 60 cm above the real one. There are hollows under logs, some with stinging nettles.

## Planned: a bit of dirt on everything

Memo from Ales, 2026-12-27. Not built yet. **One layer adds dirt to everything that stands or lies on the ground,** instead of every plant, trunk and rock bringing its own. It began with sword fern, which should stand on a small mound.

**Its place in the order:**

1. Plants, trees and rocks are placed.
2. **Dirt:** small mounds at their feet, and some dirt on their lowest parts.
3. The web of dead twigs (the blanket of litter) goes over it, and follows the mounds.

**What exists already, and could move into it:**

- Mounds of soil at thick trunks: models of their own, in two sizes (`mound` in `tools/baker/src/floor.rs`).
- Russet dirt in the bark, up to 90 cm high (`with_dirt` in `trees.wgsl`).
- The blanket already works out a height every 25 cm from the things around it (`litter.rs`). Mounds of dirt could use the same way, but a small fern may need finer steps.

**To find out:** how high and wide mounds are for each kind of thing, whether dirt gathers on the uphill side as at trunks, how to put dirt on rocks and stems without drawing them twice, and what it costs. It counts as terrain: 1.0 ms on the reference PC and 2.0 on the Deck.

**Until then:** plants from the plant lab get no mound of their own.

## Next, without a decision

- A finer picture of moss on stones: its strands are too large up close.
- Done on 2026-12-26: a mound of soil and needles at the foot of trunks, which also hides the hard edge there. More shed bark could still lie on it.
- Logs and rubble by the age of the stand.

## Decisions for Ales

1. **Does the new ground stay?** It is always on now, and costs 0.41 of 1.0 ms without shadows.
2. **More or less moss?** Answered: moss only on stone and large wood. The ground has low plants now.
3. **Is the undergrowth as dense as you want it?** Answered: 27% on average.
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
