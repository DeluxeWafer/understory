//! Makes what lies and grows on the forest floor: stones, outcrops, fallen logs in
//! five stages of decay, ferns and shrubs. Sizes come from measurements: see
//! docs/GROUND.md. Each has the name that `kind` in the game's floor.rs gives it: a test
//! compares their order.

use game::{LOG_METRES, LOG_PIECES, MOUND_TRUNKS, Random, floor_kind as kind};
use std::f32::consts::{PI, TAU};

use render::{GROUND, Species, TreeMesh, TreeShape, TreeVertex};

use crate::{
    devils_club, ferns,
    floor_images::{self, Picture},
    grape, ground_plants, huckleberry, rhododendron, shrubs, sprays,
    tree_images::{SIDE, mix},
    trees::{Vector, add, cross, length, unit},
};

pub fn bake() -> Species {
    Species {
        shapes: shapes(),
        images: floor_images::all(),
        image_side: SIDE,
        barks: [
            ferns::large_pictures(),
            shrubs::large_pictures(),
            sprays::large_pictures(),
            grape::large_pictures(),
            huckleberry::large_pictures(),
            ferns::lady_pictures(),
            ferns::deer_pictures(),
            rhododendron::large_pictures(),
            devils_club::large_pictures(),
        ]
        .concat(),
        bark_size: ferns::LARGE,
    }
}

/// How large one picture of rock, moss and wood is, in metres.
const PICTURE_SIZE: f32 = 1.3;

fn shapes() -> Vec<TreeShape> {
    named_shapes().into_iter().map(|(_, shape)| shape).collect()
}

/// All of them, each with its number in the game. They have to be in that order.
fn named_shapes() -> Vec<(u8, TreeShape)> {
    let slab = Stone {
        // The middle sizes of andesite blocks below cliffs, a to b to c: Verdian and
        // others 2021. The longest side is 1 here.
        half: [0.5, 0.13, 0.3],
        ..Stone::ANDESITE
    };
    let mossy = |stone: Stone| Stone { moss: 0.8, ..stone };
    let worn = Stone {
        half: [0.5, 0.33, 0.42],
        sharp: 7.0,
        chips: 5,
        ..Stone::ANDESITE
    };
    let mut shapes = vec![
        (kind::STONE, one_stone(&slab, 11, 0.32)),
        (kind::MOSSY_STONE, one_stone(&mossy(worn), 12, 0.36)),
        (
            kind::BOULDER,
            one_stone(
                &Stone {
                    half: [0.5, 0.2, 0.34],
                    ..slab
                },
                13,
                1.25,
            ),
        ),
        (
            kind::MOSSY_BOULDER,
            one_stone(
                &mossy(Stone {
                    sharp: 11.0,
                    ..worn
                }),
                14,
                1.4,
            ),
        ),
        (kind::BASALT, one_stone(&Stone::BASALT, 15, 1.1)),
        // Rounded by a river.
        (
            kind::COBBLES,
            many_stones(
                &Stone {
                    sharp: 4.0,
                    chips: 3,
                    moss: 0.1,
                    ..worn
                },
                16,
                26,
                0.95,
                0.26,
            ),
        ),
        (
            kind::RUBBLE,
            many_stones(&Stone { moss: 0.25, ..slab }, 17, 34, 1.35, 0.34),
        ),
        (
            kind::OUTCROPS,
            outcrop(21, [5.0, 2.2, 2.4], [1.5, 0.55, 1.1]),
        ),
        (
            kind::OUTCROPS + 1,
            outcrop(22, [2.8, 4.2, 2.6], [1.3, 0.8, 1.2]),
        ),
        (
            kind::OUTCROPS + 2,
            outcrop(23, [9.0, 1.7, 2.6], [1.9, 0.42, 1.3]),
        ),
    ];
    for decay in 1..=5 {
        let log = Log {
            decay,
            long: LOG_METRES[0].0,
            wide: LOG_METRES[0].1,
            roots: false,
            broken: false,
        };
        shapes.push((kind::LOGS + decay - 1, log.shape(30 + u64::from(decay))));
    }
    for decay in 2..=4 {
        let log = Log {
            decay,
            // As large as an old Douglas-fir. The game makes most of them smaller.
            long: LOG_METRES[1].0,
            wide: LOG_METRES[1].1,
            roots: decay == 2,
            broken: false,
        };
        shapes.push((
            kind::LARGE_LOGS + decay - 2,
            log.shape(40 + u64::from(decay)),
        ));
    }
    let trunks = MOUND_TRUNKS.map(|centimetres| centimetres as f32 / 100.0);
    shapes.push((kind::TWIGS, wooden(SEEDS[0], twigs)));
    shapes.extend([
        (kind::LARGE_FERN, ferns::fern(&ferns::AVERAGE, 60)),
        (kind::SMALL_FERN, ferns::fern(&ferns::SMALL, 61)),
        (kind::SALAL, shrubs::salal(&shrubs::USUAL, 62)),
        (kind::OREGON_GRAPE, grape::oregon_grape(&grape::USUAL, 63)),
        (kind::OXALIS, ground_plants::oxalis(64)),
        (kind::RHODODENDRON, rhododendron::rhododendron(0)),
        (kind::HUCKLEBERRY, huckleberry::huckleberry(0, 66)),
        // Around trunks this thick. The game makes them up to half larger or smaller.
        (kind::MOUND, mound(70, trunks[0])),
        (kind::MOUND + 1, mound(71, trunks[1])),
        (kind::LEANING, leaning(72, trunks[0])),
        (kind::LEANING + 1, leaning(73, trunks[1])),
        (kind::CARPETS, carpet(80, &TRAILING)),
        (kind::CARPETS + 1, carpet(81, &WHORLS)),
        (kind::CARPETS + 2, carpet(82, &SPROUTS)),
        (
            kind::LITTER,
            wooden(SEEDS[1], |wood, detailed| litter(wood, detailed, 0.3)),
        ),
        (
            kind::LITTER + 1,
            wooden(SEEDS[2], |wood, detailed| litter(wood, detailed, 0.8)),
        ),
        (
            kind::PILES,
            wooden(SEEDS[3], |wood, detailed| pile(wood, detailed, 0.26, 0.95)),
        ),
        (
            kind::PILES + 1,
            wooden(SEEDS[4], |wood, detailed| pile(wood, detailed, 0.40, 0.6)),
        ),
        (
            kind::LIMBS,
            wooden(SEEDS[5], |wood, detailed| limb(wood, detailed, [5.0, 0.11])),
        ),
        (
            kind::LIMBS + 1,
            wooden(SEEDS[6], |wood, detailed| limb(wood, detailed, [9.0, 0.15])),
        ),
    ]);
    // A test compares the recipe of every form with the name that the game has for it.
    let forms = (kind::FERNS..).zip(&ferns::FORMS).zip(90..);
    shapes.extend(forms.map(|((kind, recipe), seed)| (kind, ferns::fern(recipe, seed))));
    let forms = (kind::SALALS..).zip(&shrubs::FORMS).zip(100..);
    shapes.extend(forms.map(|((kind, recipe), seed)| (kind, shrubs::salal(recipe, seed))));
    // Both are about as high as the average plant in the lab with this one.
    let forms = (kind::RED_HUCKLEBERRIES..).zip(&sprays::FORMS);
    shapes.extend(forms.map(|(kind, recipe)| (kind, sprays::red_huckleberry(recipe, 105))));
    let forms = [
        (kind::SUN_HUCKLEBERRY, 1),
        (kind::SHADE_HUCKLEBERRY, 2),
        (kind::OVAL_HUCKLEBERRY, 3),
    ];
    shapes.extend(forms.map(|(kind, form)| (kind, huckleberry::huckleberry(form, 66))));
    shapes.push((kind::LADY_FERN, ferns::fern(&ferns::LADY, 106)));
    shapes.push((kind::RHODODENDRON_THICKET, rhododendron::rhododendron(1)));
    shapes.push((
        kind::DEVILS_CLUB,
        devils_club::devils_club(devils_club::SEED),
    ));
    shapes.extend(ground_plants::shapes());
    for decay in 2..=5 {
        for (number, (long, wide)) in LOG_PIECES.into_iter().enumerate() {
            let kind = kind::PIECES + (decay - 2) * 2 + number as u8;
            let piece = Log {
                decay,
                long,
                wide,
                roots: false,
                broken: true,
            };
            shapes.push((kind, piece.shape(500 + u64::from(kind))));
        }
    }
    shapes
}

/// Both meshes of something, from the same rule.
pub(crate) fn both(make: impl Fn(&mut TreeMesh, bool)) -> TreeShape {
    let meshes = [true, false].map(|detailed| {
        let mut mesh = TreeMesh::default();
        make(&mut mesh, detailed);
        mesh
    });
    let corners = || meshes.iter().flat_map(|mesh| &mesh.vertices);
    let most = |size: fn(Vector) -> f32| {
        let sizes = corners().map(|vertex| size(vertex.position));
        sizes.fold(0.05, f32::max)
    };
    TreeShape {
        height: most(|[_, y, _]| y),
        radius: most(|[x, _, z]| x.hypot(z)),
        meshes,
    }
}

/// Smooth random bumps in space, from 0 to 1, about 1 m apart.
fn bumps([x, y, z]: Vector, seed: u64) -> f32 {
    let at = [x, y, z];
    let square = at.map(|at| at.floor() as i64);
    let part = at.map(|at| {
        let part = at - at.floor();
        part * part * (3.0 - 2.0 * part)
    });
    let mut sum = 0.0;
    for corner in 0..8 {
        let side = [corner & 1, corner >> 1 & 1, corner >> 2];
        let mut weight = 1.0;
        let mut number = seed;
        for axis in 0..3 {
            let there = square[axis] + side[axis];
            weight *= if side[axis] == 1 {
                part[axis]
            } else {
                1.0 - part[axis]
            };
            number = number.wrapping_mul(0x0100_0000_01B3) ^ there as u64;
        }
        sum += weight * Random(number).between(0.0, 1.0);
    }
    sum
}

