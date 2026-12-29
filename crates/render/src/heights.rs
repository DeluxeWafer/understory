//! The heights of the ground, and what is made from them once before anything is drawn:
//! coarser ones for far away, and which way the ground faces.

/// Heights covering a square of the world, starting at its origin.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    /// Metres. Row after row: x changes fastest, then z.
    pub heights: &'a [f32],
    /// Made from `heights` by [`coarser_heights`].
    pub coarser: &'a [Vec<f32>],
    /// Made from `heights` by [`normals`].
    pub normals: &'a [Vec<u32>],
    /// How many heights there are along each side.
    pub side: usize,
    /// Whole metres between neighbouring heights.
    pub spacing: i32,
    /// The lowest and highest point.
    pub range: [f32; 2],
    /// What grows on it. `None` to show no plants on far ground.
    pub plants: Option<&'a GroundPlants>,
}

/// The plants of every square patch of the ground. Far away, where none are drawn any more,
/// the ground has their colour in blobs.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundPlants {
    /// How many patches there are along each side. More than 1. They cover all of the ground.
    pub side: usize,
    /// Row after row, like the heights: the square root of the average colour, and which part
    /// of the ground is below them, from 0 to 255.
    pub large: Vec<[u8; 4]>,
    /// The same for low plants, but with how well they grow: see [`crate::low_plants`].
    pub low: Vec<[u8; 4]>,
}

/// Enough to see across a 15 km world from any place in it.
pub(crate) const LEVELS: u32 = 6;

/// Averaged heights for the coarser levels of detail, finest first. Each has
/// every second point of the one before.
///
/// Without averaging, narrow ridges would turn into saw teeth far away, where
/// some triangles hit the ridge and others miss it. Takes a while, so do it
/// once and not while drawing.
pub fn coarser_heights(heights: &[f32], side: usize) -> Vec<Vec<f32>> {
    let mut levels: Vec<Vec<f32>> = Vec::new();
    for level in 1..LEVELS {
        let finer = levels.last().map_or(heights, Vec::as_slice);
        levels.push(halve(finer, side_of(side, level - 1)));
    }
    levels
}

/// How many heights a level has along each side.
pub(crate) fn side_of(side: usize, level: u32) -> usize {
    ((side - 1) >> level) + 1
}

/// Keeps every second point, averaged with its neighbours: a quarter of each,
/// and half of the point itself. First along x, then along z.
fn halve(heights: &[f32], side: usize) -> Vec<f32> {
    let half = side_of(side, 1);
    let last = side - 1;
    let average = |values: &[f32], step: usize, offset: usize, at: usize| {
        let value = |at: usize| values[at * step + offset];
        // Past the edge, the ground counts as going on in a straight line. So
        // the edge itself doesn't move.
        if at == 0 || at == last {
            value(at)
        } else {
            value(at) * 0.5 + (value(at - 1) + value(at + 1)) * 0.25
        }
    };
    let narrow: Vec<f32> = heights
        .chunks_exact(side)
        .flat_map(|row| (0..half).map(move |x| average(row, 1, 0, x * 2)))
        .collect();
    (0..half * half)
        .map(|index| average(&narrow, half, index % half, index / half * 2))
        .collect()
}

/// How wide the textures are for ground with `side` heights along each side.
///
/// Each level of a texture is exactly half as wide as the one before, rounded
/// down. Some space at the end makes room for the extra point that every level of
/// the heights has.
pub(crate) fn texture_width(side: usize) -> usize {
    side.next_multiple_of(1 << LEVELS)
}

/// Which way the ground faces at every height, for its light, and then averages
/// for further away: each level has one for every 2 x 2 of the one before, as the
/// GPU expects. `spacing` is as in [`Ground`]. Takes a while, so do it once and
/// not while drawing.
///
/// These don't follow the mesh's levels of detail. Light can then show ridges
/// that are narrower than the triangles.
pub fn normals(heights: &[f32], side: usize, spacing: i32) -> Vec<Vec<u32>> {
    let width = texture_width(side);
    let last = side - 1;
    let up = 2.0 * spacing as f32;
    let mut finest = Vec::with_capacity(width * width);
    for z in 0..width {
        // Past the edge, the last ones are repeated.
        let z = z.min(last);
        let row = |z: usize| &heights[z * side..][..side];
        let (before, here, after) = (row(z.saturating_sub(1)), row(z), row((z + 1).min(last)));
        // Twice as steep at the edge, where one neighbour is missing.
        let edge = |at: usize| if at == 0 || at == last { 2.0 } else { 1.0 };
        let edge_z = edge(z);
        finest.extend((0..width).map(|x| {
            let x = x.min(last);
            let across = (here[x.saturating_sub(1)] - here[(x + 1).min(last)]) * edge(x);
            let along = (before[x] - after[x]) * edge_z;
            let scale = 511.0 / (across * across + up * up + along * along).sqrt();
            // Never below 0, so cutting off the fraction rounds to the nearest.
            pack([across, up, along].map(|part| (part * scale + 512.5) as i32))
        }));
    }
    let mut levels: Vec<Vec<u32>> = vec![finest];
    for level in 1..LEVELS {
        let finer = &levels[level as usize - 1];
        let width = width >> (level - 1);
        let mut averaged = Vec::with_capacity(finer.len() / 4);
        for rows in finer.chunks_exact(2 * width) {
            let (upper, lower) = rows.split_at(width);
            let pairs = upper
                .as_chunks::<2>()
                .0
                .iter()
                .zip(lower.as_chunks::<2>().0);
            averaged.extend(pairs.map(|([a, b], [c, d])| {
                let [a, b, c, d] = [*a, *b, *c, *d].map(unpack);
                pack(std::array::from_fn(|axis| {
                    (a[axis] + b[axis] + c[axis] + d[axis] + 2) / 4
                }))
            }));
        }
        levels.push(averaged);
    }
    levels
}

