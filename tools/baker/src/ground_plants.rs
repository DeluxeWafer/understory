//! The low plants of an old forest in the western Cascades, one model for each species, or
//! two for those that cover the most ground. What they look like comes from measurements and
//! descriptions: see docs/GROUND_PLANTS.md. Each has the name that `kind` in the game's floor.rs
//! gives it.
//!
//! From eye height one sees the outline of leaves, how they are arranged, and how high they
//! are held. So every leaf that is larger than about 3 cm is a card of its own, at its real
//! size, and smaller ones share a card with their neighbours.

use game::{LOW_TALLEST, Random, floor_kind as kind};
use std::f32::consts::TAU;

use render::{TreeMesh, TreeShape, TreeVertex};

use crate::{
    floor::{Ribbon, both, scaled, tube},
    floor_images::{Color, Painter, Picture, Point, step, varied},
    tree_images::{Image, SIDE, mix},
    trees::{Vector, add, unit},
};

/// Things on the ground are drawn as far as their height says, and low plants are only
/// planted up to 48 m away. So the tallest of them have to say that they are only as tall as
/// `LOW_TALLEST`.
///
/// In the order of the game's `kind`, and each with its number there.
pub fn shapes() -> Vec<(u8, TreeShape)> {
    let mut shapes = vec![
        (kind::TWINFLOWER, herb(100, &TWINFLOWER)),
        (kind::TWINFLOWER + 1, herb(101, &TWINFLOWER)),
        (kind::BUNCHBERRY, herb(102, &BUNCHBERRY)),
        (kind::BUNCHBERRY + 1, herb(103, &BUNCHBERRY)),
        (kind::VANILLA_LEAF, herb(104, &VANILLA_LEAF)),
        (kind::VANILLA_LEAF + 1, herb(105, &VANILLA_LEAF)),
        (kind::MORE_OXALIS, oxalis(106)),
        (kind::GOLDTHREAD, herb(107, &GOLDTHREAD)),
        (kind::INSIDE_OUT, herb(108, &INSIDE_OUT)),
        (kind::DEER_FERN, deer_fern(109)),
        (kind::FOAMFLOWER, herb(110, &FOAMFLOWER)),
        (kind::TRILLIUM, trillium(111)),
        (kind::PRINCES_PINE, princes_pine(112)),
        (kind::BEADLILY, beadlily(113)),
        (kind::VIOLET, herb(114, &VIOLET)),
        (kind::SOLOMONS_SEAL, solomons_seal(115)),
        (kind::BLACKBERRY, blackberry(116)),
        (kind::BEARGRASS, beargrass(117)),
    ];
    for (_, shape) in &mut shapes {
        shape.height = shape.height.min(LOW_TALLEST);
    }
    shapes
}

/// In the order of [`Picture`], from the twinflower on.
pub fn pictures() -> Vec<Image> {
    vec![
        twinflower_picture(),
        bunchberry_picture(),
        vanilla_leaf_picture(),
        goldthread_picture(),
        inside_out_picture(),
        deer_fern_picture(),
        foamflower_picture(),
        trillium_picture(),
        princes_pine_picture(),
        beadlily_picture(),
        violet_picture(),
        solomons_seal_picture(),
        blackberry_picture(),
        beargrass_picture(),
    ]
}

pub fn oxalis(seed: u64) -> TreeShape {
    herb(seed, &OXALIS)
}

// ---------------------------------------------------------------------------------------
// Models

/// One of the parts that a picture is divided into, from 0 to 1.
#[derive(Clone, Copy)]
struct Cell {
    corner: Point,
    size: Point,
}

/// One of four squares.
const fn quarter(number: u32) -> Cell {
    Cell {
        corner: [(number % 2) as f32 * 0.5, (number / 2 % 2) as f32 * 0.5],
        size: [0.5; 2],
    }
}

/// One of `count` columns.
const fn column(number: u32, count: u32) -> Cell {
    Cell {
        corner: [(number % count) as f32 / count as f32, 0.0],
        size: [1.0 / count as f32, 1.0],
    }
}

impl Cell {
    /// Moves what was added to a mesh from the whole picture into this part of it.
    fn crop(&self, mesh: &mut TreeMesh, first: usize) {
        for vertex in &mut mesh.vertices[first..] {
            for axis in 0..2 {
                // A little inside, so that no neighbour shows at the edge.
                let at = mix(0.006, 0.994, vertex.uv[axis]);
                vertex.uv[axis] = self.corner[axis] + at * self.size[axis];
            }
        }
    }
}

/// Where the shoots of a plant stand that spreads with creeping stems. The stems leave the
/// middle in different directions, reach differently far, and put up a shoot every `gap`
/// metres. So shoots get rarer outwards, and the edge is uneven.
fn spread(random: &mut Random, count: u32, reach: f32, gap: f32) -> Vec<Point> {
    let mut places: Vec<Point> = Vec::new();
    // The tries only run out if there isn't enough room.
    for stem in 0..400 {
        let mut heading = stem as f32 * 2.399_963 + random.between(-0.5, 0.5);
        let far = reach * mix(0.45, 1.0, random.between(0.0, 1.0));
        let mut at = [0.0f32; 2].map(|_| random.between(-0.15, 0.15) * reach);
        while at[0].hypot(at[1]) < far {
            if places.len() == count as usize {
                return places;
            }
            let beside = [0, 1].map(|axis| at[axis] + random.between(-0.3, 0.3) * gap);
            let is_free =
                |place: &Point| (place[0] - beside[0]).hypot(place[1] - beside[1]) > 0.62 * gap;
            if places.iter().all(is_free) {
                places.push(beside);
            }
            heading += random.between(-0.4, 0.4);
            at = [at[0] + heading.cos() * gap, at[1] + heading.sin() * gap];
        }
    }
    places
}

/// What a card shows, and how it lies.
struct Leaf {
    /// Half of its side.
    size: f32,
    turn: f32,
    /// How much it rises along x and z, in metres for each metre.
    lean: Point,
    /// How far its corners hang below its middle, as a part of `size`.
    droop: f32,
    look: (Picture, Cell),
    color: Vector,
    sky: f32,
}

impl Leaf {
    /// Bent at its middle if `detailed`, and flat if not.
    fn add(&self, mesh: &mut TreeMesh, at: Vector, detailed: bool) {
        let first = mesh.vertices.len();
        let (sin, cos) = self.turn.sin_cos();
        let color = self.color.map(|part| part.clamp(0.0, 255.0) as u8);
        let mut corner = |x: f32, z: f32, down: f32| {
            let out = [x * cos - z * sin, x * sin + z * cos];
            let up = out[0] * self.lean[0] + out[1] * self.lean[1] - down;
            // Drooping leaves face outwards a little.
            let facing = [0, 1].map(|axis| out[axis] * self.droop * 0.5 - self.lean[axis]);
            mesh.vertices.push(TreeVertex {
                position: add(at, [out[0], up, out[1]], self.size),
                normal: unit([facing[0], 1.0, facing[1]]),
                open_sky: self.sky,
                color,
                material: self.look.0 as u8,
                uv: [x * 0.5 + 0.5, z * 0.5 + 0.5],
                along_branch: 0.1,
                moment: self.turn.fract().abs(),
            });
        };
        let around = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        for [x, z] in around {
            corner(
                x,
                z,
                if detailed {
                    self.droop
                } else {
                    self.droop * 0.4
                },
            );
        }
        let from = first as u32;
        if detailed {
            corner(0.0, 0.0, 0.0);
            for side in 0..4 {
                (mesh.indices).extend([from + side, from + (side + 1) % 4, from + 4]);
            }
        } else {
            (mesh.indices).extend([from, from + 1, from + 2, from, from + 2, from + 3]);
        }
        self.look.1.crop(mesh, first);
    }
}

