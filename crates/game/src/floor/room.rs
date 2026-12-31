//! Which things on the forest floor make room for which others. Trees come first, then rocks and
//! logs, then large plants. A thing only ever gives way to what is stronger, and it does so for
//! everything stronger that would like to stand there, whether that stays or not. So it is enough
//! to look at what is close, and the same things stay wherever the camera is.

use render::Tree;

use super::{SALAL_COVERS, kind, log_shape, plant_covers};

/// The outline of something from above: everything within `radius` of a line, in metres.
#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub ends: [[f32; 2]; 2],
    pub radius: f32,
}

impl Body {
    pub fn round(at: [f32; 2], radius: f32) -> Self {
        Self {
            ends: [at; 2],
            radius,
        }
    }

    /// The place on its line that is closest to another one.
    pub fn closest(&self, at: [f32; 2]) -> [f32; 2] {
        let [a, b] = self.ends;
        let along = [b[0] - a[0], b[1] - a[1]];
        let square = along[0] * along[0] + along[1] * along[1];
        let to = [at[0] - a[0], at[1] - a[1]];
        let part = (to[0] * along[0] + to[1] * along[1]) / square.max(1e-6);
        let part = part.clamp(0.0, 1.0);
        [a[0] + along[0] * part, a[1] + along[1] * part]
    }

    /// How far a place is from its line.
    pub fn away(&self, at: [f32; 2]) -> f32 {
        let [x, z] = self.closest(at);
        (x - at[0]).hypot(z - at[1])
    }

    /// How much room there is between two of them: less than 0 if they overlap.
    pub fn gap(&self, other: &Self) -> f32 {
        let side = |[a, b]: [[f32; 2]; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let splits = |line: [[f32; 2]; 2], ends: [[f32; 2]; 2]| {
            side(line, ends[0]) * side(line, ends[1]) < 0.0
        };
        let between = if splits(self.ends, other.ends) && splits(other.ends, self.ends) {
            0.0
        } else {
            let ours = self.ends.map(|at| other.away(at));
            let theirs = other.ends.map(|at| self.away(at));
            ours.into_iter().chain(theirs).fold(f32::MAX, f32::min)
        };
        between - self.radius - other.radius
    }
}

/// Bodies in squares of 4 m, so that those close to a place are found quickly.
pub(super) struct Bodies {
    first: [i32; 2],
    across: i32,
    squares: Vec<Vec<u32>>,
    pub all: Vec<Body>,
}

impl Bodies {
    const SIDE: f32 = 4.0;

    pub fn new(all: Vec<Body>, from: [i32; 2], to: [i32; 2]) -> Self {
        let square = |at: i32| at.div_euclid(Self::SIDE as i32);
        let [first, last] = [from.map(square), to.map(square)];
        let [across, down] = [0, 1].map(|axis| last[axis] - first[axis] + 1);
        let mut bodies = Self {
            first,
            across,
            squares: vec![Vec::new(); (across * down) as usize],
            all: Vec::new(),
        };
        for (number, body) in all.iter().enumerate() {
            let squares: Vec<_> = bodies.squares_of(body, 0.0).collect();
            for square in squares {
                bodies.squares[square].push(number as u32);
            }
        }
        bodies.all = all;
        bodies
    }

    fn squares_of(&self, body: &Body, more: f32) -> impl Iterator<Item = usize> + use<> {
        let down = self.squares.len() as i32 / self.across;
        let range = |axis: usize, count: i32| {
            let [a, b] = body.ends.map(|end| end[axis]);
            let square = |at: f32| (at / Self::SIDE).floor() as i32 - self.first[axis];
            let far = body.radius + more;
            square(a.min(b) - far).max(0)..=square(a.max(b) + far).min(count - 1)
        };
        let (columns, across) = (range(0, self.across), self.across);
        range(1, down).flat_map(move |z| columns.clone().map(move |x| (z * across + x) as usize))
    }

    /// The numbers of all that may be closer than `more` to another one. Some come twice.
    pub fn near(&self, body: &Body, more: f32) -> impl Iterator<Item = usize> + '_ {
        self.squares_of(body, more)
            .flat_map(|square| self.squares[square].iter().map(|number| *number as usize))
    }
}

/// Half of the thickness in metres from which on a piece of a log is as strong as a large log.
const THICK_PIECE: f32 = 0.32;

/// How much larger than its model something is.
pub(super) fn scale(thing: &Tree) -> f32 {
    (f32::from(thing.size) + 128.0) / 255.0
}

/// A line of `half` its length to both sides along the x axis of a thing.
pub(super) fn along(thing: &Tree, half: f32, radius: f32, turns: &[[f32; 2]; 64]) -> Body {
    let [x, z] = turns[usize::from(thing.turn) / 4];
    Body {
        ends: [-half, half].map(|far| [thing.at[0] + x * far, thing.at[1] + z * far]),
        radius,
    }
}

