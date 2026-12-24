//! Ways to give conifers more volume, to be judged one by one: see "Better
//! conifers" in docs/TREES.md.

use render::{Species, TreeMesh};

use crate::{
    species::{DOUGLAS_FIRS, KINDS},
    tree_images,
    trees::{self, Vector, add, unit},
};

/// Which ways a tree uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Volume {
    /// B: twigs of crossed cards, and some that grow up and down.
    pub thick: bool,
    /// C: branches lit like rounded things, and darker where leaves are above.
    pub round: bool,
    /// D: dark cards around the trunk.
    pub core: bool,
}

/// A sapling and a young tree, 5 and 18 m tall, with each combination. Must
/// match `trees::volume_shape` in the game.
pub fn bake() -> Species {
    let shapes = (0..8).flat_map(|bits| {
        let volume = Volume {
            thick: bits & 1 != 0,
            round: bits & 2 != 0,
            core: bits & 4 != 0,
        };
        DOUGLAS_FIRS[..2]
            .iter()
            .map(move |tree| trees::shape(tree, volume))
    });
    Species {
        shapes: shapes.collect(),
        images: tree_images::all(&KINDS[0].look),
        image_side: tree_images::SIDE,
    }
}

/// How many square metres of leaves are in every little cube around a tree.
pub struct Leaves {
    /// Of a cube.
    size: f32,
    /// Across and up.
    count: [usize; 2],
    area: Vec<f32>,
}

/// How much of a card stops light. Part of it is holes, and needles let some
/// light through.
const COVERED: f32 = 0.33;

impl Leaves {
    /// `is_leaf` says which materials are leaves.
    pub fn new(mesh: &TreeMesh, height: f32, radius: f32, is_leaf: impl Fn(u8) -> bool) -> Self {
        let size = radius / 14.0;
        let count = [30, (height / size) as usize + 2];
        let mut leaves = Self {
            size,
            count,
            area: vec![0.0; count[0] * count[0] * count[1]],
        };
        for corners in mesh.indices.as_chunks::<3>().0 {
            let corners = corners.map(|index| &mesh.vertices[index as usize]);
            if !is_leaf(corners[0].material) {
                continue;
            }
            let [a, b, c] = corners.map(|corner| corner.position);
            let [ab, ac] = [b, c].map(|other| add(other, a, -1.0));
            let area = trees::length(trees::cross(ab, ac)) / 2.0 * COVERED;
            // Spread evenly over some places in the triangle.
            const STEPS: usize = 6;
            let places = (0..STEPS).flat_map(|i| (0..STEPS - i).map(move |j| (i, j)));
            let share = area / (STEPS * (STEPS + 1) / 2) as f32;
            for (i, j) in places {
                let [i, j] = [i, j].map(|step| (step as f32 + 0.33) / STEPS as f32);
                if let Some(cube) = leaves.cube(add(add(a, ab, i), ac, j)) {
                    leaves.area[cube] += share;
                }
            }
        }
        leaves
    }

    fn cube(&self, [x, y, z]: Vector) -> Option<usize> {
        let [across, up] = self.count;
        let [x, z] = [x, z].map(|at| at / self.size + across as f32 / 2.0);
        let y = y / self.size;
        let fits = |at: f32, count: usize| (0.0..count as f32).contains(&at);
        (fits(x, across) && fits(y, up) && fits(z, across))
            .then(|| (y as usize * across + z as usize) * across + x as usize)
    }

    /// How much of the sky's light gets to a place between the leaves, from 0
    /// to 1.
    pub fn open_sky(&self, place: Vector) -> f32 {
        // Straight up, and around in two rings. More light comes from above.
        let ring = |rise: f32, weight: f32| {
            (0..6).map(move |turn| {
                let (sin, cos) = (turn as f32 / 6.0 * std::f32::consts::TAU).sin_cos();
                (unit([cos, rise, sin]), weight)
            })
        };
        let all = [([0.0, 1.0, 0.0], 2.0)].into_iter();
        let all = all.chain(ring(1.4, 1.0)).chain(ring(0.35, 0.6));
        let [mut light, mut weights] = [0.0; 2];
        for (direction, weight) in all {
            let mut thick = 0.0;
            // Not its own cube, or every leaf would shade itself.
            let mut far = 1.5;
            while let Some(cube) = self.cube(add(place, direction, far * self.size)) {
                thick += self.area[cube];
                far += 1.0;
            }
            // From square metres in a cube to layers of leaves. Half of them
            // are seen from the side.
            let layers = thick / (self.size * self.size) * 0.5;
            light += (-layers).exp() * weight;
            weights += weight;
        }
        light / weights
    }
}

/// Which way a place on a branch faces: away from the middle of the branch, a
/// little up, and away from the trunk like the rest of the crown.
pub fn round_normal(place: Vector, [from, to]: [Vector; 2]) -> Vector {
    let whole = add(to, from, -1.0);
    let long = trees::length(whole);
    let past = add(place, from, -1.0);
    let part = (0..3).map(|axis| past[axis] * whole[axis]).sum::<f32>() / (long * long);
    let aside = add(past, whole, -part.clamp(0.0, 1.0));
    // As wide as branches are: about a quarter of their length.
    let aside = aside.map(|part| part / (long * 0.25).max(0.05));
    let [x, _, z] = place;
    let away = x.hypot(z).max(0.05);
    let crown = [x / away * 0.55, 0.3, z / away * 0.55];
    unit(add(crown, aside, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_above_take_light_away() {
        let trees = bake();
        let mesh = &trees.shapes[0].meshes[0];
        let (height, radius) = (trees.shapes[0].height, trees.shapes[0].radius);
        let leaves = Leaves::new(mesh, height, radius, |material| material > 1);
        // Above the tree, in the lowest branches, and further out down there.
        let above = leaves.open_sky([0.0, height + 0.5, 0.0]);
        let inside = leaves.open_sky([0.1, 0.5, 0.0]);
        let edge = leaves.open_sky([radius, 0.5, 0.0]);
        assert!(above > 0.95, "{above}");
        assert!(inside < edge && edge < above, "{inside} {edge}");
    }

    #[test]
    fn every_way_changes_only_what_it_should() {
        let trees = bake();
        assert_eq!(trees.shapes.len(), 16);
        let read = Species::read(&trees.write()).unwrap();
        assert_eq!(read.shapes.len(), 16);
        // Without any, they are the trees of the game.
        for (shape, tree) in trees.shapes.iter().zip(&DOUGLAS_FIRS[..2]) {
            assert_eq!(*shape, trees::shape(tree, Volume::default()));
        }
        for size in 0..2 {
            let mesh = |bits: usize, level: usize| &trees.shapes[bits * 2 + size].meshes[level];
            for level in 0..2 {
                // Light only changes how it looks, and not where it is.
                assert_eq!(mesh(0, level).indices, mesh(2, level).indices);
                assert_ne!(mesh(0, level).vertices, mesh(2, level).vertices);
                let places = |bits| mesh(bits, level).vertices.iter().map(|v| v.position);
                assert!(places(0).eq(places(2)));
                // The others add to it.
                let triangles = |bits| mesh(bits, level).indices.len() / 3;
                println!("{level}: {:?}", [0, 1, 2, 4, 7].map(triangles));
                assert!(triangles(1) > triangles(0) && triangles(4) > triangles(0));
                assert!(triangles(7) < [25_000, 5_000][level]);
            }
        }
    }
}
