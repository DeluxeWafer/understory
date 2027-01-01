//! Pictures of what covers the forest floor, drawn from measured sizes: see
//! docs/GROUND.md. The square root of the colour, like all materials.

use crate::{
    devils_club, ferns, grape, ground_plants, huckleberry, rhododendron, shrubs, species, sprays,
    tree_images::{self, Image, SIDE, blend, bumps, mix},
};
use game::{BUMPY, Random};
use render::slope_pixel;

pub(crate) type Color = [f32; 3];
pub(crate) type Point = [f32; 2];

/// In the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Rock,
    Moss,
    RottenWood,
    SwordFern,
    Salal,
    OregonGrape,
    Oxalis,
    Rhododendron,
    Huckleberry,
    Trailing,
    Whorls,
    // From here on, see ground_plants.rs.
    Twinflower,
    Bunchberry,
    VanillaLeaf,
    Goldthread,
    InsideOut,
    DeerFern,
    Foamflower,
    Trillium,
    PrincesPine,
    Beadlily,
    Violet,
    SolomonsSeal,
    Blackberry,
    Beargrass,
    // From ferns.rs again.
    UnevenFern,
    RedHuckleberry,
    LadyFern,
    DevilsClub,
    /// Strands of beard lichen that hang down.
    Beard,
    /// Stems of moss that stand up side by side. It repeats to the sides.
    MossFringe,
    // Wood, and after each one its normal map: see `BUMPY`.
    Bark,
    #[expect(dead_code, reason = "a normal map is found by its place")]
    BarkBumps,
    BareWood,
    #[expect(dead_code, reason = "a normal map is found by its place")]
    BareWoodBumps,
    PatchyBark,
    #[expect(dead_code, reason = "a normal map is found by its place")]
    PatchyBarkBumps,
    /// Bark with crusts and small leaves of pale lichen.
    LichenBark,
    LichenBarkBumps,
}

const _: () = assert!(Picture::LichenBarkBumps as usize + 1 - Picture::Bark as usize == BUMPY);

pub fn all() -> Vec<Image> {
    let bark = tree_images::all(&species::KINDS[0].look).swap_remove(0);
    let mut images = vec![
        rock(),
        moss(),
        rotten_wood(),
        ferns::picture(&ferns::AVERAGE, 700),
        shrubs::picture(),
        grape::picture(),
        ground_plants::oxalis_picture(),
        rhododendron::picture(),
        huckleberry::picture(),
        trailing(),
        whorls(),
    ];
    images.extend(ground_plants::pictures());
    images.push(ferns::picture(&ferns::FORMS[6], 701));
    images.push(sprays::picture());
    images.push(ferns::picture(&ferns::LADY, 702));
    images.push(devils_club::picture());
    images.push(crate::epiphytes::hair(
        705,
        [138.0, 145.0, 110.0],
        100,
        0.35,
    ));
    images.push(moss_fringe());
    // What is dark is deep: cracks, and the gaps between fibres.
    images.extend(with_bumps(bark, 0.42, |_, light| light));
    images.extend(with_bumps(bare_wood(), 0.3, |_, light| light));
    images.extend(with_bumps(patchy_bark(), 0.42, |at, light| {
        let bark = islands(at)[0];
        // Bark is darker than wood, but lies on it.
        light * mix(0.35, 1.0, bark) + 0.3 * bark
    }));
    images.extend(with_bumps(lichen_bark(), 0.42, |_, light| light));
    images
}

