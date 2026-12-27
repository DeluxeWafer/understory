# Light

First the light of the sky and how things reflect it, then haze, mist and shafts of light.

## The sky as a source of light

The code is `sky.rs` and `sky.wgsl` in `crates/render`, and `sky_light` in `shadows.wgsl`.

One formula says which colour the sky has in every direction: deep blue above, pale at the horizon, and brighter around the sun. The visible sky is drawn with it, and the same colours light everything. The sky and the sun stand still, so most of the work is done once:

| Part | How | How often |
| --- | --- | --- |
| What a surface gets from the whole sky and from the ground below it | Added up over 1536 directions for five ways to face, and kept as four colours. For all other ways, those are blended: at most 0.02 off, where 0.3 is usual | Only when the colour of the horizon changes |
| How much of it gets through the crowns, and from which side more of it comes | A map with a value for every 4 m, 2 km wide: `canopy.wgsl` | When the camera has moved 192 m, over half a second |
| Blending both for a pixel | A few multiplications | Every pixel |

So a trunk in the shade is bluish and brighter above and on the side of a gap, and what faces down gets a little brown light from the ground.

**The sun's shadows take away 95% of its light.** The other 5% stand for light that gets there from everything around that the sun shines on. Ales chose the number. It is the slider "strength of sun shadows" in the panel "Shadows", and "light of the sky" is beside it.

**How bright:** as before within a tenth in green light, which counts most for the eye, but bluer. On level ground in the open, the sky gives 23% of all light. The colours are chosen by eye and not measured.

**What is simplified**
- Hills don't take away sky. How a slope itself faces is included, but the other side of a narrow valley isn't.
- Below the densest crowns, 40% of the sky's light are left. Real old forests see 8 to 19% of the sky ([Van Pelt and Franklin 2000](https://andrewsforest.oregonstate.edu/pubs/pdf/pub3048.pdf), table 4). Ours is brighter because the picture can't get used to the dark, as eyes do.
- The sun's disc isn't drawn. There are no clouds yet, which would make the light more even and less blue.

## Reflections of the sky

The code is `sky_shine` and `needles_shine` in `shadows.wgsl`, and `mesh_light` in `trees.wgsl`.

A matt surface takes in light and gives it back in its own colour. Nearly everything also has a thin smooth skin that sends a little light straight on, without colouring it. So a green leaf that reflects blue-white sky gets paler as well as brighter. Head-on that is about 4% of the light, and far more at a slant: the **Fresnel effect**.

| What | Which way it lies | Roughness |
| --- | --- | --- |
| Leaves on the ground: ferns, salal and so on | The real triangle. For their other light, leaves face away from the middle of their plant, which would give one sheen for the whole plant | 0.4 |
| Logs, roots, stones | Their smooth shape | 0.65 |
| Moss (green, and without holes) | As above | 0.65, and 40% of the strength |
| Trees, both needles and wood, near and far | All ways at once: 5% of the light that they get from the sky | 0.5 |

What is reflected is the blurred light of the sky, dimmed by the crowns. That suits rough surfaces, and it can't add grain, because nothing in it is random. The slider "reflections of the sky" in the panel "Shadows" goes from 0 for matt to 3, where 1 is what the formula says.

**Ales chose 2.4**, because that looks most like photos of shaded places on sunny days. It is more than such surfaces really reflect. Real shade also has light that the game lacks, such as what sunlit leaves around it give off, and that may be a part of the reason.

**Compared to a traced picture, at 1.** Blender rendered a small scene of our models, matt and reflective. "Colour" is how colourful it is, from 0 for grey to 1. The scenes and the places measured aren't the same, so only the size of the change can be compared.

| | Brighter, traced | Brighter, game | Colour, traced | Colour, game |
| --- | --- | --- | --- | --- |
| Leaves | 1.21 x | 1.24 x | 0.75 to 0.57 | 0.71 to 0.52 |
| Wood | 1.36 x | 1.18 x | 0.56 to 0.38 | 0.23 to 0.10 |
| Moss | 1.12 x | 1.06 x | 0.77 to 0.68 | 0.65 to 0.59 |

**What is simplified**
- The ground itself is still matt. In the traced picture, needles and litter got 1.23 times as bright.
- Only the sky is reflected, not the sun, and not the trees around.
- The roughness of everything is a guess, for slightly damp forest. Rain doesn't change it yet.

## Haze and mist

The code is `mist.rs` and `mist.wgsl` in `crates/render`, and the panel "Mist" turns it on.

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
- Very bright mist gets closer and closer to white, because the picture can't adapt to brightness yet.
- The mist is even. Real mist has banks and wisps, and rises when the sun warms the ground.

## Sources

1. World Meteorological Organization, [Guide to Instruments and Methods of Observation, chapter 9: visibility](https://old.wmo.int/extranet/pages/prog/www/IMOP/publications/CIMO-Guide/Prelim_2018_ed/8_I_9_en_MR_tc.pdf). Only a summary was read.
2. [Monte Carlo simulation of multiple scattered light in the atmosphere](https://arxiv.org/pdf/1402.3927), section 2.2, which has the numbers from a source of its own.
3. US National Weather Service, [fog tutorial](https://www.weather.gov/lmk/fog_tutorial): radiation fog is 3 to about 1000 feet deep.
4. Jendersie, J., d'Eon, E., NVIDIA: [An approximate Mie scattering function for fog and cloud water droplets](https://research.nvidia.com/labs/rtr/approximate-mie). Only a summary was read.
