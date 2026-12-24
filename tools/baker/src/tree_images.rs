//! Generated stand-ins for photographs of bark and twigs, until Ales's own
//! exist. Colours are as in a colour picker.

/// Pixels along each side of every image.
pub const SIDE: usize = 512;

pub type Image = Vec<[u8; 4]>;
type Point = [f32; 2];

/// Numbers that look random, but are the same every time.
pub struct Random(pub u64);

impl Random {
    fn next(&mut self) -> u64 {
        // The "splitmix64" recipe.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.next() >> 40) as f32 / (1 << 24) as f32
    }
}

/// Smooth random bumps from 0 to 1. `place` goes from 0 to 1 across the image,
/// which has this many bumps each way and repeats without a seam.
fn bumps(place: Point, count: [usize; 2], seed: u64) -> f32 {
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

fn mix(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}

fn blend(a: [f32; 3], b: [f32; 3], amount: f32) -> [f32; 3] {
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

/// The thick bark of an old Douglas-fir: long corky ridges with deep furrows
/// between them, that split and join again.
pub fn old_bark() -> Image {
    const RIDGES: f32 = 11.0;
    const PLATES: f32 = 4.0;
    each_pixel(|[x, y]| {
        let sway = (bumps([x, y], [6, 3], 1) - 0.5) * 1.3 + (bumps([x, y], [22, 9], 2) - 0.5) * 0.7;
        let across = (x * RIDGES + sway).rem_euclid(RIDGES);
        let edge = across.fract().min(1.0 - across.fract());
        // 0 in the middle of a furrow, 1 on top of a ridge. Some are wide.
        let wide = mix(1.8, 7.0, bumps([x, y], [16, 7], 3));
        let mut ridge = (edge * wide).min(1.0);
        // Slanting cracks cut each ridge into plates, at its own heights.
        let start = Random(across as u64 + 50).between(0.0, 1.0);
        let along = y * PLATES + start + (across.fract() - 0.5) * 0.35;
        let along = along + (bumps([x, y], [20, 10], 7) - 0.5) * 0.5;
        let crack = (along.rem_euclid(1.0) - 0.5).abs() * 14.0;
        ridge = ridge.min(0.35 + crack);
        // Furrows are deep in some places and shallow in others.
        ridge = ridge.max(bumps([x, y], [13, 6], 9) * 1.1 - 0.35);
        // Fine flakes, longer than they are wide.
        let grain = bumps([x, y], [170, 60], 4) * 0.4
            + bumps([x + y * 2.0, y], [90, 31], 5) * 0.3
            + bumps([x - y, y], [230, 110], 8) * 0.3;
        let color = blend(
            [36.0, 26.0, 20.0],
            [116.0, 97.0, 82.0],
            ridge * (0.65 + grain * 0.5),
        );
        // Weathered grey on top, reddish on the sides.
        let grey = bumps([x, y], [5, 7], 6) * ridge;
        blend(color, [128.0, 120.0, 108.0], grey * 0.55).map(|part| part * (0.6 + grain * 0.75))
    })
}

/// Smooth and grey, with small blisters of resin. Also for branches.
pub fn young_bark() -> Image {
    each_pixel(|place| {
        let patches = bumps(place, [5, 9], 11);
        let [x, y] = place;
        let grain = bumps([x + y, y], [90, 130], 12) * 0.5 + bumps([x - y, y], [150, 60], 14) * 0.5;
        let blister = (bumps(place, [34, 60], 13) - 0.72).max(0.0) * 3.0;
        let color = blend([92.0, 84.0, 74.0], [126.0, 120.0, 110.0], patches);
        blend(color, [70.0, 58.0, 48.0], blister).map(|part| part * (0.8 + grain * 0.35))
    })
}

/// An image that things are cut out of. Drawn twice as large, for smooth edges.
struct Canvas {
    pixels: Vec<[f32; 4]>,
}

const LARGE: usize = SIDE * 2;

impl Canvas {
    fn new() -> Self {
        Self {
            pixels: vec![[0.0; 4]; LARGE * LARGE],
        }
    }

    /// A line that gets thinner towards its end. `widths` and places go from 0
    /// to 1 across the image.
    fn line(&mut self, from: Point, to: Point, widths: [f32; 2], color: [f32; 3]) {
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

    /// `behind` is mixed in along the edges when seen from far away.
    fn finish(&self, behind: [f32; 3]) -> Image {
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

const TWIG_BARK: [f32; 3] = [112.0, 90.0, 66.0];
/// Old and new needles.
const NEEDLES: [[f32; 3]; 2] = [[66.0, 92.0, 52.0], [108.0, 136.0, 70.0]];
/// The average of a finished twig.
const GREEN: [f32; 3] = [72.0, 98.0, 54.0];

fn turned([x, y]: Point, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    [x * cos - y * sin, x * sin + y * cos]
}

fn ahead(from: Point, along: Point, length: f32) -> Point {
    [from[0] + along[0] * length, from[1] + along[1] * length]
}

/// A twig with needles all along it. `along` is 1 long, `size` is the length of
/// a needle.
fn needles(
    canvas: &mut Canvas,
    random: &mut Random,
    from: Point,
    along: Point,
    long: f32,
    size: f32,
) {
    let count = (long / size * 17.0) as usize;
    for number in 0..count {
        let part = number as f32 / count as f32;
        let base = ahead(from, along, long * part);
        let side = if number % 2 == 0 { 1.0 } else { -1.0 };
        // Douglas-fir needles stand out all around, so some point at us and
        // look short. Those at the tip lean forwards.
        let lean = random.between(0.75, 1.35) * (1.0 - part * part * 0.6);
        let length = size * random.between(0.55, 1.0);
        let tip = ahead(base, turned(along, side * lean), length);
        // New growth at the tip is lighter.
        let young = (part * 1.6 - 0.9).max(0.0) + random.between(-0.1, 0.25);
        let color = blend(NEEDLES[0], NEEDLES[1], young);
        let color = color.map(|part| part * random.between(0.75, 1.15));
        canvas.line(base, tip, [size * 0.16, size * 0.07], color);
    }
}

/// A flat spray: a stalk with side twigs. `needle` is the length of a needle and
/// `gap` the space between side twigs. Without needles it is a dead one.
fn spray(seed: u64, needle: Option<f32>, gap: f32) -> Image {
    let mut canvas = Canvas::new();
    let random = &mut Random(seed);
    let bark = if needle.is_some() {
        TWIG_BARK
    } else {
        [104.0, 96.0, 84.0]
    };
    let bend = |y: f32| 0.5 + 0.02 * (y * 5.0 + seed as f32).sin();
    let mut y: f32 = 0.05;
    let mut side = 1.0;
    let mut twigs = Vec::new();
    while y < 0.86 {
        // Widest a third of the way up.
        let wide = (0.44 - 0.52 * (y - 0.3).max(0.0) - 0.5 * (0.3 - y).max(0.0)).max(0.04);
        let long = wide * random.between(0.85, 1.1);
        let along = turned([0.0, 1.0], -side * random.between(0.85, 1.1));
        twigs.push(([bend(y), y], along, long));
        y += gap * random.between(0.35, 0.65);
        side = -side;
    }
    twigs.push(([bend(0.84), 0.84], [0.0, 1.0], 0.12));
    for (from, along, long) in &twigs {
        // Smaller twigs on the larger ones.
        let mut at = long * 0.3;
        let mut side = 1.0;
        while at < long * 0.8 && *long > 0.12 {
            let small = turned(*along, side * random.between(0.6, 0.85));
            let small_long = (long - at) * random.between(0.35, 0.6);
            let start = ahead(*from, *along, at);
            canvas.line(start, ahead(start, small, small_long), [0.004, 0.002], bark);
            if let Some(size) = needle {
                needles(&mut canvas, random, start, small, small_long, size);
            }
            at += gap * random.between(0.35, 0.65);
            side = -side;
        }
        canvas.line(*from, ahead(*from, *along, *long), [0.007, 0.003], bark);
        if let Some(size) = needle {
            needles(&mut canvas, random, *from, *along, *long, size);
        }
    }
    let steps = 24;
    for step in 0..steps {
        let [low, high] = [step, step + 1].map(|step| step as f32 / steps as f32 * 0.9);
        let width = 0.014 - 0.009 * low;
        canvas.line([bend(low), low], [bend(high), high], [width, width], bark);
    }
    canvas.finish(if needle.is_some() { GREEN } else { bark })
}

/// About 1 m long, for trees close by.
pub fn twig() -> Image {
    spray(21, Some(0.034), 0.085)
}

/// Another one, so that they don't all look the same.
pub fn other_twig() -> Image {
    spray(22, Some(0.036), 0.095)
}

/// A whole branch of a few metres, for trees further away.
pub fn branch() -> Image {
    spray(23, Some(0.024), 0.065)
}

pub fn dead_twig() -> Image {
    spray(24, None, 0.16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twigs_have_needles_holes_and_empty_edges() {
        for image in [twig(), other_twig(), branch()] {
            let covered = image.iter().filter(|pixel| pixel[3] >= 128).count();
            let share = covered as f32 / image.len() as f32;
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
    fn bark_repeats_without_a_seam() {
        for image in [old_bark(), young_bark()] {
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
