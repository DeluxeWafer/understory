# The forest floor

What lies and grows on the ground: what the sources say, what the game does with it, and what is a guess. Written on 2026-12-25. Everything here is a test on `feat/forest-floor` until Ales has judged it.

To see it: `cargo run --release -p baker floor assets/experiments`, start the game, open "Forest floor" in the debug panels, and turn on "Stones, logs and plants". The new look of the bare ground is always on.

Numbers in brackets like [1] are the sources at the end. Rules are in `crates/game/src/floor.rs`, shapes in `tools/baker/src/floor.rs`, pictures in `tools/baker/src/floor_images.rs`, and the bare ground in `crates/render/src/ground.wgsl`.

## Fallen logs

| | Young forest | Mature | Old | In the game |
| --- | --- | --- | --- | --- |
| Volume of logs, m³ per hectare [1] | 223 | 124 | 266 (likely 219 to 324) | 298 |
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

Two sizes: 13 m long and 0.55 m thick, and 22 m long and 1.0 m thick. A log lies only where the ground is even enough to touch it along most of its length, tilts with the slope, and never goes through a trunk.

**How long they last.** Old Douglas-fir logs lie for up to nearly 200 years. No hemlock or redcedar logs older than 100 were found [2], so long-dead logs in the game should mostly be Douglas-fir.

**Nurse logs.** In the Hoh rain forest, seedlings stood 4.6 times as densely on logs as on the ground [3]. Western hemlock is known for it [4]. Moss covers 53 to 78% of logs, but only 11 to 14% of the forest floor in one survey of the Cascades [5]. Since 2026-12-26 the green of the ground is low leafy plants and not moss.

## Rock and rubble

- **Shape.** Stones break along cracks that were there before. Andesite makes flat slabs: the shortest side is about 0.26 of the longest. Basalt is chunkier, 0.36. Lengths are about twice the distance between cracks [6]. Our andesite lava splits into plates [7], so outcrops are stacks of flat blocks.
- **How they are made.** A stone is what is left between a few flat cuts, with the edges rounded by one number, from 40 (just broken) to 4 (river cobble). The same recipe gives slabs, boulders and cobbles.
- **Size.** Many small and few large ones [6].
- **Where.** Outcrops need a steep slope, little soil and hard rock, all from the geological map. Rubble and boulders lie below them. Streams get cobbles.
- **How steep loose rock can lie.** Crushed stone holds to about 45 degrees, natural gravel with sand 25 to 30 [8]. No scree slopes are built yet.
- **On our map** very rocky ground is rare: about 5% of andesite and 8% of basalt. Outcrops are something one finds now and then.

## Plants

Cover in old Douglas-fir forests [1]: undergrowth 52% of the ground (likely 43 to 62%), of which herbs are 6% and shrubs that lose their leaves 12%. The larger plants of this table have 48% in the game. The low plants below come on top of that, so in total there is **more than in the survey**.

| Plant | Size | Where in the sources | Rule in the game |
| --- | --- | --- | --- |
| Sword fern | Fronds 50 to 180 cm; 11 to 23 per plant in redwood forests | Moist, rich soil, up to 2,200 m. Covers 34% on average where it rules, up to 80% | Moist, best below 750 m, none above 1,200 |
| Salal | 0.4 to 3 m, leaves 5 to 10 cm | Up to about 800 m | Dry, best below 700 m, none above 1,000 |
| Oregon grape | 10 to 60 cm | Up to 1,829 m, stands deep shade | Medium, best below 1,050 m, none above 1,400 |
| Oregon oxalis | A low carpet | Moist ground | Moist, best below 650 m, none above 950 |
| Pacific rhododendron | 1 to 5 m, leaves 8 to 20 cm | Ridges with thin, rocky soil; open and tree-like in shade | Dry, 550 to 1,250 m |
| Huckleberry | 30 to 120 cm | High ground (thinleaf huckleberry) | 800 to 1,650 m |

Sizes and heights come from the Forest Service's plant reviews [9]. The upper limits in the game are lower than the highest finds on purpose, because plants get rare long before they stop. How they are divided by wetness is a judgement.

**Missing:** vine maple as real thickets (it covers a lot, but the game has it as a rare tree), deer fern, vanilla leaf, twinflower, bunchberry, beargrass on high ridges, devil's club at streams, and mushrooms.

## Low plants, twigs and piles of branches