/// A picture of wood and its normal map. `high` says how high each place is, from where it is
/// and how light it is there, and `steep` how much it leans on average.
fn with_bumps(image: Image, steep: f32, high: impl Fn(Point, f32) -> f32) -> [Image; 2] {
    let heights: Vec<f32> = (image.iter().enumerate())
        .map(|(index, pixel)| {
            let at = [index % SIDE, index / SIDE].map(|at| (at as f32 + 0.5) / SIDE as f32);
            let light = pixel[..3].iter().map(|part| f32::from(*part)).sum::<f32>();
            high(at, light / 765.0)
        })
        .collect();
    let slopes: Vec<Point> = (0..SIDE * SIDE)
        .map(|index| {
            let [x, y] = [index % SIDE, index / SIDE];
            // It repeats, so the pixel after the last one is the first.
            let there = |x: usize, y: usize| heights[y % SIDE * SIDE + x % SIDE];
            [
                there(x + 1, y) - there(x + SIDE - 1, y),
                there(x, y + 1) - there(x, y + SIDE - 1),
            ]
        })
        .collect();
    let usual = slopes.iter().map(|[x, y]| x.hypot(*y)).sum::<f32>() / slopes.len() as f32;
    let bumps = slopes.iter().map(|slope| {
        // A surface that rises to the right leans to the left.
        let [_, down, _, right] = slope_pixel(slope.map(|part| -part * steep / usual), 0.0);
        [right, down, 128, 255]
    });
    let bumps = bumps.collect();
    [image, bumps]
}

fn solid(color: impl Fn(Point) -> Color) -> Image {
    let pixels = (0..SIDE * SIDE).map(|index| {
        let at = [index % SIDE, index / SIDE].map(|at| (at as f32 + 0.5) / SIDE as f32);
        let [red, green, blue] = color(at).map(|part| part.clamp(0.0, 255.0) as u8);
        [red, green, blue, 255]
    });
    pixels.collect()
}

/// Bumps of several sizes on top of each other, from 0 to 1.
pub(crate) fn rough(at: Point, first: usize, octaves: u32, seed: u64) -> f32 {
    let (mut sum, mut all, mut strength) = (0.0, 0.0, 1.0);
    for octave in 0..octaves {
        let count = first << octave;
        sum += strength * bumps(at, [count; 2], seed + u64::from(octave));
        all += strength;
        strength *= 0.62;
    }
    sum / all
}

/// The distance to the nearest of some random points, and how much further the
/// second one is. Both are 1 for about the distance between points. Repeats.
fn cells(at: Point, count: i32, seed: u64) -> [f32; 2] {
    let at = at.map(|at| at * count as f32);
    let square = at.map(|at| at.floor() as i32);
    let mut nearest = [f32::MAX; 2];
    for down in -1..=1 {
        for right in -1..=1 {
            let there = [square[0] + right, square[1] + down];
            let [x, y] = there.map(|at| at.rem_euclid(count) as u64);
            let mut random = Random(seed ^ ((y * 4096 + x) << 20));
            let place = [0, 1].map(|axis| there[axis] as f32 + random.between(0.1, 0.9));
            let far = (place[0] - at[0]).hypot(place[1] - at[1]);
            if far < nearest[0] {
                nearest = [far, nearest[0]];
            } else if far < nearest[1] {
                nearest[1] = far;
            }
        }
    }
    [nearest[0], nearest[1] - nearest[0]]
}

