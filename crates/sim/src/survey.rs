//! Measured heights of a real place.

use crate::{erosion::CELL, noise::STEPS_PER_METRE};

/// Heights in the file are in steps of this many of our own: 1/16 m.
const STEP: i32 = STEPS_PER_METRE / 16;

/// Measured heights on a square grid, [`CELL`] metres apart.
pub struct Survey {
    side: usize,
    heights: Vec<u16>,
}

impl Survey {
    /// Reads a file made by `tools/baker`. Returns `None` if it isn't a square.
    pub fn read(file: &[u8]) -> Option<Self> {
        let (pairs, rest) = file.as_chunks();
        let side = pairs.len().isqrt();
        let is_square = side * side == pairs.len() && side > 1 && rest.is_empty();
        is_square.then(|| Self {
            side,
            heights: pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect(),
        })
    }

    /// The length of each side.
    pub fn metres(&self) -> i32 {
        (self.side as i32 - 1) * CELL
    }

    /// The height at a place in metres, both multiples of [`CELL`]. In steps of
    /// 1 / [`STEPS_PER_METRE`] m.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        let (column, row) = ((x / CELL) as usize, (z / CELL) as usize);
        i32::from(self.heights[row * self.side + column]) * STEP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_read_row_after_row() {
        let file: Vec<u8> = (0..9_u16).flat_map(|i| (i * 16).to_le_bytes()).collect();
        let survey = Survey::read(&file).unwrap();
        assert_eq!(survey.metres(), 2 * CELL);
        assert_eq!(survey.height(2 * CELL, 0), 2 * STEPS_PER_METRE);
        assert_eq!(survey.height(CELL, 2 * CELL), 7 * STEPS_PER_METRE);
    }

    #[test]
    fn files_that_are_not_square_are_refused() {
        for bytes in [0, 2, 16, 17, 19] {
            assert!(Survey::read(&vec![0; bytes]).is_none(), "{bytes}");
        }
    }
}