Decided by Ales on 2026-12-26, from pictures of many places: a mix of plants 3 to 15 cm tall, with twigs and branches stacked up to 40 cm in some places. Only the foot of large trees is bare, with twigs on it. No measurements for this were found, so all numbers here come from that description.

| | How many on 100 m² | |
| --- | --- | --- |
| Carpets of low plants | about 40 | Three kinds: small creeping leaves where it is dry, broad leaves in whorls where it is moist, young ferns between |
| Twigs and flakes of bark | about 40 | Where the ground isn't green, and at the foot of trunks |
| Piles of branches | about 4, in groups | 26 or 40 cm tall, up to a fifth more or less |

Each covers about 1 m or more around its middle, so about 1% of the ground has none of them on it. Carpets grow where the ground itself is green: `low_plants` in `crates/render/src/ground.rs` gives the same patches as the shader. They end about 30 m away, and the green of the ground goes on.

## The bare ground

Since 2026-12-26, the ground close to the camera is drawn with three pictures: needles, soil, and small leaves. The game makes them when it starts, in `crates/game/src/ground_pictures.rs`.

**How they are made.** Thousands of simple shapes fall on a square of 1.6 m, one after the other. Each comes to rest like a stiff rod: it touches what is below it on both sides of its middle, so it can bridge a hollow. The result is a map of heights. How much sky every place sees, and which way it faces, follow from that. The square goes on at its other side, so copies show no line.

| | In the pictures | From |
| --- | --- | --- |
| Douglas-fir needles | 15 to 30 mm long, 1 to 1.5 mm wide | [10] |
| Hemlock needles | 8 to 15 mm long, 1.4 to 2 mm wide | Ales's description, width a guess |
| Paired leaves (like twinflower) | 7 to 16 mm long, a bit narrower | 5 to 16 by 4 to 10 mm [11] |
| Leaves in threes (like oxalis) | 14 to 26 mm | A guess |
| Layers of needles | Three years, about 1.1 times the ground each, more in some patches | A guess: humus shows in a few places |
| Press of a winter | Hollows lose 45% of their depth | A guess |
| Twigs, scales of cones, flakes of bark | 160, 80 and 200 on a square metre, before others fall on them | A guess |
| Crumbs of soil | 1.6 to 13 mm, many small and few large ones | A guess |

**The colours further away have not changed.** A picture only says how much brighter or darker than the average a place is, for red, green and blue. So hills look the same, and nobody has to match two sets of colours.

**Which one is where.** The same patches as before. Where two meet, the higher one is on top, so leaves reach over needles, and needles stay between crumbs of soil. The pictures are moved by another distance in every one of many winding patches, so nobody sees them repeat.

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
- **Memory, calculated:** a picture has one byte per pixel for colour and height, and half a byte for slopes. With all smaller sizes, that is 8 MB for each, **24 MB** for three. The finest size alone is 18 of those. The Steam Deck could leave it out: its pixels cover 3 mm at one's feet, so nobody would see it. GPUs that can't read compressed pictures leave it out already, and need 32 MB.

**Why the game makes them and not the baker.** The finished pictures have 24 MB, and compressed blocks hardly get smaller in a file. That is more than the limit of 10 MB. Making them takes 5.4 s on two background threads, while the world is being made anyway. The ground is ready 0.7 s later for it, and the forest 0.5 to 1.0 s. Until then, the ground has only its wide colours. They are the same on every computer, although nothing depends on that.

The layer of needles and humus is 14 to 21 mm thick in the survey [1], so nothing needs to be modelled for it.

## Next, without a decision

- A finer picture of moss on stones: its strands are too large up close.
- Done on 2026-12-26: a mound of soil and needles at the foot of trunks, which also hides the hard edge there. More shed bark could still lie on it.
- Logs and rubble by the age of the stand.

## Decisions for Ales

1. **Does the new ground stay?** It is always on now, and costs 0.41 of 1.0 ms without shadows.
2. **More or less moss?** Answered: moss only on stone and large wood. The ground has low plants now.
3. **Is the undergrowth as dense as you want it?** The larger plants are as dense as in surveys, and low plants cover most of the rest. In a game that means slow walking, or walking through leaves.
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
10. Flora of North America, text as shown in the [NEON Biorepository](https://biorepo.neonscience.org/portal/taxa/index.php?tid=28478): needles of Douglas-fir. Read through a search summary.
11. Go Botany, Native Plant Trust: [twinflower](https://gobotany.nativeplanttrust.org/species/linnaea/borealis/). Read through a search summary.
