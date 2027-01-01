//! Two pictures of the ground that need no lab.
//!
//! Moss: feathery stems that lie over each other on low cushions. And bare soil from above, for where the litter is thin: crumbs, a few stones, scales of cones and
//! flakes of bark. The game had this picture on all of its ground until the ground lab came, with
//! pale twigs in it that are gone now.
//!
//! Thousands of simple shapes fall on a square, one after the other, and each comes to rest on
//! what lies there already. The square goes on at its other side, so it repeats without a seam.

use game::Random;
use render::MOSAIC_PICTURE;

use crate::{floor_images::rough, tree_images::mix};

/// Millimetres.
const WIDTH: f32 = MOSAIC_PICTURE * 1000.0;

type Color = [f32; 3];

/// Linear light. Only how they differ matters: ground_lab.rs sets the average.
const HUMUS: Color = [0.030, 0.020, 0.013];
const SCALE: Color = [0.190, 0.105, 0.058];
const BARK: Color = [0.130, 0.080, 0.052];
const CRUMB: Color = [0.110, 0.078, 0.052];
const PEBBLE: Color = [0.150, 0.130, 0.105];
/// Stems of moss: old ones below, and what grew this year.
const OLD_MOSS: Color = [0.090, 0.085, 0.030];
const NEW_MOSS: Color = [0.150, 0.205, 0.045];

/// What is left of the hollows after a winter of rain and snow. A guess.
const PRESSED: f32 = 0.55;

/// The heights in millimetres, and the colours, of a square.
pub struct Square {
    side: usize,
    pub heights: Vec<f32>,
    pub colors: Vec<Color>,
}

/// A thing before it falls.
#[derive(Clone, Copy)]
struct Fall {
    /// Its middle, in millimetres.
    at: [f32; 2],
    /// Its direction, 1 long.
    along: [f32; 2],
    /// Half of its length and width in millimetres.
    half: [f32; 2],
}

fn scaled(color: Color, by: f32) -> Color {
    color.map(|part| part * by)
}

/// Any direction, equally likely.
fn direction(random: &mut Random) -> [f32; 2] {
    loop {
        let [x, y] = [0; 2].map(|_| random.between(-1.0, 1.0));
        let square = x * x + y * y;
        if (0.01..1.0).contains(&square) {
            let length = square.sqrt();
            return [x / length, y / length];
        }
    }
}

fn anywhere(random: &mut Random) -> [f32; 2] {
    [0; 2].map(|_| random.between(0.0, WIDTH))
}

/// How many things of this size it takes to cover the square this many times.
fn number(covers: f32, area: f32) -> usize {
    (covers * WIDTH * WIDTH / area) as usize
}

/// Where a stiff rod comes to rest on these heights, with its middle over the one in the
/// middle: how high its middle is, and how much it rises from one height to the next. It
/// touches the ground once on each side of its middle, or right there.
fn rest<const N: usize>(heights: [f32; N]) -> [f32; 2] {
    let middle = N / 2;
    let mut best = [heights[middle], 0.0];
    for before in 0..middle {
        for after in middle + 1..N {
            let rise = (heights[after] - heights[before]) / (after - before) as f32;
            let height = heights[before] + rise * (middle - before) as f32;
            if height > best[0] {
                best = [height, rise];
            }
        }
    }
    best
}

impl Square {
    fn new(side: usize) -> Self {
        Self {
            side,
            heights: vec![0.0; side * side],
            colors: vec![HUMUS; side * side],
        }
    }

    /// Millimetres from one pixel to the next.
    fn step(&self) -> f32 {
        WIDTH / self.side as f32
    }

    /// The number of a pixel. Past one side, the other begins.
    fn index(&self, x: i32, z: i32) -> usize {
        let last = self.side as i32 - 1;
        (z & last) as usize * self.side + (x & last) as usize
    }

    fn height(&self, [x, z]: [f32; 2]) -> f32 {
        let step = self.step();
        self.heights[self.index((x / step).floor() as i32, (z / step).floor() as i32)]
    }

