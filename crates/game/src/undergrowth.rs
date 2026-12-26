//! The trees below the canopy, which are only there around the camera. There are about twice
//! as many as in the canopy: far too many to keep all of them on the GPU, and from far away
//! the big trees hide them.

use std::{sync::Arc, time::Instant};

use ecs::WorldPosition;
use jobs::{Pool, Task};
use render::{Forest, ForestData, Tree};
use sim::{GroundMaps, HeightMap};

use crate::forest;

/// They are planted this far around the camera, in metres.
const REACH: i32 = 640;
/// Once the camera has moved this far, they are planted anew.
const MOVED: f32 = 64.0;
/// Up to which distances they are drawn in full detail and in the simpler one, if they aren't
/// tall enough in the picture anyway. Less than for big trees, because there are so many.
const NEAR_METRES: [f32; 2] = [12.0, 30.0];

pub struct Undergrowth {
    /// The models of the canopy, without any trees.
    models: Arc<ForestData>,
    data: Option<ForestData>,
    /// Where the camera was when `data` was planted.
    around: [i32; 2],
    task: Option<Task<(ForestData, [i32; 2])>>,
    /// Another one for every forest, with room for those that follow the camera.
    version: u32,
}

impl Undergrowth {
    /// Below a canopy of this version.
    pub fn new(canopy: &ForestData, version: u32) -> Self {
        Self {
            models: Arc::new(canopy.with_trees(&[])),
            data: None,
            around: [0; 2],
            task: None,
            version: version << 20,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.data.is_some() && self.task.is_none()
    }

    /// Plants new ones if the camera has moved. Call every frame.
    pub fn update(
        &mut self,
        map: &Arc<HeightMap>,
        ground: &Arc<GroundMaps>,
        camera: &WorldPosition,
        pool: &'static Pool,
    ) {
        if let Some((data, around)) = self.task.as_mut().and_then(Task::take) {
            self.task = None;
            self.data = Some(data);
            self.around = around;
            self.version += 1;
        }
        let [x, _, z] = camera.metres();
        let here = [x, z].map(|at| at as i32);
        let away = [0, 1].map(|axis| (here[axis] - self.around[axis]) as f32);
        if self.task.is_some() || self.data.is_some() && away[0].hypot(away[1]) < MOVED {
            return;
        }
        let (map, ground, models) = (map.clone(), ground.clone(), self.models.clone());
        self.task = Some(pool.start(move || {
            let start = Instant::now();
            let trees: Vec<Tree> = forest::undergrowth(&map, &ground, here, REACH, pool);
            let milliseconds = start.elapsed().as_millis();
            log::debug!("{} trees below others after {milliseconds} ms", trees.len());
            (models.with_trees(&trees), here)
        }));
    }

    /// Drawn like the canopy above it.
    pub fn for_renderer<'a>(&'a self, canopy: &Forest<'a>) -> Option<Forest<'a>> {
        Some(Forest {
            data: self.data.as_ref()?,
            near_metres: [0, 1].map(|level| canopy.near_metres[level].min(NEAR_METRES[level])),
            version: self.version,
            ..*canopy
        })
    }
}
