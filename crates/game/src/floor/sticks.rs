//! Single sticks that come to rest on the ground, on rocks and logs, and on the sticks below them.
//!
//! A map says for every 12.5 cm how high the things there reach. A stick is a stiff rod: it touches
//! that map on both sides of its middle, and then becomes part of it. So piles form where many come
//! down, and no two are alike.

/// Cells for each metre.
const PER_METRE: f32 = 8.0;

/// How high things reach above the ground around the camera.
pub(super) struct Relief {
    /// The first corner, in whole metres.
    first: [i32; 2],
    side: usize,
    /// In metres, row after row. 0 where nothing lies.
    tops: Vec<f32>,
}

impl Relief {
    /// For `reach` metres in every direction.
    pub fn new(around: [i32; 2], reach: i32) -> Self {
        let side = (2 * reach) as usize * PER_METRE as usize;
        Self {
            first: around.map(|at| at - reach),
            side,
            tops: vec![0.0; side * side],
        }
    }

    fn cell(&self, at: [f32; 2]) -> Option<[usize; 2]> {
        let cell = [0, 1].map(|axis| (at[axis] - self.first[axis] as f32) * PER_METRE);
        let is_inside = cell.iter().all(|at| (0.0..self.side as f32).contains(at));
        is_inside.then_some(cell.map(|at| at as usize))
    }

    /// How high things reach there above the ground.
    pub fn at(&self, at: [f32; 2]) -> f32 {
        self.cell(at)
            .map_or(0.0, |[x, z]| self.tops[z * self.side + x])
    }

    /// Something in the square between two corners. `top` is how high it reaches at a place, above
    /// the ground.
    pub fn put(&mut self, low: [f32; 2], high: [f32; 2], top: impl Fn([f32; 2]) -> f32) {
        let range = |axis: usize| {
            let cell = |at: f32| {
                let cell = (at - self.first[axis] as f32) * PER_METRE;
                cell.clamp(0.0, self.side as f32) as usize
            };
            cell(low[axis])..(cell(high[axis]) + 1).min(self.side)
        };
        let (columns, rows) = (range(0), range(1));
        for z in rows {
            for x in columns.clone() {
                let middle = [(x, 0), (z, 1)]
                    .map(|(cell, axis)| self.first[axis] as f32 + (cell as f32 + 0.5) / PER_METRE);
                let here = &mut self.tops[z * self.side + x];
                *here = here.max(top(middle));
            }
        }
    }

    /// The average of a square of 62 cm, of how much things there reach above `base`.
    pub fn above(&self, at: [f32; 2], base: f32) -> f32 {
        let Some([x, z]) = self.cell(at) else {
            return 0.0;
        };
        if ![x, z].iter().all(|at| (2..self.side - 3).contains(at)) {
            return 0.0;
        }
        let rows =
            (z - 2..=z + 2).map(|z| &self.tops[z * self.side + x - 2..=z * self.side + x + 2]);
        rows.flatten().map(|top| (top - base).max(0.0)).sum::<f32>() / 25.0
    }
}

/// How something stiff lies on `heights`, which are the same distance apart and have its middle at
/// `N / 2`: how high its middle is, and how much it rises from one of them to the next. It touches
/// one on each side of the middle.
pub(super) fn rest(heights: &[f32]) -> [f32; 2] {
    let middle = heights.len() / 2;
    let mut best = [f32::MIN, 0.0];
    for (left, low) in heights[..middle].iter().enumerate() {
        for (right, high) in heights.iter().enumerate().skip(middle + 1) {
            let rise = (high - low) / (right - left) as f32;
            let here = low + rise * (middle - left) as f32;
            if here > best[0] {
                best = [here, rise];
            }
        }
    }
    // Something under the middle: it lies on that, and leans like before.
    best[0] = best[0].max(heights[middle]);
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_touches_on_both_sides_of_its_middle() {
        assert_eq!(rest(&[0.0; 5]), [0.0, 0.0]);
        assert_eq!(rest(&[1.0, 0.0, 0.0, 0.0, 0.0]), [0.5, -0.25]);
        // It never goes through anything while something holds it on both sides.
        let heights = [0.1, 0.5, 0.2, 0.0, 0.3, 0.6, 0.0];
        let [middle, rise] = rest(&heights);
        for (at, height) in heights.iter().enumerate() {
            assert!(middle + rise * (at as f32 - 3.0) >= height - 1e-6);
        }
        assert_eq!(rest(&[0.0, 0.0, 1.0, 0.0, 0.0])[0], 1.0);
    }

    #[test]
    fn what_was_put_there_is_found_again() {
        let mut relief = Relief::new([100, 200], 8);
        relief.put([99.0, 199.0], [101.0, 201.0], |_| 0.5);
        assert_eq!(relief.at([100.3, 200.7]), 0.5);
        assert_eq!(relief.at([102.0, 200.0]), 0.0);
        assert_eq!(relief.at([500.0, 200.0]), 0.0);
        assert!((relief.above([100.0, 200.0], 0.2) - 0.3).abs() < 1e-6);
        // Over the edge of the map.
        relief.put([-50.0, 199.0], [101.0, 201.0], |_| 0.7);
        assert_eq!(relief.at([92.1, 200.0]), 0.7);
    }
}