/// A thin stalk: one flat strip, because nobody sees that it isn't round.
fn stalk(mesh: &mut TreeMesh, from: Vector, to: Vector, thick: f32, color: [u8; 3]) {
    let first = mesh.vertices.len() as u32;
    let heading = (from[0] * 91.0 + from[2] * 57.0).sin() * 3.0;
    let across = [heading.cos(), 0.0, heading.sin()];
    for (place, along) in [(from, 0.0), (to, 1.0)] {
        for side in [-0.5, 0.5] {
            mesh.vertices.push(TreeVertex {
                position: add(place, across, side * thick),
                normal: [0.0, 1.0, 0.0],
                open_sky: mix(0.7, 1.0, along),
                color,
                material: Picture::Bark as u8,
                uv: [0.1 + side * 0.02, 0.1 + along * 0.1],
                along_branch: 0.1 * along,
                moment: 0.0,
            });
        }
    }
    (mesh.indices).extend([first, first + 1, first + 3, first, first + 3, first + 2]);
}

/// Low cards that show many small leaves on creeping stems.
struct Mat {
    count: u32,
    size: Point,
    high: Point,
    /// Which of the four parts of the picture they use.
    cells: [u32; 2],
}

/// A patch of a plant that spreads, with leaves held flat towards the light.
struct Herb {
    picture: Picture,
    /// Half as wide as the whole patch, and how far shoots are apart along a creeping stem.
    reach: f32,
    gap: f32,
    shoots: u32,
    /// How many leaves come out of the ground together, and how far each leans out.
    leaves: u32,
    out: f32,
    /// How high leaves are held.
    high: Point,
    /// Half the width of a leaf, or of a whorl of them.
    size: Point,
    cells: [u32; 2],
    droop: f32,
    lean: f32,
    /// How thick stalks are, and their colour. None is drawn where one can't see them.
    stalk: f32,
    stalk_color: [u8; 3],
    mat: Option<Mat>,
    /// How many cards of the mat and leaves the simpler model has at most.
    far: [u32; 2],
}

/// The colour of leaves is in the pictures.
const PLAIN: Vector = [240.0, 243.0, 238.0];
const GREEN_STALK: [u8; 3] = [235, 255, 160];
const BROWN_STALK: [u8; 3] = [255, 225, 175];

/// Creeping stems with pairs of round leaves of 7 to 25 mm, and leafy shoots below 10 cm.
const TWINFLOWER: Herb = Herb {
    picture: Picture::Twinflower,
    reach: 0.72,
    gap: 0.075,
    shoots: 62,
    leaves: 1,
    out: 0.0,
    high: [0.035, 0.085],
    size: [0.026, 0.036],
    cells: [3, 4],
    droop: 0.15,
    lean: 0.45,
    stalk: 0.0,
    stalk_color: BROWN_STALK,
    mat: Some(Mat {
        count: 62,
        size: [0.085, 0.115],
        high: [0.014, 0.04],
        cells: [0, 3],
    }),
    far: [48, 20],
};

/// 4 to 7 leaves of 2 to 8 cm in one whorl at the top of a stem of 5 to 20 cm.
const BUNCHBERRY: Herb = Herb {
    picture: Picture::Bunchberry,
    reach: 0.62,
    gap: 0.085,
    shoots: 118,
    leaves: 1,
    out: 0.0,
    high: [0.07, 0.15],
    size: [0.046, 0.07],
    cells: [0, 4],
    droop: 0.2,
    lean: 0.16,
    stalk: 0.0025,
    stalk_color: BROWN_STALK,
    mat: None,
    far: [0, 68],
};

/// A single leaf of three fans, 5 to 20 cm wide, on a stalk of 10 to 30 cm.
const VANILLA_LEAF: Herb = Herb {
    picture: Picture::VanillaLeaf,
    reach: 0.66,
    gap: 0.12,
    shoots: 74,
    leaves: 1,
    out: 0.0,
    high: [0.13, 0.29],
    size: [0.06, 0.1],
    cells: [0, 4],
    droop: 0.22,
    lean: 0.16,
    stalk: 0.003,
    stalk_color: GREEN_STALK,
    mat: None,
    far: [0, 68],
};

/// Leaves of three hearts, up to 4.5 cm wide each, on stalks of 3 to 20 cm.
const OXALIS: Herb = Herb {
    picture: Picture::Oxalis,
    reach: 0.6,
    gap: 0.07,
    shoots: 118,
    leaves: 1,
    out: 0.0,
    high: [0.08, 0.15],
    size: [0.034, 0.047],
    cells: [0, 2],
    droop: 0.28,
    lean: 0.2,
    stalk: 0.002,
    stalk_color: BROWN_STALK,
    mat: Some(Mat {
        count: 42,
        size: [0.085, 0.11],
        high: [0.045, 0.09],
        cells: [2, 4],
    }),
    far: [38, 30],
};

/// Shining leaves of three leaflets of 2 to 5 cm, cut deeply. Below 20 cm.
const GOLDTHREAD: Herb = Herb {
    picture: Picture::Goldthread,
    reach: 0.6,
    gap: 0.13,
    shoots: 42,
    leaves: 3,
    out: 0.055,
    high: [0.05, 0.12],
    size: [0.036, 0.055],
    cells: [0, 4],
    droop: 0.22,
    lean: 0.3,
    stalk: 0.0018,
    stalk_color: GREEN_STALK,
    mat: None,
    far: [0, 68],
};

/// Leaves with nine leaflets like the feet of ducks, on wiry stalks. 20 to 40 cm tall.
const INSIDE_OUT: Herb = Herb {
    picture: Picture::InsideOut,
    reach: 0.55,
    gap: 0.17,
    shoots: 30,
    leaves: 2,
    out: 0.09,
    high: [0.17, 0.32],
    size: [0.085, 0.12],
    cells: [0, 4],
    droop: 0.2,
    lean: 0.22,
    stalk: 0.0022,
    stalk_color: BROWN_STALK,
    mat: None,
    far: [0, 58],
};

/// Leaves of three lobed leaflets, up to 9 cm wide, on stalks two to three times as long.
const FOAMFLOWER: Herb = Herb {
    picture: Picture::Foamflower,
    reach: 0.5,
    gap: 0.19,
    shoots: 18,
    leaves: 6,
    out: 0.095,
    high: [0.06, 0.15],
    size: [0.036, 0.056],
    cells: [0, 4],
    droop: 0.18,
    lean: 0.25,
    stalk: 0.002,
    stalk_color: GREEN_STALK,
    mat: None,
    far: [0, 68],
};

/// Leathery hearts of 1 to 3 cm on runners.
const VIOLET: Herb = Herb {
    picture: Picture::Violet,
    reach: 0.55,
    gap: 0.09,
    shoots: 46,
    leaves: 3,
    out: 0.035,
    high: [0.03, 0.07],
    size: [0.013, 0.02],
    cells: [2, 4],
    droop: 0.2,
    lean: 0.3,
    stalk: 0.0,
    stalk_color: GREEN_STALK,
    mat: Some(Mat {
        count: 44,
        size: [0.06, 0.08],
        high: [0.015, 0.04],
        cells: [0, 2],
    }),
    far: [44, 24],
};

