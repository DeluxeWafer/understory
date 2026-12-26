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

Low plants, fresh and old needles, soil and rock, mixed by random patches from 4 m down to 1.5 cm. Close to the camera, single needles lie across each other. Each layer fades out where it would be finer than a pixel, so it doesn't flicker. The layer of needles and humus is 14 to 21 mm thick in the survey [1], so nothing needs to be modelled for it.

## Next, without a decision

- A finer picture of moss on stones: its strands are too large up close.
- Done on 2026-12-26: a mound of soil and needles at the foot of trunks, which also hides the hard edge there. More shed bark could still lie on it.
- Logs and rubble by the age of the stand.

## Decisions for Ales

1. **Does the new ground stay?** It is always on now, and costs up to 0.46 of 1.0 ms.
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
