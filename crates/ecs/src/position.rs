//! Where things are in the world.
//!
//! An f32 holds about 7 digits. 15 km from the origin, that leaves steps of
//! about a millimetre, which makes nearby objects shake as the camera moves. So
//! the world is divided into square tiles, and a position is a tile plus an
//! offset inside it. The offset stays small, and therefore exact, everywhere.

use bevy_ecs::component::Component;

/// The length of a tile's sides in metres. A power of two, because f32 can
/// divide and multiply by those without rounding.
pub const TILE_SIZE: f32 = 256.0;

/// A place in the world, always with x and z of `local` inside the tile: at
/// least 0 and less than [`TILE_SIZE`]. That way each place has only one
/// spelling, so positions can be compared.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldPosition {
    /// Counts tiles along x and z.
    tile: [i32; 2],
    /// Metres from the tile's corner. Height (y) has no tiles and is measured
    /// from the world's zero height.
    local: [f32; 3],
}

impl WorldPosition {
    pub const ORIGIN: Self = Self {
        tile: [0; 2],
        local: [0.0; 3],
    };

    /// `local` may lie outside the tile, even far outside.
    pub fn new(tile: [i32; 2], local: [f32; 3]) -> Self {
        let [x, y, z] = local;
        let (tile_x, x) = carry(tile[0], x);
        let (tile_z, z) = carry(tile[1], z);
        Self {
            tile: [tile_x, tile_z],
            local: [x, y, z],
        }
    }

    /// From whole metres, which are exact at any distance.
    pub fn from_metres(x: i32, height: f32, z: i32) -> Self {
        let size = TILE_SIZE as i32;
        Self {
            tile: [x.div_euclid(size), z.div_euclid(size)],
            local: [x.rem_euclid(size) as f32, height, z.rem_euclid(size) as f32],
        }
    }

    pub fn tile(&self) -> [i32; 2] {
        self.tile
    }

    pub fn local(&self) -> [f32; 3] {
        self.local
    }

    /// Moves by `offset` metres, into another tile if needed.
    pub fn translated(&self, offset: [f32; 3]) -> Self {
        Self::new(
            self.tile,
            std::array::from_fn(|axis| self.local[axis] + offset[axis]),
        )
    }

    /// The nearest place with x and z between 0 and `limit` metres.
    pub fn clamped(&self, limit: i32) -> Self {
        let last = Self::from_metres(limit, 0.0, limit);
        let clamp = |tile: i32, local: f32, last_tile: i32, last_local: f32| {
            if tile < 0 {
                (0, 0.0)
            } else if (tile, local) > (last_tile, last_local) {
                (last_tile, last_local)
            } else {
                (tile, local)
            }
        };
        let [x, y, z] = self.local;
        let (tile_x, x) = clamp(self.tile[0], x, last.tile[0], last.local[0]);
        let (tile_z, z) = clamp(self.tile[1], z, last.tile[1], last.local[2]);
        Self {
            tile: [tile_x, tile_z],
            local: [x, y, z],
        }
    }

    /// The same x and z at another height.
    pub fn at_height(&self, height: f32) -> Self {
        let [x, _, z] = self.local;
        Self {
            tile: self.tile,
            local: [x, height, z],
        }
    }

    /// The offset in metres from `origin` to this position. With the camera as
    /// `origin`, this is what the GPU gets: numbers that are small, and so
    /// precise, for everything near the camera.
    pub fn relative_to(&self, origin: &WorldPosition) -> [f32; 3] {
        // i64, because the difference between two i32 may not fit in an i32.
        let tiles = |axis: usize| {
            (i64::from(self.tile[axis]) - i64::from(origin.tile[axis])) as f32 * TILE_SIZE
        };
        let local = |axis: usize| self.local[axis] - origin.local[axis];
        [tiles(0) + local(0), local(1), tiles(1) + local(2)]
    }