/// Every how many of `count` things are left if there may be only `most`.
fn every(count: usize, most: u32) -> usize {
    count.div_ceil(most.max(1) as usize).max(1)
}

fn herb(seed: u64, herb: &Herb) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        let turn = |random: &mut Random| random.between(0.0, TAU);
        if let Some(mat) = &herb.mat {
            let places = spread(&mut random, mat.count, herb.reach * 0.92, mat.size[0]);
            let every = every(places.len(), herb.far[0]);
            for (number, [x, z]) in places.iter().enumerate() {
                let leaf = Leaf {
                    size: random.between(mat.size[0], mat.size[1]),
                    turn: turn(&mut random),
                    lean: [0; 2].map(|_: i32| random.between(-0.14, 0.14)),
                    droop: 0.08,
                    look: (herb.picture, quarter(pick(&mut random, mat.cells))),
                    color: scaled(PLAIN, random.between(0.8, 0.95)),
                    sky: random.between(0.55, 0.8),
                };
                let up = random.between(mat.high[0], mat.high[1]);
                if detailed || number % every == 0 {
                    // Flat both times: these are too low to show a bend.
                    leaf.add(mesh, [*x, up, *z], false);
                }
            }
        }
        let places = spread(&mut random, herb.shoots, herb.reach, herb.gap);
        let count = places.len() * herb.leaves as usize;
        let every = every(count, herb.far[1]);
        // Fewer leaves are a little larger, to cover as much.
        let larger = if detailed {
            1.0
        } else {
            (every as f32).sqrt().min(1.45)
        };
        let mut number = 0usize;
        for [x, z] in places {
            // Young shoots at the edge are lower.
            let old = 1.0 - 0.3 * (x.hypot(z) / herb.reach).powi(2);
            let first = turn(&mut random);
            for leaf in 0..herb.leaves {
                let heading =
                    first + leaf as f32 * TAU / herb.leaves as f32 + random.between(-0.4, 0.4);
                let up = random.between(herb.high[0], herb.high[1]) * old;
                // Those that lean out most are the lowest.
                let out = herb.out * random.between(0.6, 1.3);
                let at = [x + heading.cos() * out, up, z + heading.sin() * out];
                // The higher ones get more light. Below them it is dark.
                let above = (up / herb.high[1]).min(1.0);
                let leaning = random.between(0.0, herb.lean);
                let outwards = if herb.leaves > 1 {
                    -leaning
                } else {
                    leaning * (heading * 3.0).sin()
                };
                let card = Leaf {
                    size: random.between(herb.size[0], herb.size[1]) * larger,
                    turn: turn(&mut random),
                    lean: [heading.cos() * outwards, heading.sin() * outwards],
                    droop: herb.droop * random.between(0.5, 1.4),
                    look: (herb.picture, quarter(pick(&mut random, herb.cells))),
                    color: scaled(PLAIN, random.between(0.9, 1.06)),
                    sky: mix(0.6, 1.0, above),
                };
                number += 1;
                if !detailed && !number.is_multiple_of(every) {
                    continue;
                }
                card.add(mesh, at, detailed);
                if detailed && herb.stalk > 0.0 {
                    let foot = [x, 0.0, z];
                    stalk(mesh, foot, at, herb.stalk, herb.stalk_color);
                }
            }
        }
    })
}

fn pick(random: &mut Random, cells: [u32; 2]) -> u32 {
    cells[0] + random.below((cells[1] - cells[0]) as i32) as u32
}

/// Adds a bent card that shows only one part of a picture.
fn bent(mesh: &mut TreeMesh, ribbon: &Ribbon, cell: Cell, pieces: u32) {
    let first = mesh.vertices.len();
    ribbon.add(mesh, pieces);
    cell.crop(mesh, first);
}

fn shaded(random: &mut Random, low: f32, high: f32) -> [u8; 3] {
    scaled(PLAIN, random.between(low, high)).map(|part| part.min(255.0) as u8)
}

/// One tuft. Leaves without spores lie out flat around it, 20 to 55 cm long, and a few
/// narrow ones with spores stand up in the middle.
fn deer_fern(seed: u64) -> TreeShape {
    const FLAT: u32 = 21;
    const UPRIGHT: u32 = 5;
    both(|mesh, detailed| {
        let mut random = Random(seed);
        for number in 0..FLAT + UPRIGHT {
            let is_upright = number >= FLAT;
            let part = number as f32 / FLAT as f32;
            let heading = number as f32 * 2.399_963 + random.between(-0.25, 0.25);
            let foot = random.between(0.01, 0.035);
            // The outer ones lie on the ground.
            let rise = mix(0.35, 1.05, part) + random.between(-0.1, 0.1);
            let long = random.between(0.3, 0.52);
            let color = shaded(&mut random, 0.86, 1.05);
            let mut ribbon = Ribbon {
                from: [heading.cos() * foot, 0.0, heading.sin() * foot],
                heading,
                rise,
                bend: rise + random.between(0.0, 0.25),
                long,
                wide: long * 0.2,
                picture: Picture::DeerFern,
                color,
                sky: mix(0.8, 1.0, part),
            };
            if is_upright {
                ribbon.rise = random.between(1.25, 1.45);
                ribbon.bend = random.between(0.1, 0.4);
                ribbon.long = random.between(0.45, 0.65);
                ribbon.wide = 0.075;
            }
            if !detailed {
                if number % 2 == 1 {
                    continue;
                }
                ribbon.wide *= 1.4;
            }
            let cell = column(u32::from(is_upright), 2);
            bent(mesh, &ribbon, cell, if detailed { 5 } else { 2 });
        }
    })
}

/// Three broad leaves of 5 to 15 cm at the top of a bare stem of 10 to 40 cm. It hardly
/// spreads, so there are only a few of them together.
fn trillium(seed: u64) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        for (x, z, tall, size) in [
            (0.0, 0.0, 0.29, 0.15),
            (0.21, 0.09, 0.22, 0.12),
            (-0.1, 0.2, 0.13, 0.075),
        ] {
            let lean = [0; 2].map(|_: i32| random.between(-0.12, 0.12));
            let top = [x + lean[0] * tall, tall, z + lean[1] * tall];
            let sides = if detailed { 5 } else { 3 };
            let color = [215, 200, 140];
            tube(mesh, &[([x, 0.0, z], 0.0035), (top, 0.0025)], sides, color);
            let leaf = Leaf {
                size,
                turn: random.between(0.0, TAU),
                lean: lean.map(|part| -part),
                droop: 0.16,
                look: (Picture::Trillium, quarter(random.below(4) as u32)),
                color: PLAIN,
                sky: 1.0,
            };
            leaf.add(mesh, top, detailed);
        }
    })
}

