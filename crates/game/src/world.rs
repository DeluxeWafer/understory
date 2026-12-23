//! Making the ground on other threads, while the window already responds.

use std::{thread::JoinHandle, time::Instant};

use render::Ground;
use sim::{HeightMap, Hills};

use crate::fly_camera::WORLD_METRES;

/// Enough tiles to cover the world. The last ones stick out by 104 m, so there
/// is still ground past the place where the player is stopped.
pub const WORLD_TILES: u32 = (WORLD_METRES as u32).div_ceil(ecs::TILE_SIZE as u32);

/// How many heights the ground has along each side.
pub const GROUND_SIDE: usize = HeightMap::side_for(WORLD_TILES);

/// The most CPU cores that background work may use.
pub const BACKGROUND_THREADS: usize = 2;

pub enum World {
    Growing(JoinHandle<HeightMap>),
    Ready(HeightMap),
    /// Only while going from one to the other.
    Changing,
}

impl World {
    pub fn start(seed: u64, hills: Hills) -> Self {
        Self::Growing(std::thread::spawn(move || {
            let start = Instant::now();
            let map = HeightMap::generate(seed, &hills, WORLD_TILES, BACKGROUND_THREADS);
            let [lowest, highest] = map.range();
            log::info!(
                "ground ready after {:.2} s: seed {seed}, {lowest:.0} to {highest:.0} m high",
                start.elapsed().as_secs_f32()
            );
            map
        }))
    }

    /// The ground, once it is ready.
    pub fn ground(&mut self) -> Option<&HeightMap> {
        if matches!(self, Self::Growing(thread) if thread.is_finished())
            && let Self::Growing(thread) = std::mem::replace(self, Self::Changing)
        {
            *self = Self::Ready(thread.join().expect("making the ground failed"));
        }
        match self {
            Self::Ready(map) => Some(map),
            _ => None,
        }
    }
}

/// The same ground, as the renderer wants it.
pub fn for_renderer(map: &HeightMap) -> Ground<'_> {
    Ground {
        heights: map.heights(),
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