    /// Lets something fall. `surface` says how high it is and what colour it has at a place
    /// on it, from -1 to 1 along and across, or that it isn't there.
    fn fall(&mut self, fall: Fall, surface: impl Fn([f32; 2]) -> Option<(f32, Color)>) {
        let Fall { at, along, half } = fall;
        let across = [-along[1], along[0]];
        let below = |direction: [f32; 2], far: f32| {
            self.height([0, 1].map(|axis| at[axis] + direction[axis] * far))
        };
        let [mut base, rise] = rest::<9>(std::array::from_fn(|index| {
            below(along, (index as f32 / 4.0 - 1.0) * half[0])
        }));
        let mut slopes = [rise * 4.0 / half[0], 0.0];
        // Only wide things tip over sideways.
        if half[1] > 2.0 {
            let [height, rise] = rest::<5>(std::array::from_fn(|index| {
                below(across, (index as f32 / 2.0 - 1.0) * half[1])
            }));
            base = base.max(height);
            slopes[1] = rise * 2.0 / half[1];
        }
        // A stalk holds it up, unless it lies on something higher.
        let slopes = [0, 1].map(|axis| slopes[axis].clamp(-0.6, 0.6));
        let step = self.step();
        let reach =
            [0, 1].map(|axis| (along[axis] * half[0]).abs() + (across[axis] * half[1]).abs());
        let first = [0, 1].map(|axis| ((at[axis] - reach[axis]) / step).floor() as i32);
        let last = [0, 1].map(|axis| ((at[axis] + reach[axis]) / step).ceil() as i32);
        for z in first[1]..=last[1] {
            for x in first[0]..=last[0] {
                let away = [
                    (x as f32 + 0.5) * step - at[0],
                    (z as f32 + 0.5) * step - at[1],
                ];
                let far = away[0] * along[0] + away[1] * along[1];
                let beside = away[0] * across[0] + away[1] * across[1];
                if far.abs() > half[0] || beside.abs() > half[1] {
                    continue;
                }
                let Some((thick, color)) = surface([far / half[0], beside / half[1]]) else {
                    continue;
                };
                let height = base + far * slopes[0] + beside * slopes[1] + thick;
                let index = self.index(x, z);
                if height > self.heights[index] {
                    self.heights[index] = height;
                    self.colors[index] = color;
                }
            }
        }
    }

