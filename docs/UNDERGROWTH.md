# The undergrowth map

How well shrubs and herbs grow in every patch of 16 m, compared to the average. The code is `crates/game/src/undergrowth.rs`. To see it, press F1, choose "World", "Maps of the ground", and then "Shrubs" or "Herbs and ferns".

## Three scales

Real undergrowth is patchy for different reasons at different sizes. The game treats each one on its own:

| Size | What causes it in real forests | In the game |
| --- | --- | --- |
| A slope, hundreds of metres | How dry and how warm it is, which follows from rock, soil, shape of the land and height [1] | The map |
| A stand | When it last burned, and how the trees grew back. Two old stands in the Andrews Forest had 8% and 23% shrubs and herbs. The one with 8% had burned lightly from below [2] | Not there yet. Noise with patches of 64 m stands in for it |
| 7 to 12 m | Clumps of crowns and gaps between them: that is the size of the main pattern in six old forests [2]. In one stand, some herbs were almost only below large openings, and salal kept away from firs [3] | Not there yet. Noise with patches of 16 m stands in for it |
| 1 to 10 m | Plants that creep make patches of one kind: salal, Oregon grape, twinflower, oxalis | Noise for every kind: `PATCHES` in `floor.rs` and `low_plants.rs` |

Light from above doesn't decide it alone. The sun comes from the side, so the brightest ground isn't below the gap. Young trees at the same six places didn't stand in gaps more often than elsewhere [2].

## From the place to the plants

1. **How moist:** half is the wetness of the place among all others, and half is its soil. The soil is a third each how soft the rock is, how deep the soil is and how few stones it has. This is built like an index in the study [1]. How our numbers fit into it is a judgement.
2. **How warm:** falls evenly with the height, about 85 at 500 m and 35 at 1500 m, on the scale of the study.
3. **How thirsty plants get** at the end of summer, from 6.5 to 28 bars: between the moistest and the driest place there is at that warmth, read from a figure [1].
4. **Cover:** shrubs = thirst ^ 1.085 x e ^ (0.01735 x warmth), and herbs = thirst ^ -0.982. We fitted both to the 15 kinds of forest in the study.
5. The average of all land is set to 1. The amounts of each plant were already set by surveys, and are multiplied with this.

The game uses tables and whole numbers instead of these formulas, because computers may round powers differently.

## How much to trust it

Real plots on our map are compared with it in [GROUND_PLOTS.md](GROUND_PLOTS.md).

- The formula for shrubs explains half of the differences between kinds of forest it hasn't seen. The one for herbs explains almost nothing: that herbs like moist ground is well known, but not how much.
- Rock itself matters little here. The map without it would be nearly the same (r = 0.94), because rock works through soil and slope.
- In eight measured old forests [4], steeper ones had less undergrowth. Height and how closed the crowns are showed nothing.

## Can the place tell which species grows?

Partly. In the study, kinds of forest line up by warmth and moisture, but most species live in many of them. So a place says which species are likely, and not which one stands there. The game works the same way: height and wetness decide what may grow, this map decides how much, and chance decides between those that are left.

## Sources

1. Zobel, D. B., and others. 1976. [Relationships of environment to composition, structure, and diversity of forest communities of the central western Cascades of Oregon](https://andrewsforest.oregonstate.edu/sites/default/files/lter/pubs/pdf/pub192.pdf). *Ecological Monographs* 46, 135-156, figures 7 and 15.
2. Van Pelt, R., Franklin, J. F. 2000. [Influence of canopy structure on the understory environment in tall, old-growth, conifer forests](https://andrewsforest.oregonstate.edu/pubs/pdf/pub3048.pdf). *Canadian Journal of Forest Research* 30, 1231-1245, tables 4 and 6.
3. Song, B., Chen, J., Williams, T. M. 2014. [Spatial relationships between canopy structure and understory vegetation of an old-growth Douglas-fir forest](https://www.longdom.org/articles/183875/spatial-relationships-between-canopy-structure-and-understory-vegetation-of-an-old-growth-douglas-fir-forest). *Forest Research* 3(2). One stand of 12 hectares. An automatic summary was read.
4. Wright, C. S., and others. 2012. [Photo series of owl habitat](https://research.fs.usda.gov/treesearch/43073), PNW-GTR-878.
