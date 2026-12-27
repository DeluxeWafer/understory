//! Generated stand-ins for photographs of bark and twigs, until Ales's own
//! exist. Colours are as in a colour picker.

use game::Random;

/// Pixels along each side of every image.
pub const SIDE: usize = 512;

pub type Image = Vec<[u8; 4]>;
type Point = [f32; 2];

/// The colours and shapes of a species.
pub struct Look {
    pub old_bark: Bark,
    pub young_bark: SmoothBark,
    pub foliage: Foliage,
}

/// Bark with ridges and furrows.
pub struct Bark {
    /// How many ridges there are across an image, and how many plates each is
    /// cut into. Whole numbers.
    pub ridges: f32,
    pub plates: f32,
    /// How deep the cracks between plates are, from 0 to 1.
    pub cracks: f32,
    pub furrow: [f32; 3],
    pub ridge: [f32; 3],
    /// Patches on top of the ridges.
    pub weathered: [f32; 3],
}

pub struct SmoothBark {
    pub patches: [[f32; 3]; 2],
    pub blisters: [f32; 3],
}

pub struct Foliage {
    pub leaf: Leaf,
    /// The length of a needle or leaf. 1 for Douglas-fir.
    pub size: f32,
    /// The space between side twigs. 1 for Douglas-fir.
    pub gap: f32,
    pub stalk: [f32; 3],
    /// Of old and new leaves.
    pub colors: [[f32; 3]; 2],
}

pub enum Leaf {
    Needle {
        /// At the start and the end, as a part of the length.
        wide: [f32; 2],
        /// How far they stand out, in radians.
        lean: [f32; 2],
        /// How many there are. 17 for Douglas-fir.
        crowd: f32,
    },
    /// Like an egg, with a pointed end.
    Oval,
    /// Round, with pointed lobes.
    Lobed,
}

/// In the order of `Material` in trees.rs.
pub fn all(look: &Look) -> Vec<Image> {
    let leaves = &look.foliage;
    vec![
        old_bark(&look.old_bark),
        young_bark(&look.young_bark),
        // About 1 m long, for trees close by.
        spray(21, Some((leaves, 0.034)), 0.085),
        // Another one, so that they don't all look the same.
        spray(22, Some((leaves, 0.036)), 0.095),
        // A whole branch of a few metres, for trees further away.
        spray(23, Some((leaves, 0.024)), 0.065),
        // A dead one.
        spray(24, None, 0.16),
    ]
}

/// For old trees: a twig and a whole branch with gaps, bare ends and side twigs
/// of very different lengths. They come after `all`.
pub fn rough(look: &Look) -> Vec<Image> {
    let leaves = &look.foliage;
    vec![
        rough_spray(31, Some((leaves, 0.034)), 0.085, 1.0),
        rough_spray(32, Some((leaves, 0.024)), 0.065, 1.0),
    ]
}

/// Smooth random bumps from 0 to 1. `place` goes from 0 to 1 across the image,
/// which has this many bumps each way and repeats without a seam.
pub fn bumps(place: Point, count: [usize; 2], seed: u64) -> f32 {
    let at = [0, 1].map(|axis| place[axis].rem_euclid(1.0) * count[axis] as f32);
    let value = |right: usize, down: usize| {
        let x = (at[0] as usize + right) % count[0];
        let y = (at[1] as usize + down) % count[1];
        Random(seed ^ ((y * 4096 + x) as u64) << 20).between(0.0, 1.0)
    };
    let [right, down] = at.map(|at| {
        let part = at.fract();
        part * part * (3.0 - 2.0 * part)
    });
    let top = value(0, 0) + (value(1, 0) - value(0, 0)) * right;
    let bottom = value(0, 1) + (value(1, 1) - value(0, 1)) * right;
    top + (bottom - top) * down
}

pub fn mix(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}

pub fn blend(a: [f32; 3], b: [f32; 3], amount: f32) -> [f32; 3] {
    std::array::from_fn(|part| a[part] + (b[part] - a[part]) * amount.clamp(0.0, 1.0))
}

fn each_pixel(color: impl Fn(Point) -> [f32; 3]) -> Image {
    (0..SIDE * SIDE)
        .map(|index| {
            let place = [index % SIDE, index / SIDE].map(|at| (at as f32 + 0.5) / SIDE as f32);
            let [r, g, b] = color(place).map(|part| part.clamp(0.0, 255.0) as u8);
            [r, g, b, 255]
        })
        .collect()
}