pub(crate) fn scaled(v: Vector, by: f32) -> Vector {
    v.map(|part| part * by)
}

pub(crate) fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn step(low: f32, high: f32, x: f32) -> f32 {
    let part = ((x - low) / (high - low)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// A ball of triangles that are all about as large: 20 times 4 for each step.
fn ball(steps: u32) -> (Vec<Vector>, Vec<[usize; 3]>) {
    let long = (1.0 + 5.0f32.sqrt()) / 2.0;
    let mut places = Vec::new();
    for [a, b] in [[1.0, long], [-1.0, long], [1.0, -long], [-1.0, -long]] {
        places.extend([[a, b, 0.0], [0.0, a, b], [b, 0.0, a]].map(unit));
    }
    // Neighbours are the pairs that are closest together.
    let near = |a: usize, b: usize| dot(places[a], places[b]) > 0.4;
    let mut triangles = Vec::new();
    for a in 0..12 {
        for b in a + 1..12 {
            for c in b + 1..12 {
                if near(a, b) && near(b, c) && near(a, c) {
                    let outwards = dot(cross(places[a], places[b]), places[c]) > 0.0;
                    triangles.push(if outwards { [a, b, c] } else { [a, c, b] });
                }
            }
        }
    }
    for _ in 0..steps {
        let mut middles = std::collections::BTreeMap::new();
        let mut smaller = Vec::new();
        for [a, b, c] in triangles {
            let [ab, bc, ca] = [[a, b], [b, c], [c, a]].map(|[a, b]| {
                *middles.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                    places.push(unit(add(places[a], places[b], 1.0)));
                    places.len() - 1
                })
            });
            smaller.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        }
        triangles = smaller;
    }
    (places, triangles)
}

/// A piece of rock: what is left between planes along which it broke.
#[derive(Clone, Copy)]
struct Stone {
    /// Half of its size along x, y and z. For the kinds, the longest side is 1.
    half: Vector,
    /// 40 for one that has just broken off, 4 for one that a river has rolled.
    sharp: f32,
    /// How many corners have broken off.
    chips: u32,
    color: Vector,
    /// How much of its upper side is covered, from 0 to 1.
    moss: f32,
}

impl Stone {
    const ANDESITE: Self = Self {
        half: [0.5, 0.13, 0.3],
        sharp: 26.0,
        chips: 9,
        color: [226.0, 226.0, 228.0],
        moss: 0.0,
    };
    /// Darker, and less like a slab: 0.36 of its length thick and not 0.26.
    const BASALT: Self = Self {
        half: [0.5, 0.18, 0.32],
        sharp: 30.0,
        chips: 6,
        color: [178.0, 180.0, 188.0],
        moss: 0.15,
    };

    /// Adds one with its middle at a place, turned around the vertical and tipped.
    fn add(&self, mesh: &mut TreeMesh, at: Vector, turn: f32, tip: f32, seed: u64, steps: u32) {
        let mut random = Random(seed);
        let mut planes = Vec::new();
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let mut towards = [0, 1, 2].map(|_| random.between(-0.13, 0.13));
                towards[axis] = side;
                planes.push((unit(towards), random.between(0.88, 1.06)));
            }
        }
        for _ in 0..self.chips {
            let towards = unit([0, 1, 2].map(|_| random.between(-1.0, 1.0)));
            // Of a box, this is a corner and not a side.
            let far = towards.iter().map(|part| part.abs()).sum::<f32>();
            planes.push((towards, far * random.between(0.66, 0.9)));
        }
        let (directions, triangles) = ball(steps);
        let size = self.half[0].max(self.half[2]);
        let places: Vec<Vector> = (directions.iter())
            .map(|direction| {
                // The nearest plane decides. With a small power, others count too, and
                // that rounds the edges.
                let sum: f32 = (planes.iter())
                    .map(|(towards, far)| (dot(*direction, *towards) / far).max(0.0))
                    .map(|part| part.powf(self.sharp))
                    .sum();
                let far = 1.0 / sum.powf(1.0 / self.sharp);
                let place = scaled(*direction, far);
                let rough = bumps(scaled(place, 2.3), seed) + 0.5 * bumps(scaled(place, 5.0), seed);
                let far = 1.0 + 0.09 * (rough - 0.75);
                [0, 1, 2].map(|axis| place[axis] * self.half[axis] * far)
            })
            .collect();
        let (sin, cos) = turn.sin_cos();
        let (down, level) = tip.sin_cos();
        let places: Vec<Vector> = (places.into_iter())
            .map(|[x, y, z]| {
                let [x, y] = [x * level - y * down, x * down + y * level];
                add(at, [x * cos + z * sin, y, z * cos - x * sin], 1.0)
            })
            .collect();
        self.cover(mesh, &places, &triangles, seed, size);
    }

    /// Gives a surface its colours and pictures.
    fn cover(
        &self,
        mesh: &mut TreeMesh,
        places: &[Vector],
        triangles: &[[usize; 3]],
        seed: u64,
        size: f32,
    ) {
        let normals = normals(places, triangles);
        let shade = Random(seed + 9).between(0.9, 1.08);
        let look = |index: usize, on_moss: bool| {
            let (place, normal) = (places[index], normals[index]);
            let patchy = bumps(scaled(place, 2.1), 77) + 0.5 * bumps(scaled(place, 6.0), 78);
            let moss = step(
                1.25,
                1.5,
                normal[1] * 0.65 + patchy * 0.75 + self.moss * 0.9 - 0.1,
            );
            let moss = if self.moss > 0.0 { moss } else { 0.0 };
            // Moss on its own picture has its own colour. At its edge, where triangles
            // show rock, only a tint is left of it.
            let (rock, green) = if on_moss {
                ([200.0, 190.0, 165.0], [245.0, 250.0, 235.0])
            } else {
                (scaled(self.color, shade), [160.0, 184.0, 84.0])
            };
            let color = [0, 1, 2].map(|part| mix(rock[part], green[part], moss));
            // Little light gets between a stone and the ground.
            let sky = mix(0.4, 1.0, step(-0.05, 0.25 + size * 0.5, place[1]));
            let below = mix(0.75, 1.0, step(-0.6, 0.4, normal[1]));
            let color = color.map(|part| part.clamp(0.0, 255.0) as u8);
            (moss, color, sky * below)
        };
        wrap(mesh, places, &normals, triangles, look);
    }
}

fn normals(places: &[Vector], triangles: &[[usize; 3]]) -> Vec<Vector> {
    let mut normals = vec![[0.0; 3]; places.len()];
    for [a, b, c] in triangles {
        let [to_b, to_c] = [b, c].map(|other| add(places[*other], places[*a], -1.0));
        let normal = cross(to_b, to_c);
        for corner in [a, b, c] {
            normals[*corner] = add(normals[*corner], normal, 1.0);
        }
    }
    normals.into_iter().map(unit).collect()
}

/// Puts pictures on a surface from the front, the side or above, whichever each
/// triangle faces most. `look` gives a corner's moss, colour and light, and gets told
/// whether the triangle shows moss.
fn wrap(
    mesh: &mut TreeMesh,
    places: &[Vector],
    normals: &[Vector],
    triangles: &[[usize; 3]],
    look: impl Fn(usize, bool) -> (f32, [u8; 3], f32),
) {
    let mut made = std::collections::BTreeMap::new();
    for triangle in triangles {
        let facing = triangle
            .iter()
            .fold([0.0; 3], |sum, corner| add(sum, normals[*corner], 1.0));
        let axis = (0..3)
            .max_by(|a, b| facing[*a].abs().total_cmp(&facing[*b].abs()))
            .unwrap_or(1);
        let moss: f32 = triangle.iter().map(|corner| look(*corner, false).0).sum();
        let is_moss = moss > 2.85;
        let picture = if is_moss {
            Picture::Moss
        } else {
            Picture::Rock
        };
        for corner in triangle {
            let index = *made
                .entry((*corner, axis, picture as u8))
                .or_insert_with(|| {
                    let place = places[*corner];
                    let (_, color, open_sky) = look(*corner, is_moss);
                    // Never below 0, because the file can't hold that.
                    let flat = [place[(axis + 1) % 3], place[(axis + 2) % 3]];
                    mesh.vertices.push(TreeVertex {
                        position: place,
                        normal: normals[*corner],
                        open_sky,
                        color,
                        material: picture as u8,
                        uv: flat.map(|at| at / PICTURE_SIZE + 20.0),
                        along_branch: 0.0,
                        moment: 0.0,
                    });
                    mesh.vertices.len() as u32 - 1
                });
            mesh.indices.push(index);
        }
    }
}

/// A single stone, partly in the ground. `long` is its longest side in metres.
fn one_stone(stone: &Stone, seed: u64, long: f32) -> TreeShape {
    let stone = Stone {
        half: scaled(stone.half, long),
        ..*stone
    };
    both(|mesh, detailed| {
        let at = [0.0, stone.half[1] * 0.45, 0.0];
        stone.add(mesh, at, 0.0, 0.12, seed, if detailed { 3 } else { 2 });
    })
}

/// Stones of many sizes, close together in a circle. Half of them are smaller than
/// `long`, and sizes vary like those below real cliffs: by a factor of 2 for most.
fn many_stones(stone: &Stone, seed: u64, count: u32, radius: f32, long: f32) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        for number in 0..count {
            // Golden angles spread them evenly.
            let far = radius * ((number as f32 + 0.5) / count as f32).sqrt();
            let around = number as f32 * 2.399_963;
            // The sum of a few random numbers is close to a bell curve.
            let luck: f32 = (0..4).map(|_| random.between(-1.0, 1.0)).sum::<f32>() / 1.15;
            let long = (long * (luck * 0.6).exp()).min(radius * 0.7);
            let stone = Stone {
                half: scaled(stone.half, long),
                moss: stone.moss * random.between(0.0, 2.0),
                ..*stone
            };
            let at = [
                around.cos() * far,
                stone.half[1] * random.between(0.1, 0.8),
                around.sin() * far,
            ];
            let [turn, tip] = [random.between(0.0, TAU), random.between(-0.4, 0.4)];
            let steps = 1 + u32::from(detailed && long > 0.18);
            stone.add(mesh, at, turn, tip, seed * 100 + u64::from(number), steps);
        }
    })
}

