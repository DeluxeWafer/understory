//! Making the ground on other threads, while the window already responds.

use std::{thread::JoinHandle, time::Instant};

use render::Ground;
use sim::{Erosion, HeightMap, Hills, Survey};

use crate::fly_camera::WORLD_METRES;

/// Enough tiles to cover the world. The last ones stick out by 104 m, so there
/// is still ground past the place where the player is stopped.
pub const WORLD_TILES: u32 = (WORLD_METRES as u32).div_ceil(ecs::TILE_SIZE as u32);

/// How many heights the ground has along each side.
pub const GROUND_SIDE: usize = HeightMap::side_for(WORLD_TILES);

/// The most CPU cores that background work may use.
pub const BACKGROUND_THREADS: usize = 2;

/// The land the world is based on: the Old Cascades around Bagby Hot Springs in
/// Oregon. Made by `tools/baker/fetch_terrain.ps1` from elevation data of the
/// USGS 3D Elevation Program. North is towards lower z.
const SURVEY: &[u8] = include_bytes!("../../../assets/old_cascades.heights");

/// Decides the small bumps, which are too small for the survey.
const SEED: u64 = 1;
const BUMPS: Hills = Hills {
    // 64 m and 32 m wide.
    widest_log2: 6,
    strength: 3,
    roughness: 50,
    octaves: 2,
};

/// Real rivers have already shaped this land. Here it also rises about as fast
/// as it wears down, so 300,000 years change its shape very little.
const EROSION: Erosion = Erosion {
    strength: 0,
    steepest: 110,
};

/// Somewhere to look at.
pub struct Place {
    pub name: &'static str,
    /// Metres along x and z.
    pub at: [i32; 2],
    /// The place to face from there.
    pub towards: [i32; 2],
}

pub const PLACES: [Place; 3] = [
    Place {
        name: "Vault site 1",
        at: [7882, 10363],
        // Downhill, across the valley of the Hot Springs Fork.
        towards: [4500, 9700],
    },
    Place {
        name: "Bagby Hot Springs",
        at: [6935, 8390],
        towards: [7882, 10363],
    },
    Place {
        name: "Bull of the Woods",
        at: [13168, 13985],
        towards: [7500, 7500],
    },
];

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
    pub fn start() -> Self {
        Self::Growing(std::thread::spawn(move || {
            let start = Instant::now();
            let map = make(BACKGROUND_THREADS);
            let [lowest, highest] = map.range();
            let coarser = render::coarser_heights(map.heights(), map.side());
            let seconds = start.elapsed().as_secs_f32();
            log::info!("ground ready after {seconds:.2} s: {lowest:.0} to {highest:.0} m high");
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

/// Makes the whole ground. Always the same, whatever the number of threads.
pub fn make(threads: usize) -> HeightMap {
    let survey = Survey::read(SURVEY).expect("the survey file is damaged");
    HeightMap::from_survey(&survey, &EROSION, SEED, &BUMPS, threads)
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
    use ecs::WorldPosition;

    use super::*;

    #[test]
    fn the_land_looks_like_the_real_place() {
        let map = make(BACKGROUND_THREADS);
        assert_eq!(map.side(), GROUND_SIDE);
        let height = |[x, z]: [i32; 2]| map.height_at(&WorldPosition::from_metres(x, 0.0, z));
        // From maps: the springs are 695 m high, the peak 1686 m. Smoothing
        // lowers peaks. The rivers leave in the north-east.
        let [_, springs, peak] = PLACES.map(|place| height(place.at));
        assert!((680.0..710.0).contains(&springs), "{springs}");
        assert!((1600.0..1700.0).contains(&peak), "{peak}");
        assert!(height([15_000, 2_800]) < 560.0);
    }

    #[test]
    fn tiles_reach_past_where_the_player_stops() {
        assert_eq!(WORLD_TILES, 59);
        assert_eq!(
            WORLD_TILES * ecs::TILE_SIZE as u32 - WORLD_METRES as u32,
            104
        );
    }
}
