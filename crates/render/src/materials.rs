//! What things are made of: pictures of bark, twigs and leaves, and the numbers that corners
//! use to choose one.

/// What tree meshes are made of: pictures of bark, twigs and so on. They repeat
/// endlessly in both directions.
#[derive(Clone, Copy)]
pub struct Materials<'a> {
    /// The square root of the colour, and 255 where there is anything, or else
    /// 0. At least two images.
    pub images: &'a [Vec<[u8; 4]>],
    /// All are squares with this many pixels along each side.
    pub side: usize,
    /// Bark that is too large for that: taller than wide, and without holes.
    /// Corners with a `material` of [`GROWN_BARK`] or more use these.
    ///
    /// Things on the ground have no such bark, but can have large pictures of leaves here,
    /// with holes. Then every second image says how the surface of the one before lies: see
    /// [`slope_pixel`]. Only the near meshes may use them.
    pub barks: &'a [Vec<[u8; 4]>],
    /// How wide and tall those are.
    pub bark_size: [usize; 2],
    /// How many of the images, at the end, are for the small cards of shared branches, where
    /// noise chooses the pixels from far away.
    pub small_cards: usize,
    /// How many of the images, right before those, come in pairs: wood without holes, and after each
    /// one its normal map. Red and green of that are the last and the second number of
    /// [`slope_pixel`]. Only things on the ground may have them.
    pub bumpy: usize,
}

impl Materials<'_> {
    /// Whether `barks` are leaves with holes.
    pub(crate) fn has_large_leaves(&self) -> bool {
        have_holes(self.barks)
    }
}

pub(crate) fn have_holes(images: &[Vec<[u8; 4]>]) -> bool {
    images.iter().flatten().any(|pixel| pixel[3] < 255)
}

/// The steepest slope that [`slope_pixel`] can store. Must match trees.wgsl.
const STEEPEST_LEAF: f32 = 1.5;

/// A pixel of a normal map: how far a surface leans to the right and down the picture, for
/// each metre that it faces up from it. Green and the last number keep most detail when they
/// are compressed. Blue has how much the surface shines, from 0 to 1. It is the same
/// for a whole leaf, so it takes nothing away from the others. Red is empty.
pub fn slope_pixel(slope: [f32; 2], shine: f32) -> [u8; 4] {
    let [right, down] =
        slope.map(|part| (128.0 + (part / STEEPEST_LEAF).clamp(-1.0, 1.0) * 127.0).round() as u8);
    [
        0,
        down,
        (shine.clamp(0.0, 1.0) * 255.0).round() as u8,
        right,
    ]
}

/// Metres of trunk until bark in [`Materials::barks`] repeats.
pub const BARK_TALL: f32 = 8.0;

/// The number of the first bark in [`Materials::barks`]. Must match trees.wgsl.
pub const GROWN_BARK: u8 = 128;

/// A `material` that is no image: it looks like the ground at the same place. How much more
/// litter lies there is in the first number of `uv`. Must match trees.wgsl.
pub const GROUND: u8 = 127;

/// Barks of one trunk follow each other, from young to old. The `moment` of its
/// corners, times this, says how many barks after the first one it has there, and
/// anything between two is a blend. Must match trees.wgsl.
pub const BARK_STEPS: f32 = 16.0;

/// Less than this much of a bark isn't there. Must match trees.wgsl.
pub(crate) const ALMOST_NONE: f32 = 0.001;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_has_the_same_numbers() {
        let shader = include_str!("trees.wgsl");
        for (name, expected) in [
            ("STEEPEST_LEAF", STEEPEST_LEAF),
            ("GROWN_BARK", f32::from(GROWN_BARK)),
            ("GROUND", f32::from(GROUND)),
            ("BARK_STEPS", BARK_STEPS),
        ] {
            assert_eq!(crate::tests::constant(shader, name), expected, "{name}");
        }
        assert!(shader.contains(&format!("if part < {ALMOST_NONE:?} {{")));
    }
}