/// Woody stems of 10 to 30 cm with one to three whorls of narrow, shining leaves.
fn princes_pine(seed: u64) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        let places = spread(&mut random, 40, 0.55, 0.12);
        for [x, z] in places {
            let whorls = 1 + random.below(3) as u32;
            let tall = mix(0.07, 0.2, whorls as f32 / 3.0) * random.between(0.85, 1.15);
            let lean = [0; 2].map(|_: i32| random.between(-0.25, 0.25));
            let place = |up: f32| [x + lean[0] * up, up, z + lean[1] * up];
            for whorl in 0..whorls {
                let part = (whorl + 1) as f32 / whorls as f32;
                let up = tall * mix(0.35, 1.0, part);
                let leaf = Leaf {
                    size: random.between(0.045, 0.066) * if detailed { 1.0 } else { 1.12 },
                    turn: random.between(0.0, TAU),
                    lean: lean.map(|part| -part * 0.7),
                    // The top ones point up a little, and older ones hang.
                    droop: if whorl + 1 == whorls { -0.18 } else { 0.25 },
                    look: (Picture::PrincesPine, quarter(random.below(4) as u32)),
                    color: scaled(PLAIN, mix(0.86, 1.03, part)),
                    sky: mix(0.65, 1.0, part),
                };
                if detailed || whorl + 1 == whorls {
                    leaf.add(mesh, place(up), detailed);
                }
            }
            if detailed {
                stalk(mesh, place(0.0), place(tall), 0.004, BROWN_STALK);
            }
        }
    })
}

/// Two or three leaves of 7 to 15 cm from the ground, a third as wide, that bend over.
fn beadlily(seed: u64) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        let mut number = 0;
        for [x, z] in spread(&mut random, 28, 0.56, 0.145) {
            let first = random.between(0.0, TAU);
            let leaves = 2 + random.below(2);
            for leaf in 0..leaves {
                let heading =
                    first + leaf as f32 * TAU / leaves as f32 + random.between(-0.35, 0.35);
                let long = random.between(0.11, 0.18);
                let rise = random.between(0.4, 0.8);
                let ribbon = Ribbon {
                    from: [x, 0.0, z],
                    heading,
                    rise,
                    bend: rise * random.between(0.5, 1.0),
                    long,
                    wide: long * if detailed { 0.46 } else { 0.62 },
                    picture: Picture::Beadlily,
                    color: shaded(&mut random, 0.9, 1.05),
                    sky: 1.0,
                };
                let cell = column(random.below(4) as u32, 4);
                number += 1;
                if detailed || number % 2 == 0 {
                    bent(mesh, &ribbon, cell, if detailed { 3 } else { 1 });
                }
            }
        }
    })
}

/// Arching stems of 20 to 60 cm with leaves in two rows, all leaning towards the light.
fn solomons_seal(seed: u64) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        // Neighbours lean about the same way.
        let main = random.between(0.0, TAU);
        let places = spread(&mut random, 34, 0.55, 0.13);
        for (number, [x, z]) in places.into_iter().enumerate() {
            let long = random.between(0.28, 0.5);
            let ribbon = Ribbon {
                from: [x, 0.0, z],
                heading: main + random.between(-1.1, 1.1),
                rise: random.between(1.1, 1.4),
                bend: random.between(0.55, 1.05),
                long,
                wide: random.between(0.17, 0.22) * if detailed { 1.0 } else { 1.35 },
                picture: Picture::SolomonsSeal,
                color: shaded(&mut random, 0.9, 1.06),
                sky: 1.0,
            };
            let cell = column(random.below(2) as u32, 2);
            if detailed || number % 2 == 0 {
                bent(mesh, &ribbon, cell, if detailed { 4 } else { 2 });
            }
        }
    })
}

/// Thin stems that run over the ground, up to 6 m long in all, with a leaf of three
/// leaflets every few centimetres.
fn blackberry(seed: u64) -> TreeShape {
    both(|mesh, detailed| {
        let mut random = Random(seed);
        // They come from one side, and spread out.
        let main = random.between(0.0, TAU);
        for stem in 0..6 {
            let mut heading = main + (stem as f32 - 2.5) * 0.2 + random.between(-0.2, 0.2);
            let side = (stem as f32 - 2.5) * 0.14;
            let mut at = [
                -main.cos() * 0.68 - main.sin() * side,
                -main.sin() * 0.68 + main.cos() * side,
            ];
            let mut path = Vec::new();
            for number in 0..13 {
                let up = 0.012 + 0.03 * random.between(0.0, 1.0f32).powi(2);
                path.push(([at[0], up, at[1]], 0.0022));
                let step = 0.115;
                let out = if number % 2 == 0 { 1.0 } else { -1.0 } * random.between(0.6, 1.2);
                let long = random.between(0.03, 0.07);
                let away = [(heading + out).cos() * long, (heading + out).sin() * long];
                let leaf = Leaf {
                    size: random.between(0.045, 0.07) * if detailed { 1.0 } else { 1.1 },
                    // The largest leaflet points away from the stem.
                    turn: heading + out - TAU / 4.0,
                    lean: [0; 2].map(|_: i32| random.between(-0.2, 0.2)),
                    droop: 0.2,
                    look: (Picture::Blackberry, quarter(random.below(4) as u32)),
                    color: scaled(PLAIN, random.between(0.88, 1.06)),
                    sky: random.between(0.8, 1.0),
                };
                let place = [at[0] + away[0], random.between(0.04, 0.1), at[1] + away[1]];
                if detailed || number % 5 != 4 {
                    leaf.add(mesh, place, detailed);
                }
                heading += random.between(-0.22, 0.22);
                at = [at[0] + heading.cos() * step, at[1] + heading.sin() * step];
            }
            if detailed {
                let bends: Vec<_> = path.into_iter().step_by(3).collect();
                tube(mesh, &bends, 3, [200, 190, 150]);
            }
        }
    })
}

/// One tussock: hundreds of tough leaves like grass, 30 to 100 cm long and 2 to 6 mm wide,
/// that bend over to all sides. Each card shows a few of them.
fn beargrass(seed: u64) -> TreeShape {
    const LIVING: u32 = 46;
    const DEAD: u32 = 9;
    both(|mesh, detailed| {
        let mut random = Random(seed);
        for number in 0..LIVING + DEAD {
            let is_dead = number >= LIVING;
            let part = number as f32 / LIVING as f32;
            let heading = number as f32 * 2.399_963 + random.between(-0.3, 0.3);
            let foot = 0.09 * (1.0 - part.min(1.0)).max(0.15) * random.between(0.5, 1.2);
            // The youngest stand up in the middle.
            let rise = if is_dead {
                random.between(0.2, 0.4)
            } else {
                mix(0.35, 1.5, part) + random.between(-0.15, 0.15)
            };
            let long = random.between(0.38, 0.78);
            let color = if is_dead {
                [215, 190, 168]
            } else {
                shaded(&mut random, 0.88, 1.05)
            };
            let ribbon = Ribbon {
                from: [heading.cos() * foot, 0.0, heading.sin() * foot],
                heading,
                rise,
                // Those in the middle hide where all of them come from.
                bend: rise * mix(1.2, 0.5, part.min(1.0)) * random.between(0.8, 1.2) + 0.2,
                long,
                wide: random.between(0.09, 0.16) * if detailed { 1.0 } else { 1.7 },
                picture: Picture::Beargrass,
                color,
                sky: if is_dead { 0.6 } else { 1.0 },
            };
            let cell = column(random.below(4) as u32, 4);
            if detailed || number % 4 == 0 {
                bent(mesh, &ribbon, cell, if detailed { 4 } else { 2 });
            }
        }
    })
}

// ---------------------------------------------------------------------------------------
// Pictures

