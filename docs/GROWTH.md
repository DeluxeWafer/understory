# How fast trees and their branches grow

What studies measured, their formulas, and which of them the baker uses (`tools/baker/src/growth.rs`). Everything here is about Douglas-fir unless it says otherwise.

## Branches get thicker fast, then slower, then not at all

**Weiskittel, Maguire and Monserud 2007** ([paper](https://sncc.forestry.oregonstate.edu/sites/default/files/Weiskettel_etal_2007_Response%20D-fir_branch%20growth.pdf)). 1,156 branches on 103 trees in plantations, 8 to 22 years at breast height. The average branch was 24.2 mm thick (2.8 to 56.4) and grew 1.61 mm a year.

```
growth (mm a year) = exp(-0.8201 - 0.0646 D + 0.9564 ln D + 0.3232 W + 1.1801 R
                         - 0.3202 S + 0.1776 B + 0.0365 M)
```

| | |
| --- | --- |
| D | thickness of the branch in mm |
| W | 1 for a strong branch of a yearly ring, 0 for one between rings |
| R | 1.1 at the top of the crown, 0.1 at its lowest branch |
| S | how sparse the crown is, 5 on average |
| B | growth of the trunk's basal area. Its unit is unclear in the paper, so the baker leaves it out |
| M | height of the middle of the crown in metres, 10 on average |

Growth is fastest at 0.9564 / 0.0646 = 15 mm, and falls after that. Without differences between trees and sites, the formula explains only 23% of the variation.

The chance that a branch dies, from the same paper, with A the thickness of all living branches above added up, F how crowded the Douglas-firs of the stand are (their relative density, 5 on average), and Sm the average of S:

```
ln(P / (1 - P)) = -11.8914 - 0.1394 D - 7.2184 R + 2.0107 ln A - 0.0649 M + 0.4070 F + 0.1299 Sm
```

So a branch dies sooner if it is thin, low, and has much above it that takes its light, or crowded neighbours. Thinning made branches grow 49% faster, and severe needle cast 36% slower.

**Kershaw, Maguire and Hann 1990**, "Longevity and duration of radial growth in Douglas-fir branches" ([abstract](https://doi.org/10.1139/x90-225)). Only the abstract could be read. 2,153 branches just below the living crown, in southwest Oregon:

- They lived for 24 years on average, from 4 to 72.
- For the last 8 years on average (0 to 49), they got no thicker. That is 34% of their life.
- Branches that lived longer were without growth for a smaller part of their life.

**Newton and others 2012** ([abstract](https://agris.fao.org/search/en/records/65df9da74c5aef494fe3985a)): with more space between trees, branches get thicker and live longer.

## Old trees

**Ishii and Wilson 2001** ([paper](https://da.lib.kobe-u.ac.jp/da/kernel/90000778/90000778.pdf)): six trees of about 400 years, up to 60 m tall. Their crowns have few living branches, many dead ones, very different thicknesses next to each other, and gaps of more than 2 m. 15 to 48% of the living branches are epicormic: they sprouted late from the old trunk, and are thinner and shorter. Branches in the middle of the crown had 126 to 162 rings. The regular shape of young trees only holds for the upper part of the crown.

## Height

**DeMars and Herman 1987** ([paper](https://research.fs.usda.gov/treesearch/9214)): dominant trees from 52 places in the high Cascades, from McKenzie Pass to Stevens Pass. H100 is the height after 100 years at breast height, A the years at breast height:

```
H = 1.3716 + (H100 - 1.3716) / (0.6192 - 1.6274 / (H100 - 1.3716)
                                + (240.29 + 1026.83 / (H100 - 1.3716)) A^-1.4)
```

With H100 = 44 m, a tree is 27 m tall after 50 years, 44 m after 100 and 62 m after 250.

## What makes trunks grow faster or slower

- **Space when young** matters most. Old trees in the Coast Range were 40 to 69 cm thick at 50 years, where unthinned young forests get to 30 to 48 cm ([Tappeiner and others 1997](https://andrewsforest.oregonstate.edu/sites/default/files/lter/pubs/pdf/pub2329.pdf)). They grew fastest at 10 to 30 years.
- **Wood added for each year** rises for 30 to 40 years, and then stays about the same from 50 to 300 years. Elevation, slope and direction explained little of it ([Poage and Tappeiner 2002](https://pubs.usgs.gov/publication/1016181), 505 trees in western Oregon, abstract).
- **Temperature and water:** growth rises with the day's highest temperature up to a best value and then falls. Water in the soil matters as much, and on dry ground the best temperature is lower ([Beedlow and others 2012](https://doi.org/10.1016/j.agrformet.2012.10.010), abstract).
- **The size of the crown, and neighbours that are larger,** are what forest models such as ORGANON use besides these. Their numbers for this region could not be read.

## What the baker does with it

1. The height curve gives each limb its year of birth, from its place on the trunk. H100 of each species is in `grows` in `species.rs`. 44 m for Douglas-fir is judgement, and so are the other species.
2. The crown is assumed to have always begun at the same part of the height. That gives the year in which each limb got shaded and died. A dense stand has short crowns, so its limbs die young: 41 years on the 46 m fir with a short crown, 108 on the 53 m one with a long crown.
3. Each year adds what the formula of 2007 says, until 8 years before death.
4. Other species use the same formula, faster or slower by `wood` in `species.rs`. That is judgement.

A strong limb 10 m up a 33 m fir, year by year:

| Years | 0 | 6 | 12 | 18 | 24 and later |
| --- | --- | --- | --- | --- | --- |
| mm | 4 | 15 | 25 | 32 | 33 |

**Outside of what was measured:** the formula comes from trees younger than 22 years, and the baker uses it for hundreds. The longest life in the study of 1990 was 72 years, on trees of up to 130 years. Old firs in the game have limbs that live for 260. Limbs of real old trees reach more than 10 cm, those in the game about 9.5.

## The shape of crowns

All of these are in `tools/baker/src/trees.rs`. They follow what the studies describe, but their numbers are judgement.

| Rule | Function | How it works |
| --- | --- | --- |
| Where rings of limbs are | `ring_height` | 40% of the way from evenly spread to one ring a year (`YEARLY`). Old trees grow a few cm a year, so their tops get dense and the rest sparse |
| Which limbs still live | `lives_on` | Shade kills up to a crowded tree's whole share of weak limbs in the lowest third of the crown. Storms break about two of three limbs in 650 years (`STORMS`), weak ones first. Half of the dead ones leave a stub |
| How they point | `rise` | A new limb goes up. Within about 5 years (`BENDS`) it bends towards how low limbs of its species hang, and more so further down |
| How much is bare | `bare` | From the trunk on, 5% of a new limb and up to 45% of an old one |
| Tufts | `limb` in `Maker` | Old limbs have twigs in groups with gaps between them |
| Brown needles | `browned` | Most low in the crown and near the trunk, more on crowded trees, 2% elsewhere |
| Thick and thin parts of the crown | `Sides` | Slow waves on the way up, stronger on old trees. A few limbs are longer than all others |
| Buttresses and roots | `ribs`, `buttress`, `roots` | On trunks thicker than 0.4 m, five, each of its own strength. Uphill they flare out and begin higher up the trunk. Downhill they hug it and go mostly down. Strongest on redcedar. How much: `buttress` in `species.rs` |
| Crooked limbs | `Crook` | Old limbs bend to the sides, a little up and down, and some turn up at the end. Dead ones more. Three ways to bend, so that trees can share branches. How much: `gnarled` in `species.rs`, 0 to 1 |

**How crowded a tree is** comes from where its crown begins: high up in a dense stand, low in the open. The game already gives firs in deep shade the model with a short crown.

**Why not the formula for death from 2007:** it was tried. On trees of 5 and 18 m it thins out low limbs believably, and more so in dense stands. On trees over 30 m it kills almost none, because thick limbs hardly ever died in its young plantations. Real old crowns are sparse, as Ishii and Wilson found.