/// How high rocks are above the ground at their middle, before they are scaled, and `solid` says
/// how wide they are. From the models.
pub(super) fn rock_height(model: u8) -> f32 {
    match model {
        kind::STONE => 0.07,
        kind::MOSSY_STONE => 0.16,
        kind::BOULDER | kind::BASALT => 0.38,
        kind::MOSSY_BOULDER => 0.65,
        kind::COBBLES | kind::RUBBLE => 0.24,
        kind::OUTCROPS..kind::LOGS => [2.2, 3.4, 1.6][usize::from(model - kind::OUTCROPS)],
        _ => 0.0,
    }
}

/// Which rank a rock or a log has, from the strongest, and its outline. `None` for everything
/// else. Rubble may lie a little into each other, so outlines are smaller than the models.
pub(super) fn solid(thing: &Tree, turns: &[[f32; 2]; 64]) -> Option<(u8, Body)> {
    let size = scale(thing);
    let round = |radius: f32| Body::round(thing.at, radius * size);
    if let Some(log) = log_shape(thing.model) {
        let radius = log.radius * size;
        let is_thick = match thing.model {
            kind::PIECES.. => radius > THICK_PIECE,
            _ => thing.model >= kind::LARGE_LOGS,
        };
        // Outlines have round ends, and those of neighbours in a line mustn't overlap.
        let half = (log.half * size - radius).max(0.0);
        let body = along(thing, half, radius, turns);
        return Some((if is_thick { 1 } else { 2 }, body));
    }
    Some(match thing.model {
        kind::OUTCROPS..kind::LOGS => {
            let body = match thing.model - kind::OUTCROPS {
                0 => round(1.9),
                1 => round(1.4),
                // This one is long.
                _ => along(thing, 2.6 * size, 1.4 * size, turns),
            };
            (0, body)
        }
        // What leans on a trunk.
        kind::LEANING => (3, round(0.8)),
        thick if thick == kind::LEANING + 1 => (3, round(1.5)),
        kind::BOULDER | kind::BASALT => (4, round(0.55)),
        kind::MOSSY_BOULDER => (4, round(0.7)),
        kind::COBBLES => (4, round(0.8)),
        kind::RUBBLE => (4, round(1.1)),
        kind::STONE | kind::MOSSY_STONE => (5, round(0.17)),
        _ => return None,
    })
}

/// How far the leaves of a large plant reach, in metres. `None` for everything else, and for what
/// holds on to a trunk, a rock or a log.
pub(super) fn reach(thing: &Tree) -> Option<f32> {
    if matches!(
        thing.model,
        kind::HALF_FERN | kind::YOUNG_RED_HUCKLEBERRY | kind::OXALIS
    ) {
        return None;
    }
    let covers = plant_covers(thing.model)?;
    Some((covers as f32 / 100.0 / std::f32::consts::PI).sqrt() * scale(thing))
}

/// How close two large plants may stand, as a part of how far both reach together. In a thicket
/// they grow through each other.
pub(super) fn closeness(one: u8, other: u8) -> f32 {
    let is_dense = |model| {
        matches!(
            model,
            kind::SALAL_THICKET | kind::RHODODENDRON_THICKET | kind::SUN_FERN
        )
    };
    let is_salal = |model| SALAL_COVERS.iter().any(|form| form.0 == model);
    if one == other && is_dense(one) {
        0.4
    } else if is_salal(one) && is_salal(other) {
        0.55
    } else {
        0.7
    }
}

/// Mixes the place of a thing into a number, for which of two equals is stronger. Any order does,
/// as long as it is the same from everywhere.
pub(super) fn strength(at: [f32; 2]) -> u32 {
    let [x, z] = at.map(|at| (at * 16.0) as u32);
    let mixed = x.wrapping_mul(0x9E37_79B1) ^ z.wrapping_mul(0x85EB_CA77);
    (mixed ^ (mixed >> 15)).wrapping_mul(0xC2B2_AE3D)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_are_measured_between_outlines() {
        let log = Body {
            ends: [[0.0, 0.0], [10.0, 0.0]],
            radius: 0.5,
        };
        let stone = |x, z| Body::round([x, z], 0.25);
        assert_eq!(log.gap(&stone(4.0, 2.0)), 1.25);
        assert_eq!(log.gap(&stone(13.0, 0.0)), 2.25);
        let crossing = Body {
            ends: [[5.0, -4.0], [5.0, 4.0]],
            radius: 0.5,
        };
        assert_eq!(log.gap(&crossing), -1.0);
        assert_eq!(crossing.gap(&log), -1.0);
    }

    #[test]
    fn everything_close_is_found() {
        let all: Vec<_> = (0..900)
            .map(|index| Body::round([index % 30, index / 30].map(|at| at as f32 * 2.1), 0.7))
            .collect();
        let bodies = Bodies::new(all.clone(), [0; 2], [64; 2]);
        let long = Body {
            ends: [[3.0, 8.0], [40.0, 31.0]],
            radius: 0.4,
        };
        for (number, body) in all.iter().enumerate() {
            if long.gap(body) < 1.0 {
                assert!(bodies.near(&long, 1.0).any(|near| near == number));
            }
        }
    }
}
