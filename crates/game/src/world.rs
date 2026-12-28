//! Making the ground on other threads, while the window already responds.

use std::{sync::Arc, time::Instant};

use jobs::{Pool, Task};
use render::{Ground, GroundPlants};
use sim::{Erosion, GroundMaps, HeightMap, Hills, Survey};

use crate::{
    floor,
    fly_camera::WORLD_METRES,
    ground,
    sites::{self, Sites},
    undergrowth::{self, Undergrowth},
};

/// Enough tiles to cover the world. The last ones stick out by 104 m, so there
/// is still ground past the place where the player is stopped.
pub const WORLD_TILES: u32 = (WORLD_METRES as u32).div_ceil(ecs::TILE_SIZE as u32);

/// How many heights the ground has along each side.
pub const GROUND_SIDE: usize = HeightMap::side_for(WORLD_TILES);

/// The land the world is based on: the Old Cascades around Bagby Hot Springs in
/// Oregon. Made by `tools/baker/fetch_terrain.ps1` from laser measurements by
/// the Oregon Department of Geology and Mineral Industries, and then worn down
/// for 300,000 years by the baker's `evolve.rs`. North is towards lower z.
const SURVEY: &[u8] = include_bytes!("../../../assets/old_cascades.heights");

/// Decides the small bumps, which are too small for the survey.
const SEED: u64 = 1;
const BUMPS: Hills = Hills {
    // 16 m and 8 m wide.
    widest_log2: 4,
    strength: 1,
    roughness: 50,
    octaves: 2,
};

/// The baker has already worn this land down.
const EROSION: Erosion = Erosion {
    strength: 0,
    // Real cliffs: 63 degrees. Only 1 place in 5000 is steeper.
    steepest: 200,
};

/// Somewhere to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Shared with work on other threads.
    pub map: Arc<HeightMap>,
    /// Rock, water, sunlight and soil.
    pub patches: Arc<GroundMaps>,
    /// How well shrubs and herbs grow.
    pub undergrowth: Arc<Undergrowth>,
    /// Where a vault or its power station could stand.
    pub sites: Sites,
    /// The same, averaged for the renderer. See [`render::coarser_heights`].
    coarser: Vec<Vec<f32>>,
    /// Which way it faces everywhere. See [`render::normals`].
    normals: Vec<Vec<u32>>,
    /// What far ground looks like. See [`floor::from_afar`].
    plants: GroundPlants,
    /// How long it took to make.
    pub seconds: f32,
}

pub struct World {
    /// Makes the ground. Its result is moved to `land`.
    task: Task<Land>,
    land: Option<Land>,
}

impl World {
    pub fn start() -> Self {
        let task = jobs::background().start(|| {
            let start = Instant::now();
            let map = make(jobs::background());
            let patches = ground::make(&map, jobs::background());
            let undergrowth = undergrowth::make(&map, &patches, jobs::background());
            let plants = floor::from_afar(&map, &patches, &undergrowth, jobs::background());
            let sites = sites::find(&map, &patches, jobs::background());
            for site in sites.places() {
                log::info!("{}", site.describe());
            }
            let [lowest, highest] = map.range();
            let coarser = render::coarser_heights(map.heights(), map.side());
            let normals = render::normals(map.heights(), map.side(), sim::SPACING);
            let seconds = start.elapsed().as_secs_f32();
            log::info!("ground ready after {seconds:.2} s: {lowest:.0} to {highest:.0} m high");
            Land {
                map: Arc::new(map),
                patches: Arc::new(patches),
                undergrowth: Arc::new(undergrowth),
                sites,
                coarser,
                normals,
                plants,
                seconds,
            }
        });
        Self { task, land: None }
    }

    /// The ground, once it is ready.
    pub fn land(&mut self) -> Option<&Land> {
        if self.land.is_none() {
            self.land = self.task.take();
        }
        self.land.as_ref()
    }
}

/// Makes the whole ground. Always the same, whatever the number of threads.
pub fn make(pool: &Pool) -> HeightMap {
    make_from(SURVEY, pool)
}

/// The same from other heights.
pub fn make_from(survey: &[u8], pool: &Pool) -> HeightMap {
    let survey = Survey::read(survey).expect("the survey file is damaged");
    HeightMap::from_survey(&survey, &EROSION, SEED, &BUMPS, pool)
}

/// The same ground, as the renderer wants it.
pub fn for_renderer(land: &Land) -> Ground<'_> {
    let map = &land.map;
    Ground {
        heights: map.heights(),
        coarser: &land.coarser,
        normals: &land.normals,
        side: map.side(),
        spacing: sim::SPACING,
        range: map.range(),
        plants: Some(&land.plants),
    }
}

#[cfg(test)]
mod tests {
    use ecs::WorldPosition;

    use super::*;

    #[test]
    fn the_land_looks_like_the_real_place() {
        let map = make(jobs::background());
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