/// Rock in its place: blocks in layers between three sets of cracks. The upper and
/// outer ones have weathered most. The whole thing goes on below the ground.
fn outcrop(seed: u64, size: Vector, block: Vector) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        // As if the ground were this much higher at the back.
        let deep = 1.2 + size[2] * 0.5;
        let layers = ((size[1] + deep) / block[1]).ceil() as i32;
        for layer in 0..layers {
            let bottom = layer as f32 * block[1] - deep;
            let up = ((bottom + block[1]) / size[1]).clamp(0.0, 1.0);
            // It gets narrower towards the top.
            let shrink = 1.0 - 0.55 * up * up;
            let [across, back] =
                [0, 2].map(|axis| ((size[axis] * shrink / block[axis]).round() as i32).max(1));
            let shift = random.between(-0.5, 0.5) * block[0];
            for x in 0..across {
                for z in 0..back {
                    let luck = random.between(0.0, 1.0);
                    let push = [0, 1, 2].map(|_| random.between(-1.0, 1.0));
                    let turn = random.between(-0.09, 0.09);
                    // Some have fallen out near the top. Those inside can't be seen.
                    let is_inside = x > 0 && x < across - 1 && z > 0 && z < back - 1;
                    if luck < 0.3 * up || is_inside && up < 0.95 {
                        continue;
                    }
                    let place = [
                        (x as f32 - (across - 1) as f32 * 0.5) * block[0] + shift + push[0] * 0.07,
                        bottom + block[1] * 0.5 + push[1] * 0.02,
                        (z as f32 - (back - 1) as f32 * 0.5) * block[2] + push[2] * 0.12,
                    ];
                    let stone = Stone {
                        half: [0, 1, 2].map(|axis| block[axis] * (0.52 + 0.05 * push[axis])),
                        sharp: mix(24.0, 13.0, up),
                        chips: 5,
                        moss: 0.55,
                        ..Stone::ANDESITE
                    };
                    let number = (layer * 256 + x * 16 + z) as u64;
                    // Only a steep slope shows anything of the lower ones.
                    let is_buried = bottom + block[1] < -0.2;
                    let steps = 1 + u32::from(detailed && !is_buried) + u32::from(!is_buried);
                    stone.add(
                        mesh,
                        place,
                        turn,
                        0.05 * push[2],
                        seed * 4096 + number,
                        steps,
                    );
                }
            }
        }
    })
}

/// A fallen trunk along x, with its foot at the left.
/// How high the middle of a log is at each stage of decay, in halves of its width.
const LOG_UP: [f32; 5] = [0.95, 0.85, 0.62, 0.22, -0.02];
/// How high its top is above that. The game has the sum of both in `LOG_TOPS`.
const LOG_FLAT: [f32; 5] = [1.0, 0.99, 0.94, 0.78, 0.6];

struct Log {
    /// From 1, freshly fallen, to 5, a soft mound: the classes that foresters use.
    decay: u8,
    long: f32,
    /// How thick it is at both ends.
    wide: [f32; 2],
    /// Whether the plate of roots came out of the ground with it.
    roots: bool,
    /// Whether it is a piece of a tree, with splintered ends.
    broken: bool,
}

impl Log {
    fn shape(&self, seed: u64) -> TreeShape {
        both(|mesh, detailed| self.add(mesh, detailed, seed))
    }

    fn radius(&self, along: f32) -> f32 {
        mix(self.wide[0], self.wide[1], along) * 0.5
    }

    /// Its middle at a place along it, from 0 to 1.
    fn middle(&self, along: f32) -> Vector {
        // Branches hold a new one up. Later it lies on the ground, and sinks in.
        let up = LOG_UP[usize::from(self.decay) - 1];
        let bent = 0.12 * (along * 5.0).sin() * f32::from(self.decay >= 3);
        [(along - 0.5) * self.long, self.radius(along) * up, bent]
    }

    fn add(&self, mesh: &mut TreeMesh, detailed: bool, seed: u64) {
        let decay = usize::from(self.decay) - 1;
        let mut random = Random(seed);
        // It loses its round shape once it can't carry itself.
        let flat = LOG_FLAT[decay];
        let spread = [1.0, 1.0, 1.03, 1.15, 1.35][decay];
        let rough = [0.04, 0.05, 0.1, 0.2, 0.4][decay];
        let moss = [0.0, 0.12, 0.5, 0.95, 1.1][decay];
        let bark = [1.0, 0.85, 0.35, 0.05, 0.0][decay];
        let [rings, sides] = if detailed {
            [(self.long * 3.2) as usize, 18]
        } else {
            [(self.long * 0.8) as usize, 9]
        };
        let wide = sides + 1;
        let mut places = Vec::new();
        for ring in 0..=rings {
            let along = ring as f32 / rings as f32;
            let middle = self.middle(along);
            // Ragged where it broke, and thin at the end of a mound.
            let end = along.min(1.0 - along) * self.long;
            let closing = if decay == 4 && self.broken {
                // Short ones would only be a point at both ends.
                step(-0.12, 0.75, end).sqrt()
            } else if decay == 4 {
                step(-0.1, 1.6, end)
            } else {
                1.0
            };
            for side in 0..=sides {
                let (sin, cos) = ((side % sides) as f32 / sides as f32 * TAU).sin_cos();
                let far = self.radius(along) * closing;
                let place = add(middle, [0.0, sin * far * flat, cos * far * spread], 1.0);
                let lumps = bumps(scaled(place, 1.7), seed) + 0.5 * bumps(scaled(place, 5.0), seed);
                let far = (lumps - 0.75) * 2.0 * rough * far;
                let splinters = if self.broken && (ring == 0 || ring == rings) {
                    self.splinters(side % sides, seed + ring as u64)
                } else {
                    0.0
                };
                let inwards = if ring == 0 { splinters } else { -splinters };
                places.push(add(place, [inwards, sin * far, cos * far], 1.0));
            }
        }
        let mut triangles = Vec::new();
        for ring in 0..rings {
            for side in 0..sides {
                let here = ring * wide + side;
                let [next, after] = [here + 1, here + wide];
                // In this order `normals` makes them point outwards.
                triangles.extend([[here, after, next], [next, after, after + 1]]);
            }
        }
        let mut normals = normals(&places, &triangles);
        // The seam is one line, but there are two corners on it.
        for ring in 0..=rings {
            let [first, last] = [ring * wide, ring * wide + sides];
            let both = unit(add(normals[first], normals[last], 1.0));
            [normals[first], normals[last]] = [both; 2];
        }
        let mossy = |corner: usize| {
            let (place, normal) = (places[corner], normals[corner]);
            let lumps = bumps(scaled(place, 2.4), 80) + 0.5 * bumps(scaled(place, 7.0), 81);
            let all = normal[1] * 0.6 + lumps * 0.6 + moss * 0.7 - 0.15;
            if moss > 0.0 { step(1.0, 1.3, all) } else { 0.0 }
        };
        for triangle in &triangles {
            let middle = places[triangle[0]];
            let patch = bumps(scaled(middle, 1.4), seed + 1) * 0.7
                + bumps(scaled(middle, 4.0), seed + 2) * 0.3;
            let has_bark = patch < bark;
            let is_moss = triangle.iter().map(|corner| mossy(*corner)).sum::<f32>() > 2.85;
            let picture = match (is_moss, has_bark) {
                (true, _) => Picture::Moss,
                (false, true) => Picture::Bark,
                (false, false) => Picture::RottenWood,
            };
            for corner in triangle {
                let (place, normal) = (places[*corner], normals[*corner]);
                let green = mossy(*corner);
                // Wood that has just lost its bark is pale and grey, and gets browner.
                let wood = match (has_bark, decay) {
                    (true, _) => [255.0, 240.0, 222.0],
                    (false, 0..=2) => [232.0, 230.0, 226.0],
                    _ => [226.0, 206.0, 190.0],
                };
                // Moss on its own picture has its own colour.
                let (wood, leaves) = if is_moss {
                    ([200.0, 190.0, 165.0], [245.0, 250.0, 235.0])
                } else {
                    (wood, [170.0, 206.0, 96.0])
                };
                let color = [0, 1, 2].map(|part| mix(wood[part], leaves[part], green) as u8);
                let sky = mix(0.35, 1.0, step(-0.05, self.radius(0.5) * 1.2, place[1]));
                let (ring, side) = (corner / wide, corner % wide);
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertices.push(TreeVertex {
                    position: place,
                    normal,
                    open_sky: sky,
                    color,
                    material: picture as u8,
                    uv: [
                        side as f32 / sides as f32 * (self.wide[0] * PI / 1.6).ceil(),
                        ring as f32 / rings as f32 * self.long / 1.6,
                    ],
                    along_branch: 0.0,
                    moment: 0.0,
                });
            }
        }
        if decay < 4 {
            for (ring, facing) in [(0, -1.0), (rings, 1.0)] {
                self.end(mesh, &places[ring * wide..(ring + 1) * wide], facing);
            }
        }
        if decay <= 2 {
            self.stubs(mesh, detailed, &mut random);
        }
        if self.roots {
            self.root_plate(mesh, detailed, seed);
        }
        if decay >= 3 {
            // Red huckleberry and young hemlocks like to start on rotten wood.
            for _ in 0..(self.long * 0.9) as u32 {
                let along = random.between(0.08, 0.92);
                let foot = add(
                    self.middle(along),
                    [0.0, self.radius(along) * flat * 0.8, 0.0],
                    1.0,
                );
                let ribbon = Ribbon {
                    from: foot,
                    heading: random.between(0.0, TAU),
                    rise: random.between(0.9, 1.45),
                    bend: 0.5,
                    long: random.between(0.25, 0.6),
                    wide: 0.3,
                    picture: Picture::RedHuckleberry,
                    color: [235, 240, 235],
                    sky: 0.95,
                };
                ribbon.add(mesh, if detailed { 3 } else { 1 });
            }
        }
    }