/// What the veins of a leaf look like.
#[derive(Clone, Copy)]
enum Veins {
    /// So many on each side, that leave the middle and point to the tip.
    Feather(f32),
    /// So many on each side, that follow the edge from one end to the other.
    Bow(f32),
    None,
}

/// A leaf or leaflet with an outline. Sizes are parts of a cell's width.
#[derive(Clone, Copy)]
struct Blade {
    from: Point,
    /// 0 points down the picture, which is towards the tip of a card.
    angle: f32,
    long: f32,
    wide: f32,
    /// Where it is widest, from 0 at its start to 1 at its tip.
    widest: f32,
    /// How each end narrows: 0.5 is round, 1 is a wedge with bent sides, more is drawn out.
    ends: Point,
    /// How deep the tip is cut in, like in a heart, and how far the start reaches back
    /// around its stalk. Both are parts of the length.
    notch: f32,
    back: f32,
    /// How many there are along each side, and how deep they are cut, as a part of the
    /// width. They point to the tip.
    lobes: Point,
    teeth: Point,
    veins: Veins,
    color: Color,
    /// How much light the surface throws back in streaks beside the veins.
    shine: f32,
}

const BLADE: Blade = Blade {
    from: [0.5; 2],
    angle: 0.0,
    long: 0.4,
    wide: 0.2,
    widest: 0.45,
    ends: [0.6, 0.8],
    notch: 0.0,
    back: 0.0,
    lobes: [0.0; 2],
    teeth: [0.0; 2],
    veins: Veins::Feather(5.0),
    color: [80.0, 112.0, 50.0],
    shine: 0.0,
};

/// 0 in the middle of each step, and 1 where two of them meet.
fn zigzag(at: f32) -> f32 {
    (at.rem_euclid(1.0) * 2.0 - 1.0).abs()
}

impl Blade {
    /// The colour at a place along the leaf and beside its middle, both as parts of its
    /// length. `None` outside.
    fn color(&self, along: f32, beside: f32) -> Option<Color> {
        let part = (along + self.back) / (1.0 + self.back);
        if !(0.0..=1.0).contains(&part) {
            return None;
        }
        let from_end = |far: f32| 1.0 - (1.0 - far.min(1.0)).powi(2);
        let mut half = 0.5 * self.wide / self.long
            * if part < self.widest {
                from_end(part / self.widest).powf(self.ends[0])
            } else {
                from_end((1.0 - part) / (1.0 - self.widest)).powf(self.ends[1])
            };
        let whole = half.max(1e-4);
        let away = beside.abs();
        // Lobes and teeth point forwards.
        let ahead = along - away * 0.7;
        for ([count, deep], sharp) in [(self.lobes, 1.6), (self.teeth, 1.0)] {
            if count > 0.0 {
                half *= 1.0 - deep * zigzag(ahead * count).powf(sharp);
            }
        }
        // The stalk is in the gap at the start.
        if away > half || along < 0.0 && away < -along * 0.55 {
            return None;
        }
        if self.notch > 0.0
            && along > 1.0 - self.notch * (1.0 - away / (0.32 * self.wide / self.long)).max(0.0)
        {
            return None;
        }
        let across = away / whole;
        let vein = match self.veins {
            Veins::Feather(count) => {
                let far = (ahead * count + 0.5).rem_euclid(1.0) - 0.5;
                1.0 - step(0.0, 0.09, far.abs())
            }
            Veins::Bow(count) => {
                let far = (across * (count + 0.6) + 0.5).rem_euclid(1.0) - 0.5;
                1.0 - step(0.0, 0.16, far.abs())
            }
            Veins::None => 0.0,
        };
        let middle = 1.0 - step(0.0, 0.05, away);
        let mut light = 1.0 + 0.06 * beside.signum() - 0.12 * across.powi(3);
        // Leaves sink in at their veins, and shine between them.
        light *= 1.0 - 0.14 * vein * (1.0 - middle);
        light += 0.16 * middle;
        light += self.shine * (1.0 - vein) * step(0.25, 0.6, across) * (1.0 - across);
        Some(self.color.map(|part| part * light))
    }
}

/// One part of a picture to draw on. Its width counts as 1.
struct Canvas<'a> {
    painter: &'a mut Painter,
    cell: Cell,
}

impl Canvas<'_> {
    /// Colours every pixel around a place for which there is a colour. That gets how far
    /// away the pixel is, along a direction and beside it.
    fn draw(&mut self, at: Point, angle: f32, reach: f32, color: impl Fn(Point) -> Option<Color>) {
        let side = SIDE as f32;
        let one = self.cell.size[0] * side;
        let corner = self.cell.corner.map(|at| at * side);
        let (sin, cos) = angle.sin_cos();
        let range = |axis: usize| {
            // Two pixels at the edge stay empty, so that neighbours don't mix.
            let most = self.cell.size[axis] * side - 2.0;
            let [from, to] = [-reach, reach].map(|far| (at[axis] + far) * one);
            from.max(2.0) as usize..to.clamp(2.0, most) as usize
        };
        for y in range(1) {
            for x in range(0) {
                let right = (x as f32 + 0.5) / one - at[0];
                let down = (y as f32 + 0.5) / one - at[1];
                let place = [right * sin + down * cos, right * cos - down * sin];
                if let Some(color) = color(place) {
                    let [red, green, blue] = color.map(|part| part.clamp(0.0, 255.0) as u8);
                    let [x, y] = [corner[0] as usize + x, corner[1] as usize + y];
                    self.painter.image[y * SIDE + x] = [red, green, blue, 255];
                }
            }
        }
    }

    fn blade(&mut self, blade: &Blade) {
        let reach = blade.long.max(blade.wide) * 1.1;
        self.draw(blade.from, blade.angle, reach, |[along, beside]| {
            blade.color(along / blade.long, beside / blade.long)
        });
    }

    fn line(&mut self, from: Point, to: Point, wide: f32, color: Color) {
        let [right, down] = [to[0] - from[0], to[1] - from[1]];
        let long = right.hypot(down);
        self.draw(from, right.atan2(down), long + wide, |[along, beside]| {
            ((0.0..=long).contains(&along) && beside.abs() < wide * 0.5).then_some(color)
        });
    }
}

/// A picture with a drawing in each of some cells.
fn drawn(
    seed: u64,
    green: Color,
    cells: &[Cell],
    draw: impl Fn(&mut Canvas, &mut Random, usize),
) -> Image {
    let mut painter = Painter::new(green, false);
    for (number, cell) in cells.iter().enumerate() {
        let mut random = Random(seed * 16 + number as u64);
        let mut canvas = Canvas {
            painter: &mut painter,
            cell: *cell,
        };
        draw(&mut canvas, &mut random, number);
    }
    painter.image
}

const QUARTERS: [Cell; 4] = [quarter(0), quarter(1), quarter(2), quarter(3)];
const COLUMNS: [Cell; 4] = [column(0, 4), column(1, 4), column(2, 4), column(3, 4)];
const HALVES: [Cell; 2] = [column(0, 2), column(1, 2)];

fn moved(from: Point, angle: f32, far: f32) -> Point {
    [from[0] + angle.sin() * far, from[1] + angle.cos() * far]
}

/// Leaves of one plant look much more alike than those of two.
fn lighter(color: Color, random: &mut Random) -> Color {
    let light = random.between(0.95, 1.05);
    color.map(|part| part * light)
}

