//! Grows Douglas-firs: a trunk, branches along it, and twigs along those. Wood
//! becomes tapering tubes, and twigs become flat cards with a picture on them.
//!
//! Always the same trees from the same code. Nothing in the game's world
//! depends on their exact shape.

use std::f32::consts::TAU;

use render::{Species, TreeMesh, TreeShape, TreeVertex};

use crate::tree_images::{self as images, Random};

type Vector = [f32; 3];

/// The materials, in the order of the file.
#[derive(Clone, Copy)]
enum Material {
    OldBark,
    YoungBark,
    Twig,
    OtherTwig,
    Branch,
    DeadTwig,
}

/// What makes one Douglas-fir different from another. Lengths in metres.
#[derive(Clone, Copy, Debug)]
struct Fir {
    seed: u64,
    height: f32,
    /// How thick the trunk is at breast height.
    trunk: f32,
    /// Where the living branches begin, as a part of the height.
    crown: f32,
    /// The length of the longest branches.
    reach: f32,
    /// 0 for a pointed young tree, 1 for the ragged column of an old one.
    age: f32,
    /// Where the top has broken off, as a part of the height.
    broken: Option<f32>,
    alive: bool,
    /// How many branches the living part has.
    branches: u32,
}

const YOUNG: Fir = Fir {
    seed: 1,
    height: 5.0,
    trunk: 0.09,
    crown: 0.04,
    reach: 1.6,
    age: 0.0,
    broken: None,
    alive: true,
    branches: 80,
};

/// From a sapling to a standing dead tree. In a dense forest the lower branches
/// get no light and die, so the crown begins higher up on taller trees.
const FIRS: [Fir; 8] = [
    YOUNG,
    Fir {
        seed: 2,
        height: 18.0,
        trunk: 0.28,
        crown: 0.14,
        reach: 3.5,
        age: 0.1,
        branches: 175,
        ..YOUNG
    },
    Fir {
        seed: 3,
        height: 33.0,
        trunk: 0.5,
        crown: 0.4,
        reach: 3.6,
        age: 0.3,
        branches: 130,
        ..YOUNG
    },
    Fir {
        seed: 4,
        height: 46.0,
        trunk: 0.8,
        crown: 0.45,
        reach: 4.8,
        age: 0.5,
        branches: 150,
        ..YOUNG
    },
    Fir {
        seed: 5,
        height: 53.0,
        trunk: 1.0,
        crown: 0.4,
        reach: 5.4,
        age: 0.65,
        branches: 165,
        ..YOUNG
    },
    Fir {
        seed: 6,
        height: 64.0,
        trunk: 1.5,
        crown: 0.42,
        reach: 6.4,
        age: 0.9,
        branches: 180,
        ..YOUNG
    },
    Fir {
        seed: 7,
        height: 74.0,
        trunk: 2.1,
        crown: 0.4,
        reach: 7.4,
        age: 1.0,
        broken: Some(0.92),
        branches: 190,
        ..YOUNG
    },
    Fir {
        seed: 8,
        height: 52.0,
        trunk: 1.1,
        crown: 0.35,
        reach: 5.0,
        age: 0.9,
        broken: Some(0.72),
        alive: false,
        branches: 90,
    },
];

/// Metres of trunk that one image of bark covers.
const BARK_SIZE: f32 = 1.6;

/// The whole species, as the game reads it.
pub fn bake() -> Species {
    Species {
        shapes: FIRS.iter().map(shape).collect(),
        images: vec![
            images::old_bark(),
            images::young_bark(),
            images::twig(),
            images::other_twig(),
            images::branch(),
            images::dead_twig(),
        ],
        image_side: images::SIDE,
    }
}

fn shape(fir: &Fir) -> TreeShape {
    let meshes = [true, false].map(|detailed| {
        let mut maker = Maker {
            fir,
            detailed,
            random: Random(fir.seed),
            mesh: TreeMesh::default(),
        };
        maker.tree();
        maker.mesh
    });
    // Whatever sticks out furthest, in both meshes.
    let corners = || meshes.iter().flat_map(|mesh| &mesh.vertices);
    let most = |size: fn(Vector) -> f32| {
        let sizes = corners().map(|vertex| size(vertex.position));
        sizes.fold(0.0, f32::max)
    };
    TreeShape {
        height: most(|[_, y, _]| y),
        radius: most(|[x, _, z]| x.hypot(z)),
        meshes,
    }
}

fn add(a: Vector, b: Vector, times: f32) -> Vector {
    std::array::from_fn(|axis| a[axis] + b[axis] * times)
}