/// Long ridges with furrows between them, that split and join again.
fn old_bark(bark: &Bark) -> Image {
    each_pixel(|[x, y]| {
        let sway = (bumps([x, y], [6, 3], 1) - 0.5) * 1.3 + (bumps([x, y], [22, 9], 2) - 0.5) * 0.7;
        let across = (x * bark.ridges + sway).rem_euclid(bark.ridges);
        let edge = across.fract().min(1.0 - across.fract());
        // 0 in the middle of a furrow, 1 on top of a ridge. Some are wide.
        let wide = mix(1.8, 7.0, bumps([x, y], [16, 7], 3));
        let mut ridge = (edge * wide).min(1.0);
        // Slanting cracks cut each ridge into plates, at its own heights.
        let start = Random(across as u64 + 50).between(0.0, 1.0);
        let along = y * bark.plates + start + (across.fract() - 0.5) * 0.35;
        let along = along + (bumps([x, y], [20, 10], 7) - 0.5) * 0.5;
        let crack = (along.rem_euclid(1.0) - 0.5).abs() * 14.0;
        ridge = ridge.min(mix(1.0, 0.35, bark.cracks) + crack);
        // Furrows are deep in some places and shallow in others.
        ridge = ridge.max(bumps([x, y], [13, 6], 9) * 1.1 - 0.35);
        // Fine flakes, longer than they are wide.
        let grain = bumps([x, y], [170, 60], 4) * 0.4
            + bumps([x + y * 2.0, y], [90, 31], 5) * 0.3
            + bumps([x - y, y], [230, 110], 8) * 0.3;
        let color = blend(bark.furrow, bark.ridge, ridge * (0.65 + grain * 0.5));
        let grey = bumps([x, y], [5, 7], 6) * ridge;
        blend(color, bark.weathered, grey * 0.55).map(|part| part * (0.6 + grain * 0.75))
    })
}

/// Smooth, with small blisters. Also for branches.
fn young_bark(bark: &SmoothBark) -> Image {
    each_pixel(|place| {
        let patches = bumps(place, [5, 9], 11);
        let [x, y] = place;
        let grain = bumps([x + y, y], [90, 130], 12) * 0.5 + bumps([x - y, y], [150, 60], 14) * 0.5;
        let blister = (bumps(place, [34, 60], 13) - 0.72).max(0.0) * 3.0;
        let color = blend(bark.patches[0], bark.patches[1], patches);
        blend(color, bark.blisters, blister).map(|part| part * (0.8 + grain * 0.35))
    })
}

/// An image that things are cut out of. Drawn twice as large, for smooth edges.
pub struct Canvas {
    pixels: Vec<[f32; 4]>,
}

const LARGE: usize = SIDE * 2;

impl Canvas {
    pub fn new() -> Self {
        Self {
            pixels: vec![[0.0; 4]; LARGE * LARGE],
        }
    }

    /// A line that gets thinner towards its end. `widths` and places go from 0
    /// to 1 across the image.
    pub fn line(&mut self, from: Point, to: Point, widths: [f32; 2], color: [f32; 3]) {
        let size = LARGE as f32;
        let along = [to[0] - from[0], to[1] - from[1]];
        let long = along[0].hypot(along[1]).max(1e-6);
        let margin = widths[0].max(widths[1]);
        let range = |axis: usize| {
            let low = (from[axis].min(to[axis]) - margin) * size;
            let high = (from[axis].max(to[axis]) + margin) * size;
            low.max(0.0) as usize..(high.max(0.0) as usize + 1).min(LARGE)
        };
        for y in range(1) {
            for x in range(0) {
                let place = [x, y].map(|at| (at as f32 + 0.5) / size);
                let away = [place[0] - from[0], place[1] - from[1]];
                let part = (away[0] * along[0] + away[1] * along[1]) / (long * long);
                let beside = (away[0] * along[1] - away[1] * along[0]) / long;
                let half = (widths[0] + (widths[1] - widths[0]) * part) / 2.0;
                if (0.0..=1.0).contains(&part) && beside.abs() <= half {
                    // Rounded: lighter on one side.
                    let shine = 1.0 + 0.2 * beside / half;
                    let [r, g, b] = color.map(|part| part * shine);
                    self.pixels[y * LARGE + x] = [r, g, b, 1.0];
                }
            }
        }
    }