/// Leaves around the middle, at even angles that vary by `loose`.
fn whorl(canvas: &mut Canvas, random: &mut Random, count: u32, loose: f32, leaf: &Blade) {
    let first = random.between(0.0, TAU);
    let color = varied(leaf.color, random);
    for number in 0..count {
        let angle = first + number as f32 * TAU / count as f32;
        let size = random.between(0.88, 1.0);
        canvas.blade(&Blade {
            angle: angle + random.between(-loose, loose),
            long: leaf.long * size,
            wide: leaf.wide * size,
            color: lighter(color, random),
            ..*leaf
        });
    }
}

/// Three parts of a card of 20 cm with creeping stems, and one with the end of a shoot.
fn twinflower_picture() -> Image {
    let green = [72.0, 97.0, 51.0];
    let leaf = Blade {
        widest: 0.52,
        ends: [0.55, 0.5],
        teeth: [4.0, 0.08],
        veins: Veins::Feather(3.0),
        shine: 0.12,
        ..BLADE
    };
    drawn(800, green, &QUARTERS, |canvas, random, number| {
        if number == 3 {
            // Pairs of leaves above each other, each turned by a quarter.
            for pair in 0..3 {
                let long = [0.42, 0.36, 0.24][pair];
                for side in 0..2 {
                    let angle = pair as f32 * TAU / 4.0 + side as f32 * TAU / 2.0 + 0.4;
                    let light = 0.86 + 0.13 * pair as f32;
                    canvas.blade(&Blade {
                        from: moved([0.5; 2], angle, 0.05),
                        angle,
                        long,
                        wide: long * 0.72,
                        color: varied(green, random).map(|part| part * light),
                        ..leaf
                    });
                }
            }
            return;
        }
        for _ in 0..7 {
            let mut heading = random.between(0.0, TAU);
            let mut at = moved([0.5; 2], heading + TAU / 2.0, random.between(0.1, 0.42));
            let shade = random.between(0.82, 1.08);
            for _ in 0..12 {
                heading += random.between(-0.3, 0.3);
                let next = moved(at, heading, 0.085);
                if next.iter().any(|at| !(0.06..0.94).contains(at)) {
                    break;
                }
                canvas.line(at, next, 0.009, [104.0, 84.0, 54.0]);
                for side in [-1.3, 1.3] {
                    // 9 to 16 mm.
                    let long = random.between(0.05, 0.082);
                    canvas.blade(&Blade {
                        from: moved(next, heading + side, 0.008),
                        angle: heading + side + random.between(-0.2, 0.2),
                        long,
                        wide: long * 0.8,
                        color: varied(green, random).map(|part| part * shade),
                        ..leaf
                    });
                }
                at = next;
            }
        }
    })
}

/// Whorls of four to seven leaves with veins that follow their edge.
fn bunchberry_picture() -> Image {
    let green = [71.0, 102.0, 51.0];
    drawn(810, green, &QUARTERS, |canvas, random, number| {
        let count = [6, 4, 6, 5][number];
        let long = 0.47;
        let leaf = Blade {
            long,
            wide: long * 0.6,
            widest: 0.5,
            ends: [0.75, 0.9],
            veins: Veins::Bow(2.0),
            color: green,
            shine: 0.08,
            ..BLADE
        };
        whorl(canvas, random, count, 0.1, &leaf);
    })
}

/// Seen from above: two large fans like the wings of a butterfly, and a smaller one.
fn vanilla_leaf_picture() -> Image {
    let green = [97.0, 129.0, 72.0];
    drawn(820, green, &QUARTERS, |canvas, random, _| {
        // Its middle is where the stalk is, away from the gap between the wings.
        let from = [0.5, 0.42];
        let whole = varied(green, random);
        for (angle, half, long) in [
            (1.72f32, 0.88f32, 0.47),
            (-1.72, 0.88, 0.47),
            (0.0, 0.7, 0.47),
        ] {
            let color = lighter(whole, random);
            let phase = random.between(0.0, 1.0);
            let long = long * random.between(0.94, 1.0);
            canvas.draw(from, angle, 0.55, |[along, beside]| {
                let far = along.hypot(beside);
                let around = beside.atan2(along) / half;
                if around.abs() > 1.0 {
                    return None;
                }
                // Blunt, with a few coarse waves along the edge.
                let round = (1.0 - around.abs().powi(4)).max(0.0).powf(0.32);
                let edge = long * round * (1.0 - 0.13 * zigzag(around * 3.0 + phase).powf(1.5));
                if far > edge {
                    return None;
                }
                let vein = (around * 3.5 + 0.5).rem_euclid(1.0) - 0.5;
                let vein = 1.0 - step(0.0, 0.1, vein.abs() * (far / long).max(0.15));
                let light = 1.0 + 0.05 * around - 0.1 * vein - 0.08 * (far / edge).powi(4);
                // Darker where the leaflets meet.
                Some(color.map(|part| part * light * mix(0.86, 1.0, step(0.0, 0.12, far))))
            });
        }
    })
}

/// Two parts with a single leaf, and two with several.
pub fn oxalis_picture() -> Image {
    let green = [76.0, 108.0, 50.0];
    let leaf = |canvas: &mut Canvas, random: &mut Random, at: Point, size: f32, light: f32| {
        let first = random.between(0.0, TAU);
        let color = varied(green, random).map(|part| part * light);
        for leaflet in 0..3 {
            let angle = first + leaflet as f32 * TAU / 3.0;
            canvas.blade(&Blade {
                from: at,
                angle,
                long: size,
                // Hearts touch each other.
                wide: size * 1.22,
                widest: 0.66,
                ends: [0.95, 0.5],
                notch: 0.27,
                veins: Veins::None,
                color,
                ..BLADE
            });
        }
        // Many have a pale spot in the middle.
        canvas.draw(at, 0.0, size * 0.1, |[x, y]| {
            (x.hypot(y) < size * 0.07).then_some(color.map(|part| part * 1.15))
        });
    };
    drawn(830, green, &QUARTERS, |canvas, random, number| {
        if number < 2 {
            leaf(canvas, random, [0.5; 2], 0.47, 1.05);
            return;
        }
        // About 7 cm wide each on a card of 20 cm. The later ones are higher.
        for index in 0..15 {
            let around = index as f32 * 2.399_963;
            let far = 0.32 * random.between(0.0, 1.0f32).sqrt();
            let at = [0.5 + around.cos() * far, 0.5 + around.sin() * far];
            let light = mix(0.68, 1.0, index as f32 / 14.0);
            let size = random.between(0.13, 0.175);
            leaf(canvas, random, at, size, light);
        }
    })
}

/// Three leaflets on short stalks, each cut into three nearly to its middle.
fn goldthread_picture() -> Image {
    let green = [63.0, 98.0, 44.0];
    drawn(840, green, &QUARTERS, |canvas, random, _| {
        let from = [0.5, 0.36];
        let whole = varied(green, random);
        for (angle, long) in [(1.75, 0.38), (-1.75, 0.38), (0.0, 0.45)] {
            let color = lighter(whole, random);
            let angle = angle + random.between(-0.12, 0.12);
            canvas.line(from, moved(from, angle, 0.1), 0.014, [96.0, 120.0, 52.0]);
            for (turn, size) in [(0.72, 0.74), (-0.72, 0.74), (0.0, 1.0)] {
                canvas.blade(&Blade {
                    from: moved(from, angle, 0.07),
                    angle: angle + turn,
                    long: long * size,
                    wide: long * size * 0.72,
                    widest: 0.58,
                    ends: [1.1, 0.7],
                    lobes: [2.6, 0.45],
                    teeth: [9.0, 0.2],
                    veins: Veins::Feather(2.6),
                    color,
                    shine: 0.3,
                    ..BLADE
                });
            }
        }
    })
}