    /// How far a break goes into the wood on one side, in metres. Wood splits along its
    /// length, so neighbours can be far apart.
    fn splinters(&self, side: usize, seed: u64) -> f32 {
        let mut random = Random(seed * 977 + side as u64);
        let deep = random.between(0.0, 1.0);
        // Less than the way to the next ring of corners. Rot makes breaks blunt.
        deep * deep * [0.26, 0.26, 0.24, 0.16, 0.0][usize::from(self.decay) - 1]
    }

    /// Where it broke or was cut off by time.
    fn end(&self, mesh: &mut TreeMesh, ring: &[Vector], facing: f32) {
        let sum = ring[1..]
            .iter()
            .fold([0.0; 3], |sum, place| add(sum, *place, 1.0));
        let mut middle = scaled(sum, 1.0 / (ring.len() - 1) as f32);
        if self.broken {
            // The heart rots first.
            middle[0] -= facing * [0.0, 0.03, 0.12, 0.2, 0.0][usize::from(self.decay) - 1];
        }
        let color = if self.decay <= 2 {
            [250, 232, 205]
        } else {
            [190, 165, 145]
        };
        let first = mesh.vertices.len() as u32;
        for place in std::iter::once(&middle).chain(ring) {
            let flat = [place[1], place[2]];
            mesh.vertices.push(TreeVertex {
                position: *place,
                normal: [facing, 0.0, 0.0],
                open_sky: 0.7,
                color,
                material: Picture::RottenWood as u8,
                uv: flat.map(|at| at / PICTURE_SIZE + 20.0),
                along_branch: 0.0,
                moment: 0.0,
            });
        }
        for side in 0..ring.len() as u32 - 1 {
            mesh.indices
                .extend([first, first + side + 1, first + side + 2]);
        }
    }

    /// What is left of its branches.
    fn stubs(&self, mesh: &mut TreeMesh, detailed: bool, random: &mut Random) {
        let most = [1.5, 0.7, 0.25][usize::from(self.decay) - 1];
        for _ in 0..(self.long * 2.2) as u32 {
            let along = random.between(0.25, 1.0);
            let around = random.between(0.1, PI - 0.1);
            let long = most * random.between(0.2, 1.0);
            let from = self.middle(along);
            // Leaning towards the top.
            let towards = unit([0.45, around.sin(), around.cos()]);
            let thick = self.radius(along) * random.between(0.1, 0.17);
            let start = self.radius(along) * 0.8;
            let bent = [random.between(-0.15, 0.15), random.between(-0.3, 0.05), 0.0];
            let path = [
                (add(from, towards, start), thick),
                (add(from, towards, start + long * 0.5), thick * 0.75),
                (
                    add(add(from, towards, start + long), bent, long),
                    thick * 0.3,
                ),
            ];
            tube(mesh, &path, if detailed { 6 } else { 3 }, [235, 222, 208]);
        }
    }

    /// The roots of a tree that the wind has blown over, with soil and stones.
    fn root_plate(&self, mesh: &mut TreeMesh, detailed: bool, seed: u64) {
        let radius = self.wide[0] * 1.35;
        let foot = add(self.middle(0.0), [-0.1, 0.0, 0.0], 1.0);
        let soil = Stone {
            half: [0.24, radius, radius * 1.15],
            sharp: 5.0,
            chips: 14,
            color: [168.0, 132.0, 104.0],
            moss: 0.0,
        };
        soil.add(mesh, foot, 0.0, 0.1, seed, if detailed { 3 } else { 2 });
        let mut random = Random(seed + 5);
        for number in 0..18 {
            let around = number as f32 / 18.0 * TAU + random.between(-0.15, 0.15);
            let long = radius * random.between(0.35, 0.95);
            let thick = random.between(0.025, 0.075);
            let out = |far: f32, back: f32, droop: f32| {
                let place = [back, around.sin() * far - droop, around.cos() * far * 1.1];
                add(foot, place, 1.0)
            };
            let back = random.between(-0.5, 0.15);
            let path = [
                (out(radius * 0.55, 0.0, 0.0), thick),
                (out(radius * 0.9, back * 0.3, 0.0), thick * 0.8),
                (
                    out(radius * 0.9 + long * 0.5, back, long * 0.1),
                    thick * 0.5,
                ),
                (
                    out(radius * 0.9 + long, back * 1.5, long * 0.35),
                    thick * 0.15,
                ),
            ];
            tube(mesh, &path, if detailed { 6 } else { 3 }, [176, 150, 130]);
        }
    }
}

/// Wood along a path, with its radius at every place.
pub(crate) fn tube(mesh: &mut TreeMesh, path: &[(Vector, f32)], sides: u32, color: [u8; 3]) {
    let first = mesh.vertices.len() as u32;
    let ahead = unit(add(path[path.len() - 1].0, path[0].0, -1.0));
    let other = if ahead[1].abs() < 0.8 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = unit(cross(ahead, other));
    let up = cross(right, ahead);
    let mut far = 0.0;
    for (index, (place, radius)) in path.iter().enumerate() {
        if index > 0 {
            far += length(add(*place, path[index - 1].0, -1.0));
        }
        for side in 0..=sides {
            let part = side as f32 / sides as f32;
            let (sin, cos) = (part * TAU).sin_cos();
            let normal = add(scaled(right, cos), up, sin);
            let place = add(*place, normal, *radius);
            mesh.vertices.push(TreeVertex {
                position: place,
                normal,
                open_sky: mix(0.5, 0.95, step(-0.05, 0.35, place[1])),
                color,
                material: Picture::Bark as u8,
                uv: [part * 0.25, far / 1.6],
                along_branch: 0.0,
                moment: 0.0,
            });
        }
    }
    for ring in 0..path.len() as u32 - 1 {
        for side in 0..sides {
            let here = first + ring * (sides + 1) + side;
            let above = here + sides + 1;
            mesh.indices
                .extend([here, here + 1, above + 1, here, above + 1, above]);
        }
    }
}

/// Low plants that cover the ground, 3 to 15 cm tall.
struct Carpet {
    /// Leaves that lie nearly flat, seen from above.
    flat: Picture,
    /// How high those are, in metres.
    high: [f32; 2],
    /// Shoots that stand up between them, which is what one sees from the side.
    shoot: Picture,
    shoots: u32,
    long: [f32; 2],
    rise: [f32; 2],
}

const TRAILING: Carpet = Carpet {
    flat: Picture::Trailing,
    high: [0.025, 0.06],
    shoot: Picture::RedHuckleberry,
    shoots: 22,
    long: [0.07, 0.13],
    rise: [0.3, 0.9],
};

const WHORLS: Carpet = Carpet {
    flat: Picture::Whorls,
    high: [0.05, 0.09],
    shoot: Picture::Salal,
    shoots: 18,
    long: [0.08, 0.14],
    rise: [0.4, 1.0],
};

/// Young ferns between creeping stems.
const SPROUTS: Carpet = Carpet {
    flat: Picture::Trailing,
    high: [0.025, 0.05],
    shoot: Picture::SwordFern,
    shoots: 34,
    long: [0.13, 0.24],
    rise: [0.4, 1.0],
};

fn carpet(seed: u64, carpet: &Carpet) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        let cards = if detailed { 13 } else { 7 };
        for number in 0..cards {
            let around = number as f32 * 2.399_963;
            // An uneven edge.
            let far = 0.78 * (number as f32 / cards as f32).sqrt() * random.between(0.8, 1.1);
            let up = random.between(carpet.high[0], carpet.high[1]);
            let at = [around.cos() * far, up, around.sin() * far];
            let most = up * 0.8;
            let lean = [
                random.between(-most, most),
                0.0,
                random.between(-most, most),
            ];
            let sky = random.between(0.7, 1.0);
            let size = random.between(0.2, 0.27) * if detailed { 1.0 } else { 1.35 };
            card(
                mesh,
                at,
                size,
                around,
                lean.map(|part| part / size),
                (carpet.flat, sky),
            );
        }
        let shoots = carpet.shoots;
        for number in 0..shoots {
            let around = number as f32 * 2.399_963 + 1.0;
            let far = 0.85 * (number as f32 / shoots as f32).sqrt();
            let heading = random.between(0.0, TAU);
            let long = random.between(carpet.long[0], carpet.long[1]);
            let rise = random.between(carpet.rise[0], carpet.rise[1]);
            let shade = random.between(195.0, 245.0);
            // The picture of fronds is as light as the freshest ones.
            let is_fern = carpet.shoot == Picture::SwordFern;
            let shade = (shade * if is_fern { 0.75 } else { 1.0 }) as u8;
            if !detailed && number % 3 > 0 {
                continue;
            }
            let ribbon = Ribbon {
                from: [around.cos() * far, 0.0, around.sin() * far],
                heading,
                rise,
                bend: 0.6,
                long: long * if detailed { 1.0 } else { 1.2 },
                wide: long
                    * if carpet.shoot == Picture::SwordFern {
                        0.3
                    } else {
                        0.8
                    },
                picture: carpet.shoot,
                color: [shade, shade, shade - 10],
                sky: 1.0,
            };
            ribbon.add(mesh, if detailed { 2 } else { 1 });
        }
    })
}

/// What state dead wood is in, which decides its colour. Rain washes the bark off dead twigs
/// and the sun bleaches them, so dry ones are nearly white. Water makes wood darker, and on the
/// ground it stays wet and rots. What has lain there for long is lumpy, with things growing
/// on it.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Dry,
    Wet,
    Grown,
}

/// The random numbers for twigs, two kinds of litter, two piles and two limbs. Found by trying
/// until each had as much wood of every thickness as `game::WOOD_METRES` says, which is what
/// makes the forest match the survey.
const SEEDS: [u64; 7] = [50, 115, 111, 719, 525, 324, 118];

/// How much a stick can turn from one piece to the next, in radians, if it had only one. A
/// guess, by eye.
const BEND: f32 = 0.9;
/// How much of that goes up and down. A bent stick rolls over until most of its bend lies flat.
const FLATTER: f32 = 0.6;

