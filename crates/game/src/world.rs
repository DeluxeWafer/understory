//! Making the ground on other threads, while the window already responds.

use std::{thread::JoinHandle, time::Instant};

use render::Ground;
use sim::{Erosion, HeightMap, Hills};

use crate::fly_camera::WORLD_METRES;

/// Enough tiles to cover the world. The last ones stick out by 104 m, so there
/// is still ground past the place where the player is stopped.
pub const WORLD_TILES: u32 = (WORLD_METRES as u32).div_ceil(ecs::TILE_SIZE as u32);

/// How many heights the ground has along each side.
pub const GROUND_SIDE: usize = HeightMap::side_for(WORLD_TILES);

/// The most CPU cores that background work may use.
pub const BACKGROUND_THREADS: usize = 2;

/// The finished ground.
pub struct Land {
    pub map: HeightMap,
    /// The same, averaged for the renderer. See [`render::coarser_heights`].
    coarser: Vec<Vec<f32>>,
    /// How long it took to make.
    pub seconds: f32,
}

pub enum World {
    Growing(JoinHandle<Land>),
    Ready(Land),
    /// Only while going from one to the other.
    Changing,
}

impl World {
    pub fn start(seed: u64, hills: Hills, erosion: Erosion) -> Self {
        Self::Growing(std::thread::spawn(move || {
            let start = Instant::now();
            let map = make(seed, &hills, &erosion);
            let [lowest, highest] = map.range();
            let coarser = render::coarser_heights(map.heights(), map.side());
            let seconds = start.elapsed().as_secs_f32();
            log::info!(
                "ground ready after {seconds:.2} s: seed {seed}, {lowest:.0} to {highest:.0} m high"
            );
            Land {
                map,
                coarser,
                seconds,
            }
        }))
    }

    /// The ground, once it is ready.
    pub fn land(&mut self) -> Option<&Land> {
        if matches!(self, Self::Growing(thread) if thread.is_finished())
            && let Self::Growing(thread) = std::mem::replace(self, Self::Changing)
        {
            *self = Self::Ready(thread.join().expect("making the ground failed"));
        }
        match self {
            Self::Ready(land) => Some(land),
            _ => None,
        }
    }
}

/// Makes the whole ground. Always the same for the same input.
pub fn make(seed: u64, hills: &Hills, erosion: &Erosion) -> HeightMap {
    HeightMap::generate_eroded(seed, hills, erosion, WORLD_TILES, BACKGROUND_THREADS)
}

/// The same ground, as the renderer wants it.
pub fn for_renderer(land: &Land) -> Ground<'_> {
    let map = &land.map;
    Ground {
        heights: map.heights(),
        coarser: &land.coarser,
        side: map.side(),
        spacing: sim::SPACING,
        range: map.range(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_reach_past_where_the_player_stops() {
        assert_eq!(WORLD_TILES, 59);
        assert_eq!(
            WORLD_TILES * ecs::TILE_SIZE as u32 - WORLD_METRES as u32,
            104
        );
    }
}
