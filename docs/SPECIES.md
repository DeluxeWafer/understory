# The other tree species

What the sources say about the trees on the list in `TREES.md`, how that compares with the game, and what to change. Written on 2026-12-25. Nothing here is built, except the draft recipes named at the end. Douglas-fir is covered in `TREES.md`.

Numbers are for wild trees, usual sizes first and records in brackets. "Game" is the rule in `NEEDS` in `crates/game/src/forest.rs`: best heights, and the last height where any grow. Metres above the sea unless it says otherwise.

## What stands out

1. **The game's heights hold up.** Six of eight species agree with the sources. Red alder goes a bit too high, and silver fir could start a little lower.
2. **Needles tell the conifers apart up close, branch angles from far away.** Silver, noble and subalpine fir hold stiff branches at right angles. Both hemlocks and the two cedars hang.
3. **Redcedar and yellow-cedar have no needles.** They have flat sprays of scales. The twig lab can't make those: it needs a second kind of twig.
4. **Broadleaf trees need leaves of their own.** The lab can't make those either. Bigleaf maple is the largest gap: huge leaves, a short branching trunk, and thick moss.
5. **Young silver firs in the shade are often over 100 years old and under 2 m tall.** They and small hemlocks would fill the space under the canopy, and are cheap to draw.

## Conifers with needles

| Species | Shape | Needles | Bark | Where | Game |
| --- | --- | --- | --- | --- | --- |
| Western hemlock | Narrow cone, drooping top and branch tips | 10 to 20 mm (5 to 30), very uneven lengths, in flat rows, two white bands below | Grey-brown, scaly, with shallow furrows | 0 to 1,830 m; stands deep shade; starts on rotten wood | Best to 950, last 1,250 |
| Pacific silver fir | Spire; short, stiff branches at right angles | 10 to 25 mm (40), 1 to 3 wide; two rows, with more lying forward over the twig; silver below | Pale grey, smooth, with resin blisters; reddish-grey scales when old | Mostly above 1,000 m in Oregon; dies in fire | Best 1,100 to 1,450, from 820 |
| Noble fir | Spire, very straight, even rings; to 80 m | 10 to 30 mm (35), 1.5 to 2 wide, bent like a hockey stick, bluish | Thick, furrowed, reddish brown | High ground; needs light | Best 1,050 to 1,450, from 850 |
| Mountain hemlock | Dense, narrow cone; crooked and low at the tree line | 7 to 20 mm, 1 to 1.5 wide, all around the twig, bluish on every side | Rough, dark, furrowed | 1,600 to 2,300 m in southern Oregon, lower in the north | Best from 1,480, from 1,180 |
| Subalpine fir | Very narrow spire to 50 m; stiff rings at right angles | 11 to 31 mm, 1.25 to 2 wide, turned up, bluish on both sides | Grey, smooth, with blisters | Highest ridges | Not in the game |
| Western white pine | Narrow cone, later broad and flat; 30 m (70) | Five together, 4 to 10 cm long, 0.7 to 1 mm wide, blue-green | Six-sided or square plates | High forest; cones 10 to 25 cm hang from the tips | Not in the game |
| Lodgepole pine | Slim, to 50 m | Two together, 2 to 8 cm, twisted, yellow-green | Thin plates | Poor, burnt or frosty ground | Not in the game |
| Pacific yew | Small and crooked: to 15 m (25), 50 cm thick (140) | 8 to 35 mm, 1 to 3 wide, flat rows | Purple-red, thin scales; the trunk is fluted | Deep shade under old trees; branches take root | Not in the game |

For comparison, Douglas-fir: 15 to 30 mm (40), 1.2 to 1.5 wide.

## Conifers with scales

| | Western redcedar | Alaska yellow-cedar |
| --- | --- | --- |
| Shape | Wide foot with buttresses, branches that swing down and up again; old ones have many leaders and dead spikes | 24 to 40 m (60), everything hangs, like wet cloth |
| Sprays | 15 to 50 cm long, 5 to 15 wide, 14 to 30 side shoots that alternate | Fewer side shoots, four-sided |
| Bark | Long fibres, 10 to 25 mm thick, reddish to grey | Pale, almost white |
| Where | 0 to 1,500 m, moist | Rarely below 600 m in the south; wet or snowy ground, avalanche tracks |
| Game | Best to 900, last 1,250 | Not in the game |

## Broadleaf trees