/// The place on a crooked piece of wood that is nearest to a part of its length, from 0 to 1.
/// Twigs grow where it bends.
fn knot(path: &[Vector], part: f32) -> Vector {
    path[(part * (path.len() - 1) as f32).round() as usize]
}

/// Dead wood on the ground, and how much of it there is.
struct Wood<'a> {
    mesh: &'a mut TreeMesh,
    random: Random,
    /// Its own random numbers for the shape of sticks, so that a stick with more bends doesn't
    /// move all others.
    bends: Random,
    /// Bends don't rise above this, in metres.
    highest: f32,
    /// Metres of wood up to 6, 25, 76 and 229 mm thick: the classes of surveys.
    lengths: [f32; 4],
}

impl Wood<'_> {
    /// Whether a piece is wet: more likely close to the ground, where it doesn't dry, and in
    /// wet places. `wet` goes from 0 to 1.
    fn state(&mut self, up: f32, wet: f32) -> State {
        // Air reaches it from below at about 10 cm.
        let likely = mix(wet, wet * 0.3, step(0.02, 0.12, up));
        if self.random.between(0.0, 1.0) >= likely {
            State::Dry
        } else if self.random.between(0.0, 1.0) < 0.3 {
            State::Grown
        } else {
            State::Wet
        }
    }

    /// A crooked piece that starts at `from`, and the places along it. `up` is how much it
    /// rises for each metre, and `thick` is half of its thickness at the start.
    fn stick(
        &mut self,
        from: Vector,
        [heading, up]: [f32; 2],
        [long, thick]: [f32; 2],
        [pieces, sides]: [u32; 2],
        state: State,
    ) -> Vec<Vector> {
        let each = long / pieces as f32;
        // Up and down as well, or it would be a straight line for someone who looks at it from
        // the side.
        let mut turns = |much: f32| -> Vec<f32> {
            let mut now = 0.0;
            let turn = |_| {
                let before = now;
                now += self.bends.between(-much, much);
                before
            };
            (0..pieces).map(turn).collect()
        };
        // Many small bends or a few large ones: it ends up about as crooked.
        let much = BEND / (pieces as f32).sqrt();
        let (aside, rises) = (turns(much), turns(much * FLATTER));
        // Without what they have in common, it still ends as high as it should.
        let average = rises.iter().sum::<f32>() / pieces as f32;
        let mut place = from;
        let mut off = 0.0;
        let mut path = vec![(place, thick)];
        for piece in 1..=pieces {
            let number = piece as usize - 1;
            let heading = heading + aside[number];
            place = add(place, [heading.cos(), 0.0, heading.sin()], each);
            let part = piece as f32 / pieces as f32;
            let half = thick * (1.0 - 0.6 * part);
            // It lies on the ground and doesn't go through it.
            let line = from[1] + up * long * part;
            off += (rises[number] - average) * each;
            place[1] = (line + off)
                .min(self.highest.max(line))
                .max(line.min(half * 0.6));
            // Thickness between the two ends, in millimetres.
            let wide = (path[path.len() - 1].1 + half) * 1000.0;
            let class = [6.4, 25.4, 76.2].iter().position(|most| wide < *most);
            self.lengths[class.unwrap_or(3)] += each;
            // Thicker where twigs once grew, and torn at the end.
            let lumps = match (state, piece < pieces) {
                (State::Grown, true) => [0.8, 1.5],
                (_, true) => [0.85, 1.3],
                (_, false) => [0.3, 1.1],
            };
            path.push((place, half * self.bends.between(lumps[0], lumps[1])));
        }
        let first = self.mesh.vertices.len();
        tube(self.mesh, &path, sides, [255; 3]);
        let light = match state {
            State::Dry => self.random.between(180.0, 250.0),
            State::Wet => self.random.between(95.0, 135.0),
            State::Grown => self.random.between(80.0, 115.0),
        };
        for vertex in &mut self.mesh.vertices[first..] {
            let mut color = [light, light * 0.985, light * 0.96];
            if state == State::Grown {
                // Crusts of lichen in patches, on wood that has gone brown.
                let crust = step(0.55, 0.75, bumps(scaled(vertex.position, 9.0), 5));
                let brown = [light, light * 0.93, light * 0.85];
                color = [0, 1, 2].map(|part| mix(brown[part], [150.0, 156.0, 140.0][part], crust));
            }
            vertex.color = color.map(|part| part.min(255.0) as u8);
            vertex.material = Picture::BareWood as u8;
        }
        path.into_iter().map(|(place, _)| place).collect()
    }
}

/// Makes both meshes of something with wood in it.
fn wooden(seed: u64, make: impl Fn(&mut Wood, bool)) -> TreeShape {
    both(|mesh, detailed| {
        make(
            &mut Wood {
                mesh,
                random: Random(seed),
                bends: Random(seed + 9000),
                highest: f32::MAX,
                lengths: [0.0; 4],
            },
            detailed,
        );
    })
}

/// Twigs of 1 to 4 mm and cones, close together: what lies where no larger piece has fallen.
fn twigs(wood: &mut Wood, detailed: bool) {
    for number in 0..70 {
        let around = wood.random.between(0.0, TAU);
        let far = 1.05 * wood.random.between(0.0, 1.0f32).sqrt();
        let large = wood.random.between(0.0, 1.0).powi(2);
        let long = mix(0.06, 0.32, large);
        let thick = mix(0.0009, 0.0026, large);
        let heading = wood.random.between(0.0, TAU);
        let from = [
            around.cos() * far - heading.cos() * long * 0.5,
            thick + wood.random.between(0.0, 0.012),
            around.sin() * far - heading.sin() * long * 0.5,
        ];
        let up = wood.random.between(0.0, 0.1);
        let state = wood.state(0.0, 0.45);
        if detailed {
            // Nobody sees a bend in the shortest ones.
            let pieces = 1 + u32::from(long > 0.16) + u32::from(long > 0.24);
            wood.stick(from, [heading, up], [long, thick], [pieces, 3], state);
        } else if number % 7 == 0 {
            wood.stick(from, [heading, up], [long, thick * 2.0], [1, 3], state);
        }
    }
    // Cones of Douglas-fir are 5 to 9 cm long, and those of hemlock 2 cm.
    for number in 0..if detailed { 9 } else { 4 } {
        let around = number as f32 * 2.399_963 + 0.9;
        let far = 0.95 * wood.random.between(0.0, 1.0f32).sqrt();
        let long = if number % 3 == 0 {
            wood.random.between(0.05, 0.085)
        } else {
            0.024
        };
        let heading = wood.random.between(0.0, TAU);
        let thick = long * 0.24;
        let at = |along: f32| {
            let out = long * along;
            [
                around.cos() * far + heading.cos() * out,
                thick * 0.8,
                around.sin() * far + heading.sin() * out,
            ]
        };
        let path = [
            (at(0.0), thick * 0.5),
            (at(0.35), thick),
            (at(1.0), thick * 0.25),
        ];
        tube(
            wood.mesh,
            &path,
            if detailed { 5 } else { 3 },
            [225, 175, 135],
        );
    }
}

/// Twigs up to 2.5 cm thick with flakes of bark. `wet` is the share of pieces that are.
fn litter(wood: &mut Wood, detailed: bool, wet: f32) {
    for number in 0..34 {
        let around = wood.random.between(0.0, TAU);
        let far = 1.0 * wood.random.between(0.0, 1.0f32).sqrt();
        // Many short and thin ones, and few long ones.
        let large = wood.random.between(0.0, 1.0).powi(2);
        let long = mix(0.12, 0.95, large);
        let thick = mix(0.0025, 0.013, large);
        let heading = wood.random.between(0.0, TAU);
        let up = wood.random.between(0.0, 0.12);
        // Its middle is at that place, and not its end.
        let from = [
            around.cos() * far - heading.cos() * long * 0.5,
            thick * 0.6 + wood.random.between(0.0, 0.02),
            around.sin() * far - heading.sin() * long * 0.5,
        ];
        let state = wood.state(from[1] + up * long * 0.5, wet);
        if detailed {
            let pieces = if long > 0.3 { 4 } else { 2 };
            let path = wood.stick(from, [heading, up], [long, thick], [pieces, 3], state);
            if number % 4 == 0 {
                let middle = knot(&path, 0.5);
                let size = [long * 0.4, thick * 0.6];
                wood.stick(middle, [heading + 0.7, 0.1], size, [1, 3], state);
            }
        } else if number % 3 == 0 {
            // Fewer and thicker, to look as dense.
            let pieces = if long > 0.55 { 2 } else { 1 };
            wood.stick(from, [heading, up], [long, thick * 1.7], [pieces, 3], state);
        }
    }
    for number in 0..if detailed { 6 } else { 2 } {
        let around = number as f32 * 2.399_963 + 0.5;
        let far = 0.9 * wood.random.between(0.0, 1.0f32).sqrt();
        let from = [around.cos() * far, 0.012, around.sin() * far];
        let heading = wood.random.between(0.0, TAU);
        let long = wood.random.between(0.05, 0.14);
        let ahead = [heading.cos(), wood.random.between(0.0, 0.2), heading.sin()];
        let to = add(from, ahead, long);
        slab(wood.mesh, from, to, [long * 0.8, 0.004], &mut wood.random);
    }
}