    /// Scales of cones and flakes of bark.
    fn crumbs_of_trees(&mut self, random: &mut Random, share: f32) {
        // How many there are of each on the square. All of them are guesses.
        for _ in 0..(200.0 * share) as usize {
            // Round at one end, and a stalk at the other.
            let size = random.between(6.0, 10.0);
            let light = random.between(0.7, 1.3);
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half: [size, size],
            };
            self.fall(fall, |[u, v]| {
                let square = u * u + v * v;
                let width = if u > 0.0 { 1.0 } else { 1.0 + u * 0.8 };
                (square < 1.0 && v.abs() < width).then(|| {
                    // Paler at its edge, which was outside.
                    let shade = light * (0.75 + 0.5 * square * u.max(0.0));
                    (1.4 + 1.8 * (1.0 - square), scaled(SCALE, shade))
                })
            });
        }
        for _ in 0..(520.0 * share) as usize {
            let half = [random.between(3.0, 11.0), random.between(2.0, 6.0)];
            let light = random.between(0.6, 1.4);
            let cuts: [f32; 4] = std::array::from_fn(|_| random.between(0.5, 1.0));
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half,
            };
            self.fall(fall, |[u, v]| {
                // Broken off along straight lines.
                let is_there = u + v * 0.5 < cuts[0]
                    && v - u * 0.6 < cuts[1]
                    && -u - v * 0.4 < cuts[2]
                    && -v + u * 0.5 < cuts[3];
                is_there.then(|| (1.3 + 0.3 * u * v, scaled(BARK, light * (1.0 + 0.2 * v))))
            });
        }
    }

    /// The weight of a winter.
    fn press(&mut self) {
        for height in &mut self.heights {
            *height *= PRESSED;
        }
    }

    /// Crumbs of soil, few large and many small ones, with some stones.
    pub fn soil(random: &mut Random, side: usize) -> Self {
        /// Half of the width of the smallest and of the largest crumb.
        const SIZES: [f32; 2] = [0.8, 6.5];
        let mut square = Self::new(side);
        let ratio = SIZES[0] / SIZES[1];
        // Numbers fall with the third power of the size, which gives this average.
        let area = std::f32::consts::TAU * SIZES[0] * SIZES[0] * 2.1;
        let all = number(3.0, area);
        for index in 0..all {
            if index % (all / 3 + 1) == all / 3 {
                square.press();
            }
            let chance = random.between(0.0, 1.0);
            let size = SIZES[0] / (1.0 - chance * (1.0 - ratio * ratio)).sqrt();
            let long = size * random.between(1.0, 1.5);
            let is_stone = size > 1.6 && random.below(12) == 0;
            let light = random.between(0.6, 1.4);
            let color = scaled(if is_stone { PEBBLE } else { CRUMB }, light);
            let edge = random.between(-0.4, 0.4);
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half: [long, size],
            };
            square.fall(fall, |[u, v]| {
                let square = u * u + v * v + edge * u * v;
                (square < 1.0).then(|| (size * 0.8 * (1.0 - square).sqrt(), color))
            });
        }
        square.crumbs_of_trees(random, 0.3);
        square
    }

    /// Moss that covers all of it, and which part of it is higher, from 1 to 255: every number is
    /// equally common, so moss for any part of the ground is what lies above some number.
    pub fn moss(random: &mut Random, side: usize) -> (Self, Vec<u8>) {
        let mut square = Self::new(side);
        // Its cushions, in millimetres.
        let places = (0..side * side)
            .map(|index| [index % side, index / side].map(|at| (at as f32 + 0.5) / side as f32));
        let wide: Vec<_> = places
            .map(|at| 26.0 * rough(at, 6, 2, 900) + 16.0 * rough(at, 28, 2, 910))
            .collect();
        square.heights.clone_from(&wide);
        square.colors.fill(scaled(OLD_MOSS, 0.6));
        let all = number(2.6, 4.0 * 17.0 * 5.5);
        for index in 0..all {
            let long = random.between(11.0, 23.0);
            let age = index as f32 / all as f32 * 0.7 + random.between(0.0, 0.3);
            let light = random.between(0.75, 1.25);
            let color: Color =
                std::array::from_fn(|part| light * mix(OLD_MOSS[part], NEW_MOSS[part], age));
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half: [long, long * random.between(0.26, 0.4)],
            };
            // As far apart as two pixels can still show.
            let branches = (long / 2.6).round() * std::f32::consts::PI;
            square.fall(fall, |[u, v]| {
                // Widest near its start, and pointed.
                let wide = (1.0 - u) * (1.0 + u).sqrt() * 0.92;
                let beside = v.abs();
                if beside > wide {
                    return None;
                }
                // Its branches point forward.
                let branch = ((u - 0.5 * beside) * branches).sin().abs();
                let stem = 1.0 - (beside * 5.0).min(1.0);
                let there = branch.max(stem);
                (there > 0.35).then(|| (0.8 + 1.6 * there, scaled(color, 0.6 + 0.5 * there)))
            });
        }
        // Cushions come first, with stems that reach out over the edge.
        let high: Vec<_> = (square.heights.iter().zip(&wide))
            .map(|(high, wide)| high + 0.6 * wide)
            .collect();
        let mut order: Vec<_> = (0..high.len()).collect();
        order.sort_by(|a, b| high[*a].total_cmp(&high[*b]).then(a.cmp(b)));
        let mut ranks = vec![0; high.len()];
        for (place, index) in order.into_iter().enumerate() {
            ranks[index] = (1 + place * 255 / high.len()) as u8;
        }
        (square, ranks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: usize = 256;

    #[test]
    fn a_rod_rests_on_what_is_highest_on_both_sides() {
        assert_eq!(rest([0.0; 5]), [0.0, 0.0]);
        // Over a stone in the middle, it could tip either way, so it stays level.
        assert_eq!(rest([0.0, 0.0, 3.0, 0.0, 0.0]), [3.0, 0.0]);
        // From the ground at one end to a stone at the other.
        assert_eq!(rest([0.0, 0.0, 0.0, 0.0, 4.0]), [2.0, 1.0]);
        // A bridge over a hollow.
        assert_eq!(rest([2.0, 0.0, -5.0, 0.0, 2.0]), [2.0, 0.0]);
    }

    #[test]
    fn crumbs_hide_nearly_all_of_the_humus() {
        let square = Square::soil(&mut Random(2), SMALL);
        let bare = square.colors.iter().filter(|color| **color == HUMUS);
        let share = bare.count() as f32 / square.colors.len() as f32;
        assert!(share < 0.1, "{share}");
    }

    #[test]
    fn what_falls_over_the_edge_comes_in_on_the_other_side() {
        let mut square = Square::new(SMALL);
        let fall = Fall {
            at: [0.0, WIDTH / 2.0],
            along: [1.0, 0.0],
            half: [100.0, 50.0],
        };
        square.fall(fall, |_| Some((1.0, CRUMB)));
        let row = &square.heights[SMALL * SMALL / 2..][..SMALL];
        assert_eq!([row[0], row[SMALL - 1], row[SMALL / 2]], [1.0, 1.0, 0.0]);
    }
}
