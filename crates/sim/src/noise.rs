//! Smooth random hills from a seed.
//!
//! All the maths uses whole numbers. They give the same result on every
//! machine, so the same seed always gives the same world. Fractions are stored
//! as fixed point: a whole number that counts small steps. "Q16" below means
//! steps of 1/65536 (2 to the power of 16).

use std::ops::Range;

/// Steps per metre in the heights this module returns. A power of two, so that
/// heights convert to f32 without rounding.
pub const STEPS_PER_METRE: i32 = 1024;

/// The most layers [`Hills`] can have.
const MAX_OCTAVES: usize = 12;

/// The shape of the hills, made by adding up layers of noise called octaves.
/// Each one has hills half as wide as the one before, and lower.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hills {
    /// The width of the largest hills is 2 to this power, in metres. At most 16.
    pub widest_log2: u32,
    /// How strong the largest hills are, in metres. Real peaks reach about half
    /// of this above and below zero.
    pub strength: i32,
    /// How strong each octave is compared to the one before, in percent. Higher
    /// is rougher.
    pub roughness: i32,
    /// How many octaves to add up. The smallest is at least 1 m wide, so this
    /// is at most `widest_log2 + 1`, and at most 12.
    pub octaves: u32,
}

/// One layer of noise, ready to use.
#[derive(Clone, Copy, Default)]
struct Octave {
    width_log2: u32,
    strength: i64,
    /// Makes this octave different from the others.
    key: u64,
    /// Moves this octave sideways, in metres. Noise is always 0 at the corners
    /// of its cells, and without this the corners would line up.
    shift: [i32; 2],
}

/// Hills for one seed.
pub struct Noise {
    octaves: [Octave; MAX_OCTAVES],
    count: usize,
}

impl Noise {
    /// Panics if `hills` is outside the limits given at its fields.
    pub fn new(seed: u64, hills: &Hills) -> Self {
        let count = hills.octaves as usize;
        assert!(count <= MAX_OCTAVES && hills.widest_log2 <= 16);
        assert!(hills.octaves <= hills.widest_log2 + 1);
        let mut octaves = [Octave::default(); MAX_OCTAVES];
        let mut strength = i64::from(hills.strength) * i64::from(STEPS_PER_METRE);
        for (index, octave) in octaves[..count].iter_mut().enumerate() {
            let key = scramble(seed ^ scramble(index as u64 + 1));
            let shift = scramble(key);
            *octave = Octave {
                width_log2: hills.widest_log2 - index as u32,
                strength,
                key,
                shift: [(shift & 0xF_FFFF) as i32, (shift >> 32 & 0xF_FFFF) as i32],
            };
            strength = strength * i64::from(hills.roughness) / 100;
        }
        Self { octaves, count }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// How many octaves have hills at least this wide. Those come first.
    pub fn octaves_wider_than(&self, metres: i32) -> usize {
        self.octaves[..self.count]
            .iter()
            .filter(|octave| 1 << octave.width_log2 >= metres)
            .count()
    }

    /// The height at a whole metre, in steps of 1 / [`STEPS_PER_METRE`] m.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        self.height_of(0..self.count, x, z)
    }

    /// The same, but only for some of the octaves.
    pub fn height_of(&self, octaves: Range<usize>, x: i32, z: i32) -> i32 {
        let sum: i64 = self.octaves[octaves]
            .iter()
            .map(|octave| octave.strength * i64::from(octave.value(x, z)))
            .sum();
        (sum >> 28) as i32
    }
}

