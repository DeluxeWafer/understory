# Undergrowth species and their shapes

Every plant below the trees: what is known of its shape, what the game draws now, and where the two differ. Written on 2026-12-26 for Ales to correct. Where they grow is in [GROUND.md](GROUND.md), [GROUND_PLANTS.md](GROUND_PLANTS.md) and [UNDERGROWTH.md](UNDERGROWTH.md).

- [In the game: ferns and shrubs](#in-the-game-ferns-and-shrubs)
- [In the game: low plants](#in-the-game-low-plants)
- [Not in the game yet](#not-in-the-game-yet)
- [Suggested order](#suggested-order)
- [The plant lab](#the-plant-lab)

"Drawn" is read from the code, in `tools/baker/src/floor.rs` and `floor_images.rs`. Leaf sizes there are worked out from the size of a picture and of the card it is on. Real sizes come from the sources at the end.

## In the game: ferns and shrubs

All of them except sword fern, rhododendron and vine maple are made the same way: flat pictures of a frond, a leaf or a leafy shoot, on bent strips that start at the ground. None has wood that you can see, which is the largest mistake for the shrubs.

### Sword fern, *Polystichum munitum*

| | Real | Drawn |
| --- | --- | --- |
| Fronds in a plant | 11 to 23 on average, sometimes 75 to 100 [1] | Nine forms with 8 to 46, and dead ones |
| Length of a frond | 20 to 250 cm. Averages of 48 to 87 cm at seven redwood sites [1] | Longer with more fronds: 37 cm with 8, 61 with 18, 92 with 45, 185 for giants |
| Width of a frond | 5 to 25 cm [2] | A sixth of the length |
| Leaflets | 1 to 15 cm long. A small lobe at the base points to the tip of the frond, and each has a short stalk [1][3] | 42 pairs with the lobe, an S-curve and a groove, painted from the recipe |
| Stalk below the leaflets | An eighth to a quarter of the frond, with dense scales [1] | 18% of the frond, with scales |
| Habit | A crown on a short, upright root stock. It doesn't creep. Leathery and evergreen. In shade all leaflets lie in one plane, in sun they twist and fronds stand more upright [1] | A crown. Upright and dense in the sun |

**Ales's ferns** (2026-12-27, from real ones). The recipes are in `tools/plant_lab/recipes`, and the baker reads them:

| Form | Fronds | Where |
| --- | --- | --- |
| Eighteen fronds, average (Ales's recipe), very uneven | 18, 24, 20 | Everywhere. Most ferns |
| Young | 8 | More where trunks are thin, and in some parts of the forest |
| Old | 45 | Old forest and moist ground. The second group |
| Double | 24 and 19 | A fifth of the large ones |
| Giant double, 1.8 m high | 46 and 37 | Rare: only where the forest is old and the ground wet |
| In the sun | 30 | Few or thin trunks around it, and a sunny slope. Straight, upright, 1 to 4 close together |
| Half | 9 | On thick trunks where it is wet, 0.6 to 1.6 m up, and on ledges of outcrops |

Of all ferns on the tested ground, the middle one has 18 to 20 fronds, and 17% have 43 or more. **Judgement, not measured:** the shares, and that frond length grows with the number of fronds to the power of 0.45.

### Salal, *Gaultheria shallon*

| | Real | Drawn |
| --- | --- | --- |
| Height | 0.4 to 3 m. Thickets of 30 to 90 cm in the sun, thin and up to 3 m in shade [4] | 22 shoots of 40 to 85 cm |
| Leaves | 5 to 10 cm long and 3 to 7 cm wide, egg-shaped, leathery, shining, with fine teeth, on stalks below 1 cm [4][5] | About 8 cm, from 4 to 14, a bit more than half as wide as long, smooth edge |
| Stems | Woody, and bend at every leaf in a zigzag. Twigs are reddish brown, older bark peels [4] | Only thin lines in the picture, straight |
| Habit | Spreads by rhizomes: thickets without a middle. Evergreen | A bush 1 m wide at the foot, with a middle |

**To correct:** real stems with a zigzag, a more even leaf size, and a tall, thin form for deep shade.
**Sources disagree** on whether young stems are hairy.

### Dwarf Oregon grape, *Mahonia nervosa*

| | Real | Drawn |
| --- | --- | --- |
| Height | 10 to 60 cm, at most 2.1 m [6] | Up to about 45 cm |
| Leaves | 25 to 45 cm long with 7 to 21 leaflets of 5 to 7.5 cm, thick, with teeth like spines [6][7] | 9 leaves of 28 to 46 cm with 15 leaflets of 4 to 10 cm, with spines |
| Stems | Upright and without branches. All leaves are in a tuft at the top [6] | None: leaves start at the ground |
| Habit | Rhizomes: loose colonies. Evergreen | Single tufts |

**To correct:** one short, upright stem under each tuft, 10 to 40 cm high.
**Sources disagree** on whether leaves are dull or slightly shining.

### Pacific rhododendron, *Rhododendron macrophyllum*

| | Real | Drawn |
| --- | --- | --- |
| Height | 1 to 5 m, up to 9 [8] | 7 stems that end 1 to 2 m up, and twigs that reach up to 2.5 m |
| Leaves | 7.5 to 20 cm long and 3 to 8 cm wide, leathery, paler or rusty below. Up to 2.5 times larger in deep shade [8][9] | 12 to 19 cm long, 3 to 5 cm wide, the same colour below |
| Where leaves are | Gathered at the ends of branches. They stay for three years or more [8] | Two flat stars of leaves at the end of every twig |
| Stems | Long and straggling when crowded, like a small tree in shade. Green and slightly hairy when young, later the bark peels [8][10] | Bent, reddish grey, from one place |

**In the game from Ales's recipe since 2026-12-29:** leaves stand around the tips, bushes are larger on fertile ground, and there are thickets. The column "Drawn" is the older model. **Still to do:** a paler underside, a taller form for deep shade, and flowers once there are seasons.

### Huckleberry, taken as thinleaf (big) huckleberry, *Vaccinium membranaceum*

| | Real | Drawn |
| --- | --- | --- |
| Height | 30 to 120 cm [11], up to 1.8 m in another source [12] | 20 shoots of 60 to 125 cm |
| Leaves | 1.3 to 7 cm, thin, with fine teeth [11][12] | About 5 cm, from 2 to 10, smooth edge |
| Stems | Many branches. Twigs are yellow-green and slightly angled [12] | Only thin lines in the picture |
| Habit | Rhizomes 8 to 30 cm deep: patches. Loses its leaves in autumn [11] | A bush. Always green |

**To correct:** woody stems with branches, and smaller leaves.

### Vine maple, *Acer circinatum*

The game treats it as a small tree. Since 2026-12-29 it grows from Ales's recipe in the plant lab.

| | Real | Drawn |
| --- | --- | --- |
| Height | To 9 or 10 m, trunks to 20 or 30 cm [13][14] | 2.6 and 3.8 m, about 8 m across, with 2 main stems that arch |
| Leaves | Round, with 7 to 9 pointed lobes, on stalks of about 4 cm. In opposite pairs (general knowledge) | Round with 11 pointed lobes, about 6 cm wide, in rings of three on level twigs. About 10,000 on a plant |
| Bark | Thin and smooth. Young twigs are green [13][14] | Greenish grey |
| Habit | In shade about three stems, which lie down and take root. Up to 34 stems in clearings [13] | Stems arch and spread widely. None takes root |

**To correct:** stems that root, and real thickets. It covers a lot of ground in reality, and is a rare tree in the game.
**Sources disagree** on leaf size: 3 to 6 cm long [13], or 5 to 13 cm across [14]. One calls the bark bright reddish brown [13].

## In the game: low plants

All 15 have models of their own. [GROUND_PLANTS.md](GROUND_PLANTS.md) compares each with its real size and way of growing, and lists what still looks wrong.

| Plant | What to recognise it by |
| --- | --- |
| Twinflower | Creeping woody threads, pairs of round leaves of 7 to 25 mm |
| Bunchberry | One whorl of 4 to 7 leaves on a stem of 5 to 20 cm. Veins follow the edge |
| Vanilla leaf | One flat leaf of three fans, 5 to 20 cm wide, on a bare stalk |
| Oregon oxalis | Three hearts to a leaf, each up to 4.5 cm wide. Carpets |
| Cutleaf goldthread | Three leaflets, cut again into three and toothed. Shining, evergreen |
| Inside-out flower | Nine or more leaflets with three blunt lobes, on wiry stalks. Airy, 20 to 40 cm |
| Deer fern | A tuft with two kinds of fronds: leafy ones that lie flat, and thin upright ones with spores. Leaflets sit on the stem with their whole base |
| Foamflower, coolwort | Toothed leaves up to 9 or 12 cm wide, from the ground. The first has three leaflets, the second five lobes |
| Western trillium | Exactly three large leaves of 5 to 15 cm on a bare stem |
| Prince's pine | Whorls of narrow, leathery, sharply toothed leaves of 3 to 7 cm |
| Queencup beadlily | Two or three smooth, strap-like leaves of 7 to 15 cm from the ground |
| Evergreen violet | Heart-shaped leaves of 1 to 3 cm on runners |
| Starry Solomon's seal | One arching stem with two rows of leaves. It bends at each leaf |
| Trailing blackberry | Stems along the ground, up to 6 m, with three toothed leaflets |
| Beargrass | A tussock of tough leaves like grass, 30 to 100 cm long and only 2 to 6 mm wide |

None has flowers, fruit, holes or brown edges.

## Not in the game yet

| Plant | What is known of its shape | Where |
| --- | --- | --- |
| Red huckleberry, *Vaccinium parvifolium* | 1.2 to 3 m. Leaves 1.3 to 3.8 cm, very thin, smooth edge. Bright green, angled twigs [15]. Loses its leaves | General knowledge: often on rotten stumps and logs. **In the game since 2026-12-28.** On the west slope of the Cascades near Mount Hood from the lowest places up to Government Camp, about 1,200 m [19] |
| Oval-leaf huckleberry, *Vaccinium ovalifolium* | 0.4 to 4 m, lower in shade. Blunt oval leaves of 2.5 to 5 cm, hardly toothed, pale below. Angled twigs [16]. Loses its leaves | From sea level to the tree line, most common at middle heights [16, summary only]. **In the game since 2026-12-29** |
| Devil's club, *Oplopanax horridus* | 1 to 3 m, few branches. Spines on stems and on the veins of leaves. Leaves with 5 to 7 lobes, 10 to 35 cm wide [17]. Loses its leaves | Wet ground, streams. **In the game since 2026-12-29** |
| Lady fern, *Athyrium filix-femina* | Fronds 20 to 90 cm long and 5 to 25 wide, divided two or three times, narrow at both ends, light yellow-green [18]. Dies back in winter | General knowledge: wet ground |
| Mushrooms | Not looked up | |

## Suggested order

1. **Stems** for Oregon grape and huckleberry. They are why these look like bundles of leaves. Salal has them now.
2. **Sword fern:** lobes, stalk and length. It covers the most ground.
3. **Vine maple** as thickets. It arches since 2026-12-29.
4. **Rhododendron:** done on 2026-12-29, except a form for deep shade.
5. **New:** all three are in the game: red huckleberry for logs and stumps, and lady fern and devil's club for wet ground.

## The plant lab

Open `tools/plant_lab/index.html` in a browser. It grows 25 species from numbers, and every number has a slider. **The game has all of them from here** since 2026-12-29. **Ales made or chose these recipes:** vine maple, devil's club, rhododendron, oval-leaf huckleberry, sword fern, lady fern, deer fern, salal, thinleaf huckleberry, red huckleberry and dwarf Oregon grape. The other 14, all low plants, have the "Usual" recipes, which are first versions by Claude, made from the sizes on this page and in [GROUND_PLANTS.md](GROUND_PLANTS.md). **Nobody has checked them:** Ales wants to leave that to a botanist.

- **What it has that the game lacks:** woody stems that bend at every leaf, branches, the lobe on fern leaflets, a scaly stalk, a stem below Oregon grape, pale undersides, berries, and new fern fronds that are still rolled up.
- **Sword ferns differ a lot, though all are one species** (Ales, 2026-12-27, from real ones): leaflets have an S-curve, turn about their own axis so that the upper side faces the tip of the frond, and have a slight V-shaped groove. Fronds are even or very uneven, some are curled, some perked up, and some droop with a strong S. The lab has sliders and starting points for each. "Plants in a patch differ" spreads them around the recipe. That unevenness grows with a frond's age is Ales's guess, and has its own slider.
- **Salal leaves** (Ales, 2026-12-27): a saddle like a potato chip, but each half arches up on its own. The outline is a fat bay leaf that curves in to a pointed tip. Each half has 5 or 6 side veins, closer together towards the tip, with a bulge between them that varies by leaf. One or two waves can be anywhere in the edge. The sliders are in "Broad leaf". The main vein is thin. Side veins alternate a little between left and right, end before the edge, and wander slightly. The recipe is Ales's. Real leaves have fine teeth, but ours have a smooth edge: the teeth are too small to see in the game (Ales).
- **How salal grows** (Ales, 2026-12-27): denser towards the top. In sunny places, branches turn to the sun, and more leaves are paler and face up. There are big old thickets, and small plants as undergrowth. The lab has "Denser towards the top" and "Sunny place" for this, and five forms: usual, big old thicket (2 m), small undergrowth (26 cm), dense in the sun, and tall in deep shade. All five are in the game since 2026-12-27. Light, room and the age of the forest choose the form, and the shares are guesses: 37% usual, 4% thickets, 43% small, 5% in the sun and 12% in deep shade. Ales has seen the forms in the lab and likes them, with less pale leaves in the sun and less lean in thickets. In shade, salal looks silvery, because it reflects the sky as strongly as all plants and is darker itself. Ales decided to keep that. Since 2026-12-28 all plants reflect less, so it is weaker. The height of old thickets is an estimate: only the range up to 3 m has a source.
- **How thinleaf huckleberry grows** (Ales, 2026-12-28): in full sun leaves are pointier, lighter and yellower, face up more, curl less, and are further apart, because shoots seem to grow faster. In full shade they are wider, rounder, wavier, more uneven and dark green, and grow in sheets. The lab has a form for each, with "Grows in sheets" for the second. The recipe is Ales's, the numbers of both forms are Claude's. New recipe on the same day, after a closer look at the plant: leaves in two rows at a wide angle along fine side twigs, five side veins, and slightly shinier. In the game since then.
- **Red huckleberry** (Ales, 2026-12-28): the recipe is Ales's. Branches grow in level sheets, but sag slightly, and each is tilted a little differently, within about 5 degrees at first, and 16 in the second recipe. "Sheets sag" and "Sheets tilt differently" do that.
- **Dwarf Oregon grape** (Ales, 2026-12-28): not built like a fern. It should grow like other shrubs. Leaves have pointed lobes, and the edge between them curls strongly. The lab does this with "Whole leaves" and "Lobes"; the first numbers were Claude's. Second round, same day: lobes are uneven, points longer and sharper, and many waves along the edge replace the curl for each lobe. Third round, same day: the two sides of a leaflet have different numbers and sizes of lobes, and points sweep forward or backward. Last round, with Ales's recipe: more lobes and more sweep towards the tip, slightly yellow points, a varying number of leaflets, and leaves that keep their upper side up. In the game since then.
- **"Branching veins"** (Ales, 2026-12-29) grows a net of up to three octaves of veins in each lobe, or in a whole leaf without lobes. Veins turn away from each other and from the edge, and end where there is no room. They never cross. Devil's club, where veins are the hallmark, and vine maple have it from the start. On devil's club, two slightly larger veins sometimes end in two small lobes, about 0.75 of the way to the tip (Ales). The front lobe always has both. The next few lobes have only one, on the side that faces away from the front lobe (Ales, after a second look). The lab gives them to three lobes in all; that number is Claude's guess. 0 octaves is the old look, which all recipes in the game use.
- **"Six leaves"** shows six different leaves or fronds of the same recipe.
- **"Compared with real ones"** puts the averages of the plant beside the measurements above. Orange is outside of them. That isn't wrong for a very young or old plant.
- **"A patch"** shows up to 19 plants of the same recipe, because single plants say little about a thicket. Heavy plants get fewer.
- **Recipes:** changes stay in that browser. "Recipe" copies all numbers as text. Finished ones go into `tools/plant_lab/recipes/`, one file for each plant.
- **Judged by eye, not measured:** all colours, and how many stems, branches and leaves the shrubs have.
- **Shapes for the other 20** (2026-12-28): "Hands and fans" for lobes and leaflets that start at one point, "Around stems and tips" for pairs, rings and leaves around the ends of branches. Also creeping stems, upright branches, spines, blades of grass, berries at tips, fronds divided twice, and upright fronds with spores.
- **Not possible yet:** flowers, mushrooms, and stems that take root where they touch the ground, as vine maple does.

**On the way into the game:** the lab's plants have 7,000 to 1.8 million triangles, far too many for a forest. As with twigs, the baker has to turn a recipe into pictures on a few cards, and keep real stems close to the camera.

## What is still unknown

- How many stems and leaves a plant of salal, Oregon grape or huckleberry has: no counts were found.
- Exact colours. The game's come from judgement.
- How each looks when old, eaten, or in its first years.

## Sources

Most pages were read by an automatic reader, and some only as a summary in search results. Three weren't available, so their facts come from the others: the Forest Service's review of salal, Flora of North America on rhododendron, and the University of British Columbia on devil's club and lady fern.

1. [Sword fern, Forest Service](https://research.fs.usda.gov/feis/species-reviews/polmun)
2. A plant guide from British Columbia, only as a summary in search results. Its address wasn't kept
3. [Sword fern, University of British Columbia](https://blogs.ubc.ca/coastal-plants/plants-of-bc/entry/66)
4. [Salal, Virginia Tech](https://dendro.cnre.vt.edu/dendrology/syllabus/factsheet.cfm?ID=210). The greatest height is from [GROUND.md](GROUND.md)
5. [Salal, Kwantlen Polytechnic University](https://plantdatabase.kpu.ca/Plant/gash)
6. [Dwarf Oregon grape, Forest Service](https://research.fs.usda.gov/feis/species-reviews/mahner)
7. [Dwarf Oregon grape, Virginia Tech](https://dendro.cnre.vt.edu/dendrology/syllabus/factsheet.cfm?ID=195)
8. [Pacific rhododendron, Forest Service](https://research.fs.usda.gov/feis/species-reviews/rhomac)
9. [Pacific rhododendron, Oregon State University](https://landscapeplants.oregonstate.edu/plants/rhododendron-macrophyllum)
10. [Pacific rhododendron, Virginia Tech](https://dendro.cnre.vt.edu/dendrology/syllabus/factsheet.cfm?ID=248)
11. [Thinleaf huckleberry, Forest Service](https://research.fs.usda.gov/feis/species-reviews/vacmem)
12. [Thinleaf huckleberry, Virginia Tech](https://dendro.cnre.vt.edu/dendrology/syllabus/factsheet.cfm?ID=460)
13. [Vine maple, Forest Service](https://research.fs.usda.gov/feis/species-reviews/acecir)
14. [Vine maple, Trees and Shrubs Online](https://www.treesandshrubsonline.org/articles/acer/acer-circinatum/)
15. [Red huckleberry, Virginia Tech](https://dendro.cnre.vt.edu/dendrology/syllabus/factsheet.cfm?ID=448)
16. [Oval-leaf huckleberry, Forest Service](https://research.fs.usda.gov/feis/species-reviews/vacovl)
17. [Devil's club, Forest Service](https://research.fs.usda.gov/feis/species-reviews/oplhor)
18. [Lady fern, Wikipedia](https://en.wikipedia.org/wiki/Athyrium_filix-femina)
19. A search of 2026-12-28 for red huckleberry in the Oregon Cascades. Its summary gave this for the Zigzag Ranger District, probably from [this Forest Service document](https://www.fs.usda.gov/Internet/FSE_DOCUMENTS/fseprd1181185.pdf), which nobody has opened yet
