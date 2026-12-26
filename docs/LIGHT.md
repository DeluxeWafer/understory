# Light in the air

Haze, mist and shafts of light. The code is `mist.rs` and `mist.wgsl` in `crates/render`, and the panel "Mist" turns it on.

## What a shaft of light is

Mist sends a small part of the sun's light towards the eye from every place that the sun reaches. Where a crown is in the way, it doesn't. So a shaft is lit mist beside shaded mist, and there is none without both mist and gaps between trees. For every pixel, the light of all the mist up to the thing behind it is added up:

mist there × light that goes in this direction × whether the sun gets there × how much of it gets through to the eye

## The parts

| Part | How | Source |
| --- | --- | --- |
| How much mist | From how far one can see: light lost per metre = 3.912 / visibility. At that distance, 2% of the contrast is left | Koschmieder's law [1] |
| Where it goes | Mostly straight on, as with real droplets: "Henyey-Greenstein" with g = 0.75. Haze has 0.7 to 0.8, mist 0.8 to 0.85, fog 0.85 to 0.9 | [2] |
| Height | Each 100 m up, 37% of the mist are left. So valleys have more | A guess. Fog on clear nights is 1 to 300 m deep [3] |
| Densest fog | 30 m visibility | A guess |
| Where the sun gets | Near the camera from the shadow maps, further away from the light below crowns, up to 1 km | `shadows.rs`, `canopy.rs` |

**The same haze as before is part of it, and isn't counted twice.** While mist is on, the ground and trees leave their haze out, and the mist adds both. The haze keeps its colour: sunlight that is scattered evenly in all directions gives a quarter of what white ground in the sun has, and the sky gives the rest. With the slider at its end (35 km), only this haze is left, now with shadows in it. Where nothing is in shadow, that is exactly today's picture.

**Mist has the colour of its light**, a quarter of the sun's and all of the sky's. It moves the sun's part towards the sun, but adds up to the same over all directions.

## What is simplified

- Light is scattered once. In thick fog it is scattered many times, which softens shafts. That is also why g is at the low end: light that was scattered several times spreads out more.
- One formula with one g is not exact for droplets. A better one exists for fog [4], but almost all of its light goes to within a few degrees of the sun, and very little to the side.
- Very bright mist gets closer and closer to white, because the picture can't adapt to brightness yet.
- The mist is even. Real mist has banks and wisps, and rises when the sun warms the ground.

## Sources

1. World Meteorological Organization, [Guide to Instruments and Methods of Observation, chapter 9: visibility](https://old.wmo.int/extranet/pages/prog/www/IMOP/publications/CIMO-Guide/Prelim_2018_ed/8_I_9_en_MR_tc.pdf). Only a summary was read.
2. [Monte Carlo simulation of multiple scattered light in the atmosphere](https://arxiv.org/pdf/1402.3927), section 2.2, which has the numbers from a source of its own.
3. US National Weather Service, [fog tutorial](https://www.weather.gov/lmk/fog_tutorial): radiation fog is 3 to about 1000 feet deep.
4. Jendersie, J., d'Eon, E., NVIDIA: [An approximate Mie scattering function for fog and cloud water droplets](https://research.nvidia.com/labs/rtr/approximate-mie). Only a summary was read.
