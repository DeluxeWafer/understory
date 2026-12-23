//! The height of the ground everywhere in the world.

use ecs::{TILE_SIZE, WorldPosition};
use jobs::Pool;

use crate::{
    erosion::{self, Erosion},
    noise::{Hills, Noise, STEPS_PER_METRE},
    survey::Survey,
};

/// Metres between neighbouring heights.
pub const SPACING: i32 = 4;

/// Heights along one side of a tile, not counting the next tile's first one.
const PER_TILE: i32 = TILE_SIZE as i32 / SPACING;

/// How many rows a thread makes at a time. Few enough that all threads finish at
/// about the same time.
const ROWS_EACH: usize = 64;

/// Heights on a square grid, [`SPACING`] metres apart, covering tiles from
/// (0, 0) up.
pub struct HeightMap {
    /// Metres. Row after row: x changes fastest, then z.
    heights: Vec<f32>,
    side: usize,
    lowest: f32,
    highest: f32,
}

impl HeightMap {
    /// How many heights there are along each side of a world of `tiles` x
    /// `tiles`.
    pub const fn side_for(tiles: u32) -> usize {
        tiles as usize * PER_TILE as usize + 1
    }

    /// Makes the ground of a real place, as big as `survey`. First erosion wears
    /// it down, then `bumps` adds detail that is too small for the survey. The
    /// bumps depend on `seed`.
    ///
    /// The erosion runs on one CPU thread and the rest on all of `pool`. The
    /// result doesn't depend on how many it has.
    pub fn from_survey(
        survey: &Survey,
        erosion: &Erosion,
        seed: u64,
        bumps: &Hills,
        pool: &Pool,
    ) -> Self {
        let tile = TILE_SIZE as i32;
        assert_eq!(survey.metres() % tile, 0, "the survey must fill its tiles");
        let noise = Noise::new(seed, bumps);
        let eroded = erosion::erode(erosion, survey.metres(), |x, z| survey.height(x, z));
        let tiles = (survey.metres() / tile) as u32;
        Self::from_rows(tiles, pool, |z, row| {
            eroded.finer_row(z, row, |x| {
                noise.height(x as i32 * SPACING, z as i32 * SPACING)
            });
        })
    }

    /// Makes a world of `tiles` x `tiles` with hills straight from the noise,
    /// using all threads of `pool`. The result doesn't depend on their number.
    pub fn generate(seed: u64, hills: &Hills, tiles: u32, pool: &Pool) -> Self {
        let noise = Noise::new(seed, hills);
        Self::from_rows(tiles, pool, |z, row| {
            for (x, height) in row.iter_mut().enumerate() {
                *height = noise.height(x as i32 * SPACING, z as i32 * SPACING);
            }
        })
    }

    /// `fill` gets the number of a row and fills it, in steps of
    /// 1 / [`STEPS_PER_METRE`] m. Rows are filled in any order.
    fn from_rows(tiles: u32, pool: &Pool, fill: impl Fn(usize, &mut [i32]) + Sync) -> Self {
        let side = Self::side_for(tiles);
        let mut heights = vec![0.0; side * side];
        pool.for_each_chunk(&mut heights, ROWS_EACH * side, |part, rows| {
            let mut steps = vec![0; side];
            for (index, row) in rows.chunks_mut(side).enumerate() {
                fill(part * ROWS_EACH + index, &mut steps);
                for (height, steps) in row.iter_mut().zip(&steps) {
                    // Exact: f32 holds whole numbers up to 16 million, and
                    // dividing by a power of two doesn't round.
                    *height = *steps as f32 / STEPS_PER_METRE as f32;
                }
            }
        });
        let lowest = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let highest = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        Self {
            heights,
            side,
            lowest,
            highest,
        }
    }

    /// All heights in metres, row after row: x changes fastest, then z.
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// How many heights there are along each side.
    pub fn side(&self) -> usize {
        self.side
    }

    /// The lowest and highest point in metres.
    pub fn range(&self) -> [f32; 2] {
        [self.lowest, self.highest]
    }

    /// One number that changes if any bit of any height does (FNV-1a). Two
    /// machines with the same number have the same ground.
    pub fn hash(&self) -> u64 {
        self.heights
            .iter()
            .fold(0xCBF2_9CE4_8422_2325, |hash, height| {
                (hash ^ u64::from(height.to_bits())).wrapping_mul(0x100_0000_01B3)
            })
    }

    /// The place of the highest height, at ground level. If several are equally
    /// high, the first one.
    pub fn highest_point(&self) -> WorldPosition {
        let index = self
            .heights
            .iter()
            .position(|height| *height == self.highest)
            .unwrap_or(0);
        let metres = |steps: usize| steps as i32 * SPACING;
        WorldPosition::from_metres(
            metres(index % self.side),
            self.highest,
            metres(index / self.side),
        )
    }