    /// A flat leaf that begins at `from`, with veins.
    fn leaf(&mut self, from: Point, along: Point, long: f32, lobed: bool, color: [f32; 3]) {
        let size = LARGE as f32;
        let range = |axis: usize| {
            let middle = from[axis] + along[axis] * long * 0.5;
            let low = (middle - long * 0.75) * size;
            let high = (middle + long * 0.75) * size;
            low.max(0.0) as usize..(high.max(0.0) as usize + 1).min(LARGE)
        };
        for y in range(1) {
            for x in range(0) {
                let place = [x, y].map(|at| (at as f32 + 0.5) / size);
                let away = [place[0] - from[0], place[1] - from[1]];
                // Along the leaf from 0 to 1, and to its side.
                let part = (away[0] * along[0] + away[1] * along[1]) / long;
                let beside = (away[0] * along[1] - away[1] * along[0]) / long;
                let (inside, vein) = if lobed {
                    // The lobes all point away from where the stalk ends.
                    let (ahead, far) = (part - 0.32, (part - 0.32).hypot(beside));
                    let turn = beside.atan2(ahead) * 1.35;
                    let lobe = (turn * 1.5).cos().abs();
                    (far < 0.3 + 0.36 * lobe * lobe, lobe > 0.985)
                } else {
                    let half = 0.36 * (part.clamp(0.0, 1.0).powf(0.8) * std::f32::consts::PI).sin();
                    let slanted = (part * 9.0 - beside.abs() * 7.0).rem_euclid(1.0);
                    (beside.abs() < half, slanted < 0.14 || beside.abs() < 0.02)
                };
                if inside {
                    // One half catches more light.
                    let shine = if beside > 0.0 { 1.06 } else { 0.94 };
                    let shine = shine * if vein { 1.14 } else { 1.0 };
                    let [r, g, b] = color.map(|part| part * shine);
                    self.pixels[y * LARGE + x] = [r, g, b, 1.0];
                }
            }
        }
    }

    /// A round lobe of a leafy lichen: wavy, with a net of ridges, and lighter where its edge
    /// curls up. `size` is its radius, and `seed` its own shape.
    pub fn lobe(&mut self, middle: Point, size: f32, seed: u64, color: [f32; 3]) {
        let large = LARGE as f32;
        let mut random = Random(seed);
        let phases = [0; 3].map(|_| random.between(0.0, std::f32::consts::TAU));
        let range = |axis: usize| {
            let [low, high] = [-1.5, 1.5].map(|far| (middle[axis] + size * far) * large);
            low.max(0.0) as usize..(high.max(0.0) as usize + 1).min(LARGE)
        };
        for y in range(1) {
            for x in range(0) {
                let place = [x, y].map(|at| (at as f32 + 0.5) / large);
                let away = [0, 1].map(|axis| (place[axis] - middle[axis]) / size);
                let turn = away[1].atan2(away[0]);
                let wavy = (turn * 3.0 + phases[0]).sin() * 0.16
                    + (turn * 5.0 + phases[1]).sin() * 0.1
                    + (turn * 11.0 + phases[2]).sin() * 0.05;
                let part = away[0].hypot(away[1]) / (1.0 + wavy);
                if part > 1.0 {
                    continue;
                }
                let net = bumps(place, [46; 2], seed % 7);
                let ridge = 1.0 - (net - 0.5).abs() * 3.0;
                // It is a shallow bowl: dark inside.
                let shine = 0.62 + 0.3 * part * part + 0.14 * ridge.max(0.0);
                let shine = shine + if part > 0.9 { 0.16 } else { 0.0 };
                let [r, g, b] = color.map(|part| part * shine);
                self.pixels[y * LARGE + x] = [r, g, b, 1.0];
            }
        }
    }

    /// `behind` is mixed in along the edges when seen from far away.
    pub fn finish(&self, behind: [f32; 3]) -> Image {
        (0..SIDE * SIDE)
            .map(|index| {
                let corner = index / SIDE * 2 * LARGE + index % SIDE * 2;
                let four = [corner, corner + 1, corner + LARGE, corner + LARGE + 1]
                    .map(|index| self.pixels[index]);
                let cover: f32 = four.iter().map(|pixel| pixel[3]).sum();
                let [r, g, b] = std::array::from_fn(|part| {
                    let sum: f32 = four.iter().map(|pixel| pixel[part]).sum();
                    let color = if cover > 0.0 {
                        sum / cover
                    } else {
                        behind[part]
                    };
                    color.clamp(0.0, 255.0) as u8
                });
                [r, g, b, (cover / 4.0 * 255.0) as u8]
            })
            .collect()
    }
}