/// Fallen branches that lie across each other, up to `high` metres. Old piles have sunk down
/// and stay wet, and in new ones the air dries what lies on top.
fn pile(wood: &mut Wood, detailed: bool, high: f32, wet: f32) {
    wood.highest = high - 0.03;
    // Most of them came down the same way.
    let main = wood.random.between(0.0, TAU);
    const COUNT: u32 = 26;
    for number in 0..COUNT {
        let part = number as f32 / COUNT as f32;
        let large = wood.random.between(0.0, 1.0f32).powf(1.1);
        let long = mix(0.7, 2.3, large);
        let thick = mix(0.007, 0.032, large);
        let heading = main + wood.random.between(-1.3, 1.3) + (number % 4 / 3) as f32 * 1.5;
        let [x, z] = [0, 1].map(|_| wood.random.between(-0.6, 0.6) * (1.1 - part));
        // Later ones lie on top, and lean down to one side.
        let middle = high * 0.8 * part.sqrt() * wood.random.between(0.5, 1.0);
        let lean = wood.random.between(0.0, 1.0) * middle.min(0.3) / (long * 0.5);
        let from = [
            x - heading.cos() * long * 0.5,
            (middle - lean * long * 0.5).max(thick),
            z - heading.sin() * long * 0.5,
        ];
        // Nothing sticks out above the pile.
        let up = lean.min((high - 0.05 - from[1]) / long);
        let state = wood.state(middle, wet);
        if !detailed && number % 2 == 1 {
            continue;
        }
        let (wider, shape) = if detailed {
            (1.0, [6, 3])
        } else {
            (1.4, [2, 3])
        };
        let path = wood.stick(from, [heading, up], [long, thick * wider], shape, state);
        for twig in 0..if detailed { 3 } else { 1 } {
            let along = 0.35 + twig as f32 * 0.17;
            let start = knot(&path, along);
            let side = if twig % 2 == 0 { 0.8 } else { -0.8 };
            let to = [heading + side, wood.random.between(-0.1, 0.15)];
            let size = [long * wood.random.between(0.15, 0.35), thick * 0.35 * wider];
            wood.stick(start, to, size, [if detailed { 2 } else { 1 }, 3], state);
        }
    }
}

/// A large branch or the trunk of a small tree, along x. `long` and `wide` in metres. Most of
/// these are rotten: two thirds of their weight in surveys.
fn limb(wood: &mut Wood, detailed: bool, [long, wide]: [f32; 2]) {
    let pieces = if detailed { 14 } else { 5 };
    let half = wide * 0.5;
    let from = [-long * 0.5, half * 0.55, 0.0];
    let first = wood.mesh.vertices.len();
    wood.stick(
        from,
        [0.0, 0.0],
        [long, half * 1.4],
        [pieces, if detailed { 8 } else { 4 }],
        State::Grown,
    );
    for vertex in &mut wood.mesh.vertices[first..] {
        // Rotten wood, darker in places and with crusts of lichen.
        let [x, _, z] = vertex.position;
        let patch = bumps([x * 1.4, 0.0, z * 9.0], 6);
        let light = mix(
            105.0,
            185.0,
            bumps([x * 5.0, vertex.normal[1] * 2.0, vertex.normal[2] * 2.0], 7),
        );
        vertex.material = Picture::RottenWood as u8;
        if patch > 0.72 {
            vertex.color = [150, 160, 135];
        } else {
            vertex.color = [light, light * 0.95, light * 0.9].map(|part| part as u8);
        }
        // It has to stay near its line, where the game has looked for level ground.
        let along = vertex.position[0] / long;
        vertex.position[2] = vertex.position[2].clamp(-0.9, 0.9) * mix(1.0, 0.6, along.abs() * 2.0);
    }
    for number in 0..if detailed { 11 } else { 4 } {
        let along = wood.random.between(-0.42, 0.45);
        let side = if number % 2 == 0 { 1.0 } else { -1.0 };
        // Only stubs are left of most of them.
        let size = [
            wood.random.between(0.0, 1.0f32).powi(2) * 0.9 + 0.08,
            half * 0.22,
        ];
        let to = [
            side * wood.random.between(0.7, 1.3),
            wood.random.between(-0.1, 0.6),
        ];
        let state = wood.state(0.1, 0.5);
        let middle = &wood.mesh.vertices[first..];
        let near = |corner: &&TreeVertex| (corner.position[0] - along * long).abs();
        let start = middle.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
        let z = start.map_or(0.0, |corner| corner.position[2]);
        wood.stick([along * long, half * 0.7, z], to, size, [3, 3], state);
    }
}

/// Soil and litter that have piled up around a trunk with this radius. Uphill, at +x, the
/// trunk holds back what comes down the slope.
fn mound(seed: u64, trunk: f32) -> TreeShape {
    /// How far out, in radii of the trunk. The last two go into the ground.
    const RINGS: [f32; 8] = [0.5, 1.0, 1.4, 1.8, 2.3, 2.8, 3.2, 3.4];
    both(|mesh, detailed| {
        let sides = if detailed { 28 } else { 14 };
        let rings: Vec<_> = (RINGS.into_iter().enumerate())
            .filter(|(number, _)| detailed || number % 2 == 1)
            .map(|(_, ring)| ring)
            .collect();
        let place = |ring: f32, angle: f32| {
            let (sin, cos) = angle.sin_cos();
            // Roots divide it into lobes.
            let lobes = bumps([cos * 1.7, 0.0, sin * 1.7], seed);
            let far = ring * (0.8 + 0.4 * lobes + 0.12 * cos);
            let small = bumps([cos * far * 2.0, 5.0, sin * far * 2.0], seed + 1);
            let top = mix(0.10, 0.36, 0.5 + 0.5 * cos) * (0.6 + 0.8 * lobes);
            let up = top * (1.0 - step(0.9, 3.0, ring)) * (0.75 + 0.5 * small)
                - 0.05 * step(2.3, 3.2, ring)
                - 0.4 * step(3.2, 3.4, ring);
            [far * cos * trunk, up * trunk, far * sin * trunk]
        };
        for ring in &rings {
            for side in 0..=sides {
                let angle = side as f32 / sides as f32 * TAU;
                let [out, in_] = [0.05, -0.05].map(|more| place(ring + more, angle));
                let [on, back] = [0.05, -0.05].map(|more| place(*ring, angle + more));
                let normal = cross(add(on, back, -1.0), add(out, in_, -1.0));
                mesh.vertices.push(TreeVertex {
                    position: place(*ring, angle),
                    // The skirt that goes into the ground shouldn't look dark.
                    normal: if *ring > 3.0 {
                        [0.0, 1.0, 0.0]
                    } else {
                        unit(normal)
                    },
                    open_sky: mix(0.5, 1.0, step(0.8, 2.4, *ring)),
                    color: [255; 3],
                    material: GROUND,
                    uv: [1.0 - step(1.0, 2.9, *ring), 0.0],
                    along_branch: 0.0,
                    moment: 0.0,
                });
            }
        }
        for ring in 0..rings.len() as u32 - 1 {
            for side in 0..sides {
                let here = ring * (sides + 1) + side;
                let out = here + sides + 1;
                (mesh.indices).extend([here, here + 1, out + 1, here, out + 1, out]);
            }
        }
    })
}

/// Branches and slabs of bark that have come down and lean on a trunk with this radius, at
/// its side towards +x.
fn leaning(seed: u64, trunk: f32) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        for number in 0..11 {
            let around: f32 = random.between(-1.0, 1.0);
            let (sin, cos) = around.sin_cos();
            // The lower end lies outside of the roots.
            let foot = trunk * random.between(1.9, 2.5) + 0.15;
            let high = trunk * random.between(0.7, 1.7) + 0.2;
            let aside = random.between(-0.5, 0.5) * trunk;
            let from = [foot * cos - aside * sin, 0.0, foot * sin + aside * cos];
            let to = [trunk * 1.06 * cos, high, trunk * 1.06 * sin];
            // Some have slid further down, and some stick out above.
            let along = |part: f32| add(from, add(to, from, -1.0), part);
            if number < 3 {
                let size = [trunk * 0.3, 0.012 + trunk * 0.015];
                slab(
                    mesh,
                    along(0.0),
                    along(random.between(0.6, 1.0)),
                    size,
                    &mut random,
                );
                continue;
            }
            // Many thin ones, and few thick ones.
            let thick = mix(0.006, 0.032, random.between(0.0, 1.0).powi(3)) * (0.5 + trunk);
            let long = random.between(0.55, 1.35);
            let mut path = Vec::new();
            for piece in 0..5 {
                let part = piece as f32 / 4.0;
                let bent = [0, 1, 2].map(|_| random.between(-0.04, 0.04) * trunk);
                path.push((
                    add(along(part * long), bent, 1.0),
                    thick * (1.0 - 0.7 * part),
                ));
            }
            // It stands in the air, so it is dry.
            let light = random.between(195.0, 250.0) as u8;
            let first = mesh.vertices.len();
            tube(mesh, &path, if detailed { 6 } else { 3 }, [light; 3]);
            for vertex in &mut mesh.vertices[first..] {
                vertex.material = Picture::BareWood as u8;
            }
        }
    })
}

/// A flat piece of bark between two places. `thick` is half of its thickness.
fn slab(
    mesh: &mut TreeMesh,
    from: Vector,
    to: Vector,
    [wide, thick]: [f32; 2],
    random: &mut Random,
) {
    let ahead = unit(add(to, from, -1.0));
    let side = unit(cross(ahead, [0.0, 1.0, 0.0]));
    let up = cross(side, ahead);
    let half = wide * random.between(0.3, 0.6);
    let ends = [
        (from, 0.7),
        (add(from, add(to, from, -1.0), 0.5), 1.0),
        (to, 0.6),
    ];
    // Around it once at every end. Corners aren't shared, so that edges are sharp.
    let around = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
    for (face, corner) in around.into_iter().enumerate() {
        let next = around[(face + 1) % 4];
        let out = [corner[0] + next[0], corner[1] + next[1]];
        let normal = unit(add(scaled(side, out[0]), up, out[1]));
        let first = mesh.vertices.len() as u32;
        for (number, (place, narrow)) in ends.into_iter().enumerate() {
            for (edge, [x, y]) in [corner, next].into_iter().enumerate() {
                let position = add(add(place, side, x * half * narrow), up, y * thick);
                mesh.vertices.push(TreeVertex {
                    position,
                    normal,
                    open_sky: mix(0.5, 0.9, step(-0.05, 0.5, position[1])),
                    color: [235, 215, 195],
                    material: Picture::Bark as u8,
                    uv: [0.2 + edge as f32 * half, 0.2 + number as f32 * 0.4],
                    along_branch: 0.0,
                    moment: 0.0,
                });
            }
        }
        for number in 0..2 {
            let here = first + number * 2;
            (mesh.indices).extend([here, here + 1, here + 3, here, here + 3, here + 2]);
        }
    }
}

