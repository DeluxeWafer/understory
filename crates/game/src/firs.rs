//! The first real trees: Douglas-firs from the baker, planted to look at them.
//! Where trees really grow will be decided from the ground maps.

use ecs::WorldPosition;
use jobs::Pool;
use render::{Forest, Species, Tree, TreeModel, pictures};
use sim::HeightMap;

use crate::stand_ins::{self, Random, Stand};

/// Made by `baker trees`: see `tools/baker/src/trees.rs`. From a sapling to an
/// old giant, then a dead one, and three
/// whose top has folded over.
const DOUGLAS_FIR: &[u8] = include_bytes!("../../../assets/douglas_fir.trees");

/// How many of every 1000 trees have each shape. Ales's estimate for folded tops:
/// 0.5 to 1% are fresh, and about 5% are dead.
const SHARES: [u8; 11] = [140, 160, 205, 165, 105, 75, 40, 50, 8, 26, 26];

/// Where to plant them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Many, around the camera.
    Forest(Stand),
    /// One of each, side by side in front of the camera.
    Row,
}

pub struct Firs {
    species: Species,
    models: Vec<TreeModel>,
    trees: Vec<Tree>,
    /// Changes with every new forest.
    version: u32,
}

impl Firs {
    /// `yaw` is where the camera looks. Takes a while.
    pub fn plant(
        map: &HeightMap,
        around: &WorldPosition,
        yaw: f32,
        layout: Layout,
        version: u32,
        pool: &Pool,
    ) -> Self {
        let mut species = Species::read(DOUGLAS_FIR).expect("the tree file is damaged");
        let shapes = std::mem::take(&mut species.shapes);
        let mut models: Vec<_> = shapes.into_iter().map(|shape| (shape, None)).collect();
        let materials = species.materials();
        pool.for_each_chunk(&mut models, 1, |_, model| {
            let (shape, finished) = &mut model[0];
            let (height, radius) = (shape.height, shape.radius);
            *finished = Some(TreeModel {
                pictures: pictures(&shape.meshes[0], &materials, height, radius),
                meshes: std::mem::take(&mut shape.meshes),
                height,
                radius,
            });
        });
        let models: Vec<_> = models.into_iter().filter_map(|(_, model)| model).collect();
        let trees = match layout {
            Layout::Forest(stand) => forest(map, around, stand),
            Layout::Row => row(map, around, yaw, &models),
        };
        Self {
            species,
            models,
            trees,
            version,
        }
    }

    pub fn for_renderer(&self, depth_first: bool) -> Forest<'_> {
        Forest {
            models: &self.models,
            materials: self.species.materials(),
            trees: &self.trees,
            leaves_are_cards: true,
            depth_first,
            version: self.version,
        }
    }
}

fn forest(map: &HeightMap, around: &WorldPosition, stand: Stand) -> Vec<Tree> {
    let mut trees = stand_ins::trees(map, around, stand);
    for (index, tree) in trees.iter_mut().enumerate() {
        let mut random = Random(index as u64 + 1_000_000);
        let luck = random.between(0.0, 1000.0);
        let mut sum = 0.0;
        let shape = SHARES.iter().position(|share| {
            sum += f32::from(*share);
            luck < sum
        });
        tree.model = shape.unwrap_or(0) as u8;
        // From 0.85 to 1.15 times the size of the model.
        tree.size = random.between(90.0, 166.0) as u8;
        tree.tint = random.between(70.0, 180.0) as u8;
    }
    trees
}

fn row(map: &HeightMap, from: &WorldPosition, yaw: f32, models: &[TreeModel]) -> Vec<Tree> {
    let (sin, cos) = yaw.sin_cos();
    let mut across = 0.0;
    let mut places: Vec<f32> = Vec::new();
    for model in models {
        across += model.radius + 1.0;
        places.push(across);
        across += model.radius + 1.0;
    }
    places
        .iter()
        .enumerate()
        .map(|(model, place)| {
            let right = place - across / 2.0;
            // The camera looks along (-sin, -cos), and its right is (cos, -sin).
            let away = across * 0.65;
            let [x, z] = [right * cos - away * sin, -right * sin - away * cos];
            let place = from.translated([x, 0.0, z]);
            let [x, _, z] = place.metres();
            Tree {
                at: [x as f32, z as f32],
                ground: map.height_at(&place),
                turn: 0,
                // The size of the model.
                size: 128,
                tint: 128,
                model: model as u8,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        stand_ins::{LARGE_STAND, STAND},
        world,
    };

    #[test]
    fn every_shape_gets_planted() {
        assert_eq!(
            SHARES.iter().map(|share| u32::from(*share)).sum::<u32>(),
            1000
        );
        let map = world::make(jobs::background());
        let middle = WorldPosition::from_metres(7000, 0.0, 7000);
        let pool = jobs::background();
        let firs = Firs::plant(&map, &middle, 0.0, Layout::Row, 1, pool);
        let models: Vec<_> = firs.trees.iter().map(|tree| tree.model).collect();
        assert_eq!(models, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        // North of the camera, which is where it looks, from west to east.
        assert!(firs.trees.iter().all(|tree| tree.at[1] < 7000.0));
        assert!(firs.trees.is_sorted_by(|a, b| a.at[0] < b.at[0]));
        // From a corner, where the square has to move to fit in.
        let corner = WorldPosition::from_metres(10, 0.0, 14_990);
        let large = forest(&map, &corner, LARGE_STAND);
        assert!(large.len() >= 2_000_000);
        let inside = |at: &f32| (0.0..15_000.0).contains(at);
        assert!(large.iter().all(|tree| tree.at.iter().all(inside)));
        let forest = forest(&map, &middle, STAND);
        assert!(forest.len() >= 200_000);
        for shape in 0..SHARES.len() as u8 {
            let count = forest.iter().filter(|tree| tree.model == shape).count();
            let share = count as f32 / forest.len() as f32 * 1000.0;
            assert!(
                (share - f32::from(SHARES[usize::from(shape)])).abs() < 5.0,
                "{share}"
            );
        }
    }
}