fn turned([x, y]: Point, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    [x * cos - y * sin, x * sin + y * cos]
}

fn ahead(from: Point, along: Point, length: f32) -> Point {
    [from[0] + along[0] * length, from[1] + along[1] * length]
}

/// A twig with leaves all along it. `along` is 1 long, `size` is the length of a
/// leaf.
fn leaves(
    canvas: &mut Canvas,
    random: &mut Random,
    foliage: &Foliage,
    from: Point,
    along: Point,
    long: f32,
    size: f32,
) {
    let Leaf::Needle { wide, lean, crowd } = foliage.leaf else {
        return broad_leaves(canvas, random, foliage, from, along, long, size);
    };
    let count = (long / size * crowd) as usize;
    for number in 0..count {
        let part = number as f32 / count as f32;
        let base = ahead(from, along, long * part);
        let side = if number % 2 == 0 { 1.0 } else { -1.0 };
        // They stand out all around, so some point at us and look short. Those
        // at the tip lean forwards.
        let lean = random.between(lean[0], lean[1]) * (1.0 - part * part * 0.6);
        let length = size * random.between(0.55, 1.0);
        let tip = ahead(base, turned(along, side * lean), length);
        // New growth at the tip is lighter.
        let young = (part * 1.6 - 0.9).max(0.0) + random.between(-0.1, 0.25);
        let color = blend(foliage.colors[0], foliage.colors[1], young);
        let color = color.map(|part| part * random.between(0.75, 1.15));
        canvas.line(base, tip, wide.map(|wide| size * wide), color);
    }
}

fn broad_leaves(
    canvas: &mut Canvas,
    random: &mut Random,
    foliage: &Foliage,
    from: Point,
    along: Point,
    long: f32,
    size: f32,
) {
    let count = (long / size * 1.5).ceil() as usize;
    for number in 0..=count {
        let part = number as f32 / count as f32;
        let side = if number % 2 == 0 { 1.0 } else { -1.0 };
        // The last one points ahead.
        let lean = if number == count { 0.0 } else { side };
        let lean = lean * random.between(0.6, 1.3) + random.between(-0.2, 0.2);
        let base = ahead(from, along, long * part);
        let color = blend(
            foliage.colors[0],
            foliage.colors[1],
            random.between(0.0, 1.0),
        );
        let color = color.map(|part| part * random.between(0.94, 1.06));
        let length = size * random.between(0.7, 1.0);
        let lobed = matches!(foliage.leaf, Leaf::Lobed);
        // Leaves at the edge of the image would be cut off.
        let middle = ahead(base, turned(along, lean), length * 0.5);
        let margin = length * 0.66;
        if middle.iter().any(|at| *at < margin || *at > 1.0 - margin) {
            continue;
        }
        canvas.leaf(base, turned(along, lean), length, lobed, color);
    }
}

/// A flat spray: a stalk with side twigs. `leaf` is what grows on it and how
/// long, and `gap` the space between side twigs. Without leaves it is a dead one.
fn spray(seed: u64, leaf: Option<(&Foliage, f32)>, gap: f32) -> Image {
    rough_spray(seed, leaf, gap, 0.0)
}