    /// Metres from the world's origin, for showing to people. f64 has room for
    /// all the digits. Don't use this for drawing.
    pub fn metres(&self) -> [f64; 3] {
        let [x, y, z] = self.local.map(f64::from);
        let start = |tile: i32| f64::from(tile) * f64::from(TILE_SIZE);
        [start(self.tile[0]) + x, y, start(self.tile[1]) + z]
    }

    /// How far x and z are past the last multiple of `period` metres. Lets a
    /// pattern that repeats across the world be drawn without large numbers.
    pub fn phase(&self, period: u32) -> [f32; 2] {
        let phase = |tile: i32, local: f32| {
            // Whole numbers don't round, so this stays exact for any tile.
            let start = i64::from(tile) * TILE_SIZE as i64;
            (start.rem_euclid(i64::from(period)) as f32 + local) % period as f32
        };
        [
            phase(self.tile[0], self.local[0]),
            phase(self.tile[1], self.local[2]),
        ]
    }
}

/// Moves whole tiles from `local` to `tile`.
fn carry(tile: i32, local: f32) -> (i32, f32) {
    let tiles = (local / TILE_SIZE).floor();
    let inside = local - tiles * TILE_SIZE;
    // A hair below zero, such as -0.000001, plus 256 rounds to 256 itself,
    // which belongs to the next tile.
    if inside >= TILE_SIZE {
        (tile + tiles as i32 + 1, 0.0)
    } else {
        (tile + tiles as i32, inside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The size of the largest world planned.
    const WORLD: i32 = 15_000;

    /// Two places on opposite sides of a tile edge can round differently, by up
    /// to this much. It is far below anything visible.
    const ROUNDING: f32 = 0.000_05;

    fn assert_close(a: [f32; 3], b: [f32; 3]) {
        let close = (0..3).all(|axis| (a[axis] - b[axis]).abs() <= ROUNDING);
        assert!(close, "{a:?} is not close to {b:?}");
    }

    #[test]
    fn crossing_a_tile_edge_changes_the_tile() {
        let start = WorldPosition::new([3, 7], [255.5, 2.0, 0.5]);
        let end = start.translated([1.0, 0.0, -1.0]);
        assert_eq!(end.tile(), [4, 6]);
        assert_eq!(end.local(), [0.5, 2.0, 255.5]);
        assert_eq!(end.translated([-1.0, 0.0, 1.0]), start, "and back again");
    }

    #[test]
    fn tiles_continue_below_zero() {
        let position = WorldPosition::default().translated([-0.25, 0.0, -600.0]);
        assert_eq!(position.tile(), [-1, -3]);
        assert_eq!(position.local(), [255.75, 0.0, 168.0]);
        assert_eq!(position.metres(), [-0.25, 0.0, -600.0]);
    }

    #[test]
    fn a_tile_edge_belongs_to_the_next_tile_only() {
        let edge = WorldPosition::new([0, 0], [TILE_SIZE, 0.0, -TILE_SIZE]);
        assert_eq!(edge, WorldPosition::new([1, -1], [0.0; 3]));
    }

    #[test]
    fn offset_never_rounds_up_to_the_tile_size() {
        let position = WorldPosition::new([5, 5], [-1e-9, 0.0, -1e-9]);
        assert_eq!(position.tile(), [5, 5]);
        assert_eq!(position.local(), [0.0; 3]);
    }

    #[test]
    fn long_moves_cross_many_tiles() {
        let far = WorldPosition::default().translated([15_000.0, 0.0, 15_000.0]);
        assert_eq!(far, WorldPosition::from_metres(WORLD, 0.0, WORLD));
    }

    #[test]
    fn far_corner_is_as_precise_as_the_origin() {
        let near = WorldPosition::from_metres(0, 1.7, 0);
        let far = WorldPosition::from_metres(WORLD, 1.7, WORLD);
        assert_eq!(far.tile(), [58, 58]);
        assert_eq!(far.metres()[0], 15_000.0);
        // A tenth of a millimetre still counts there. One plain f32 loses it.
        let step = [0.0001, 0.0, 0.0001];
        assert_close(far.translated(step).relative_to(&far), step);
        assert_ne!(far.translated(step), far);
        assert_eq!(15_000.0_f32 + 0.0001, 15_000.0);
        // The same objects around the camera give the same numbers.
        for offset in [[0.3, -1.0, 2.7], [-90.1, 5.0, 130.2], [250.0, 0.0, -250.0]] {
            assert_close(near.translated(offset).relative_to(&near), offset);
            assert_close(far.translated(offset).relative_to(&far), offset);
        }
    }

    #[test]
    fn relative_offset_is_smooth_across_a_tile_edge() {
        let object = WorldPosition::new([58, 58], [0.5, 0.0, 10.0]);
        let start = WorldPosition::new([57, 58], [255.0, 0.0, 10.0]);
        for step in 0..=200 {
            let moved = step as f32 * 0.01;
            let camera = start.translated([moved, 0.0, 0.0]);
            assert_eq!(camera.tile()[0], if step < 100 { 57 } else { 58 });
            assert_close(object.relative_to(&camera), [1.5 - moved, 0.0, 0.0]);
        }
    }

    #[test]
    fn relative_offset_spans_the_whole_world() {
        let origin = WorldPosition::default();
        let corner = WorldPosition::from_metres(WORLD, 0.0, WORLD);
        assert_eq!(corner.relative_to(&origin), [15_000.0, 0.0, 15_000.0]);
        assert_eq!(origin.relative_to(&corner), [-15_000.0, 0.0, -15_000.0]);
        // The most extreme tiles must not overflow.
        let first = WorldPosition::new([i32::MIN, 0], [0.0; 3]);
        let last = WorldPosition::new([i32::MAX, 0], [0.0; 3]);
        assert!(last.relative_to(&first)[0] > 1e12);
    }

    #[test]
    fn clamping_stops_at_the_edges_and_changes_nothing_inside() {
        let corner = WorldPosition::from_metres(WORLD, 3.0, WORLD);
        let origin = WorldPosition::from_metres(0, 3.0, 0);
        assert_eq!(corner.clamped(WORLD), corner);
        assert_eq!(origin.clamped(WORLD), origin);
        // The last tile sticks out: 15,000 m is in the middle of it.
        assert_eq!(corner.translated([0.5, 0.0, 9e3]).clamped(WORLD), corner);
        assert_eq!(origin.translated([-0.5, 0.0, -9e3]).clamped(WORLD), origin);
        let inside = WorldPosition::from_metres(14_999, -8.0, 1);
        assert_eq!(inside.clamped(WORLD), inside);
    }

    #[test]
    fn phase_repeats_across_tiles() {
        // 15,000 is a multiple of 100, although tile 58 starts at 14,848.
        let corner = WorldPosition::from_metres(WORLD, 0.0, WORLD);
        assert_eq!(corner.phase(100), [0.0, 0.0]);
        let west = corner.translated([-0.25, 0.0, 12.5]);
        assert_eq!(west.phase(100), [99.75, 12.5]);
        let negative = WorldPosition::default().translated([-30.0, 0.0, -130.0]);
        assert_eq!(negative.phase(100), [70.0, 70.0]);
    }

    #[test]
    fn same_moves_give_identical_bits() {
        // Recorded results, so that two machines are compared with each other
        // and not only with themselves.
        let mut position = WorldPosition::from_metres(WORLD, 1.7, WORLD);
        for step in 0..10_000 {
            let step = step as f32;
            position = position.translated([0.37, 0.001, -0.013 * step % 1.9]);
        }
        let bits = position.local().map(f32::to_bits);
        assert_eq!(
            (position.tile(), bits),
            ([73, 21], [1094693217, 1094399899, 1126169229])
        );
    }
}