pub(crate) fn step(low: f32, high: f32, x: f32) -> f32 {
    let part = ((x - low) / (high - low)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Fine-grained lava: grey, with small pits where crystals have weathered out, a few
/// cracks, and crusts of pale lichen. Models tint it for each kind of rock.
fn rock() -> Image {
    solid(|at| {
        let grain = rough(at, 48, 3, 500);
        let wide = rough(at, 4, 5, 510);
        let mut color = blend(
            [118.0, 118.0, 116.0],
            [176.0, 173.0, 167.0],
            wide * 1.5 - 0.25,
        );
        color = color.map(|part| part * mix(0.86, 1.12, grain));
        // Iron stains.
        color = blend(
            color,
            [170.0, 142.0, 112.0],
            step(0.58, 0.8, rough(at, 3, 4, 520)) * 0.4,
        );
        // Only pieces of cracks: whole ones look like tiles.
        let bent = [0, 1].map(|axis| at[axis] + 0.12 * (rough(at, 5, 4, 530 + axis as u64) - 0.5));
        let crack = cells(bent, 3, 540)[1];
        let is_here = step(0.42, 0.6, rough(at, 4, 3, 545));
        let crack = mix(1.0, step(0.0, 0.03, crack), is_here);
        color = color.map(|part| part * mix(0.6, 1.0, crack));
        let pits = step(0.6, 0.78, rough(at, 40, 3, 550));
        color = color.map(|part| part * mix(1.0, 0.74, pits));
        let ragged = cells(at, 11, 560)[0] + 0.5 * (rough(at, 20, 3, 570) - 0.5);
        let where_it_is = step(0.45, 0.62, rough(at, 5, 3, 580));
        let lichen = (1.0 - step(0.26, 0.32, ragged)) * where_it_is;
        blend(color, [196.0, 200.0, 184.0], lichen * 0.75)
    })
}

/// A carpet of feathery stems that lie over each other.
fn moss() -> Image {
    let ground = [52.0, 62.0, 30.0];
    let mut painter = Painter::new(ground, true);
    let mut random = Random(600);
    for index in 0..5200 {
        let depth = index as f32 / 5200.0;
        let from = [0, 1].map(|_| random.between(0.0, 1.0));
        let angle = random.between(0.0, std::f32::consts::TAU);
        let color = blend(
            [62.0, 78.0, 34.0],
            [132.0, 150.0, 66.0],
            depth * 0.75 + random.between(0.0, 0.25),
        );
        painter.leaf(&LeafShape {
            from,
            angle,
            long: random.between(0.018, 0.04),
            wide: random.between(0.0035, 0.007),
            pointed: 0.7,
            color,
            rib: 0.0,
        });
    }
    painter.image
}

/// Brown rot breaks wood into cubes.
fn rotten_wood() -> Image {
    solid(|[across, along]| {
        let bend = 0.05 * (rough([across, along], 4, 4, 610) - 0.5);
        // Along the trunk, and shorter ones across it.
        let long = step(0.0, 0.16, cells([across + bend, along * 0.25], 16, 620)[1]);
        let short = step(0.0, 0.1, cells([along + bend, across * 0.3], 20, 625)[1]);
        let where_short = step(0.45, 0.65, rough([across, along], 4, 3, 628));
        let fibre = bumps([across + bend, along], [120, 4], 630) * 0.6
            + bumps([across + bend, along], [250, 9], 631) * 0.4;
        let wide = rough([across, along], 3, 5, 640);
        let mut color = blend([84.0, 66.0, 52.0], [148.0, 118.0, 92.0], wide * 1.7 - 0.35);
        color = color.map(|part| part * mix(0.7, 1.15, fibre) * mix(0.6, 1.0, long));
        color.map(|part| part * mix(1.0, mix(0.65, 1.0, short), where_short))
    })
}

/// A leaf, needle or stalk, as parts of the whole picture.
struct LeafShape {
    from: Point,
    /// 0 points down the picture, which is towards the tip of a card.
    angle: f32,
    long: f32,
    wide: f32,
    /// 0 for an even strip, 1 for a leaf that is widest near its start.
    pointed: f32,
    color: Color,
    /// How light the line along its middle is.
    rib: f32,
}

pub(crate) struct Painter {
    pub(crate) image: Image,
    /// Things that go over an edge continue at the other one.
    repeats: bool,
}

impl Painter {
    pub(crate) fn new(color: Color, repeats: bool) -> Self {
        let [red, green, blue] = color.map(|part| part as u8);
        let solid = if repeats { 255 } else { 0 };
        Self {
            image: vec![[red, green, blue, solid]; SIDE * SIDE],
            repeats,
        }
    }

    fn leaf(&mut self, leaf: &LeafShape) {
        let side = SIDE as f32;
        let (sin, cos) = leaf.angle.sin_cos();
        let reach = (leaf.long + leaf.wide) * side + 1.0;
        let middle = leaf.from.map(|at| at * side);
        let [left, top] = middle.map(|at| (at - reach).floor() as i32);
        let across = (2.0 * reach).ceil() as i32 + 1;
        for y in top..=top + across {
            for x in left..=left + across {
                let inside = [x, y].map(|at| (0..SIDE as i32).contains(&at));
                if !self.repeats && inside != [true; 2] {
                    continue;
                }
                let [right, down] = [x as f32 + 0.5 - middle[0], y as f32 + 0.5 - middle[1]];
                let along = (right * sin + down * cos) / (leaf.long * side);
                if !(0.0..=1.0).contains(&along) {
                    continue;
                }
                let beside = (right * cos - down * sin) / side;
                // Round at the start, and pointed at the end.
                let widest = if leaf.pointed < 0.99 {
                    1.25 * (along * 7.0).min(1.0).sqrt() * (1.0 - along).max(0.0).powf(0.75)
                } else {
                    // Like an egg with a short tip.
                    1.7 * along.powf(0.45) * (1.0 - along).max(0.0).powf(0.62)
                };
                let half = leaf.wide * 0.5 * mix(1.0, widest, leaf.pointed);
                let half = half.max(0.4 / side);
                if beside.abs() > half {
                    continue;
                }
                let part = beside / half;
                // One half catches more light, and the middle line is a little lighter.
                let light = 1.0 + 0.07 * part.signum() - 0.12 * part.abs().powi(3);
                let rib = leaf.rib * (1.0 - step(0.0, 0.16, part.abs()));
                let color = leaf
                    .color
                    .map(|c| (c * light * (1.0 + rib)).clamp(0.0, 255.0) as u8);
                let [x, y] = [x, y].map(|at| at.rem_euclid(SIDE as i32) as usize);
                self.image[y * SIDE + x] = [color[0], color[1], color[2], 255];
            }
        }
    }

    fn strip(&mut self, from: Point, to: Point, wide: f32, color: Color) {
        let [right, down] = [to[0] - from[0], to[1] - from[1]];
        self.leaf(&LeafShape {
            from,
            angle: right.atan2(down),
            long: right.hypot(down),
            wide,
            pointed: 0.0,
            color,
            rib: 0.0,
        });
    }
}

/// A little darker or lighter, and more yellow or blue.
pub(crate) fn varied(color: Color, random: &mut Random) -> Color {
    let light = random.between(0.88, 1.1);
    let warm = random.between(-0.05, 0.06);
    [
        color[0] * light * (1.0 + warm),
        color[1] * light,
        color[2] * light * (1.0 - warm),
    ]
}

/// Dry wood without bark, bleached by sun and rain: light grey fibres with fine dark cracks
/// along them. Wet wood is the same, multiplied with a darker colour.
fn bare_wood() -> Image {
    solid(|[across, along]| {
        let bend = 0.04 * (rough([across, along], 3, 3, 790) - 0.5);
        let fibre = bumps([across + bend, along], [64, 3], 791) * 0.6
            + bumps([across + bend, along], [160, 6], 792) * 0.4;
        let crack = step(0.0, 0.10, cells([across + bend, along * 0.15], 14, 793)[1]);
        let stain = rough([across, along], 4, 4, 794);
        let color = blend(
            [172.0, 166.0, 156.0],
            [214.0, 211.0, 203.0],
            stain * 1.6 - 0.3,
        );
        color.map(|part| part * mix(0.86, 1.08, fibre) * mix(0.55, 1.0, crack))
    })
}

/// A branch that has lost part of its bark: dark islands with torn edges, and pale wood between
/// them. A stick shows a quarter of the width, and 1.6 m from top to bottom.
fn patchy_bark() -> Image {
    solid(|[across, along]| {
        let [bark, gap] = islands([across, along]);
        let ridge = bumps([across, along], [72, 40], 803) * 0.6
            + bumps([across, along], [150, 90], 804) * 0.4;
        let dark = blend([44.0, 33.0, 25.0], [84.0, 64.0, 49.0], ridge);
        let fibre = bumps([across, along], [90, 4], 805) * 0.6
            + bumps([across, along], [200, 9], 806) * 0.4;
        let pale = blend([98.0, 82.0, 64.0], [148.0, 130.0, 108.0], fibre);
        let pale = pale.map(|part| part * mix(1.0, 0.5, gap));
        blend(pale, dark, bark)
    })
}

/// Whether there is still bark at a place of `patchy_bark`, and whether it is right beside some,
/// each from 0 to 1.
fn islands([across, along]: Point) -> [f32; 2] {
    let torn = 0.10 * (rough([across, along], 24, 3, 802) - 0.5);
    let island = rough([across, along], 9, 3, 800) + torn;
    let bark = step(0.425, 0.44, island);
    // The edge of the bark stands up, so there is a dark line beside it.
    [bark, step(0.40, 0.427, island) * (1.0 - bark)]
}

/// Feathery stems with small leaves on both sides, from the upper edge of the picture down to
/// where each one ends. The later ones are in front, shorter and lighter.
fn moss_fringe() -> Image {
    let mut painter = Painter::new([84.0, 98.0, 44.0], true);
    painter.image.fill([84, 98, 44, 0]);
    let mut random = Random(820);
    const STEMS: u32 = 74;
    for stem in 0..STEMS {
        let front = stem as f32 / STEMS as f32;
        let long = mix(0.9, 0.4, front) * random.between(0.65, 1.05);
        let lean = random.between(-0.3, 0.3);
        let color = blend([58.0, 72.0, 32.0], [128.0, 144.0, 66.0], front);
        let color = varied(color, &mut random);
        let from = [random.between(0.0, 1.0), 0.0];
        let at = |part: f32| [from[0] + lean * long * part * part, long * part];
        const PIECES: u32 = 14;
        for piece in 0..PIECES {
            let [here, next] = [piece, piece + 1].map(|at| at as f32 / PIECES as f32);
            painter.strip(at(here), at(next), 0.009, color.map(|part| part * 0.8));
            for side in [-1.0, 1.0] {
                painter.leaf(&LeafShape {
                    from: at(here),
                    angle: side * random.between(0.6, 1.1) + lean * here,
                    // Shorter towards the tip.
                    long: random.between(0.045, 0.075) * (1.15 - here),
                    wide: 0.015,
                    pointed: 0.7,
                    color,
                    rib: 0.0,
                });
            }
        }
    }
    painter.image
}

/// Bark as above, with round patches of grey-green lichen. They have paler edges, where they
/// grow, and some have run into each other.
fn lichen_bark() -> Image {
    solid(|[across, along]| {
        let ridge = bumps([across, along], [72, 40], 813) * 0.6
            + bumps([across, along], [150, 90], 814) * 0.4;
        let dark = blend([44.0, 33.0, 25.0], [84.0, 64.0, 49.0], ridge);
        let ragged = 0.35 * (rough([across, along], 40, 3, 811) - 0.5);
        let [near, _] = cells([across, along], 9, 812);
        let where_it_grows = rough([across, along], 4, 2, 810);
        let size = mix(0.1, 0.75, step(0.38, 0.62, where_it_grows));
        let covers = 1.0 - step(size - 0.05, size, near + ragged);
        let edge = step(size - 0.25, size - 0.05, near + ragged);
        let grain = bumps([across, along], [120, 120], 815);
        let pale = blend(
            [92.0, 100.0, 80.0],
            [146.0, 152.0, 124.0],
            edge * 0.6 + grain * 0.4,
        );
        blend(dark, pale, covers * 0.9)
    })
}

/// Twinflower and others like it: thin stems that creep over the ground, with pairs of round
/// leaves about 1 cm long. On a card of about 40 cm.
fn trailing() -> Image {
    let mut painter = Painter::new([72.0, 104.0, 46.0], false);
    let mut random = Random(760);
    for _ in 0..34 {
        let mut place = [0, 1].map(|_| random.between(0.12, 0.88));
        let mut angle = random.between(0.0, std::f32::consts::TAU);
        let green = blend(
            [56.0, 84.0, 38.0],
            [104.0, 140.0, 62.0],
            random.between(0.0, 1.0),
        );
        for _ in 0..9 {
            angle += random.between(-0.35, 0.35);
            let next = [
                place[0] + angle.sin() * 0.034,
                place[1] + angle.cos() * 0.034,
            ];
            if next.iter().any(|at| !(0.04..0.96).contains(at)) {
                break;
            }
            painter.strip(place, next, 0.005, [112.0, 84.0, 54.0]);
            for side in [-1.2, 1.2] {
                let long = random.between(0.028, 0.042);
                painter.leaf(&LeafShape {
                    from: next,
                    angle: angle + side,
                    long,
                    wide: long * 0.8,
                    pointed: 0.4,
                    color: varied(green, &mut random),
                    rib: 0.15,
                });
            }
            place = next;
        }
    }
    painter.image
}

/// Bunchberry and others like it: four to six leaves of 4 to 7 cm around each stem. On a
/// card of about 50 cm.
fn whorls() -> Image {
    let mut painter = Painter::new([80.0, 116.0, 52.0], false);
    let mut random = Random(770);
    for index in 0..30 {
        let far = 0.4 * random.between(0.0, 1.0).sqrt();
        let around = random.between(0.0, std::f32::consts::TAU);
        let place = [0.5 + around.cos() * far, 0.5 + around.sin() * far];
        let depth = index as f32 / 30.0;
        let green = blend([54.0, 82.0, 36.0], [100.0, 140.0, 64.0], depth);
        let green = varied(green, &mut random);
        let leaves = 4 + index % 3;
        for leaf in 0..leaves {
            let long = random.between(0.075, 0.11);
            painter.leaf(&LeafShape {
                from: place,
                angle: around + leaf as f32 * std::f32::consts::TAU / leaves as f32,
                long,
                wide: long * 0.6,
                pointed: 1.0,
                color: varied(green, &mut random),
                rib: 0.3,
            });
        }
    }
    painter.image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_solid_or_cut_out() {
        let images = all();
        assert_eq!(images.len(), Picture::LichenBarkBumps as usize + 1);
        for (number, image) in images.iter().enumerate() {
            let filled = image.iter().filter(|pixel| pixel[3] == 255).count();
            let share = filled as f32 / image.len() as f32;
            let is_wood = number >= Picture::Bark as usize;
            if number < Picture::SwordFern as usize || is_wood {
                assert_eq!(share, 1.0, "picture {number}");
            } else {
                assert!((0.2..0.8).contains(&share), "picture {number}: {share}");
            }
        }
    }

    /// How far each pixel of a normal map leans to the right and down, in parts of the most.
    fn slopes(image: &Image) -> impl Iterator<Item = [f32; 2]> + '_ {
        let lean = |part: u8| (f32::from(part) - 128.0) / 127.0;
        image
            .iter()
            .map(move |pixel| [lean(pixel[0]), lean(pixel[1])])
    }

    #[test]
    fn normal_maps_of_wood_are_rough_but_lean_nowhere_on_average() {
        for bumps in all()[Picture::Bark as usize..].iter().skip(1).step_by(2) {
            let count = bumps.len() as f32;
            let middle = [0, 1].map(|axis| slopes(bumps).map(|s| s[axis]).sum::<f32>() / count);
            let steep = slopes(bumps).map(|[x, y]| x.hypot(y)).sum::<f32>() / count;
            assert!(middle.iter().all(|part| part.abs() < 0.02), "{middle:?}");
            assert!((0.12..0.4).contains(&steep), "{steep}");
        }
    }

    #[test]
    fn a_ridge_leans_away_from_its_middle_on_both_sides() {
        let image = solid(|[across, _]| [255.0 * (1.0 - (across * 2.0 - 1.0).abs()); 3]);
        let [_, bumps] = with_bumps(image, 0.4, |_, light| light);
        let [left, right] = [0.25, 0.75].map(|at| bumps[(at * SIDE as f32) as usize][0]);
        assert!(left < 118 && right > 138, "{left} {right}");
    }

    #[test]
    fn rock_continues_over_its_edges() {
        let image = rock();
        let bright = |x: usize, y: usize| i32::from(image[y * SIDE + x][0]);
        let across = |x: usize, next: usize| {
            let steps = (0..SIDE).map(|y| (bright(x, y) - bright(next, y)).abs());
            steps.sum::<i32>() / SIDE as i32
        };
        assert!(across(SIDE - 1, 0) <= across(100, 101) * 2 + 2);
    }
}
