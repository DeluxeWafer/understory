# Light

First how light becomes a picture, then the light of the sun, the sky and leaves, the shade below plants, reflections, and last haze, mist and shafts of light.

## From light to a picture

The code is `exposure.rs` and `upscale.wgsl` in `crates/render`. The tab "Lighting" in the menu has a switch and three sliders for it.

In the sun there is about ten times as much light as in the shade of a dense forest, and eyes hardly notice, because they get used to it. A screen can't show such a range. So the world is drawn with real amounts of light, in 16 bits per colour, and the last step makes a picture of it:

1. **Exposure:** everything is multiplied with one number. It follows from how much sun and sky the crowns within 16 m of the camera let through, worked out on the CPU from the same map as in `canopy.rs`. Eyes get used to 70% of the difference (in steps, as on a camera), so shade still looks darker than the open.
2. **Tone curve:** medium light becomes medium grey, light around it changes 1.35 times as steeply, and very bright light comes closer and closer to white. The formula is Timothy Lottes's (2016).

**The exposure only depends on the place**, not on the picture or on time. So there is nothing to read back from the GPU, every setting gets the same brightness, and a jump to another place looks right at once. The price: it doesn't notice whether one looks at the dark ground or the bright sky.

Hills aren't counted: below a mountain that hides the sun, the exposure thinks that there is sun.

## The sky as a source of light

The code is `sky.rs` and `sky.wgsl` in `crates/render`, and `sky_light` in `shadows.wgsl`.

One formula says which colour the sky has in every direction: deep blue above, pale at the horizon, and brighter around the sun. The visible sky is drawn with it, and the same colours light everything. The sky and the sun stand still, so most of the work is done once:

| Part | How | How often |
| --- | --- | --- |
| What a surface gets from the whole sky and from the ground below it | Added up over 1536 directions for seven ways to face, and kept as five colours. For all other ways, those are blended: at most 0.02 off, where 0.3 is usual | Only when the colour of the horizon changes |
| How much of it gets through the crowns, and from which side more of it comes | A map with a value for every 4 m, 2 km wide: `canopy.wgsl` | When the camera has moved 192 m, over half a second |
| Blending both for a pixel | A few multiplications | Every pixel |

So a trunk in the shade is bluish and brighter above and on the side of a gap, and what faces down gets a little brown light from the ground.

**The sun's shadows take away all of its light.** Until 2026-12-28 they left 5%, for light from everything around that the sun shines on. Now light from leaves does that. It is the slider "strength of sun shadows" in the menu under "Lighting", "Light of sky, shade and leaves", and "light of the sky" is beside it.

**How bright, and which colours** (since `feat/daylight`; before, they were chosen by eye):

| What | Now | Where it is from |
| --- | --- | --- |
| How much of the light on level ground is the sky's, with the sun 32° high | 21% (23% before) | The Illuminating Engineering Society's formulas for clear days: 127.5 × e^(-0.21 / sin h) klx from the sun, 0.8 + 15.5 × √sin h from the sky. **Written down from memory:** no page with them could be opened. A search result does confirm the 0.21, as an average of measurements |
| Straight up, compared to a sky that is equally bright everywhere | 60% (78% before) | Measured: 0.190 kcd/m² per klx for clear skies and a sun 30 to 50° high [5] |
| At the horizon | 3 times as bright as straight up (3.1 before) | A guess |
| Around the sun | What is left to get to 21%: nearly 6 times as bright as straight up | Follows from the others |
| Colour of the sun | 2.0, 1.85, 1.52 (blue was 1.55) | Worked out: a glowing body of 5900 K [6], minus what air scatters away on 1.9 times the shortest way through it |
| Colour of the sky | Straight up as 20,000 K, the horizon 7500 K, around the sun 6000 K | Blue sky away from the sun has 15,000 to 27,000 K [6]. The other two are guesses |
| What counts as white | Sun and sky together | As a camera set to daylight |

So the sun had the right colour already. What was off is the sky: too bright and too pale above, and violet at the horizon. The chosen colour at the horizon is also that of the haze.

**What is simplified**
- Hills don't take away sky. How a slope itself faces is included, but the other side of a narrow valley isn't.
- The sun's disc isn't drawn. There are no clouds yet, which would make the light more even and less blue.

## Light from leaves