/// The same, but `rough` from 0 to 1: how uneven it is, and how much is bare.
fn rough_spray(seed: u64, leaf: Option<(&Foliage, f32)>, gap: f32, rough: f32) -> Image {
    let leaf = leaf.map(|(foliage, size)| (foliage, size * foliage.size));
    let mut canvas = Canvas::new();
    let random = &mut Random(seed);
    let gap = gap * leaf.map_or(1.0, |(foliage, _)| foliage.gap);
    let bark = leaf.map_or([104.0, 96.0, 84.0], |(foliage, _)| foliage.stalk);
    let bend = |y: f32| 0.5 + 0.02 * (y * 5.0 + seed as f32).sin();
    let mut y: f32 = 0.05;
    let mut side = 1.0;
    let mut twigs = Vec::new();
    // Needles grow on twigs that get narrow little by little, up to a thin tip.
    let is_needle = leaf.is_some_and(|(foliage, _)| matches!(foliage.leaf, Leaf::Needle { .. }));
    let (end, narrower) = if is_needle {
        (0.92, 0.66)
    } else {
        (0.86, 0.52)
    };
    while y < end {
        // Widest a third of the way up.
        let wide = (0.44 - narrower * (y - 0.3).max(0.0) - 0.5 * (0.3 - y).max(0.0)).max(0.04);
        let long = wide * random.between(0.85 - 0.5 * rough, 1.1);
        let along = turned([0.0, 1.0], -side * random.between(0.85, 1.1));
        twigs.push(([bend(y), y], along, long));
        y += gap * random.between(0.35, 0.65);
        side = -side;
    }
    let top = end - 0.02;
    twigs.push(([bend(top), top], [0.0, 1.0], 0.96 - top));
    for (from, along, long) in &twigs {
        // Some have lost their leaves. No luck is used up on even ones, so that
        // their images stay the same.
        let leaf = leaf.filter(|_| rough == 0.0 || random.between(0.0, 1.0) > 0.22 * rough);
        // Smaller twigs on the larger ones.
        let mut at = long * 0.3;
        let mut side = 1.0;
        while at < long * 0.8 && *long > 0.12 {
            let small = turned(*along, side * random.between(0.6, 0.85));
            let small_long = (long - at) * random.between(0.35, 0.6);
            let start = ahead(*from, *along, at);
            canvas.line(start, ahead(start, small, small_long), [0.004, 0.002], bark);
            if let Some((foliage, size)) = leaf {
                leaves(&mut canvas, random, foliage, start, small, small_long, size);
            }
            at += gap * random.between(0.35, 0.65);
            side = -side;
        }
        canvas.line(*from, ahead(*from, *along, *long), [0.007, 0.003], bark);
        if let Some((foliage, size)) = leaf {
            leaves(&mut canvas, random, foliage, *from, *along, *long, size);
        }
    }
    let steps = 24;
    for step in 0..steps {
        let [low, high] = [step, step + 1].map(|step| step as f32 / steps as f32 * (end + 0.04));
        let width = 0.014 - 0.009 * low;
        canvas.line([bend(low), low], [bend(high), high], [width, width], bark);
    }
    // Between the old and the new leaves, like the average of a twig.
    let behind = leaf.map(|(foliage, _)| blend(foliage.colors[0], foliage.colors[1], 0.15));
    canvas.finish(behind.unwrap_or(bark))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::KINDS;

    #[test]
    fn twigs_have_leaves_holes_and_empty_edges() {
        for image in KINDS.iter().flat_map(|kind| all(&kind.look)[2..5].to_vec()) {
            let covered = image.iter().filter(|pixel| pixel[3] >= 128).count();
            let share = covered as f32 / image.len() as f32;
            println!("{share:.2} covered");
            assert!((0.2..0.7).contains(&share), "{share}");
            // Only the stalk reaches an edge, or the image would show again on
            // the other side of a card.
            for at in 0..SIDE {
                let edges = [at * SIDE, at * SIDE + SIDE - 1, (SIDE - 1) * SIDE + at];
                assert!(edges.iter().all(|index| image[*index][3] < 128), "{at}");
            }
        }
    }

    #[test]
    fn old_twigs_are_sparser_and_as_empty_at_the_edges() {
        let look = &KINDS[0].look;
        let cover = |image: &Image| image.iter().filter(|pixel| pixel[3] >= 128).count() as f32;
        let (even, rough) = (all(look), rough(look));
        for (even, rough) in [(&even[2], &rough[0]), (&even[4], &rough[1])] {
            let share = cover(rough) / cover(even);
            println!("{share:.2} of an even one");
            assert!((0.5..0.9).contains(&share), "{share}");
            for at in 0..SIDE {
                let edges = [at * SIDE, at * SIDE + SIDE - 1, (SIDE - 1) * SIDE + at];
                assert!(edges.iter().all(|index| rough[*index][3] < 128), "{at}");
            }
        }
    }

    #[test]
    fn bark_repeats_without_a_seam() {
        for image in KINDS.iter().flat_map(|kind| all(&kind.look)[..2].to_vec()) {
            let brightness = |x: usize, y: usize| f32::from(image[y % SIDE * SIDE + x % SIDE][1]);
            // The jump from one pixel to the next, averaged along a line.
            let jump = |x: usize| {
                let jumps = (0..SIDE).map(|y| (brightness(x, y) - brightness(x + 1, y)).abs());
                jumps.sum::<f32>() / SIDE as f32
            };
            let usual = (0..SIDE - 1).map(jump).sum::<f32>() / (SIDE - 1) as f32;
            assert!(jump(SIDE - 1) < usual * 2.5, "{} {usual}", jump(SIDE - 1));
        }
    }
}