/// Three times three leaflets on thin stalks. Each has three blunt lobes.
fn inside_out_picture() -> Image {
    let green = [88.0, 119.0, 61.0];
    let stem = [120.0, 112.0, 66.0];
    drawn(850, green, &QUARTERS, |canvas, random, _| {
        let from = [0.5, 0.3];
        let whole = varied(green, random);
        for (angle, far) in [(1.45, 0.17), (-1.45, 0.17), (0.0, 0.27)] {
            let angle = angle + random.between(-0.12, 0.12);
            let knot = moved(from, angle, far);
            canvas.line(from, knot, 0.01, stem);
            for (turn, stalk) in [(1.35, 0.045), (-1.35, 0.045), (0.0, 0.085)] {
                let angle = angle + turn + random.between(-0.15, 0.15);
                let long = random.between(0.155, 0.19);
                let start = moved(knot, angle, stalk);
                canvas.line(knot, start, 0.008, stem);
                let color = lighter(whole, random);
                // The middle lobe, and one at each side.
                for (lean, size) in [(0.5, 0.92), (-0.5, 0.92), (0.0, 1.0)] {
                    canvas.blade(&Blade {
                        from: start,
                        angle: angle + lean,
                        long: long * size,
                        wide: long * 0.62,
                        widest: 0.55,
                        ends: [0.6, 0.45],
                        back: 0.1,
                        veins: Veins::Feather(3.0),
                        color,
                        ..BLADE
                    });
                }
            }
        }
    })
}

/// Left a leaf without spores: 35 to 70 pairs of leaflets that touch each other, longest in
/// the middle. Right one with spores, with thin leaflets far apart.
fn deer_fern_picture() -> Image {
    let green = [60.0, 89.0, 43.0];
    drawn(860, green, &HALVES, |canvas, random, number| {
        // The cell is twice as tall as wide.
        let is_upright = number == 1;
        let pairs = if is_upright { 30 } else { 38 };
        let start = if is_upright { 0.5 } else { 0.16 };
        for pair in 0..pairs {
            let part = (pair as f32 + 0.5) / pairs as f32;
            let y = mix(start, 1.96, part);
            let shape = (part * 3.2 + 0.12).min(1.0).powf(0.8) * (1.0 - part).powf(0.55);
            for side in [-1.0, 1.0] {
                let color = varied(green, random).map(|part| part * mix(0.92, 1.1, y / 2.0));
                let long = 0.47 * shape * random.between(0.95, 1.0);
                canvas.blade(&Blade {
                    from: [0.5, y],
                    angle: side * (1.4 - 0.45 * part),
                    long: long.max(0.03),
                    wide: if is_upright { 0.02 } else { 0.035 },
                    widest: 0.2,
                    ends: [0.2, 0.5],
                    veins: Veins::None,
                    color: if is_upright {
                        color.map(|part| part * 0.86)
                    } else {
                        color
                    },
                    shine: 0.1,
                    ..BLADE
                });
            }
        }
        // Its stalk is purple-brown.
        canvas.line([0.5, 0.0], [0.5, start + 0.4], 0.024, [86.0, 58.0, 44.0]);
        canvas.line([0.5, start + 0.3], [0.5, 1.95], 0.016, [92.0, 96.0, 50.0]);
    })
}

/// Two parts with three leaflets, and two with one leaf of five lobes: both kinds grow in
/// the Cascades.
fn foamflower_picture() -> Image {
    let green = [79.0, 108.0, 54.0];
    drawn(870, green, &QUARTERS, |canvas, random, number| {
        let color = varied(green, random);
        let blade = Blade {
            lobes: [3.0, 0.24],
            teeth: [9.0, 0.13],
            veins: Veins::Feather(3.0),
            ends: [0.8, 0.62],
            color,
            ..BLADE
        };
        if number % 2 == 0 {
            let from = [0.5, 0.34];
            for (angle, long) in [(1.35f32, 0.42), (-1.35, 0.42), (0.0, 0.58)] {
                canvas.blade(&Blade {
                    from,
                    angle: angle + random.between(-0.08, 0.08),
                    long,
                    wide: long * 0.82,
                    widest: 0.55,
                    color: lighter(color, random),
                    ..blade
                });
            }
        } else {
            let from = [0.5, 0.36];
            for (angle, long) in [
                (2.35f32, 0.36),
                (-2.35, 0.36),
                (1.2, 0.47),
                (-1.2, 0.47),
                (0.0, 0.57),
            ] {
                canvas.blade(&Blade {
                    from,
                    angle,
                    long,
                    wide: long * 0.92,
                    widest: 0.5,
                    ends: [0.5, 0.7],
                    ..blade
                });
            }
        }
    })
}

/// Three leaves without stalks, often as broad as long.
fn trillium_picture() -> Image {
    let green = [75.0, 106.0, 51.0];
    drawn(880, green, &QUARTERS, |canvas, random, _| {
        let long = 0.48;
        let leaf = Blade {
            long,
            wide: long * random.between(0.78, 0.92),
            widest: 0.46,
            ends: [0.8, 1.05],
            veins: Veins::Bow(3.0),
            color: green,
            shine: 0.06,
            ..BLADE
        };
        whorl(canvas, random, 3, 0.05, &leaf);
    })
}

/// Whorls of narrow leaves that are widest near their tip, with sharp teeth.
fn princes_pine_picture() -> Image {
    let green = [54.0, 82.0, 42.0];
    drawn(890, green, &QUARTERS, |canvas, random, number| {
        let long = 0.48;
        let leaf = Blade {
            long,
            wide: long * 0.33,
            widest: 0.68,
            ends: [1.0, 0.75],
            teeth: [11.0, 0.16],
            veins: Veins::Feather(6.0),
            color: green,
            shine: 0.32,
            ..BLADE
        };
        whorl(canvas, random, [7, 6, 8, 6][number], 0.14, &leaf);
    })
}

/// One leaf in each column: long, smooth and shining, with veins along it.
fn beadlily_picture() -> Image {
    let green = [74.0, 107.0, 52.0];
    drawn(900, green, &COLUMNS, |canvas, random, _| {
        canvas.blade(&Blade {
            from: [0.5, 0.02],
            long: 3.94,
            wide: random.between(0.86, 0.95),
            widest: 0.6,
            ends: [1.05, 0.62],
            veins: Veins::Bow(3.0),
            color: varied(green, random),
            shine: 0.07,
            ..BLADE
        });
    })
}