/// A card that bends over like a frond.
pub(crate) struct Ribbon {
    pub from: Vector,
    pub heading: f32,
    /// How steeply it starts, and how much less it rises at the end, in radians.
    pub rise: f32,
    pub bend: f32,
    pub long: f32,
    pub wide: f32,
    pub picture: Picture,
    pub color: [u8; 3],
    /// How much light its tip gets.
    pub sky: f32,
}

impl Ribbon {
    pub(crate) fn add(&self, mesh: &mut TreeMesh, pieces: u32) {
        let first = mesh.vertices.len() as u32;
        let (sin, cos) = self.heading.sin_cos();
        let across = [-sin, 0.0, cos];
        let mut place = self.from;
        for piece in 0..=pieces {
            let along = piece as f32 / pieces as f32;
            // More and more towards the tip.
            let angle = |along: f32| self.rise - self.bend * along.powf(1.3);
            if piece > 0 {
                let (up, out) = angle(along - 0.5 / pieces as f32).sin_cos();
                let ahead = [out * cos, up, out * sin];
                place = add(place, ahead, self.long / pieces as f32);
            }
            let (up, out) = angle(along).sin_cos();
            let normal = [-up * cos, out, -up * sin];
            for side in [-1.0f32, 0.0, 1.0] {
                // Both halves lean up a little, like an open book.
                let lift = side.abs() * self.wide * 0.09;
                let corner = add(place, across, side * self.wide * 0.5);
                mesh.vertices.push(TreeVertex {
                    position: add(corner, normal, lift),
                    // How it really lies: the shader makes the light softer.
                    normal: unit(add(normal, across, -side * 0.3)),
                    open_sky: mix(0.4, self.sky, along.sqrt()),
                    color: self.color,
                    material: self.picture as u8,
                    uv: [0.5 + side * 0.5, along * 0.998],
                    along_branch: along * self.long * 2.0,
                    moment: (self.heading / TAU).rem_euclid(1.0),
                });
            }
        }
        for piece in 0..pieces {
            for half in 0..2 {
                let here = first + piece * 3 + half;
                let next = here + 3;
                mesh.indices
                    .extend([here, here + 1, next + 1, here, next + 1, next]);
            }
        }
    }
}