fn unit(v: Vector) -> Vector {
    let length = v.iter().map(|part| part * part).sum::<f32>().sqrt();
    v.map(|part| part / length)
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn mix(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}

impl Fir {
    fn top(&self) -> f32 {
        self.height * self.broken.unwrap_or(1.0)
    }

    /// The middle of the trunk at a height. No trunk is perfectly straight.
    fn trunk_at(&self, height: f32) -> Vector {
        let sway = |turn: f32, wave: f32| {
            let up = height / self.height;
            (up * wave + turn).sin() - turn.sin()
        };
        let much = self.trunk * 0.35;
        let seed = self.seed as f32;
        [sway(seed, 3.0) * much, height, sway(seed * 2.0, 4.0) * much]
    }

    fn trunk_radius(&self, height: f32) -> f32 {
        let left = (1.0 - height / self.height).max(0.0);
        // Wider where it meets the ground.
        let foot = 1.0 + 0.45 * (-height.max(0.0) / (self.trunk * 1.1)).exp();
        self.trunk / 2.0 * left.powf(0.75) * foot + 0.008
    }

    /// How long branches are, with 0 at the start of the crown and 1 at the top.
    fn branch_length(&self, up: f32) -> f32 {
        let down = 1.0 - up;
        // A cone, or a column that is rounded at the top.
        let cone = down.powf(0.85);
        let column = (down * 2.4).min(1.0).powf(0.7) * mix(0.8, 1.0, down);
        // The lowest ones in a forest get little light.
        let shade = 1.0 - 0.45 * self.age.min(0.6) * (1.0 - (up * 6.0).min(1.0));
        self.reach * mix(cone, column, self.age) * shade + 0.12
    }
}

/// Outlines of a card: across from 0 to 1, and along. Without the corners of the
/// image, which are always empty.
const OUTLINE: [[f32; 2]; 8] = [
    [0.44, 0.0],
    [0.56, 0.0],
    [0.98, 0.42],
    [0.92, 0.68],
    [0.62, 0.99],
    [0.38, 0.99],
    [0.08, 0.68],
    [0.02, 0.42],
];

struct Maker<'a> {
    fir: &'a Fir,
    detailed: bool,
    random: Random,
    mesh: TreeMesh,
}

