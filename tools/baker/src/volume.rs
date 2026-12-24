//! Ways to give conifers more volume, to be judged one by one: see "Better
//! conifers" in docs/TREES.md.

use render::{Species, TreeMesh};

use crate::{
    species::DOUGLAS_FIRS,
    tree_images::{Image, SIDE},
    trees::{self, Vector, add, unit},
};

/// How the branches of a tree are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    /// Leaves slope down on both sides of a branch and a twig, like a roof, with
    /// a few stray twigs on top. Old trees have uneven twigs, some branches with
    /// few leaves or none, and dead ones below the crown. Not for broad leaves.
    pub limbs: bool,
    /// H: a steeper roof.
    pub steep: bool,
    /// I: another card stands on edge along every branch.
    pub upright: bool,
    /// C and D: branches lit like rounded things, darker where leaves are above,
    /// and dark cards around the trunk.
    pub shaded: bool,
}

pub const BROADLEAF: Volume = Volume {
    limbs: false,
    steep: false,
    upright: false,
    shaded: false,
};
pub const CONIFER: Volume = Volume {
    limbs: true,
    upright: true,
    ..BROADLEAF
};

/// How many combinations of H, I, and C with D there are.
pub const COMBINATIONS: usize = 8;
/// Which Douglas-firs: 5, 18 and 64 m tall.
pub const TREES: [usize; 3] = [0, 1, 5];

fn combination(bits: usize) -> Volume {
    Volume {
        limbs: true,
        steep: bits & 1 != 0,
        upright: bits & 2 != 0,
        shaded: bits & 4 != 0,
    }
}

/// Those trees with each combination. Must match `trees::volume_shape` in the
/// game. `images` are those of Douglas-fir.
pub fn bake(images: Vec<Image>) -> Species {
    let shapes = (0..COMBINATIONS).flat_map(|bits| {
        TREES.map(|number| trees::shape(&DOUGLAS_FIRS[number], combination(bits)))
    });
    Species {
        shapes: shapes.collect(),
        images,
        image_side: SIDE,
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
    use crate::{leaf_files::drawn, species::KINDS};

    #[test]
    fn leaves_above_take_light_away() {
        let trees = bake(drawn(&KINDS[0]));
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
        let trees = bake(drawn(&KINDS[0]));
        let count = COMBINATIONS * TREES.len();
        assert_eq!(trees.shapes.len(), count);
        let read = Species::read(&trees.write()).unwrap();
        assert_eq!(read.shapes.len(), count);
        // One of them is what the game has.
        let own = (0..COMBINATIONS).find(|bits| combination(*bits) == CONIFER);
        for (shape, number) in trees.shapes[own.unwrap() * TREES.len()..].iter().zip(TREES) {
            let own = trees::shape(&DOUGLAS_FIRS[number], CONIFER);
            assert_eq!(*shape, own);
        }
        for size in 0..TREES.len() {
            let shape = |bits: usize| &trees.shapes[bits * TREES.len() + size];
            let triangles = |bits, level: usize| shape(bits).meshes[level].indices.len() / 3;
            for level in 0..2 {
                println!(
                    "{size} {level}: {:?}",
                    [0, 1, 2, 3, 4, 7].map(|bits| triangles(bits, level))
                );
                let most = [30_000, 4_500][level];
                assert!((0..COMBINATIONS).all(|bits| triangles(bits, level) < most));
            }
            for bits in 0..COMBINATIONS {
                let (one, now) = (shape(bits), shape(0));
                assert!((one.height / now.height - 1.0).abs() < 0.1, "{size} {bits}");
                assert!(
                    (one.radius / now.radius - 1.0).abs() < 0.25,
                    "{size} {bits}"
                );
            }
        }
    }

    /// Seen from the side, both meshes of a tree cover about as much.
    #[test]
    fn simpler_meshes_are_as_dense() {
        let trees = bake(drawn(&KINDS[0]));
        let materials = trees.materials();
        // At the same time, because every one takes a while.
        let shares = std::thread::scope(|scope| {
            let tasks: Vec<_> = (trees.shapes.chunks(4))
                .map(|shapes| {
                    scope.spawn(|| {
                        let covers = shapes.iter().map(|shape| {
                            shape.meshes.each_ref().map(|mesh| {
                                let (height, radius) = (shape.height, shape.radius);
                                let seen = render::pictures(mesh, &materials, height, radius);
                                let covered = seen.outline(0).filter(|covered| *covered);
                                covered.count() as f32 / (128.0 * 256.0)
                            })
                        });
                        covers.collect::<Vec<_>>()
                    })
                })
                .collect();
            let shares = tasks.into_iter().flat_map(|task| task.join().unwrap());
            shares.collect::<Vec<_>>()
        });
        for (number, [near, simple]) in shares.iter().enumerate() {
            let (bits, size) = (number / TREES.len(), number % TREES.len());
            println!("{size} {bits}: {near:.3}, {:.2}", simple / near);
        }
        let fits = |[near, simple]: &[f32; 2]| (0.75..1.25).contains(&(simple / near));
        assert!(shares.iter().all(fits));
    }
}