- **Green light in the shade** (`LEAVES` in `shadows.wgsl`): until now, 40% of the blue sky were left below the densest crowns, because the picture couldn't get used to the dark. Now crowns take away as much sky as they hide. Real old forests see 8 to 19% of it ([Van Pelt and Franklin 2000](https://andrewsforest.oregonstate.edu/pubs/pdf/pub3048.pdf), table 4). Instead, crowns send down some of the sun's light, green and warm: 5% to 6% of what a meadow gets, where they hide everything. **The amount and colour are guesses.** Measured conifer forests in Oregon ([Atzet and Waring 1970](https://doi.org/10.1139/b70-312), only a summary was read) let through clearly more green than red and blue only where they are dense. So real shade is probably less green than ours.
- **Sun through leaves** (`through_leaf`, `through_needles`): who sees the side of a leaf that the sun doesn't shine on, sees the light that came through it: about as much as a leaf reflects, and more yellow. Needles glow around the sun instead, because each lies another way. Both are guesses.
- **Sun on inner leaves:** how deep a leaf is inside its plant used to dim the sun as well as the sky. Now it dims only the sky, up to 10 m away. From 60 m on it dims both, because no shadow map shows single twigs there.

The same part of the menu has a slider for each of the first two.

## The shade below plants

The code is `overhead.rs`, and `open_above` in `shadows.wgsl`. The slider is "shade below plants".

A second kind of shadow map looks straight down on everything that lies and grows on the ground, and on young trees: 40 x 40 m around the camera, with a height for every 4 cm. Every pixel looks at up to 8 places within half a metre around it (leaves: 3). For each one where something is higher than itself, by at least 0.8 times the distance, it loses a part of the light from the sky, from leaves. Below dense plants nothing remains. The sun itself isn't touched: its own maps say where it shines.

- It costs nothing to keep. It is drawn again when the camera has moved 2.5 m, or when plants were replaced.
- Only the top of things is known, so below something 6 m high or more it takes away half as much: there, light usually comes in from the sides.
- Trunks of large trees aren't on it. Further away than 20 m there is no such shade.

**Why not from the picture itself** ("screen-space ambient occlusion")? That only knows what the camera sees. Ground below a shrub is dark because of leaves above it that the camera often doesn't see, and shade would change as one turns around.

## Reflections of the sky

The code is `sky_shine` and `needles_shine` in `shadows.wgsl`, and `mesh_light` in `trees.wgsl`.

A matt surface takes in light and gives it back in its own colour. Nearly everything also has a thin smooth skin that sends a little light straight on, without colouring it. So a green leaf that reflects blue-white sky gets paler as well as brighter. Head-on that is about 4% of the light, and far more at a slant: the **Fresnel effect**.

| What | Which way it lies | Roughness |
| --- | --- | --- |
| Leaves on the ground: ferns, salal and so on | The real triangle. For their other light, leaves face away from the middle of their plant, which would give one sheen for the whole plant | 0.4 |
| Logs, roots, stones | Their smooth shape | 0.65 |
| Moss (green, and without holes) | As above | 0.65, and 40% of the strength |
| Trees, both needles and wood, near and far | All ways at once: 5% of the light that they get from the sky | 0.5 |

What is reflected is the blurred light of the sky, dimmed by the crowns. That suits rough surfaces, and it can't add grain, because nothing in it is random. The slider "reflections of the sky" there goes from 0 for matt to 3, where 1 is what the formula says.

**What hides the sky from a reflection** (since 2026-12-28, for everything on the ground). It isn't enough to know how much sky a place sees: what counts is the direction that it mirrors. Before, a leaf seen at a slant mirrored a bright horizon even where trees or its neighbours stood there, which put a grey veil over all undergrowth.
- **Crowns** (`crowns_towards`): light from low down has a longer way through them, so between trees hardly any of the horizon is left, and more from straight above. Together that is as much as before. The green light of leaves is there instead.
- **Plants, wood, stones and young trees close by** (`open_towards`): three looks along the mirrored direction, about 0.1, 0.3 and 0.9 m away, at the map of heights from above that the shade below plants uses. Where something is in the way, 12% of the light is left, for the plants one sees mirrored there. That is a guess. It follows the slider "shade below plants", and fades out between 14 and 19 m from the middle of that map.

**It is at 1 since 2026-12-28.** Before, Ales had chosen 2.4, because that looked most like photos of shaded places on sunny days. Then the picture began to get used to the light, and leaves to light the shade, and Ales set all strengths back to 1. Leaves in the shade look less silvery since.

**Compared to a traced picture, at 1.** Blender rendered a small scene of our models, matt and reflective. "Colour" is how colourful it is, from 0 for grey to 1. The scenes and the places measured aren't the same, so only the size of the change can be compared.

| | Brighter, traced | Brighter, game | Colour, traced | Colour, game |
| --- | --- | --- | --- | --- |
| Leaves | 1.21 x | 1.24 x | 0.75 to 0.57 | 0.71 to 0.52 |
| Wood | 1.36 x | 1.18 x | 0.56 to 0.38 | 0.23 to 0.10 |
| Moss | 1.12 x | 1.06 x | 0.77 to 0.68 | 0.65 to 0.59 |

**What is simplified**
- The ground itself is still matt. In the traced picture, needles and litter got 1.23 times as bright.
- Only leaves of salal and sword ferns mirror the sun (`sun_glint`, since 2026-12-28), as much as "Shine" in their recipe says, up to about 13 m away. The same number makes them mirror more sky at a slant. Everything else only mirrors the sky. Trees and plants around hide it, but one can't make out their shapes.
- Large trunks aren't on the map from above, so they don't hide the sky from reflections beside them. Reflections on trees themselves only know how much sky their place sees.
- The table above is from before anything hid reflections, and wasn't measured again.
- The roughness of everything is a guess, for slightly damp forest. Rain doesn't change it yet.

## Haze and mist

The code is `mist.rs` and `mist.wgsl` in `crates/render`, and "Mist and light shafts" in the menu under "Lighting" turns it on.

### What a shaft of light is

Mist sends a small part of the sun's light towards the eye from every place that the sun reaches. Where a crown is in the way, it doesn't. So a shaft is lit mist beside shaded mist, and there is none without both mist and gaps between trees. For every pixel, the light of all the mist up to the thing behind it is added up:

mist there × light that goes in this direction × whether the sun gets there × how much of it gets through to the eye

### The parts

| Part | How | Source |
| --- | --- | --- |
| How much mist | From how far one can see: light lost per metre = 3.912 / visibility. At that distance, 2% of the contrast is left | Koschmieder's law [1] |
| Where it goes | Mostly straight on, as with real droplets: "Henyey-Greenstein" with g = 0.75. Haze has 0.7 to 0.8, mist 0.8 to 0.85, fog 0.85 to 0.9 | [2] |
| Height | Each 100 m up, 37% of the mist are left. So valleys have more | A guess. Fog on clear nights is 1 to 300 m deep [3] |
| Densest fog | 30 m visibility | A guess |
| Where the sun gets | Near the camera from the shadow maps, further away from the light below crowns, up to 1 km | `shadows.rs`, `canopy.rs` |

**The same haze as before is part of it, and isn't counted twice.** While mist is on, the ground and trees leave their haze out, and the mist adds both. The haze keeps its colour: sunlight that is scattered evenly in all directions gives a quarter of what white ground in the sun has, and the sky gives the rest. With the slider at its end (35 km), only this haze is left, now with shadows in it. Where nothing is in shadow, that is exactly today's picture.

**Mist has the colour of its light**, a quarter of the sun's and all of the sky's. It moves the sun's part towards the sun, but adds up to the same over all directions.

### What is simplified

- Light is scattered once. In thick fog it is scattered many times, which softens shafts. That is also why g is at the low end: light that was scattered several times spreads out more.
- One formula with one g is not exact for droplets. A better one exists for fog [4], but almost all of its light goes to within a few degrees of the sun, and very little to the side.
- Very bright mist gets closer and closer to white. That was made when there was no exposure, and hasn't been looked at again.
- Mist keeps 40% of the sky's light below the densest crowns, as everything did before there was light from leaves.
- The mist is even. Real mist has banks and wisps, and rises when the sun warms the ground.

## Sources

1. World Meteorological Organization, [Guide to Instruments and Methods of Observation, chapter 9: visibility](https://old.wmo.int/extranet/pages/prog/www/IMOP/publications/CIMO-Guide/Prelim_2018_ed/8_I_9_en_MR_tc.pdf). Only a summary was read.
2. [Monte Carlo simulation of multiple scattered light in the atmosphere](https://arxiv.org/pdf/1402.3927), section 2.2, which has the numbers from a source of its own.
3. US National Weather Service, [fog tutorial](https://www.weather.gov/lmk/fog_tutorial): radiation fog is 3 to about 1000 feet deep.
4. Jendersie, J., d'Eon, E., NVIDIA: [An approximate Mie scattering function for fog and cloud water droplets](https://research.nvidia.com/labs/rtr/approximate-mie). Only a summary was read.
5. Treado, S., Remmert, W., Bean, J.: [Sky luminance and illuminance beam measurements](https://nvlpubs.nist.gov/nistpubs/Legacy/IR/nbsir85-3251.pdf), NBSIR 85-3251, 1985, table 2. From Maryland.
6. Wikipedia, [Color temperature](https://en.wikipedia.org/wiki/Color_temperature).