impl Maker<'_> {
    fn tree(&mut self) {
        let fir = self.fir;
        self.trunk();
        let start = fir.height * fir.crown;
        for number in 0..fir.branches {
            // Rings of about five, one for each year, with some in between.
            let ring = (number / 5) as f32 + self.random.between(-0.12, 0.12);
            let ring = ring + fir.age * self.random.between(-0.5, 0.5);
            let up = (ring / (fir.branches / 5) as f32).clamp(0.0, 0.995);
            // Closer together towards the top.
            let up = 1.0 - (1.0 - up).powf(1.15);
            let turn = (number % 5) as f32 / 5.0 + ring.floor() * 0.17;
            let turn = turn + self.random.between(-0.08, 0.08);
            let height = mix(start, fir.height, up);
            // Always drawn, so that a broken top doesn't change the rest.
            let luck = self.random.between(0.0, 1.0);
            if height < fir.top() {
                self.branch(height, up, turn, luck);
            }
        }
        // Dead stubs below the crown.
        let stubs = (fir.age * 40.0) as u32;
        for _ in 0..stubs {
            let up = self.random.between(0.35, 1.0);
            let turn = self.random.between(0.0, 1.0);
            let long = fir.reach * self.random.between(0.08, 0.4);
            self.stub(start * up, turn, long, self.detailed);
        }
    }

    fn trunk(&mut self) {
        let fir = self.fir;
        let (sides, rings) = if self.detailed { (12, 22) } else { (6, 8) };
        let old = fir.trunk > 0.4;
        let around = (TAU * fir.trunk / 2.0 / BARK_SIZE).round().max(1.0);
        let path: Vec<_> = (0..=rings)
            .map(|ring| {
                // Closer together near the ground, where the trunk gets wide.
                let part = (ring as f32 / rings as f32).powf(1.6);
                // The foot is below the ground, for places that slope.
                let height = mix(-0.6 * fir.trunk - 0.15, fir.top(), part);
                (fir.trunk_at(height), fir.trunk_radius(height))
            })
            .collect();
        let material = if old {
            Material::OldBark
        } else {
            Material::YoungBark
        };
        let color = if fir.alive {
            [255, 255, 255]
        } else {
            // Bleached.
            [245, 250, 255]
        };
        self.tube(&path, sides, material, color, around);
        if fir.broken.is_some() {
            // A splinter on top.
            let (end, radius) = path[rings];
            let tip = add(end, [0.3, 1.0, 0.2], radius * 3.5);
            self.tube(
                &[(end, radius), (tip, 0.01)],
                5,
                Material::YoungBark,
                color,
                1.0,
            );
        }
    }

    /// The direction away from the trunk, for a turn from 0 to 1.
    fn outwards(turn: f32) -> Vector {
        let (sin, cos) = (turn * TAU).sin_cos();
        [cos, 0.0, sin]
    }

    /// Not `drawn` in a simpler mesh, but that has to use up as many random
    /// numbers, or the next branches would be in other places.
    fn stub(&mut self, height: f32, turn: f32, long: f32, drawn: bool) {
        let from = self.fir.trunk_at(height);
        let droop = self.random.between(-0.5, 0.1);
        if !drawn {
            return;
        }
        let along = unit(add(Self::outwards(turn), [0.0, 1.0, 0.0], droop));
        // Only the thick ones are left on a dead tree.
        let much = if self.fir.alive { 1.0 } else { 2.0 };
        let thick = (0.012 + long * 0.012) * much;
        let long = long + self.fir.trunk_radius(height);
        let end = add(from, along, long);
        let path = [(from, thick), (end, 0.004)];
        self.tube(&path, 3, Material::YoungBark, [190, 185, 180], 1.0);
        if long > 1.0 {
            let across = unit(cross(along, [0.0, 1.0, 0.0]));
            let start = add(from, along, long * 0.4);
            let size = long * 0.8;
            self.card(
                start,
                along,
                across,
                [size; 2],
                0.1,
                Material::DeadTwig,
                200,
            );
        }
    }

    /// `up` is the place in the crown from 0 to 1, and so is `luck`.
    fn branch(&mut self, height: f32, up: f32, turn: f32, luck: f32) {
        let fir = self.fir;
        let from = fir.trunk_at(height);
        let mut long = fir.branch_length(up) * mix(mix(0.8, 0.45, fir.age), 1.0, luck);
        if !fir.alive {
            long *= 0.2 + luck * luck * 0.9;
            self.stub(height, turn, long, self.detailed || luck > 0.5);
            return;
        }
        let out = Self::outwards(turn);
        let across = [-out[2], 0.0, out[0]];
        // High branches rise towards the light, low ones hang under their own
        // weight, and the tips of all turn up a little.
        let rise = mix(-0.45, 0.85, up.powf(1.2)) + self.random.between(-0.12, 0.12);
        let rise = rise - 0.15 * fir.age * (1.0 - up);
        let sag = long * 0.05 * (1.0 - up);
        let inside = fir.trunk_radius(height) * 0.8;
        let place = |part: f32| {
            let far = inside + long * part;
            let lift = rise * long * (part - 0.35 * part * part) - sag * (part * 4.0).sin();
            let up_turn = 0.12 * long * part.powi(3);
            add(add(from, out, far * 0.96), [0.0, 1.0, 0.0], lift + up_turn)
        };
        let thick = (0.008 + long * 0.0105) * mix(1.0, 1.25, fir.age);
        let pieces = match long {
            2.0.. => 4,
            0.8.. => 3,
            _ => 2,
        };
        let path: Vec<_> = (0..=pieces)
            .map(|piece| {
                let part = piece as f32 / pieces as f32;
                let part_long = if piece == pieces { 0.92 } else { part };
                (place(part_long), thick * (1.0 - part) + 0.004)
            })
            .collect();
        if self.detailed {
            self.tube(&path, 3, Material::YoungBark, [215, 205, 195], 1.0);
        } else {
            self.simple_branch(&place, across, long, luck);
        }

        // Twigs to the left and right in turn. The part near the trunk is bare.
        let count = (3.0 + long * 1.25).round() as u32;
        let bare = mix(0.12, 0.3, fir.age) * (1.0 - up);
        for number in 0..=count {
            let part = mix(bare, 0.9, number as f32 / count as f32);
            let start = place(part);
            let ahead = unit(add(place(part + 0.06), start, -1.0));
            let is_tip = number == count;
            let side = if number % 2 == 0 { 1.0 } else { -1.0 };
            let aside = if is_tip {
                0.0
            } else {
                side * self.random.between(0.7, 1.15)
            };
            let mut along = add(ahead, across, aside);
            // The twigs of old trees hang down like curtains.
            along[1] -= fir.age * self.random.between(0.05, 0.55);
            let along = unit(along);
            let size = (0.32 + long * mix(0.4, 0.22, part)) * self.random.between(0.85, 1.15);
            // Flat, but never quite level.
            let flat = unit(cross([0.0, 1.0, 0.0], along));
            let flat = unit(add(flat, [0.0, 1.0, 0.0], self.random.between(-0.45, 0.45)));
            let material = if self.random.between(0.0, 1.0) < 0.5 {
                Material::Twig
            } else {
                Material::OtherTwig
            };
            let shade = self.random.between(205.0, 255.0) as u8;
            // The simpler mesh does everything but this, to use up as many
            // random numbers. Otherwise its next branch would be elsewhere.
            if self.detailed {
                self.card(start, along, flat, [size; 2], 0.12, material, shade);
            }
        }
    }

    /// Two cards with a picture of a whole branch, one above the other.
    fn simple_branch(
        &mut self,
        place: &dyn Fn(f32) -> Vector,
        across: Vector,
        long: f32,
        luck: f32,
    ) {
        let start = place(0.0);
        let along = unit(add(place(0.8), start, -1.0));
        let up = [0.0, 1.0, 0.0];
        // As far as the twigs of the near mesh reach, ahead and to both sides.
        let twig = 0.32 + long * 0.31;
        let size = [
            long * 0.9 + twig * 0.8,
            twig * mix(1.45, 1.75, self.fir.age),
        ];
        let tilt = (luck - 0.5) * 0.6;
        let flat = unit(add(across, up, tilt));
        self.card(start, along, flat, size, 0.05, Material::Branch, 230);
        // Hangs a little below the first, as twigs do on old trees.
        let along = unit(add(along, up, -0.1 * self.fir.age));
        let flat = unit(add(across, up, tilt - 0.7));
        let size = size.map(|size| size * 0.8);
        self.card(place(0.1), along, flat, size, 0.1, Material::Branch, 230);
    }

    /// How much of the sky's light reaches a place in the crown.
    fn open_sky(&self, [x, y, z]: Vector) -> f32 {
        let fir = self.fir;
        let start = fir.height * fir.crown;
        let up = ((y - start) / (fir.height - start)).clamp(0.0, 1.0);
        let away = (x.hypot(z) / fir.branch_length(up)).min(1.0);
        (0.25 + 0.6 * away * away + 0.3 * up).min(1.0)
    }

    /// Wood along a path of places with a radius. `around` is how often the bark
    /// repeats on the way around.
    fn tube(
        &mut self,
        path: &[(Vector, f32)],
        sides: u32,
        material: Material,
        color: [u8; 3],
        around: f32,
    ) {
        let whole = unit(add(path[path.len() - 1].0, path[0].0, -1.0));
        // Any direction across will do.
        let helper = if whole[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let right = unit(cross(whole, helper));
        let up = cross(right, whole);
        let first = self.mesh.vertices.len() as u32;
        let mut far = 0.0;
        for (number, (middle, radius)) in path.iter().enumerate() {
            if number > 0 {
                let step = add(*middle, path[number - 1].0, -1.0);
                far += step.iter().map(|part| part * part).sum::<f32>().sqrt();
            }
            // The first corner comes again at the end, with the bark's other
            // edge.
            for side in 0..=sides {
                let part = side as f32 / sides as f32;
                let (sin, cos) = (part * TAU).sin_cos();
                let normal: Vector = std::array::from_fn(|axis| right[axis] * cos + up[axis] * sin);
                let position = add(*middle, normal, *radius);
                self.mesh.vertices.push(TreeVertex {
                    position,
                    normal,
                    open_sky: self.open_sky(position).max(0.45),
                    color,
                    material: material as u8,
                    uv: [part * around, far / BARK_SIZE],
                });
            }
        }
        let wide = sides + 1;
        for ring in 0..path.len() as u32 - 1 {
            for side in 0..sides {
                let here = first + ring * wide + side;
                let corners = [
                    here,
                    here + 1,
                    here + wide + 1,
                    here,
                    here + wide + 1,
                    here + wide,
                ];
                self.mesh.indices.extend(corners);
            }
        }
    }

    /// A picture of a twig. `along` and `across` are 1 long, `long` and `wide`
    /// are its size, and `sag` is how much the tip hangs down.
    #[expect(
        clippy::too_many_arguments,
        reason = "all of them are different things"
    )]
    fn card(
        &mut self,
        from: Vector,
        along: Vector,
        across: Vector,
        [long, wide]: [f32; 2],
        sag: f32,
        material: Material,
        shade: u8,
    ) {
        let first = self.mesh.vertices.len() as u32;
        for [u, v] in OUTLINE {
            let mut position = add(add(from, along, v * long), across, (u - 0.5) * wide);
            position[1] -= sag * long * v * v;
            position[1] = position[1].max(0.0);
            let [x, y, z] = position;
            // Away from the middle of the crown, and upwards near the top.
            let away = x.hypot(z).max(0.05);
            let start = self.fir.height * self.fir.crown;
            let up = ((y - start) / (self.fir.height - start)).clamp(0.0, 1.0);
            let normal = unit([x / away, 0.25 + up * 0.6, z / away]);
            self.mesh.vertices.push(TreeVertex {
                position,
                normal,
                open_sky: self.open_sky(position),
                color: [shade; 3],
                material: material as u8,
                uv: [u, v],
            });
        }
        let fan = (1..OUTLINE.len() as u32 - 1).flat_map(|i| [first, first + i, first + i + 1]);
        self.mesh.indices.extend(fan);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firs_have_the_size_they_were_given() {
        for fir in &FIRS {
            let shape = shape(fir);
            let top = fir.top();
            assert!(
                (top * 0.97..top * 1.08 + 1.5).contains(&shape.height),
                "{fir:?}"
            );
            assert!(
                shape.radius < fir.reach * 1.5 + 1.0,
                "{fir:?} {}",
                shape.radius
            );
            let lowest = shape.meshes.iter().flat_map(|mesh| &mesh.vertices);
            // Only the trunk goes into the ground.
            let lowest = lowest.map(|vertex| vertex.position[1]).fold(0.0, f32::min);
            assert!((-1.6..-0.1).contains(&lowest), "{fir:?} {lowest}");
        }
    }

    #[test]
    fn meshes_are_small_enough_to_draw_many() {
        for fir in &FIRS {
            let [near, middle] = shape(fir).meshes.map(|mesh| mesh.indices.len() / 3);
            println!("{} m: {near} and {middle} triangles", fir.height);
            assert!(near < 16_000, "{near}");
            assert!(middle < 2_600 && middle * 2 < near, "{middle}");
        }
    }

    #[test]
    fn the_simpler_mesh_looks_like_the_near_one() {
        let species = bake();
        for (fir, shape) in FIRS.iter().zip(&species.shapes) {
            // How much of every 8 x 8 pixels is covered, seen from one side.
            let covers = shape.meshes.each_ref().map(|mesh| {
                let materials = species.materials();
                let seen = render::pictures(mesh, &materials, shape.height, shape.radius);
                let mut cover = vec![0u32; 16 * 32];
                for (index, pixel) in seen.colors[..128 * 256].iter().enumerate() {
                    cover[index / 128 / 8 * 16 + index % 128 / 8] += u32::from(pixel[3] >= 128);
                }
                cover
            });
            let [near, simple] = covers
                .each_ref()
                .map(|cover| cover.iter().sum::<u32>() as f32);
            assert!(
                (0.82..1.18).contains(&(simple / near)),
                "{fir:?} {}",
                simple / near
            );
            let both = covers[0].iter().zip(&covers[1]);
            let shared: u32 = both.map(|(near, simple)| near.min(simple)).sum();
            // Living trees had 0.63 to 0.74 when their branches were elsewhere.
            let shared = shared as f32 / near.max(simple);
            println!(
                "{} m: {shared:.2} shared, {:.2} covered",
                fir.height,
                simple / near
            );
            assert!(shared > 0.76, "{fir:?} {shared}");
        }
    }

    #[test]
    fn trunks_get_thinner_all_the_way_up() {
        for fir in &FIRS {
            let radii: Vec<_> = (0..50)
                .map(|step| fir.trunk_radius(fir.height * step as f32 / 49.0))
                .collect();
            assert!(radii.is_sorted_by(|low, high| low > high));
            // At breast height it is as thick as it says, give or take a tenth
            // for the foot and the taper. The sapling is hardly taller than that.
            let there = fir.trunk_radius(1.3) * 2.0 / fir.trunk;
            assert!(
                fir.height < 10.0 || (0.88..1.25).contains(&there),
                "{there}"
            );
        }
    }

    #[test]
    fn the_file_in_the_game_comes_from_this_code() {
        let file = include_bytes!("../../../assets/douglas_fir.trees");
        let shapes = Species::read(file).unwrap().shapes;
        assert_eq!(shapes.len(), FIRS.len());
        for (fir, baked) in FIRS.iter().zip(&shapes) {
            let shape = shape(fir);
            // Sines may differ in their last digit on another machine.
            assert!((shape.height - baked.height).abs() < 0.01, "{fir:?}");
            for (new, old) in shape.meshes.iter().zip(&baked.meshes) {
                assert_eq!(new.indices, old.indices, "bake the trees again: {fir:?}");
            }
        }
    }
}