    /// The height of the ground at the position's x and z. Beyond the edge of
    /// the map, the height at the edge.
    pub fn height_at(&self, position: &WorldPosition) -> f32 {
        let [tile_x, tile_z] = position.tile();
        let [local_x, _, local_z] = position.local();
        let (x, right) = self.locate(tile_x, local_x);
        let (z, down) = self.locate(tile_z, local_z);
        let height = |x: usize, z: usize| self.heights[z * self.side + x];
        // Each square between four heights is drawn as two triangles, split
        // from its low-x, low-z corner to the opposite one. Following the same
        // two triangles gives exactly the ground that is on screen up close.
        let (start, end) = (height(x, z), height(x + 1, z + 1));
        if right > down {
            let corner = height(x + 1, z);
            start + (corner - start) * right + (end - corner) * down
        } else {
            let corner = height(x, z + 1);
            start + (corner - start) * down + (end - corner) * right
        }
    }

    /// The index of the last height before a place, and how far the place is
    /// towards the next one, from 0 to 1.
    fn locate(&self, tile: i32, local: f32) -> (usize, f32) {
        let steps = local / SPACING as f32;
        let index = i64::from(tile) * i64::from(PER_TILE) + steps as i64;
        let last = self.side as i64 - 2;
        if index < 0 {
            (0, 0.0)
        } else if index > last {
            (last as usize, 1.0)
        } else {
            (index as usize, steps.fract())
        }
    }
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

    fn threads(count: usize) -> Pool {
        Pool::new("test", count)
    }

    #[test]
    fn same_seed_gives_identical_heights_on_every_machine() {
        // Recorded on the reference PC, for the full-size world. If this fails
        // on another machine, the worlds differ. If it fails after a change to
        // the noise, every existing world has changed.
        let map = HeightMap::generate(42, &HILLS, 59, &threads(4));
        assert_eq!(map.side(), 3777);
        assert_eq!(map.hash(), 18051576907802940319);
    }

    const EROSION: Erosion = Erosion {
        strength: 14,
        steepest: 110,
    };

    #[test]
    fn erosion_gives_identical_heights_whatever_the_threads() {
        // Four tiles of made-up hills, as if they had been measured.
        let side = 4 * 256 / erosion::CELL + 1;
        let noise = Noise::new(3, &HILLS);
        let height = |i: i32| noise.height(i % side * erosion::CELL, i / side * erosion::CELL);
        let file: Vec<u8> = (0..side * side)
            .flat_map(|i| ((height(i) / 64 + 16_000) as u16).to_le_bytes())
            .collect();
        let survey = Survey::read(&file).unwrap();
        let bumps = Hills {
            widest_log2: 6,
            strength: 6,
            roughness: 50,
            octaves: 2,
        };
        let hash =
            |seed, n| HeightMap::from_survey(&survey, &EROSION, seed, &bumps, &threads(n)).hash();
        assert_eq!([1, 2, 5].map(|n| hash(9, n)), [hash(9, 3); 3]);
        assert_ne!(hash(9, 2), hash(10, 2));
    }

    #[test]
    fn hash_depends_on_the_seed() {
        let hash = |seed| HeightMap::generate(seed, &HILLS, 2, &threads(2)).hash();
        assert_eq!(hash(9), hash(9));
        assert_ne!(hash(9), hash(10));
    }

    #[test]
    fn highest_point_is_the_top_of_the_highest_hill() {
        let map = HeightMap::generate(5, &HILLS, 2, &threads(1));
        let top = map.highest_point();
        assert_eq!(top.local()[1], map.range()[1]);
        assert_eq!(map.height_at(&top), map.range()[1]);
    }

    #[test]
    fn number_of_threads_does_not_matter() {
        let sums = [1, 2, 3, 7].map(|n| HeightMap::generate(9, &HILLS, 2, &threads(n)).hash());
        assert_eq!(sums, [sums[0]; 4]);
    }

    #[test]
    fn height_at_a_grid_point_is_the_stored_one() {
        let map = HeightMap::generate(5, &HILLS, 2, &threads(1));
        for (x, z) in [
            (0, 0),
            (4, 0),
            (252, 256),
            (300, 128),
            (508, 508),
            (512, 512),
        ] {
            let stored = map.heights[(z / 4 * map.side as i32 + x / 4) as usize];
            assert_eq!(
                map.height_at(&WorldPosition::from_metres(x, 0.0, z)),
                stored
            );
        }
    }

    #[test]
    fn height_is_continuous_across_triangles_squares_and_tiles() {
        let map = HeightMap::generate(5, &HILLS, 2, &threads(1));
        let start = WorldPosition::from_metres(200, 0.0, 230);
        let height = |step: i32| {
            let step = step as f32 * 0.01;
            map.height_at(&start.translated([step, 0.0, step * 0.7]))
        };
        for step in 0..10_000 {
            assert!((height(step + 1) - height(step)).abs() < 0.05, "at {step}");
        }
    }

    #[test]
    fn beyond_the_edge_the_height_stays_that_of_the_edge() {
        let map = HeightMap::generate(5, &HILLS, 1, &threads(1));
        let at = |x, z| map.height_at(&WorldPosition::from_metres(x, 0.0, z));
        assert_eq!(at(-900, 100), at(0, 100));
        assert_eq!(at(100, 9000), at(100, 256));
        assert_eq!(at(9000, 9000), at(256, 256));
    }
}