| Species | Size and shape | Leaves and bark | Where | Game |
| --- | --- | --- | --- | --- |
| Red alder | 15 to 40 m, 55 to 75 cm thick; narrow, domed crown; old at 60 to 70, dead by about 100 | Smooth, pale grey bark | Streams, landslides; to about 900 m | Best to 750, last 1,080 |
| Bigleaf maple | 15 to 30 m; in a crowd bare for half its height or more, in the open a short trunk with great limbs | Leaves 20 to 30 cm (61); moss and ferns on it weigh up to four times its leaves | Low, moist ground | Not in the game |
| Black cottonwood | To over 60 m; 17 m after 10 years | Not looked up in detail | Large streams | Not in the game |
| Sitka alder | Thickets, 3 to 4.6 m; stems first point downhill, then bend up | Leaves 3 to 10 cm | Snowy gullies above about 900 m | Not in the game |
| Vine maple | To 9 m, trunks to 30 cm; in the shade it lies down and takes root | | Below about 914 m, higher in the south | Best to 1,000, last 1,250 |
| Pacific dogwood | 6 to 23 m, 15 to 30 cm thick, 6 m wide | Large white bracts in spring | Gentle, moist slopes below 1,524 m | Not in the game |
| Cascara | 6 to 10.7 m, 20 to 30 cm thick | Long leaves, 7.5 to 12.5 cm, with 10 to 12 pairs of veins | Under other trees | Not in the game |
| Douglas maple | 6 to 9 m (12), 13 to 25 cm thick | | 850 to 2,740 m | Not in the game |
| Pacific madrone | 10 to 25 m (30); trunks at the edge of a clump lean out | | Dry, sunny slopes; rare here | Not in the game |

## What to change

**Without a decision, all small:**

- Lower the last height of red alder from 1,080 to about 1,000 m. This changes the world, so it needs a new hash.
- Umbrella-shaped young hemlocks and silver firs under 2 m in deep shade.
- More hemlock seedlings along fallen logs, once logs are part of the world.

**In this order, if Ales agrees:**

1. Western hemlock and silver fir from the lab: with Douglas-fir they are most of our forest.
2. Noble fir and mountain hemlock from the lab.
3. A twig of scales in the lab, for redcedar and later yellow-cedar.
4. Leaves of broadleaf trees in the lab: vine maple first, since it is everywhere, then bigleaf maple and red alder.
5. New species. Pacific yew and subalpine fir fit the lab as it is. White pine and lodgepole need bundles of needles. The rest are rare.

## Draft recipes

In `tools/twig_lab/recipes/`, and in the list "Species" at the top of the lab. Every species keeps your changes in the browser, and "Original" brings the recipe back. Files opened with "Recipe" work as before. After a change to a file in that folder, the list in the page has to follow by hand.

The twig of western hemlock is Ales's own recipe since 2026-12-27; its tree is still a draft. These are young trees of at most 12 m. The forest doesn't use them yet: it has its own models from `tools/baker/src/species.rs`. Lengths, widths and rows of needles, and the angles of branches, follow the table. Colours, side shoots, growth in a year and trunk thickness are judgement, and are for Ales to turn.

To see one in the game: press "Save this tree for the game" in the lab, put the file into `assets/experiments` under the name below, then press F1, choose "Foliage and debris", "Look at one species", and pick it in the list next to "From the twig lab".

| Recipe | File for the game | Height | Cost in a stand: 6 m away, 2 m away, right beside a tree |
| --- | --- | --- | --- |
| `douglas_fir_tree` (from Ales) | `fir.branches` | 11.5 m | 1.8, 3.6, 5.4 ms |
| `western_hemlock_tree` | `western_hemlock.branches` | 11 m | 0.79, 1.40, 1.93 ms |
| `pacific_silver_fir_tree` | `pacific_silver_fir.branches` | 11 m | 0.34, 0.64, 1.26 ms |
| `noble_fir_tree` | `noble_fir.branches` | 11.5 m | 0.32, 0.60, 0.98 ms |
| `mountain_hemlock_tree` | `mountain_hemlock.branches` | 8 m | 0.33, 0.65, 1.27 ms |
| `subalpine_fir_tree` | `subalpine_fir.branches` | 10 m | 0.26, 0.51, 1.39 ms |
| `pacific_yew_tree` | `pacific_yew.branches` | 6 m | 0.83, 1.78, 2.35 ms |

On the reference PC at 1920 x 1080, with a budget of 4.0 ms. The true firs are cheap because their stiff, flat sprays need few cards. All trunks still have the bark of Douglas-fir.

**Bark:** the bark lab has a list too, with a draft for all eight species of the game. "In the game now" shows the two flat pictures that a species has today. The draft for Douglas-fir is Ales's own recipe. The other seven take their colours from the game, and their shapes are guesses from the tables above.

## Sources

All read on 2026-12-24 and 25. Their text is not in the game.

- **The Gymnosperm Database**, conifers.org: every conifer above.
- **Silvics of North America**, USDA Forest Service, Agriculture Handbook 654: hemlocks, silver and noble fir, redcedar, yellow-cedar, white pine, yew, red alder, bigleaf maple, cottonwood, madrone.
- **Fire Effects Information System**, USDA Forest Service: vine maple, Pacific dogwood, Douglas maple, cascara, Sitka alder.
- **Wikipedia**: dogwood, Douglas maple, Sitka alder, yellow-cedar and madrone, for sizes that the others don't give.
- **Van Pelt 2025**: see `CREDITS.md`.
