//! Ways to give conifers more volume, to be judged one by one: see "Better
//! conifers" in docs/TREES.md.

use render::{Species, TreeMesh};

use crate::{
    bark,
    species::{DOUGLAS_FIRS, KINDS},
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
    /// C and D: branches lit like rounded things, darker where leaves are above,
    /// and dark cards around the trunk.
    pub shaded: bool,
}

pub const BROADLEAF: Volume = Volume {
    limbs: false,
    shaded: false,
};
pub const CONIFER: Volume = Volume {
    limbs: true,
    ..BROADLEAF
};

/// Which Douglas-firs to judge: 5, 18 and 64 m tall.
pub const TREES: [usize; 3] = [0, 1, 5];
const SHADED: Volume = Volume {
    shaded: true,
    ..CONIFER
};

/// Those trees, shaded. `images` are those of Douglas-fir. The game puts them in
/// the place of its own: see `trees::shaded_firs` there.
pub fn bake(images: Vec<Image>, barks: Vec<Image>) -> Species {
    Species {
        shapes: TREES
            .map(|number| trees::shape(&KINDS[0], &DOUGLAS_FIRS[number], SHADED))
            .into(),
        images,
        image_side: SIDE,
        bark_size: bark::SIZE,
        card_sizes: None,
        barks,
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
    use crate::leaf_files::drawn;

    #[test]
    fn leaves_above_take_light_away() {
        let trees = bake(drawn(&KINDS[0]), bark::blank(KINDS[0].barks));
        let mesh = &trees.shapes[0].meshes[0];
        let (height, radius) = (trees.shapes[0].height, trees.shapes[0].radius);
        let leaves = Leaves::new(mesh, height, radius, |material| {
            (2..render::GROWN_BARK).contains(&material)
        });
        // Above the tree, in the lowest branches, and further out down there.
        let above = leaves.open_sky([0.0, height + 0.5, 0.0]);
        let inside = leaves.open_sky([0.1, 0.5, 0.0]);
        let edge = leaves.open_sky([radius, 0.5, 0.0]);
        assert!(above > 0.95, "{above}");
        assert!(inside < edge && edge < above, "{inside} {edge}");
    }

    #[test]
    fn shaded_trees_have_the_same_shape() {
        let trees = bake(drawn(&KINDS[0]), bark::blank(KINDS[0].barks));
        assert_eq!(Species::read(&trees.write()).unwrap().shapes.len(), 3);
        for (shaded, number) in trees.shapes.iter().zip(TREES) {
            let own = trees::shape(&KINDS[0], &DOUGLAS_FIRS[number], CONIFER);
            for level in 0..2 {
                let count = |shape: &render::TreeShape| shape.meshes[level].indices.len() / 3;
                // Only the dark cards around the trunk come on top.
                assert!((count(&own) + 1..count(&own) + 800).contains(&count(shaded)));
            }
            assert!((shaded.height / own.height - 1.0).abs() < 0.1);
            assert!((shaded.radius / own.radius - 1.0).abs() < 0.1);
        }
    }

    /// Seen from the side, both meshes of a tree cover about as much.
    #[test]
    fn simpler_meshes_are_as_dense() {
        let trees = bake(drawn(&KINDS[0]), bark::blank(KINDS[0].barks));
        let materials = trees.materials();
        // At the same time, because every one takes a while.
        let shares = std::thread::scope(|scope| {
            let tasks: Vec<_> = (trees.shapes.chunks(1))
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
            println!("{number}: {near:.3}, {:.2}", simple / near);
        }
        let fits = |[near, simple]: &[f32; 2]| (0.75..1.25).contains(&(simple / near));
        assert!(shares.iter().all(fits));
    }
}