/// Two parts with many hearts on runners, and two with a single one.
fn violet_picture() -> Image {
    let green = [61.0, 91.0, 43.0];
    let leaf = Blade {
        widest: 0.42,
        ends: [0.5, 0.72],
        back: 0.24,
        teeth: [8.0, 0.06],
        veins: Veins::Feather(3.0),
        shine: 0.12,
        ..BLADE
    };
    drawn(910, green, &QUARTERS, |canvas, random, number| {
        if number >= 2 {
            canvas.blade(&Blade {
                from: [0.5, 0.26],
                long: 0.68,
                wide: 0.88,
                color: varied(green, random),
                ..leaf
            });
            return;
        }
        let mut at = [0.2, 0.2];
        for _ in 0..4 {
            let next = [0; 2].map(|_: i32| random.between(0.15, 0.85));
            canvas.line(at, next, 0.012, [104.0, 92.0, 58.0]);
            at = next;
        }
        for index in 0..19 {
            let around = index as f32 * 2.399_963;
            let far = 0.37 * random.between(0.02, 1.0f32).sqrt();
            // 1.5 to 3 cm on a card of 14 cm.
            let long = random.between(0.1, 0.17);
            canvas.blade(&Blade {
                from: [0.5 + around.cos() * far, 0.5 + around.sin() * far],
                angle: random.between(0.0, TAU),
                long,
                wide: long * 1.25,
                color: varied(green, random)
                    .map(|part| part * mix(0.75, 1.05, index as f32 / 18.0)),
                ..leaf
            });
        }
    })
}

/// Two shoots: long leaves in two rows that clasp a stem, which bends at each of them.
fn solomons_seal_picture() -> Image {
    let green = [84.0, 115.0, 61.0];
    drawn(920, green, &HALVES, |canvas, random, number| {
        let leaves = 10 + number * 2;
        let whole = varied(green, random);
        let mut at = [0.5, 0.0];
        let mut stem = vec![at];
        for leaf in 0..leaves {
            let part = leaf as f32 / (leaves - 1) as f32;
            let side = if leaf % 2 == number % 2 { 1.0 } else { -1.0 };
            // The lowest third of the stem is bare.
            let next = [0.5 + side * 0.012, mix(0.5, 1.62, part)];
            stem.push(next);
            at = next;
            let long = mix(0.5, 0.36, (part * 2.0 - 0.8).abs()) * random.between(0.94, 1.04);
            canvas.blade(&Blade {
                from: at,
                angle: side * mix(1.15, 0.5, part) + random.between(-0.08, 0.08),
                long,
                wide: long * 0.32,
                widest: 0.32,
                ends: [0.5, 0.95],
                veins: Veins::Bow(3.0),
                color: lighter(whole, random),
                ..BLADE
            });
        }
        for pair in stem.windows(2) {
            canvas.line(pair[0], pair[1], 0.018, [112.0, 128.0, 66.0]);
        }
    })
}

/// Three leaflets with two sizes of teeth. The one at the end is the largest.
fn blackberry_picture() -> Image {
    let green = [74.0, 99.0, 56.0];
    drawn(930, green, &QUARTERS, |canvas, random, _| {
        let from = [0.5, 0.3];
        let whole = varied(green, random);
        let stem = [118.0, 98.0, 66.0];
        canvas.line([0.5, 0.02], [0.5, 0.42], 0.012, stem);
        for (angle, start, long) in [
            (1.25, from, 0.44),
            (-1.25, from, 0.44),
            (0.0, [0.5, 0.4], 0.56),
        ] {
            canvas.blade(&Blade {
                from: start,
                angle: angle + random.between(-0.12, 0.12),
                long,
                wide: long * 0.66,
                widest: 0.36,
                ends: [0.6, 0.95],
                lobes: [5.0, 0.14],
                teeth: [14.0, 0.12],
                veins: Veins::Feather(5.0),
                color: lighter(whole, random),
                ..BLADE
            });
        }
    })
}

/// A few narrow leaves in each column that leave the same place.
fn beargrass_picture() -> Image {
    let green = [94.0, 107.0, 64.0];
    drawn(940, green, &COLUMNS, |canvas, random, _| {
        for number in 0..8 {
            let part = number as f32 / 7.0;
            let end = mix(0.08, 0.92, part) + random.between(-0.05, 0.05);
            let long = random.between(3.0, 3.9);
            let color = varied(green, random);
            let wide = random.between(0.045, 0.06);
            canvas.draw([0.5, 0.0], 0.0, 4.0, |[down, right]| {
                if !(0.0..long).contains(&down) {
                    return None;
                }
                // They leave each other quickly, and then run side by side.
                let along = down / long;
                let middle = (end - 0.5) * (along * (2.0 - along)).powf(0.8);
                // Wide at the ground, and pointed at the end.
                let half = wide * (1.0 - along.powi(3)) + 0.004;
                let away = (right - middle) / half;
                // The middle line is a pale groove.
                (away.abs() < 1.0).then(|| {
                    let light = 1.0 + 0.1 * away.signum() - 0.12 * away.abs();
                    color.map(|part| part * light)
                })
            });
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(shape: &TreeShape) -> f32 {
        let corners = shape.meshes[0].vertices.iter();
        corners.map(|corner| corner.position[1]).fold(0.0, f32::max)
    }

    /// Heights from Dyrness and Acker 2010, in metres. The game makes plants up to a sixth
    /// larger or smaller.
    #[test]
    fn plants_are_as_tall_as_real_ones() {
        let heights = [
            ("twinflower", 0.04, 0.12),
            ("twinflower", 0.04, 0.12),
            ("bunchberry", 0.05, 0.2),
            ("bunchberry", 0.05, 0.2),
            ("vanilla leaf", 0.1, 0.32),
            ("vanilla leaf", 0.1, 0.32),
            ("Oregon oxalis", 0.03, 0.2),
            ("goldthread", 0.05, 0.2),
            ("inside-out flower", 0.2, 0.4),
            ("deer fern", 0.3, 1.0),
            ("foamflower", 0.05, 0.25),
            ("trillium", 0.1, 0.4),
            ("prince's pine", 0.1, 0.3),
            ("queencup beadlily", 0.07, 0.3),
            ("evergreen violet", 0.03, 0.1),
            ("starry Solomon's seal", 0.2, 0.7),
            ("trailing blackberry", 0.03, 0.3),
            ("beargrass", 0.3, 0.8),
        ];
        let shapes = shapes();
        assert_eq!(shapes.len(), heights.len());
        for ((_, shape), (name, low, high)) in shapes.iter().zip(heights) {
            let tall = top(shape);
            assert!((low..=high).contains(&tall), "{name}: {tall}");
        }
    }

    /// There are thousands of these around the camera.
    #[test]
    fn plants_are_cheap() {
        let mut shapes = shapes();
        shapes.push((kind::OXALIS, oxalis(64)));
        for (number, shape) in &shapes {
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            assert!(near <= 900 && far <= 140, "{number}: {near} {far}");
        }
    }

    #[test]
    fn creeping_plants_thin_out_towards_an_uneven_edge() {
        for seed in 0..20 {
            let mut random = Random(seed);
            let places = spread(&mut random, 100, 0.6, 0.08);
            assert!(places.len() > 80, "{}", places.len());
            let within = |from: f32, to: f32| {
                let far = |place: &&Point| (from..to).contains(&place[0].hypot(place[1]));
                places.iter().filter(far).count() as f32 / (to * to - from * from)
            };
            assert!(within(0.0, 0.3) > 1.3 * within(0.3, 0.6));
            // How far it reaches in each of eight directions.
            let mut edge = [0.0f32; 8];
            for [x, z] in &places {
                let side = ((z.atan2(*x) / TAU + 1.0) * 8.0) as usize % 8;
                edge[side] = edge[side].max(x.hypot(*z));
            }
            let [low, high] = [
                edge.iter().copied().fold(1.0, f32::min),
                edge.iter().copied().fold(0.0, f32::max),
            ];
            assert!(high - low > 0.06, "{edge:?}");
        }
    }
}