impl Octave {
    /// Gradient noise, between about -0.7 and 0.7, in Q28.
    ///
    /// The world is divided into square cells. Every cell corner has a slope in
    /// a random direction, passing through height 0 at the corner. The height
    /// inside a cell is a smooth blend of its four corners' slopes.
    fn value(&self, x: i32, z: i32) -> i32 {
        let x = x.wrapping_add(self.shift[0]);
        let z = z.wrapping_add(self.shift[1]);
        let (cell_x, cell_z) = (x >> self.width_log2, z >> self.width_log2);
        // How far into the cell, from 0 to 1 in Q16.
        let inside =
            |metres: i32| (metres & ((1 << self.width_log2) - 1)) << (16 - self.width_log2);
        let (u, v) = (inside(x), inside(z));

        let corner = |right: i32, down: i32| {
            let place = u64::from(cell_x.wrapping_add(right) as u32)
                | u64::from(cell_z.wrapping_add(down) as u32) << 32;
            let [slope_x, slope_z] = DIRECTIONS[(scramble(self.key ^ place) >> 60) as usize];
            slope_x * (u - (right << 16)) + slope_z * (v - (down << 16))
        };
        let (blend_u, blend_v) = (smooth(u), smooth(v));
        let far = mix(corner(0, 0), corner(1, 0), blend_u);
        let near = mix(corner(0, 1), corner(1, 1), blend_u);
        mix(far, near, blend_v)
    }
}

/// Sixteen directions around a circle, each 1 long in Q12.
const DIRECTIONS: [[i32; 2]; 16] = [
    [4096, 0],
    [3784, 1567],
    [2896, 2896],
    [1567, 3784],
    [0, 4096],
    [-1567, 3784],
    [-2896, 2896],
    [-3784, 1567],
    [-4096, 0],
    [-3784, -1567],
    [-2896, -2896],
    [-1567, -3784],
    [0, -4096],
    [1567, -3784],
    [2896, -2896],
    [3784, -1567],
];

/// Turns 0 to 1 (Q16) into 0 to 1 (Q30) along an S-curve that is flat at both
/// ends, so that hills continue from cell to cell without a crease:
/// t * t * t * (6 * t * t - 15 * t + 10).
fn smooth(t: i32) -> i64 {
    let t = i64::from(t);
    let cube = (t * t * t) >> 18; // Q30
    let rest = 6 * t * t - ((15 * t) << 16) + (10 << 32); // Q32
    (cube * rest) >> 32
}

/// Goes from `a` to `b` as `blend` goes from 0 to 1 (Q30).
fn mix(a: i32, b: i32, blend: i64) -> i32 {
    a + ((i64::from(b - a) * blend) >> 30) as i32
}

/// Turns a number into a random-looking one, always the same for the same
/// input. These are the last steps of the public-domain SplitMix64 generator.
fn scramble(number: u64) -> u64 {
    let number = (number ^ (number >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let number = (number ^ (number >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    number ^ (number >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HILLS: Hills = Hills {
        widest_log2: 12,
        strength: 500,
        roughness: 50,
        octaves: 8,
    };

    #[test]
    fn curve_climbs_from_0_to_1() {
        assert_eq!(smooth(0), 0);
        assert_eq!(smooth(1 << 15), 1 << 29);
        assert_eq!(smooth(1 << 16), 1 << 30);
        // Rounding makes the flat ends wobble by 1 step of Q30, far below the
        // steps that heights are stored in.
        assert!((1..=1 << 16).all(|t| smooth(t) >= smooth(t - 1) - 1));
    }

    #[test]
    fn another_seed_gives_other_hills() {
        let [a, b] = [1, 2].map(|seed| Noise::new(seed, &HILLS));
        let same = (0..1000).filter(|x| a.height(x * 15, 77) == b.height(x * 15, 77));
        assert!(same.count() < 10);
    }

    #[test]
    fn ground_has_no_steps() {
        let noise = Noise::new(3, &HILLS);
        for x in 0..20_000 {
            // Crosses the cell edges of every octave.
            let climb = noise.height(x + 1, 5000) - noise.height(x, 5000);
            assert!(climb.abs() < 3 * STEPS_PER_METRE, "{climb} at {x}");
        }
    }

    #[test]
    fn heights_vary_but_stay_within_reach() {
        let noise = Noise::new(4, &HILLS);
        let heights = (0..150 * 150).map(|i| noise.height(i % 150 * 100, i / 150 * 100));
        let (low, high) = heights.fold((0, 0), |(low, high), h| (h.min(low), h.max(high)));
        let metres = |height: i32| height / STEPS_PER_METRE;
        assert!((-500..-100).contains(&metres(low)), "{}", metres(low));
        assert!((100..500).contains(&metres(high)), "{}", metres(high));
    }
}