/// Three numbers from 0 to 1023 in 4 bytes: x, y and z, where 512 means 0 and
/// 1023 means 1. This is what `Rgb10a2Unorm` textures hold.
fn pack([x, y, z]: [i32; 3]) -> u32 {
    (x | y << 10 | z << 20) as u32
}

fn unpack(packed: u32) -> [i32; 3] {
    [0, 10, 20].map(|bits| (packed >> bits & 1023) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::SIDE;

    #[test]
    fn every_level_fits_its_part_of_the_texture() {
        let width = texture_width(SIDE);
        for level in 0..LEVELS {
            assert!(side_of(SIDE, level) <= width >> level, "{level}");
            assert_eq!((SIDE - 1) % (1 << level), 0, "ends on a point");
        }
    }

    #[test]
    fn coarser_heights_keep_slopes_and_flatten_saw_teeth() {
        let side = 65;
        let make = |height: fn(usize, usize) -> f32| {
            let heights: Vec<f32> = (0..side * side)
                .map(|i| height(i % side, i / side))
                .collect();
            coarser_heights(&heights, side)
        };
        let slope = make(|x, z| x as f32 * 2.0 - z as f32);
        let teeth = make(|x, z| if (x + z) % 2 == 0 { 1.0 } else { -1.0 });
        assert_eq!(slope.len(), LEVELS as usize - 1);
        for (index, (slope, teeth)) in slope.iter().zip(&teeth).enumerate() {
            let level = index as u32 + 1;
            let side = side_of(side, level);
            assert_eq!(slope.len(), side * side);
            for (index, height) in slope.iter().enumerate() {
                let (x, z) = ((index % side) << level, (index / side) << level);
                assert_eq!(*height, x as f32 * 2.0 - z as f32);
            }
            assert_eq!(teeth[side + 1], 0.0);
        }
    }

    fn direction(packed: u32) -> [f32; 3] {
        unpack(packed).map(|part| (part - 512) as f32 / 511.0)
    }

    #[test]
    fn normals_point_away_from_the_slope() {
        let side = 65;
        // 3 m up for every 4 m east, and 2 m for every 4 m north.
        let heights: Vec<f32> = (0..side * side)
            .map(|i| (i % side) as f32 * 3.0 - (i / side) as f32 * 2.0)
            .collect();
        let levels = normals(&heights, side, 4);
        assert_eq!(levels.len(), LEVELS as usize);
        let length = f32::sqrt(3.0 * 3.0 + 4.0 * 4.0 + 2.0 * 2.0);
        for (level, normals) in levels.iter().enumerate() {
            let width = texture_width(side) >> level;
            assert_eq!(normals.len(), width * width);
            // The same everywhere, up to and past the edges.
            for normal in normals {
                for (part, right) in direction(*normal).into_iter().zip([-3.0, 4.0, 2.0]) {
                    assert!((part - right / length).abs() < 0.003, "{part}");
                }
            }
        }
    }

    #[test]
    fn far_away_both_sides_of_a_ridge_become_flat_ground() {
        let side = 65;
        // Diagonal ridges, 8 points apart.
        let heights: Vec<f32> = (0..side * side)
            .map(|i: usize| ((i % side + i / side) % 8).abs_diff(4) as f32 * 4.0)
            .collect();
        let levels = normals(&heights, side, 4);
        let sideways = |level: usize| {
            let middle = (texture_width(side) >> level) / 4;
            direction(levels[level][middle * (texture_width(side) >> level) + middle])[0].abs()
        };
        let steepest = levels[0].iter().map(|normal| direction(*normal)[0].abs());
        assert!(steepest.fold(0.0, f32::max) > 0.5);
        assert!(sideways(3) < 0.01, "{}", sideways(3));
    }
}