/// A flat card. `size` is half of its side, and `lean` moves its corners up and down.
fn card(mesh: &mut TreeMesh, at: Vector, size: f32, turn: f32, lean: Vector, look: (Picture, f32)) {
    let first = mesh.vertices.len() as u32;
    let (sin, cos) = turn.sin_cos();
    let normal = unit([
        lean[2] * sin - lean[0] * cos,
        1.0,
        -lean[0] * sin - lean[2] * cos,
    ]);
    for corner in 0..4 {
        let [x, z] = [corner & 1, corner >> 1].map(|side| side as f32 * 2.0 - 1.0);
        let up = x * lean[0] + z * lean[2];
        let place = [
            (x * cos - z * sin) * size,
            up * size,
            (x * sin + z * cos) * size,
        ];
        mesh.vertices.push(TreeVertex {
            position: add(at, place, 1.0),
            normal,
            open_sky: look.1,
            color: [240, 245, 235],
            material: look.0 as u8,
            uv: [x * 0.5 + 0.5, (z * 0.5 + 0.5) * 0.998],
            along_branch: 0.1,
            moment: turn.fract().abs(),
        });
    }
    mesh.indices
        .extend([first, first + 1, first + 3, first, first + 3, first + 2]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_is_closed_and_faces_outwards() {
        let (places, triangles) = ball(2);
        assert_eq!((places.len(), triangles.len()), (162, 320));
        for [a, b, c] in triangles {
            let [a, b, c] = [a, b, c].map(|corner| places[corner]);
            assert!(dot(cross(add(b, a, -1.0), add(c, a, -1.0)), a) > 0.0);
        }
    }

    #[test]
    fn mounds_are_higher_uphill_and_end_in_the_ground() {
        for (seed, trunk) in [(70, 0.4), (71, 1.0)] {
            let shape = mound(seed, trunk);
            for mesh in &shape.meshes {
                let corners = || mesh.vertices.iter();
                assert!(corners().all(|corner| corner.normal[1] > 0.3));
                let highest = |side: f32| {
                    let there = corners().filter(|corner| corner.position[0] * side > 0.0);
                    there.map(|corner| corner.position[1]).fold(0.0, f32::max)
                };
                // 20 to 60 cm beside a trunk that is 2 m thick.
                let [up, down] = [1.0, -1.0].map(|side| highest(side) / trunk);
                assert!(up > down * 1.3 && (0.2..0.6).contains(&up), "{up} {down}");
                // Its edge is hidden even where the ground isn't flat, and there it looks
                // like the ground around it.
                let far =
                    |corner: &&TreeVertex| corner.uv[0] == 0.0 && corner.position[1] < -0.3 * trunk;
                assert!(corners().filter(far).count() >= 14);
            }
        }
    }

    #[test]
    fn debris_leans_on_the_trunk() {
        for (seed, trunk) in [(72, 0.4), (73, 1.0)] {
            let shape = leaning(seed, trunk);
            let corners = || shape.meshes[0].vertices.iter();
            assert!(
                (0.5..2.5).contains(&(shape.height / trunk)),
                "{}",
                shape.height
            );
            // All of it is on one side, and hardly anything inside of the trunk.
            assert!(corners().all(|corner| corner.position[0] > 0.0));
            let out = |corner: &TreeVertex| corner.position[0].hypot(corner.position[2]) / trunk;
            let inside = corners().filter(|corner| out(corner) < 0.85).count();
            assert!(
                inside * 5 < corners().count(),
                "{inside} of {}",
                corners().count()
            );
            assert!(corners().any(|corner| out(corner) < 1.2 && corner.position[1] > 0.3 * trunk));
        }
    }

    #[test]
    fn what_covers_the_ground_is_as_tall_as_it_should_be() {
        let top = |shape: &TreeShape| {
            let corners = shape.meshes.iter().flat_map(|mesh| &mesh.vertices);
            corners.map(|corner| corner.position[1]).fold(0.0, f32::max)
        };
        // The game makes them up to a third larger or smaller.
        for (seed, plants) in [(80, &TRAILING), (81, &WHORLS), (82, &SPROUTS)] {
            let tall = top(&carpet(seed, plants));
            assert!((0.06..0.22).contains(&tall), "{seed}: {tall}");
        }
        for (seed, high) in [(SEEDS[3], 0.26), (SEEDS[4], 0.40)] {
            let tall = top(&wooden(seed, |wood, detailed| {
                pile(wood, detailed, high, 0.6)
            }));
            assert!((high * 0.75..high + 0.06).contains(&tall), "{seed}: {tall}");
        }
        let tall = top(&wooden(SEEDS[1], |wood, detailed| {
            litter(wood, detailed, 0.3)
        }));
        assert!((0.03..0.2).contains(&tall), "{tall}");
    }

    /// The game counts on these when it compares its forest with surveys.
    #[test]
    fn models_have_as_much_wood_as_the_game_thinks() {
        let lengths = |seed: u64, make: &dyn Fn(&mut Wood)| {
            let mut mesh = TreeMesh::default();
            let mut wood = Wood {
                mesh: &mut mesh,
                random: Random(seed),
                bends: Random(seed + 9000),
                highest: f32::MAX,
                lengths: [0.0; 4],
            };
            make(&mut wood);
            wood.lengths
        };
        let models = [
            lengths(SEEDS[0], &|wood| twigs(wood, true)),
            lengths(SEEDS[1], &|wood| litter(wood, true, 0.3)),
            lengths(SEEDS[2], &|wood| litter(wood, true, 0.8)),
            lengths(SEEDS[3], &|wood| pile(wood, true, 0.26, 0.95)),
            lengths(SEEDS[4], &|wood| pile(wood, true, 0.40, 0.6)),
            lengths(SEEDS[5], &|wood| limb(wood, true, [5.0, 0.11])),
            lengths(SEEDS[6], &|wood| limb(wood, true, [9.0, 0.15])),
        ];
        println!("{models:.1?}");
        for (model, expected) in models.iter().zip(game::WOOD_METRES) {
            for (metres, expected) in model.iter().zip(expected) {
                assert!(
                    (metres - expected).abs() < 0.1 + expected * 0.05,
                    "{model:?}"
                );
            }
        }
    }

    /// From the side, a stick once was a straight line, however it bent on the ground.
    #[test]
    fn sticks_are_crooked_from_the_side_too() {
        let mut mesh = TreeMesh::default();
        let mut wood = Wood {
            mesh: &mut mesh,
            random: Random(1),
            bends: Random(2),
            highest: f32::MAX,
            lengths: [0.0; 4],
        };
        let mut offs = [0.0; 2];
        const COUNT: usize = 200;
        for _ in 0..COUNT {
            let path = wood.stick([0.0, 0.2, 0.0], [0.0, 0.0], [1.0, 0.01], [6, 3], State::Dry);
            // It ends as high as it should, so that piles keep their height.
            assert!((path[6][1] - 0.2).abs() < 0.001, "{path:?}");
            for (off, axis) in offs.iter_mut().zip([1, 2]) {
                let line = |place: &Vector| place[0] / path[6][0] * (path[6][axis] - path[0][axis]);
                let far = |place: &Vector| (place[axis] - path[0][axis] - line(place)).abs();
                *off += path.iter().map(far).fold(0.0, f32::max) / COUNT as f32;
            }
        }
        // Parts of its length: 4 to 15 cm on a stick of 1 m.
        assert!(
            offs.iter().all(|off| (0.04..0.15).contains(off)),
            "{offs:?}"
        );
    }

    /// There are thousands of these around the camera.
    #[test]
    fn what_covers_the_ground_is_cheap() {
        let mut shapes = [(80, &TRAILING), (81, &WHORLS), (82, &SPROUTS)]
            .map(|(seed, plants)| carpet(seed, plants))
            .to_vec();
        shapes.push(wooden(SEEDS[1], |wood, detailed| {
            litter(wood, detailed, 0.3)
        }));
        shapes.push(wooden(SEEDS[0], twigs));
        for shape in shapes {
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            assert!(near < 900 && far < 140, "{near} {far}");
        }
    }

    /// Verdian and others 2021: andesite blocks below cliffs are 0.26 of their length
    /// thick on average, and basalt ones 0.36.
    #[test]
    fn stones_have_the_proportions_of_real_ones() {
        for (kind, thick) in [(Stone::ANDESITE, 0.26), (Stone::BASALT, 0.36)] {
            let mut sum = 0.0;
            for seed in 0..40 {
                let mut mesh = TreeMesh::default();
                kind.add(&mut mesh, [0.0; 3], 0.0, 0.0, seed, 3);
                let far = |axis: usize| {
                    let all = mesh.vertices.iter().map(|vertex| vertex.position[axis]);
                    all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
                };
                sum += far(1) / far(0) / 40.0;
            }
            assert!((sum - thick).abs() < 0.03, "{sum} and not {thick}");
        }
    }

    #[test]
    fn logs_sink_and_flatten_as_they_rot() {
        let tops: Vec<f32> = (1..=5)
            .map(|decay| {
                let log = Log {
                    decay,
                    long: 13.0,
                    wide: [0.55, 0.25],
                    roots: false,
                    broken: false,
                };
                // Half of the thickest part, without branches and seedlings.
                log.middle(0.0)[1]
            })
            .collect();
        assert!(tops.is_sorted_by(|a, b| a > b), "{tops:?}");
    }

    /// Light and moss follow the direction of the surface. It once pointed into the logs, so
    /// their tops were dark and the moss was below.
    #[test]
    fn the_surface_of_logs_points_outwards() {
        for decay in 1..=5 {
            let log = Log {
                decay,
                long: 13.0,
                wide: [0.55, 0.25],
                roots: false,
                broken: false,
            };
            let shape = log.shape(30 + u64::from(decay));
            let [mut outwards, mut all] = [0; 2];
            // The bark, wood and moss around it come first, before ends and branches.
            for vertex in &shape.meshes[1].vertices[..10 * 9 * 6] {
                let along = vertex.position[0] / log.long + 0.5;
                let middle = log.middle(along.clamp(0.0, 1.0));
                let out = add(vertex.position, middle, -1.0);
                let same = out[1] * vertex.normal[1] + out[2] * vertex.normal[2];
                outwards += usize::from(same > 0.0);
                all += 1;
            }
            assert!(outwards * 100 > all * 97, "{decay}: {outwards} of {all}");
        }
    }

    /// Seen from above, a rotten log is green. By place, and not by the direction of the
    /// surface, which was wrong in the same way.
    #[test]
    fn moss_lies_on_top_of_rotten_logs() {
        let log = Log {
            decay: 4,
            long: 34.0,
            wide: [1.3, 0.65],
            roots: false,
            broken: false,
        };
        let shape = log.shape(44);
        let mut corners = [[0; 2]; 2];
        for vertex in &shape.meshes[0].vertices {
            let along = vertex.position[0] / log.long + 0.5;
            let above = vertex.position[1] - log.middle(along.clamp(0.0, 1.0))[1];
            let is_moss = vertex.material == Picture::Moss as u8;
            if is_moss || vertex.material == Picture::RottenWood as u8 {
                corners[usize::from(above > 0.0)][usize::from(is_moss)] += 1;
            }
        }
        let [below, above] = corners.map(|[wood, moss]| moss as f32 / (wood + moss) as f32);
        assert!(above > 0.5 && below < 0.1, "{above} above, {below} below");
    }

    /// The game plants number 19 and expects a large fern. Two shapes that swap places would
    /// give no error, only the wrong plants.
    #[test]
    fn shapes_are_in_the_order_of_the_game() {
        let kinds: Vec<_> = named_shapes().iter().map(|(kind, _)| *kind).collect();
        let expected: Vec<_> = (0..kind::COUNT as u8).collect();
        assert_eq!(kinds, expected);
    }

    /// Lists of recipes have no names, so this reads the lab's file for each.
    #[test]
    fn every_form_has_the_recipe_of_its_name() {
        let ferns = |kind: u8| ferns::FORMS[usize::from(kind - kind::FERNS)].0;
        let salals = |kind: u8| shrubs::FORMS[usize::from(kind - kind::SALALS)].0;
        let red = |kind: u8| sprays::FORMS[usize::from(kind - kind::RED_HUCKLEBERRIES)].0;
        let blue = |kind: u8| huckleberry::FORMS[usize::from(kind - kind::HUCKLEBERRIES) + 1].0;
        let all = [
            (ferns::AVERAGE.0, "sword_fern"),
            (ferns::SMALL.0, "sword_fern_small"),
            (ferns(kind::YOUNG_FERN), "sword_fern_young"),
            (ferns(kind::OLD_FERN), "sword_fern_old"),
            (ferns(kind::SUN_FERN), "sword_fern_sun"),
            (ferns(kind::DOUBLE_FERN), "sword_fern_double"),
            (ferns(kind::GIANT_FERN), "sword_fern_giant"),
            (ferns(kind::HALF_FERN), "sword_fern_half"),
            (ferns(kind::UNEVEN_FERN), "sword_fern_uneven"),
            (ferns::LADY.0, "lady_fern"),
            (ferns::DEER.0, "deer_fern"),
            (shrubs::USUAL.0, "salal"),
            (salals(kind::SALAL_THICKET), "salal_thicket"),
            (salals(kind::SMALL_SALAL), "salal_small"),
            (salals(kind::SUN_SALAL), "salal_sun"),
            (salals(kind::SHADE_SALAL), "salal_shade"),
            (red(kind::RED_HUCKLEBERRY), "red_huckleberry"),
            (red(kind::YOUNG_RED_HUCKLEBERRY), "red_huckleberry_young"),
            (huckleberry::FORMS[0].0, "huckleberry"),
            (blue(kind::SUN_HUCKLEBERRY), "huckleberry_sun"),
            (blue(kind::SHADE_HUCKLEBERRY), "huckleberry_shade"),
            (blue(kind::OVAL_HUCKLEBERRY), "oval_huckleberry"),
            (rhododendron::FORMS[0].0, "rhododendron"),
            (rhododendron::FORMS[1].0, "rhododendron_thicket"),
            (devils_club::USUAL.0, "devils_club"),
        ];
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../plant_lab/recipes");
        for (recipe, name) in all {
            let file = std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap();
            assert!(recipe == file, "another recipe than {name}");
        }
    }

    #[test]
    fn the_game_knows_how_high_logs_are() {
        for (stage, top) in game::LOG_TOPS.into_iter().enumerate() {
            let expected = LOG_UP[stage] + LOG_FLAT[stage];
            assert!((top - expected).abs() < 1e-4, "stage {stage}: {top}");
        }
    }

    #[test]
    fn the_same_floor_every_time() {
        assert!(shapes() == shapes());
    }

    #[test]
    fn every_shape_can_be_stored() {
        let shapes = shapes();
        assert_eq!(shapes.len(), 84);
        for (number, shape) in shapes.iter().enumerate() {
            for mesh in &shape.meshes {
                assert!(!mesh.indices.is_empty());
                assert!(
                    mesh.indices
                        .iter()
                        .all(|index| (*index as usize) < mesh.vertices.len())
                );
                for vertex in &mesh.vertices {
                    let all = vertex.position.iter().chain(&vertex.normal);
                    assert!(all.clone().all(|part| part.is_finite()), "shape {number}");
                    assert!(
                        vertex
                            .uv
                            .iter()
                            .all(|at| (0.0..=render::REPEATS).contains(at))
                    );
                }
            }
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len());
            assert!(far < near, "shape {number}");
        }
    }
}

#[cfg(test)]
mod ledges {
    use super::*;

    /// Where a level line from outside first meets a model, towards its middle at some height.
    pub fn side(shape: &TreeShape, turn: i32, high: f32) -> Option<Vector> {
        let angle = turn as f32 / 64.0 * TAU;
        // As the game turns things.
        let out = [angle.cos(), 0.0, -angle.sin()];
        let mesh = &shape.meshes[0];
        let from = add([0.0, high, 0.0], out, 20.0);
        let hits = mesh.indices.chunks(3).filter_map(|corners| {
            let [a, b, c] = [0, 1, 2].map(|at| mesh.vertices[corners[at] as usize].position);
            let [ab, ac] = [add(b, a, -1.0), add(c, a, -1.0)];
            let towards = scaled(out, -1.0);
            let p = cross(towards, ac);
            let size = dot(ab, p);
            if size.abs() < 1e-9 {
                return None;
            }
            let s = add(from, a, -1.0);
            let u = dot(s, p) / size;
            let q = cross(s, ab);
            let v = dot(towards, q) / size;
            let far = dot(ac, q) / size;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
        });
        let nearest = hits.fold(f32::MAX, f32::min);
        (nearest < 20.0).then(|| add(from, out, -nearest))
    }

    /// Run it with `--nocapture` to get a new table.
    #[test]
    fn half_ferns_hold_on_to_the_rock() {
        let outcrops = &shapes()[7..10];
        for (shape, high) in outcrops.iter().zip([2.2, 4.2, 1.7]) {
            let line = [(8, 0.35), (24, 0.6), (40, 0.5), (56, 0.3)].map(|(turn, part)| {
                let at = side(shape, turn, high * part).expect("rock there");
                format!("([{:.2}, {:.2}, {:.2}], {turn})", at[0], at[1], at[2])
            });
            println!("    [{}],", line.join(", "));
        }
        for (shape, ledges) in outcrops.iter().zip(game::LEDGES) {
            for (at, turn) in ledges {
                let there = side(shape, turn, at[1]).expect("rock there");
                let off = add(there, at, -1.0);
                assert!(dot(off, off).sqrt() < 0.03, "{at:?} and not {there:?}");
            }
        }
    }
}
