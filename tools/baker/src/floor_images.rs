//! Pictures of what covers the forest floor, drawn from measured sizes: see
//! docs/GROUND.md. The square root of the colour, like all materials.

use crate::{
    species,
    tree_images::{self, Image, SIDE, blend, bumps, mix},
};
use game::Random;

type Color = [f32; 3];
type Point = [f32; 2];

/// In the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Rock,
    Moss,
    Bark,
    RottenWood,
    SwordFern,
    Salal,
    OregonGrape,
    Oxalis,
    Rhododendron,
    Huckleberry,
    Trailing,
    Whorls,
    BareWood,
}

pub fn all() -> Vec<Image> {
    let bark = tree_images::all(&species::KINDS[0].look).swap_remove(0);
    vec![
        rock(),
        moss(),
        bark,
        rotten_wood(),
        sword_fern(),
        salal(),
        oregon_grape(),
        oxalis(),
        rhododendron(),
        huckleberry(),
        trailing(),
        whorls(),
        bare_wood(),
    ]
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
fn rough(at: Point, first: usize, octaves: u32, seed: u64) -> f32 {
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

fn step(low: f32, high: f32, x: f32) -> f32 {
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

struct Painter {
    image: Image,
    /// Things that go over an edge continue at the other one.
    repeats: bool,
}

impl Painter {
    fn new(color: Color, repeats: bool) -> Self {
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
fn varied(color: Color, random: &mut Random) -> Color {
    let light = random.between(0.88, 1.1);
    let warm = random.between(-0.05, 0.06);
    [
        color[0] * light * (1.0 + warm),
        color[1] * light,
        color[2] * light * (1.0 - warm),
    ]
}

/// One frond, from its stalk at the top of the picture to its tip. Many narrow
/// leaflets stand out on both sides, shorter towards the tip.
fn sword_fern() -> Image {
    let green = [70.0, 100.0, 44.0];
    let mut painter = Painter::new(green, false);
    let mut random = Random(700);
    const PAIRS: usize = 46;
    for pair in 0..PAIRS {
        let along = pair as f32 / PAIRS as f32;
        let y = 0.07 + 0.9 * along;
        // Widest a third of the way.
        let long = 0.47 * (along * 6.0 + 0.45).min(1.0) * (1.0 - along).powf(0.62);
        for (side, shift) in [(-1.0, 0.0), (1.0, 0.009)] {
            let color = varied(green, &mut random);
            painter.leaf(&LeafShape {
                from: [0.5, y + shift],
                angle: side * (1.42 - 0.35 * along + random.between(-0.06, 0.06)),
                long: long.max(0.015) * random.between(0.94, 1.0),
                wide: 0.022,
                pointed: 0.75,
                color: color.map(|part| part * mix(0.92, 1.14, along)),
                rib: 0.12,
            });
        }
    }
    painter.strip([0.5, 0.0], [0.5, 0.99], 0.008, [112.0, 104.0, 60.0]);
    painter.image
}

/// A leafy shoot with egg-shaped leaves that take turns on both sides. `wide` is
/// the width of a leaf as a part of its length.
struct Shoot {
    seed: u64,
    leaves: usize,
    long: f32,
    wide: f32,
    lean: f32,
    green: Color,
    stalk: Color,
}

impl Shoot {
    fn paint(&self, painter: &mut Painter, from: Point, to: Point, random: &mut Random) {
        painter.strip(from, to, 0.007, self.stalk);
        let along_shoot = (to[0] - from[0]).atan2(to[1] - from[1]);
        for number in 0..=self.leaves {
            let along = (number as f32 + 0.5) / (self.leaves as f32 + 0.5);
            let place = [0, 1].map(|axis| mix(from[axis], to[axis], along.min(1.0)));
            let side = match number {
                last if last == self.leaves => 0.0,
                _ if number % 2 == 0 => 1.0,
                _ => -1.0,
            };
            let lean = side * self.lean + random.between(-0.2, 0.2);
            let long = self.long * random.between(0.8, 1.1);
            painter.leaf(&LeafShape {
                from: place,
                angle: along_shoot + lean,
                long,
                wide: long * self.wide,
                pointed: 1.0,
                color: varied(self.green, random),
                rib: 0.25,
            });
        }
    }

    /// A stem with side shoots.
    fn branched(&self, sides: usize, reach: f32) -> Image {
        let mut painter = Painter::new(self.green, false);
        let mut random = Random(self.seed);
        painter.strip([0.5, 0.0], [0.5, 0.7], 0.011, self.stalk);
        for number in 0..sides {
            let along = (number as f32 + 0.6) / sides as f32;
            let side = if number % 2 == 0 { 1.0 } else { -1.0 };
            let from = [0.5, 0.08 + 0.55 * along];
            let angle = side * random.between(0.75, 1.05);
            let far = reach * random.between(0.85, 1.1) * mix(1.0, 0.75, along);
            let to = [from[0] + angle.sin() * far, from[1] + angle.cos() * far];
            self.paint(&mut painter, from, to, &mut random);
        }
        self.paint(&mut painter, [0.5, 0.6], [0.5, 0.88], &mut random);
        painter.image
    }
}

/// Leathery leaves, 5 to 10 cm long, on a card of about half a metre.
fn salal() -> Image {
    let shoot = Shoot {
        seed: 710,
        leaves: 5,
        long: 0.155,
        wide: 0.62,
        lean: 0.85,
        green: [72.0, 104.0, 52.0],
        stalk: [122.0, 84.0, 58.0],
    };
    shoot.branched(6, 0.3)
}

/// One leaf with 9 to 19 stiff leaflets in pairs, like those of holly.
fn oregon_grape() -> Image {
    let green = [66.0, 98.0, 58.0];
    let mut painter = Painter::new(green, false);
    let mut random = Random(720);
    painter.strip([0.5, 0.0], [0.5, 0.88], 0.009, [128.0, 96.0, 62.0]);
    const PAIRS: usize = 7;
    for number in 0..=PAIRS * 2 {
        let along = (number / 2) as f32 / PAIRS as f32;
        let side = match number {
            last if last == PAIRS * 2 => 0.0,
            _ if number % 2 == 0 => 1.0,
            _ => -1.0,
        };
        let long = mix(0.36, 0.25, along);
        let color = varied(green, &mut random);
        let from = [0.5, mix(0.14, 0.78, along)];
        let angle = side * 1.2 + random.between(-0.08, 0.08);
        painter.leaf(&LeafShape {
            from,
            angle,
            long,
            wide: long * 0.38,
            pointed: 1.0,
            color,
            rib: 0.3,
        });
        // Spines along the edge.
        for tooth in 1..6 {
            for edge in [-1.0, 1.0] {
                let far = long * tooth as f32 / 6.5;
                let place = [from[0] + angle.sin() * far, from[1] + angle.cos() * far];
                painter.leaf(&LeafShape {
                    from: place,
                    angle: angle + edge * 0.95,
                    long: long * 0.27 * (1.0 - tooth as f32 / 9.0),
                    wide: long * 0.09,
                    pointed: 1.0,
                    color,
                    rib: 0.0,
                });
            }
        }
    }
    painter.image
}

/// A patch from above: leaves of three folded hearts each.
fn oxalis() -> Image {
    let mut painter = Painter::new([84.0, 122.0, 50.0], false);
    let mut random = Random(730);
    for index in 0..230 {
        let far = 0.44 * random.between(0.0, 1.0).sqrt();
        let around = random.between(0.0, std::f32::consts::TAU);
        let place = [0.5 + around.cos() * far, 0.5 + around.sin() * far];
        let depth = index as f32 / 230.0;
        let color = blend([58.0, 88.0, 36.0], [104.0, 146.0, 62.0], depth);
        let color = varied(color, &mut random);
        let turn = random.between(0.0, std::f32::consts::TAU);
        let long = random.between(0.032, 0.046);
        for leaflet in 0..3 {
            let angle = turn + leaflet as f32 * std::f32::consts::TAU / 3.0;
            // Two lobes make a heart.
            for lobe in [-0.33, 0.33] {
                painter.leaf(&LeafShape {
                    from: place,
                    angle: angle + lobe,
                    long,
                    wide: long * 0.72,
                    pointed: 0.35,
                    color: color.map(|part| part * if lobe > 0.0 { 1.06 } else { 0.96 }),
                    rib: 0.0,
                });
            }
        }
    }
    painter.image
}

/// The end of a stem: long leaves around it, 8 to 20 cm.
fn rhododendron() -> Image {
    let green = [74.0, 102.0, 54.0];
    let mut painter = Painter::new(green, false);
    let mut random = Random(740);
    for ring in 0..2 {
        for number in 0..6 {
            let angle = (number as f32 + ring as f32 * 0.5) * std::f32::consts::TAU / 6.0;
            let long = [0.47, 0.34][ring] * random.between(0.88, 1.0);
            painter.leaf(&LeafShape {
                from: [0.5; 2],
                angle: angle + random.between(-0.12, 0.12),
                long,
                wide: long * 0.27,
                pointed: 1.0,
                color: varied(green, &mut random).map(|part| part * [0.92, 1.1][ring]),
                rib: 0.35,
            });
        }
    }
    painter.image
}

/// Fine green twigs with small thin leaves.
fn huckleberry() -> Image {
    let shoot = Shoot {
        seed: 750,
        leaves: 12,
        long: 0.07,
        wide: 0.6,
        lean: 0.95,
        green: [98.0, 134.0, 58.0],
        stalk: [96.0, 108.0, 56.0],
    };
    shoot.branched(13, 0.4)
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
        assert_eq!(images.len(), Picture::BareWood as usize + 1);
        for (number, image) in images.iter().enumerate() {
            let filled = image.iter().filter(|pixel| pixel[3] == 255).count();
            let share = filled as f32 / image.len() as f32;
            if number < Picture::SwordFern as usize || number == Picture::BareWood as usize {
                assert_eq!(share, 1.0, "picture {number}");
            } else {
                assert!((0.2..0.8).contains(&share), "picture {number}: {share}");
            }
        }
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
