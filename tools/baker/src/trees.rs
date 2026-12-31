//! Grows trees: a trunk, branches along it, and twigs along those. Wood
//! becomes tapering tubes, and twigs become flat cards with a picture on them.
//!
//! Always the same trees from the same code. Nothing in the game's world
//! depends on their exact shape.

use std::f32::consts::{PI, TAU};

use game::Random;
use render::{BARK_STEPS, GROWN_BARK, Species, TreeMesh, TreeShape, TreeVertex};

use crate::{
    bark,
    growth::{Height, LAST_YEARS, thicker},
    species::{Kind, Tree},
    tree_images::{Image, Look, SIDE, mix},
};

pub type Vector = [f32; 3];

/// The materials, in the order of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    OldBark,
    YoungBark,
    Twig,
    OtherTwig,
    Branch,
    DeadTwig,
    /// Uneven ones. Only in files that have `images::rough`.
    RoughTwig,
    RoughBranch,
    /// The bark that grew for this trunk, see `bark.rs`. It isn't one of the
    /// images, and its number in the file is another one.
    GrownBark,
}

/// How steeply the two cards of a simple branch lean, to the left and right.
const CROSSED: f32 = 0.35;

/// Metres of trunk that one image of bark covers. Must match branches.wgsl.
pub(crate) const BARK_SIZE: f32 = 1.6;

/// A whole species, as the game reads it. `images` are in the order of `Material`,
/// and `barks` in that of `kind.barks`.
pub fn bake(kind: &Kind, images: Vec<Image>, barks: Vec<Image>) -> Species {
    Species {
        shapes: (kind.trees.iter()).map(|tree| shape(kind, tree)).collect(),
        images,
        image_side: SIDE,
        bark_size: if barks.is_empty() { [0; 2] } else { bark::SIZE },
        barks,
    }
}

/// What the bark of living and dead branches is multiplied with.
fn wood_colors(kind: &Kind) -> [[u8; 3]; 2] {
    if kind.limbs {
        // Dead wood bleaches.
        let bright = living_grey(kind);
        [bright, bright + 12.0].map(|bright| greyed(&kind.look, bright))
    } else {
        [[215, 205, 195], [190, 185, 180]]
    }
}

/// A branch with twigs that was cut off its tree. All places are where they were on the
/// tree.
#[derive(Clone, Debug)]
pub struct Cut {
    /// Where it begins, inside the trunk, and where it ends.
    pub ends: [Vector; 2],
    /// 1 if all of its twigs have leaves, and less if some are bare.
    pub leafy: f32,
    pub cards: Vec<CutCard>,
    /// The middle and radius of the wood, from the trunk to the tip.
    pub wood: Vec<(Vector, f32)>,
    /// The part of its needles that is brown, near the trunk and at the tip: see `browned`.
    pub brown: [f32; 2],
    /// How old it is, and how high up in the crown, from 0 to 1.
    pub years: f32,
    pub up: f32,
    /// Whether it is on the folded part of the trunk. All places here are where they were
    /// before that: see `Tree::folded_place`.
    pub hanging: bool,
}

/// A twig on a cut branch.
#[derive(Clone, Copy, Debug)]
pub struct CutCard {
    /// The middle of the side where it begins.
    pub from: Vector,
    /// Along it and across it, as long and wide as it is.
    pub along: Vector,
    pub across: Vector,
    /// Which way it faces.
    pub face: Vector,
    pub material: Material,
    pub shade: u8,
}

/// The near mesh of a tree without its living branches, and those. Only for conifers with
/// limbs.
pub fn cut_apart(kind: &Kind, tree: &Tree) -> (TreeMesh, Vec<Cut>) {
    let mut maker = Maker::new(kind, tree, true);
    maker.cuts = Some(Vec::new());
    maker.grow();
    (maker.mesh, maker.cuts.unwrap_or_default())
}

/// A dead branch, or what is left of it.
#[derive(Clone, Debug)]
pub struct DeadLimb {
    /// The middle and radius of its wood, from inside the trunk to its end.
    pub wood: Vec<(Vector, f32)>,
    /// Where it grew from the trunk, before a top was folded over.
    pub height: f32,
}

/// All dead branches of the near mesh.
pub fn dead_limbs(kind: &Kind, tree: &Tree) -> Vec<DeadLimb> {
    let mut maker = Maker::new(kind, tree, true);
    maker.dead = Some(Vec::new());
    maker.grow();
    maker.dead.unwrap_or_default()
}

/// The colour of a living branch, to multiply its bark with.
pub fn living_wood(kind: &Kind) -> [u8; 3] {
    wood_colors(kind)[0]
}

pub fn shape(kind: &Kind, tree: &Tree) -> TreeShape {
    let meshes = [true, false].map(|detailed| {
        let mut maker = Maker::new(kind, tree, detailed);
        maker.grow();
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

/// Half of that outline, from the middle to one side.
const HALF: [[f32; 2]; 5] = [
    [0.0, 0.0],
    [0.5, 0.4],
    [0.44, 0.68],
    [0.12, 0.99],
    [0.0, 0.99],
];

/// The triangles of a card, given its first corner.
fn fan(first: u32) -> impl Iterator<Item = u32> {
    (1..OUTLINE.len() as u32 - 1).flat_map(move |i| [first, first + i, first + i + 1])
}

pub fn add(a: Vector, b: Vector, times: f32) -> Vector {
    std::array::from_fn(|axis| a[axis] + b[axis] * times)
}

pub fn length(v: Vector) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

pub fn unit(v: Vector) -> Vector {
    let length = length(v);
    v.map(|part| part / length)
}

pub fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// One in this many dead branches is still whole. The others have broken off.
const WHOLE: u64 = 5;

/// How much thicker the first shoot of a limb is than one of a twig. Judgement.
const STOUT: f32 = 2.0;

/// Large roots around an old trunk.
const ROOTS: u32 = 5;

/// How far twigs may be turned around their own length: 5 degrees.
const ROLL: f32 = 5.0 / 360.0 * TAU;

/// How far above the middle of a branch its leaves begin, in branch radii.
const CARD_LIFT: f32 = 0.66;

/// Rings of branches would be this much closer to one for every year, instead of evenly
/// spread. Old trees grow a few cm a year, so their tops get dense and the rest sparse.
const YEARLY: f32 = 0.4;

/// After so many years, storms and snow have broken about two of three limbs. Judgement.
const STORMS: f32 = 650.0;

/// After so many years, a limb hangs most of the way down that it ever will. Judgement.
const BENDS: f32 = 5.0;

/// What dead needles are multiplied with, before the shader squares it: green gets brown.
pub const BROWN: Vector = [255.0, 150.0, 128.0];

/// How far trunks and roots go into the ground at most, in metres.
const DEEPEST: f32 = 1.4;

/// Trunks have bumps and hollows this long, in metres: short ones at the foot, long ones further
/// up. Each tilts the bark by this many degrees on average. Ales chose both.
const BUMP_LONG: [f32; 2] = [0.5, 2.0];
const BUMP_TILT: [f32; 2] = [0.5, 5.0];
/// No deeper than this part of the radius, for thin trunks. And there are none higher up than
/// this, in metres, where nobody sees them.
const BUMP_DEEP: f32 = 0.12;
const BUMPS_END: f32 = 10.0;
/// How many of them lie over each other, on average.
const BUMPS_OVERLAP: f32 = 3.0;
/// Thinner trunks stay smooth, in metres.
const BUMPY: f32 = 0.25;
/// How many small lumps there are on every metre of trunk, such as old knots and loose plates.
/// About one in seven is at the outline on each side.
const LUMPS: f32 = 2.0;

/// How narrow buttresses are: each is about a seventh of the way around.
const RIDGE: f32 = 13.0;

/// A buttress, and the root it goes on as.
#[derive(Clone, Copy, Debug)]
struct Rib {
    /// Where around the trunk, from 0 to 1.
    turn: f32,
    /// From 0 for one that holds on uphill, to 1.
    downhill: f32,
    strong: f32,
}

/// A soft bump on a trunk, or a hollow if `deep` is negative.
struct Bump {
    height: f32,
    turn: f32,
    /// From end to end, in metres. As wide as it is long, at most half the way around.
    long: f32,
    deep: f32,
}

/// How far bumps move the bark outwards at a place, in metres. And how fast that changes, per
/// metre upwards and per metre around.
fn bumped(bumps: &[Bump], height: f32, turn: f32, radius: f32) -> Vector {
    let mut all = [0.0; 3];
    for bump in bumps {
        let up = (height - bump.height) / bump.long;
        // The short way around.
        let around = (turn - bump.turn + 0.5).rem_euclid(1.0) - 0.5;
        let wide = bump.long.min(PI * radius);
        let across = around * TAU * radius / wide;
        if up.abs() < 0.5 && across.abs() < 0.5 {
            let bell = |place: f32| 0.5 + 0.5 * (place * TAU).cos();
            let slope = |place: f32| -PI * (place * TAU).sin();
            all[0] += bump.deep * bell(up) * bell(across);
            all[1] += bump.deep * slope(up) * bell(across) / bump.long;
            all[2] += bump.deep * bell(up) * slope(across) / wide;
        }
    }
    all
}

impl Rib {
    /// How much deeper it gets to its full width, in trunks. The ground is lower downhill,
    /// and higher uphill, where this is below 0.
    fn drop(&self) -> f32 {
        mix(-0.4, 0.6, self.downhill)
    }
}

/// How thick the wood of a conifer's branch is, as a radius in metres.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    /// Millimetres across: of a new shoot, and how much is added until now at the trunk.
    shoot: f32,
    added: f32,
    /// The trunk can't carry one that is nearly as thick as itself.
    most: f32,
}

impl Limb {
    /// `part` is from 0 at the trunk to 1 at the tip, where the wood is new.
    pub fn radius(&self, part: f32) -> f32 {
        let across = self.shoot + self.added * (1.0 - part).max(0.0);
        (across / 2000.0).min(self.most)
    }
}

impl Tree {
    fn top(&self) -> f32 {
        self.height * self.broken.unwrap_or(1.0)
    }

    /// Where the trunk stops going up.
    fn upright(&self) -> f32 {
        let fold = self.folded.map_or(1.0, |fold| fold.at);
        self.top().min(self.height * fold)
    }

    /// Turns a direction over, like the top that hangs down.
    pub fn turned_over(&self, v: Vector) -> Vector {
        let Some(fold) = self.folded else { return v };
        let out = outwards(fold.turn);
        let (sin, cos) = fold.angle.sin_cos();
        let ahead = v[0] * out[0] + v[2] * out[2];
        // Only the part of it along `out`, and its height.
        let turned = [ahead * cos + v[1] * sin, v[1] * cos - ahead * sin];
        let flat = add(v, out, turned[0] - ahead);
        [flat[0], turned[1], flat[2]]
    }

    /// The same for a place. It turns around the edge of the trunk.
    pub fn folded_place(&self, place: Vector) -> Vector {
        let Some(fold) = self.folded else {
            return place;
        };
        let height = self.upright();
        let hinge = add(
            self.trunk_at(height),
            outwards(fold.turn),
            self.trunk_radius(height),
        );
        add(hinge, self.turned_over(add(place, hinge, -1.0)), 1.0)
    }

    /// The middle of the trunk at a height. No trunk is perfectly straight.
    pub fn trunk_at(&self, height: f32) -> Vector {
        let sway = |turn: f32, wave: f32| {
            let up = height / self.height;
            (up * wave + turn).sin() - turn.sin()
        };
        let seed = self.seed as f32;
        // Some have grown crooked, where a storm or the shade bent them.
        let crooked = if self.stems == 0 && self.habit.round == 0.0 {
            0.5 + 0.9 * (seed * 1.7).sin().abs()
        } else {
            0.35
        };
        // Thick ones have straightened.
        let much = self.trunk.min(0.9) * crooked * (1.0 + 0.3 * self.gnarled);
        let place = [sway(seed, 3.0) * much, height, sway(seed * 2.0, 4.0) * much];
        // The soft tip of a hemlock nods to one side.
        let nod = self.habit.nod.min(self.height * 0.05);
        let over = ((height - self.height) / nod.max(0.01) + 1.0).max(0.0);
        let aside = add(place, outwards(seed * 0.37), nod * 0.6 * over * over);
        add(aside, [0.0, -1.0, 0.0], nod * 0.5 * over * over)
    }

    /// Its age. The height curve gives it.
    pub fn years(&self) -> f32 {
        self.grown().years(self.height)
    }

    /// How long ago the lower end of the crown went past a height, and killed the limbs there
    /// with its shade. 0 in the crown.
    pub fn years_below_crown(&self, height: f32) -> f32 {
        let dies = self.grown().years(height / self.crown.max(0.01));
        (self.years() - dies).max(0.0)
    }

    /// How long ago a limb lost its needles at a part of its length: `bare` the other way
    /// around. 0 where there still are some.
    pub fn bare_years(&self, years: f32, up: f32, part: f32) -> f32 {
        let lost = (part / (1.0 - up * 0.8) - 0.05) / 0.4;
        let bare_at = -70.0 * (1.0 - lost.clamp(0.0, 0.999)).ln();
        (years - bare_at).max(0.0)
    }

    fn grown(&self) -> Height {
        let [at_100, to_breast] = self.habit.grows;
        Height { at_100, to_breast }
    }

    /// A limb of the trunk at a height, from the year it began until now, or until it
    /// died: when the crown began higher up. `ring` is 1 for a strong one and 0 for a weak
    /// one. `trunk` is the radius there.
    fn limb(&self, height: f32, ring: f32, trunk: f32) -> Limb {
        let grown = self.grown();
        let born = grown.years(height);
        let now = grown.years(self.height);
        // The crown has always begun at the same part of the height.
        let dies = grown.years(height / self.crown.max(0.01));
        let end = now.min(dies - LAST_YEARS);
        let mut across = self.habit.wood[0] * STOUT;
        for year in 0..(end - born).max(0.0) as u32 {
            let tall = grown.height(born + year as f32 + 1.0);
            let start = tall * self.crown;
            let up = 1.1 - (tall - height) / (tall - start).max(0.1);
            across += self.pace() * thicker(across, ring, up, (tall + start) / 2.0);
        }
        self.wood(across, trunk)
    }

    /// How old a limb of the trunk is. Those below the crown stopped when they died.
    fn limb_years(&self, height: f32) -> f32 {
        let grown = self.grown();
        let dies = grown.years(height / self.crown.max(0.01));
        grown.years(self.height).min(dies) - grown.years(height)
    }

    /// The height of a ring of branches, with 0 at the start of the crown and 1 at the top.
    fn ring_height(&self, up: f32) -> f32 {
        let start = self.height * self.crown;
        let grown = self.grown();
        let yearly = grown.height(mix(grown.years(start), grown.years(self.height), up));
        mix(mix(start, self.height, up), yearly, YEARLY)
    }

    /// The chance that a limb of the crown still lives. Crowded trees have lost most of
    /// their lower ones: how high the crown begins says how crowded it is. Old ones break,
    /// and weak ones first. `ring` as in `limb`.
    fn lives_on(&self, years: f32, up: f32, ring: f32) -> f32 {
        let weak = 1.4 - 0.8 * ring;
        let shaded = (1.0 - up * 3.0).max(0.0) * self.crown * weak;
        (1.0 - shaded).max(0.0) * (-years * weak / STORMS).exp()
    }

    /// How much of a limb has no twigs, from the trunk on: needles are only on wood that
    /// still gets light, and that moves outwards as the limb gets older.
    fn bare(&self, years: f32, up: f32) -> f32 {
        let lost = 1.0 - (-years / 70.0).exp();
        (0.05 + 0.4 * lost) * (1.0 - up * 0.8)
    }

    /// How steeply a limb rises. New ones go for the light, and then bend under their own
    /// weight, those further down more because they are longer.
    fn rise(&self, years: f32, up: f32) -> f32 {
        let [low, high] = self.habit.rise;
        let bent = (1.0 - (-years / BENDS).exp()) * (1.0 - up).powf(0.6);
        mix(high, low, bent) - 0.15 * self.age * (1.0 - up)
    }

    /// The part of needles that is brown, on a limb and along it from 0 to 1. The ones in
    /// the shade go first: low in the crown, and near the trunk.
    fn browned(&self, up: f32, part: f32) -> f32 {
        let low = (1.0 - up * 2.5).max(0.0) * (0.3 + self.crown);
        let inner = (1.0 - part * 1.6).max(0.0);
        (0.02 + 0.5 * low * (0.25 + inner)).min(0.8)
    }

    /// The large roots at the foot of the trunk. Trees on slopes hold on with strong ones
    /// uphill, and stand on steep ones downhill. The uphill side of a model is towards x:
    /// the game turns trees that way.
    fn ribs(&self) -> [Rib; ROOTS as usize] {
        let mut random = Random(self.seed + 9000);
        // One of them always holds on straight uphill, or nearly.
        let first = random.between(-0.04, 0.04);
        let one_sided = random.between(0.7, 1.0);
        std::array::from_fn(|number| {
            let turn = (number as f32 + random.between(-0.24, 0.24)) / ROOTS as f32 + first;
            let downhill = (0.5 - 0.5 * (turn * TAU).cos()) * one_sided;
            Rib {
                turn,
                downhill,
                strong: random.between(0.7, 1.2) * mix(1.0, 0.4, downhill),
            }
        })
    }

    /// How much wider the foot of a trunk is towards its roots, and narrower between them.
    /// Also how fast that changes with the turn, for the way the bark faces.
    fn buttress(&self, height: f32, turn: f32) -> [f32; 2] {
        // Not yet on young ones.
        let old = ((self.trunk - 0.4) / 1.0).clamp(0.0, 1.0).sqrt();
        let much = self.habit.buttress * old;
        let fades = |height: f32| (-height.max(0.0) / (self.trunk * 0.85)).exp();
        let between = -0.2 * fades(height);
        self.ribs()
            .iter()
            .fold([much * between, 0.0], |[wider, change], rib| {
                let (sin, cos) = ((turn - rib.turn) * TAU).sin_cos();
                let bulge = (RIDGE * (cos - 1.0)).exp();
                let much = much * rib.strong * fades(height + rib.drop() * self.trunk);
                [wider + much * bulge, change - much * RIDGE * sin * bulge]
            })
    }

    /// Where the bark is at some heights and turns, with all its ribs and bumps.
    pub fn on_bark(&self, places: &[[f32; 2]]) -> Vec<Vector> {
        let bumps = self.bumps();
        let at = |[height, turn]: &[f32; 2]| {
            let radius = self.trunk_radius(*height) * (1.0 + self.buttress(*height, *turn)[0]);
            let [out, ..] = bumped(&bumps, *height, *turn, radius);
            add(self.trunk_at(*height), outwards(*turn), radius + out)
        };
        places.iter().map(at).collect()
    }

    /// Bumps and hollows that make its outline uneven. Every side has its own.
    fn bumps(&self) -> Vec<Bump> {
        let mut bumps = Vec::new();
        if self.trunk < BUMPY || self.stems > 0 {
            return bumps;
        }
        let mut random = Random(self.seed + 7000);
        // Trees differ.
        let rough = random.between(0.6, 1.0);
        let mut height = -0.5;
        while height < BUMPS_END.min(self.upright() * 0.8) {
            let up = (height / BUMPS_END).clamp(0.0, 1.0);
            let [short, tall] = BUMP_LONG;
            let long = random.between(mix(short, 1.0, up), mix(1.2, tall, up));
            let radius = self.trunk_radius(height);
            let [least, most] = BUMP_TILT.map(f32::to_radians);
            // It rises by this much in half its length.
            let deep = random.between(least, most * rough) * long / 2.0;
            let sign = if random.between(0.0, 1.0) < 0.5 {
                -1.0
            } else {
                1.0
            };
            bumps.push(Bump {
                height,
                turn: random.between(0.0, 1.0),
                long,
                deep: deep.min(radius * BUMP_DEEP) * sign,
            });
            // So many that they overlap, or there would be smooth places between them.
            let wide = long.min(PI * radius);
            height += long * wide / (TAU * radius) / BUMPS_OVERLAP;
        }
        bumps
    }

    /// The same for one near the top of something that only has begun to grow.
    fn young_limb(&self, years: f32, ring: f32, trunk: f32) -> Limb {
        let mut across = self.habit.wood[0] * STOUT;
        for _ in 0..years as u32 {
            across += self.pace() * thicker(across, ring, 0.9, self.height);
        }
        self.wood(across, trunk)
    }

    /// Compared to Douglas-fir.
    fn pace(&self) -> f32 {
        self.habit.wood[1] / 0.75
    }

    fn wood(&self, across: f32, trunk: f32) -> Limb {
        let shoot = self.habit.wood[0];
        Limb {
            shoot,
            added: across - shoot,
            most: trunk * 0.6,
        }
    }

    /// The wood of a twig on a branch: as old as it takes to get this long.
    pub fn twig(&self, long: f32) -> Limb {
        let [shoot, yearly, usual] = self.habit.wood;
        self.wood(shoot + yearly * long * 100.0 / usual, f32::MAX)
    }

    pub fn trunk_radius(&self, height: f32) -> f32 {
        let left = (1.0 - height / self.height).max(0.0);
        // Wider where it meets the ground.
        let [much, tall] = self.habit.foot;
        let foot = 1.0 + much * (-height.max(0.0) / (self.trunk * tall)).exp();
        self.trunk / 2.0 * left.powf(self.habit.taper) * foot + 0.008
    }

    /// How much of the sky's light reaches a place in the crown. Shared branches know it
    /// at both ends: see `branch_corner` in branches.wgsl.
    pub fn open_sky(&self, [x, y, z]: Vector) -> f32 {
        let start = self.height * self.crown;
        let up = ((y - start) / (self.height - start)).clamp(0.0, 1.0);
        let away = (x.hypot(z) / self.branch_length(up)).min(1.0);
        (0.25 + 0.6 * away * away + 0.3 * up).min(1.0)
    }

    /// How long branches are, with 0 at the start of the crown and 1 at the top.
    pub fn branch_length(&self, up: f32) -> f32 {
        let down = 1.0 - up;
        // A cone, or a column that is rounded at the top.
        let cone = down.powf(0.85);
        let column = (down * 2.4).min(1.0).powf(0.7) * mix(0.8, 1.0, down);
        // The lowest ones in a forest get little light.
        let shade = 1.0 - 0.45 * self.age.min(0.6) * (1.0 - (up * 6.0).min(1.0));
        let conifer = mix(cone, column, self.age) * shade;
        // Broad in the middle, like most trees with leaves.
        let middle = (up - 0.35) / 0.68;
        let round = (1.0 - middle * middle).max(0.0).sqrt();
        self.reach * mix(conifer, round, self.habit.round) + 0.12
    }
}

/// The direction away from the trunk, for a turn from 0 to 1.
fn outwards(turn: f32) -> Vector {
    let (sin, cos) = (turn * TAU).sin_cos();
    [cos, 0.0, sin]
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
    tree: &'a Tree,
    detailed: bool,
    /// See [`Kind`].
    limbs: bool,
    random: Random,
    more_random: Random,
    /// For where dead branches have broken off.
    breaks: Random,
    /// For which limbs have died, and which needles are brown.
    lives: Random,
    /// How many dead branches there are so far.
    stubs: u64,
    /// What the bark of living and dead branches is multiplied with.
    wood: [[u8; 3]; 2],
    /// The barks that have grown for this trunk, from young to old, if any.
    barks: &'static [bark::Place],
    sides: Sides,
    mesh: TreeMesh,
    /// Whether the tube that is added now is the trunk, which has buttresses.
    is_trunk: bool,
    /// The trunk's bumps, only in the detailed mesh.
    bumps: Vec<Bump>,
    /// Whether everything that is added now belongs to a top that hangs down.
    hanging: bool,
    /// Where the branch that is being made begins and ends.
    branch: Option<[Vector; 2]>,
    /// Its `moment`: see [`TreeVertex`].
    moment: f32,
    /// Its twigs, only while branches are cut off.
    cards: Vec<CutCard>,
    /// Living branches go here instead of into the mesh, if this is there.
    cuts: Option<Vec<Cut>>,
    /// Dead ones are listed here, if this is there.
    dead: Option<Vec<DeadLimb>>,
}

/// How bright the living branches of a species are.
fn living_grey(kind: &Kind) -> f32 {
    if kind.barks.is_empty() {
        104.0
    } else {
        bark::PLATES
    }
}

/// The average colour of living branches as they are seen in full light.
#[cfg(test)]
pub fn branch_color(kind: &Kind) -> Vector {
    let [dark, light] = kind.look.young_bark.patches;
    let color = greyed(&kind.look, living_grey(kind));
    // The last is the average of the grain in the picture.
    std::array::from_fn(|part| {
        (dark[part] + light[part]) / 2.0 * f32::from(color[part]) / 255.0 * 0.975
    })
}

/// What to multiply young bark with for a nearly grey branch this `bright`. Bark
/// is brown, so that takes more blue than red.
fn greyed(look: &Look, bright: f32) -> [u8; 3] {
    let [dark, light] = look.young_bark.patches;
    // Only a little warmer than grey.
    let wanted = [1.03, 1.0, 0.96].map(|part| part * bright);
    let times: Vector =
        std::array::from_fn(|part| wanted[part] / ((dark[part] + light[part]) / 2.0));
    // It can't get brighter than the picture.
    let most = times.into_iter().fold(1.0, f32::max);
    times.map(|part| (part / most * 255.0) as u8)
}

/// What makes the crown of a conifer uneven: a weak side, and gaps where
/// branches have broken off or got no light.
struct Sides {
    /// Which way the strong side faces, from 0 to 1.
    strong: f32,
    /// How much shorter branches are on the other side.
    much: f32,
    /// Where they are, from 0 to 1 around the trunk and up the crown.
    gaps: Vec<[f32; 2]>,
    /// Where the crown is thick and thin on its way up, and how much.
    waves: [f32; 2],
}

/// Half as wide as gaps are, around the trunk and up the crown.
const GAP: [f32; 2] = [0.11, 0.07];

impl Sides {
    fn new(tree: &Tree) -> Self {
        let mut random = Random(tree.seed + 4000);
        let strong = random.between(0.0, 1.0);
        let much = random.between(0.15, 0.3) + 0.12 * tree.age;
        // Young crowns are still whole.
        let count = (tree.age * 4.5) as usize;
        let gaps = (0..count).map(|_| [random.between(0.0, 1.0), random.between(0.05, 0.8)]);
        Self {
            strong,
            much,
            gaps: gaps.collect(),
            waves: [random.between(0.0, 1.0), 0.05 + 0.2 * tree.age],
        }
    }

    /// How long a branch is, compared to an even crown.
    fn long(&self, turn: f32, up: f32) -> f32 {
        let side = ((turn - self.strong) * TAU).cos();
        let side = 1.0 + self.much * if side > 0.0 { side * 0.4 } else { side };
        let in_gap = self.gaps.iter().any(|[around, high]| {
            let away = (turn - around).rem_euclid(1.0);
            away.min(1.0 - away) < GAP[0] && (up - high).abs() < GAP[1]
        });
        // The very top stays pointed.
        let [from, much] = self.waves;
        let wave =
            ((up * 2.7 + from) * TAU).sin() * 0.6 + ((up * 6.1 + from * 5.0) * TAU).sin() * 0.4;
        side * (1.0 + much * wave) * if in_gap { 0.4 } else { 1.0 }
    }
}

/// What a twig is multiplied with, if a part of its needles is brown.
pub fn browner(shade: u8, brown: f32) -> [u8; 3] {
    BROWN.map(|part| (f32::from(shade) * mix(1.0, part / 255.0, brown)) as u8)
}

const WAYS_TO_BEND: f32 = 3.0;

/// How a limb has grown crooked.
struct Crook {
    /// Sideways and up, as a part of its length: slow bends, and sharper ones where its
    /// tip has died and a twig went on.
    much: f32,
    phases: [f32; 4],
    /// How much the end grows up, like a small tree of its own.
    elbow: f32,
}

impl Crook {
    /// Always the same for one limb, and it uses no random numbers of others.
    fn new(tree: &Tree, height: f32, turn: f32) -> Self {
        let place = (height * 1000.0) as u64 * 1000 + (turn.rem_euclid(1.0) * 1000.0) as u64;
        let mut random = Random(((tree.seed + 8000) << 32) ^ place);
        let is_much = random.between(0.0, 1.0) < 0.6;
        let is_elbow = random.between(0.0, 1.0) < 0.35 * tree.gnarled;
        // Only a few ways to bend, so that trees can share branches.
        let mut way = Random(8000 + (random.between(0.0, WAYS_TO_BEND) as u64));
        Self {
            much: tree.gnarled * if is_much { 1.0 } else { 0.5 },
            phases: [0; 4].map(|_| way.between(0.0, 1.0)),
            elbow: if is_elbow { 0.2 } else { 0.0 },
        }
    }

    /// Sideways and up.
    fn at(&self, part: f32) -> [f32; 2] {
        // Back and forth in straight lines, from -1 to 1.
        let zigzag = |at: f32| (at.rem_euclid(1.0) * 4.0 - 2.0).abs() - 1.0;
        let bends = |[slow, sharp]: [f32; 2]| {
            let at = |part: f32| {
                ((part * 0.9 + slow) * TAU).sin() * 0.085 + zigzag(part * 2.2 + sharp) * 0.045
            };
            (at(part) - at(0.0)) * self.much
        };
        let [a, b, c, d] = self.phases;
        [
            bends([a, b]),
            bends([c, d]) * 0.3 + self.elbow * part.powi(3),
        ]
    }
}

/// Where a branch grows from.
#[derive(Clone, Copy)]
struct Base {
    place: Vector,
    /// How thick the wood is there: the branch begins inside.
    radius: f32,
    /// From 0 at the start of the crown to 1 at the top.
    up: f32,
    /// How long the branch gets, before luck.
    long: f32,
    /// How old it is, if the trunk there isn't the one of the tree.
    years: Option<f32>,
}

impl<'a> Maker<'a> {
    fn new(kind: &'a Kind, tree: &'a Tree, detailed: bool) -> Self {
        Maker {
            tree,
            detailed,
            limbs: kind.limbs,
            random: Random(tree.seed),
            // Of its own, so that the rest of the tree stays the same.
            more_random: Random(tree.seed + 1000),
            breaks: Random(tree.seed + 3000),
            lives: Random(tree.seed + 5000),
            stubs: 0,
            wood: wood_colors(kind),
            // Dead trunks have lost most of theirs.
            barks: if tree.alive { kind.barks } else { &[] },
            sides: Sides::new(tree),
            mesh: TreeMesh::default(),
            is_trunk: false,
            bumps: Vec::new(),
            hanging: false,
            branch: None,
            moment: 0.0,
            cards: Vec::new(),
            cuts: None,
            dead: None,
        }
    }

    fn grow(&mut self) {
        let tree = self.tree;
        if tree.stems > 0 {
            self.stems();
            return;
        }
        self.trunk();
        let start = tree.height * tree.crown;
        for number in 0..tree.branches {
            // Rings of about five, one for each year, with some in between.
            let ring = (number / 5) as f32 + self.random.between(-0.12, 0.12);
            let ring = ring + (tree.age + tree.habit.ragged) * self.random.between(-0.5, 0.5);
            let up = (ring / (tree.branches / 5) as f32).clamp(0.0, 0.995);
            // Closer together towards the top.
            let up = if self.limbs {
                (tree.ring_height(up) - start) / (tree.height - start)
            } else {
                1.0 - (1.0 - up).powf(1.15)
            };
            let turn = (number % 5) as f32 / 5.0 + ring.floor() * 0.17;
            let turn = turn + self.random.between(-0.08, 0.08);
            let height = mix(start, tree.height, up);
            // Always drawn, so that a broken top doesn't change the rest.
            let luck = self.random.between(0.0, 1.0);
            let chance = self.lives.between(0.0, 1.0);
            if height >= tree.top() {
                continue;
            }
            self.hanging = height > tree.upright();
            if self.limbs && tree.alive && !self.hanging {
                let lasts = tree.lives_on(tree.limb_years(height), up, luck);
                if chance > lasts {
                    // Half of them have fallen off without a trace.
                    if chance > mix(lasts, 1.0, 0.5) {
                        let long = tree.branch_length(up) * mix(0.4, 0.9, luck);
                        self.stub(height, turn, long, self.detailed || luck > 0.5);
                    }
                    continue;
                }
            }
            let bare = tree.folded.is_some_and(|fold| fold.new_top.is_some());
            if self.hanging && bare {
                // Only some short dead branches are left.
                let long = tree.branch_length(up) * (0.25 + luck * 0.5);
                self.stub(height, turn, long, self.detailed || luck > 0.5);
            } else {
                let base = Base {
                    place: tree.trunk_at(height),
                    radius: tree.trunk_radius(height),
                    up,
                    long: tree.branch_length(up),
                    years: None,
                };
                self.branch(base, height, turn, luck);
            }
        }
        self.hanging = false;
        self.new_top();
        if self.limbs && tree.alive {
            self.dead_wood(start);
            return;
        }
        // Dead stubs below the crown.
        let stubs = (tree.age * tree.habit.stubs) as u32;
        // On a thin dead tree, they are a good part of what there is to see.
        let slim = !tree.alive && tree.trunk < 0.5;
        for _ in 0..stubs {
            let up = self.random.between(0.35, 1.0);
            let turn = self.random.between(0.0, 1.0);
            let long = tree.reach * self.random.between(0.08, 0.4);
            self.stub(start * up, turn, long, self.detailed || slim);
        }
    }

    /// Below the crown of a tree that isn't young: branches that died a while
    /// ago, and further down what is left of older ones.
    fn dead_wood(&mut self, start: f32) {
        let tree = self.tree;
        // The shade of the crown kills the ones right below it first.
        let branches = (tree.age * 16.0) as u32;
        for number in 0..branches {
            let down = (number as f32 + self.more_random.between(0.0, 1.0)) / branches as f32;
            let height = start * (1.0 - 0.3 * down * down.sqrt());
            let turn = number as f32 * 0.38 + self.more_random.between(-0.1, 0.1);
            // Broken off closer to the trunk, the longer ago it died.
            let left = self.more_random.between(0.45, 0.95) * (1.0 - 0.65 * down);
            self.stub(
                height,
                turn,
                tree.reach * left,
                self.detailed || number % 2 == 0,
            );
        }
        // Some trees have shed them cleanly.
        let knobs = if tree.seed.is_multiple_of(3) {
            26.0
        } else {
            8.0
        };
        for _ in 0..(tree.age * knobs) as u32 {
            let height = start * self.more_random.between(0.12, 0.75);
            let out = outwards(self.more_random.between(0.0, 1.0));
            let long = self.more_random.between(0.08, 0.35);
            let luck = self.more_random.between(0.5, 1.0);
            if self.detailed {
                let from = tree.trunk_at(height);
                let radius = tree.trunk_radius(height);
                let thick = tree.limb(height, luck, radius).radius(0.0);
                let end = add(from, unit(add(out, [0.0, 1.0, 0.0], -0.2)), radius + long);
                let path = [(add(from, out, radius * 0.7), thick), (end, thick * 0.6)];
                self.tube(&path, 4, Material::YoungBark, self.wood[1], 1.0);
                self.list_dead(&path, height);
            }
        }
    }

    fn list_dead(&mut self, path: &[(Vector, f32)], height: f32) {
        let Some(dead) = &mut self.dead else { return };
        let mut wood = path.to_vec();
        if self.hanging {
            for (place, _) in &mut wood {
                *place = self.tree.folded_place(*place);
            }
        }
        dead.push(DeadLimb { wood, height });
    }

    fn trunk(&mut self) {
        let tree = self.tree;
        let (sides, rings) = if self.detailed { (12, 22) } else { (6, 8) };
        // Enough rings for its bumps, as far up as they go.
        let bumps = if self.detailed {
            tree.bumps()
        } else {
            Vec::new()
        };
        let (low_rings, rings) = if bumps.is_empty() {
            (0, rings)
        } else {
            (28, 38)
        };
        // Enough corners for its buttresses.
        let is_wide = tree.trunk > 0.4 && tree.habit.buttress > 0.0;
        let sides = if is_wide { sides * 2 } else { sides };
        let old = tree.trunk > tree.habit.old_bark;
        let around = if !self.barks.is_empty() {
            bark::AROUND
        } else {
            (TAU * tree.trunk / 2.0 / BARK_SIZE).round().max(1.0)
        };
        let path: Vec<_> = (0..=rings)
            .map(|ring| {
                // Closer together near the ground, where the trunk gets wide.
                let part = ring as f32 / rings as f32;
                let part = part.powf(if is_wide { 2.3 } else { 1.6 });
                // The foot is below the ground, for places that slope.
                let deep = if is_wide { 1.0 } else { 0.6 };
                let foot = -(deep * tree.trunk + 0.15).min(DEEPEST);
                let height = if low_rings == 0 {
                    mix(foot, tree.upright(), part)
                } else {
                    let bumpy = BUMPS_END.min(tree.upright() * 0.6);
                    if ring < low_rings {
                        mix(foot, bumpy, (ring as f32 / low_rings as f32).powf(1.3))
                    } else {
                        let part = (ring - low_rings) as f32 / (rings - low_rings) as f32;
                        mix(bumpy, tree.upright(), part.powf(1.2))
                    }
                };
                (tree.trunk_at(height), tree.trunk_radius(height))
            })
            .collect();
        let material = if !self.barks.is_empty() {
            Material::GrownBark
        } else if old {
            Material::OldBark
        } else {
            Material::YoungBark
        };
        let color = if tree.alive {
            [255, 255, 255]
        } else {
            // Bleached.
            [245, 250, 255]
        };
        self.is_trunk = true;
        self.bumps = bumps;
        let first = self.mesh.vertices.len();
        self.tube(&path, sides, material, color, around);
        self.is_trunk = false;
        if !self.bumps.is_empty() {
            self.lumps(first, &path, sides);
        }
        if is_wide {
            self.roots(material, color);
        }
        if let Some(fold) = tree.folded {
            let (rings, bare) = (if self.detailed { 6 } else { 2 }, fold.new_top.is_some());
            let path: Vec<_> = (0..=rings)
                .map(|ring| {
                    let part = ring as f32 / rings as f32;
                    let height = mix(tree.upright(), tree.top(), part);
                    (tree.trunk_at(height), tree.trunk_radius(height))
                })
                .collect();
            // Bleached, if it has been dead for long.
            let color = if bare { [255, 255, 255] } else { color };
            // It has lost its bark then.
            let (material, around) = if bare || self.barks.is_empty() {
                (Material::YoungBark, 1.0)
            } else {
                (Material::GrownBark, bark::AROUND)
            };
            self.hanging = true;
            self.tube(&path, sides / 2, material, color, around);
            self.hanging = false;
        }
        if tree.broken.is_some() || tree.folded.is_some() {
            let (end, radius) = path[rings];
            if radius > 0.6 {
                self.jagged_end(end, radius, color);
                return;
            }
            // A splinter on top.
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

    /// A few small lumps on the trunk whose first corner is `first`: old knots and loose plates.
    /// They lie on its real surface, bumps and all, and go on with its bark.
    fn lumps(&mut self, first: usize, path: &[(Vector, f32)], sides: u32) {
        const CORNERS: u32 = 5;
        let mut random = Random(self.tree.seed + 7500);
        let highest = BUMPS_END.min(self.tree.upright() * 0.6) - 0.3;
        let mut height = 0.4;
        loop {
            height += random.between(0.3, 1.7) / LUMPS;
            if height > highest {
                return;
            }
            let radius = self.tree.trunk_radius(height);
            // Half as long and as wide as the lump, in metres, and how far it stands out.
            let long = random.between(0.05, 0.14);
            let wide = random.between(0.04, 0.09).min(radius * 0.35);
            let high = random.between(0.012, 0.035).min(radius * 0.12);
            // Not across the edge of the bark's picture.
            let wide_sides = wide / (TAU * radius) * sides as f32;
            let side = random.between(wide_sides + 0.01, sides as f32 - wide_sides - 0.01);
            let lean = random.between(0.0, TAU);
            let outer = self.mesh.vertices.len() as u32;
            for (size, out) in [(1.0, -0.006), (0.6, high)] {
                for corner in 0..CORNERS {
                    let (sin, cos) = (lean + corner as f32 / CORNERS as f32 * TAU).sin_cos();
                    let place = [side + cos * size * wide_sides, height + sin * size * long];
                    let mut on_bark = self.on_trunk(first, path, sides, place);
                    on_bark.position = add(on_bark.position, on_bark.normal, out);
                    if out > 0.0 {
                        // Rounded, for the light.
                        let from = self.on_trunk(first, path, sides, [side, height]).position;
                        let aside = unit(add(on_bark.position, from, -1.0));
                        on_bark.normal = unit(add(on_bark.normal, aside, 0.5));
                    }
                    self.mesh.vertices.push(on_bark);
                }
            }
            for corner in 0..CORNERS {
                let next = (corner + 1) % CORNERS;
                let [a, b, c, d] = [corner, next, next + CORNERS, corner + CORNERS];
                let slope = [a, b, c, a, c, d].map(|corner| outer + corner);
                self.mesh.indices.extend(slope);
            }
            self.mesh.indices.extend(fan(outer + CORNERS).take(9));
        }
    }

    /// The corner that the trunk would have at a place: which side, and how high.
    fn on_trunk(
        &self,
        first: usize,
        path: &[(Vector, f32)],
        sides: u32,
        [side, height]: [f32; 2],
    ) -> TreeVertex {
        let ring = path.partition_point(|(middle, _)| middle[1] <= height);
        let ring = ring.clamp(1, path.len() - 1) - 1;
        let [low, high] = [ring, ring + 1].map(|ring| path[ring].0[1]);
        let up = (height - low) / (high - low);
        let start = first + ring * (sides as usize + 1) + side as usize;
        let above = start + sides as usize + 1;
        let across = side.fract();
        let blend = |of: fn(&TreeVertex) -> Vector| -> Vector {
            let [a, b, c, d] =
                [start, start + 1, above, above + 1].map(|corner| of(&self.mesh.vertices[corner]));
            std::array::from_fn(|axis| {
                mix(
                    mix(a[axis], b[axis], across),
                    mix(c[axis], d[axis], across),
                    up,
                )
            })
        };
        let [u, v, moment] = blend(|corner| [corner.uv[0], corner.uv[1], corner.moment]);
        TreeVertex {
            position: blend(|corner| corner.position),
            normal: unit(blend(|corner| corner.normal)),
            uv: [u, v],
            moment,
            ..self.mesh.vertices[start]
        }
    }

    /// Large roots that go on from the buttresses into the ground: outwards uphill, and
    /// mostly down on the other side, so that they never stand in the air there.
    fn roots(&mut self, material: Material, color: [u8; 3]) {
        let tree = self.tree;
        // Its own random numbers, so that the rest of the tree stays the same.
        let mut random = Random(tree.seed + 6000);
        for rib in tree.ribs() {
            let bend = random.between(-0.04, 0.04);
            let long = tree.trunk * random.between(0.4, 0.7) * mix(1.0, 0.12, rib.downhill);
            let low = -rib.drop();
            let edge = |high: f32| {
                let high = high * tree.trunk;
                tree.trunk_radius(high) * (1.0 + tree.buttress(high, rib.turn)[0])
            };
            let wide = tree.trunk * random.between(0.13, 0.18) * rib.strong.sqrt();
            // How high, how far out from the edge of the trunk, and how thick.
            let path = [
                (low + 0.14, -wide, 0.8),
                (low - 0.04, -0.3 * wide, 1.0),
                (low - 0.2, long * 0.55, 0.75),
                (low - 0.5, long, 0.35),
            ];
            let path = path.map(|(high, out, thick)| {
                let away = edge(high) + out;
                let place = outwards(rib.turn + bend * out / long).map(|axis| axis * away);
                let deep = (high * tree.trunk).max(0.2 - DEEPEST);
                (add(place, [0.0, 1.0, 0.0], deep), wide * thick)
            });
            let material = match material {
                Material::YoungBark => material,
                _ => Material::OldBark,
            };
            let sides = if self.detailed { 6 } else { 3 };
            self.tube(&path, sides, material, color, 1.0);
        }
    }

    /// Splinters all around the edge of a thick, hollow stump.
    fn jagged_end(&mut self, end: Vector, radius: f32, color: [u8; 3]) {
        const SPLINTERS: u32 = 9;
        for number in 0..SPLINTERS {
            let turn = number as f32 / SPLINTERS as f32 + self.random.between(-0.03, 0.03);
            let out = outwards(turn);
            let high = radius * self.random.between(0.25, 1.4);
            // A little below the edge, to leave no gap.
            let from = add(add(end, out, radius * 0.86), [0.0, 1.0, 0.0], -0.15);
            let tip = add(add(end, out, radius * 0.95), [0.0, 1.0, 0.0], high);
            let path = [(from, radius * 0.33), (tip, 0.02)];
            self.tube(&path, 4, Material::OldBark, color, 1.0);
        }
    }

    /// Several thin stems from one place, arching outwards.
    fn stems(&mut self) {
        let tree = self.tree;
        for stem in 0..tree.stems {
            let turn = stem as f32 / tree.stems as f32 + self.random.between(-0.08, 0.08);
            let size = self.random.between(0.7, 1.0);
            let lean = tree.reach * self.random.between(0.35, 1.0);
            let out = outwards(turn);
            let side = [-out[2], 0.0, out[0]];
            let bend = self.random.between(-0.25, 0.25) * lean;
            // Up at first, and then more and more to the side.
            let place = |part: f32| {
                let far = 0.08 + lean * part.powf(1.6);
                let high = tree.height * size * (part * 1.6).sin();
                let middle = add(add([0.0; 3], out, far), side, bend * part * part);
                add(middle, [0.0, 1.0, 0.0], high - 0.15 * (1.0 - part))
            };
            let thick = |part: f32| tree.trunk / 2.0 * size * (1.0 - part * 0.9) + 0.004;
            let pieces = if self.detailed { 9 } else { 5 };
            let path: Vec<_> = (0..=pieces)
                .map(|piece| piece as f32 / pieces as f32)
                .map(|part| (place(part), thick(part)))
                .collect();
            let sides = if self.detailed { 6 } else { 3 };
            self.tube(&path, sides, Material::YoungBark, [255; 3], 1.0);
            for number in 0..tree.branches {
                let part = number as f32 / tree.branches as f32;
                let part = mix(tree.crown, 0.99, part) + self.random.between(-0.03, 0.0);
                let turn = turn + number as f32 * 0.38 + self.random.between(-0.1, 0.1);
                let luck = self.random.between(0.0, 1.0);
                let base = Base {
                    place: place(part),
                    radius: thick(part),
                    up: part,
                    long: tree.reach * mix(0.55, 0.25, part),
                    years: None,
                };
                self.branch(base, 0.0, turn, luck);
            }
        }
    }

    /// The branch that took over after the top died: out a little, and then up,
    /// with rings of branches of its own like a small tree.
    fn new_top(&mut self) {
        let tree = self.tree;
        let Some(fold) = tree.folded else { return };
        let Some(long) = fold.new_top else { return };
        let height = tree.upright() - 0.5;
        // On the other side.
        let out = outwards(fold.turn + 0.45);
        let from = tree.trunk_at(height);
        let radius = tree.trunk_radius(height);
        let place = |part: f32| {
            let away = radius + 0.7 * (1.0 - (-part * 7.0).exp());
            add(
                add(from, out, away * (part * 12.0).min(1.0)),
                [0.0, 1.0, 0.0],
                long * part,
            )
        };
        let thick = |part: f32| 0.018 * long * (1.0 - part) + 0.008;
        let pieces = if self.detailed { 8 } else { 4 };
        let path: Vec<_> = (0..=pieces)
            .map(|piece| piece as f32 / pieces as f32)
            .map(|part| (place(part), thick(part)))
            .collect();
        let sides = if self.detailed { 6 } else { 4 };
        self.tube(&path, sides, Material::YoungBark, self.wood[0], 1.0);
        let count = (long * 6.0) as u32;
        for number in 0..count {
            let part = mix(0.15, 0.98, number as f32 / count as f32);
            let turn = number as f32 * 0.21 + self.random.between(-0.08, 0.08);
            let luck = self.random.between(0.3, 1.0);
            let base = Base {
                place: place(part),
                radius: thick(part),
                up: mix(0.75, 1.0, part),
                long: long * 0.42 * (1.0 - part) + 0.25,
                years: Some(tree.grown().years(long) - tree.grown().years(long * part)),
            };
            self.branch(base, height, turn, luck);
        }
    }

    /// Not `drawn` in a simpler mesh, but that has to use up as many random
    /// numbers, or the next branches would be in other places.
    fn stub(&mut self, height: f32, turn: f32, long: f32, drawn: bool) {
        let from = self.tree.trunk_at(height);
        let droop = self.random.between(-0.5, 0.1);
        self.stubs += 1;
        let is_broken = !(self.stubs + self.tree.seed).is_multiple_of(WHOLE);
        let left = self.breaks.between(0.12, 0.5);
        let left = is_broken.then_some(left);
        // Whole ones are most of what there is to see on a thin dead tree.
        let slim = !self.tree.alive && self.tree.trunk < 0.5;
        if !drawn && !(slim && self.limbs && !is_broken) {
            return;
        }
        let along = unit(add(outwards(turn), [0.0, 1.0, 0.0], droop));
        let trunk = self.tree.trunk_radius(height);
        // As thick as it was when it died.
        let ring = if is_broken { 0.5 } else { 1.0 };
        let limb = self.tree.limb(height, ring, trunk);
        if self.limbs
            && let Some(left) = left
        {
            // Broken off, with a splinter at the end.
            let end = add(from, along, trunk + long * left);
            // Three sides look thinner than four.
            let (sides, wider) = if self.detailed { (4, 1.0) } else { (3, 1.1) };
            let [thick, radius] = [0.0, left].map(|part| limb.radius(part) * wider);
            let tip = add(end, unit(add(along, [0.0, 1.0, 0.0], 0.5)), radius * 2.0);
            let path = [(from, thick), (end, radius), (tip, 0.003)];
            self.tube(&path, sides, Material::YoungBark, self.wood[1], 1.0);
            self.list_dead(&path, height);
            return;
        }
        // Only the thick ones are left on a dead tree.
        let much = if self.tree.alive { 1.0 } else { 2.0 };
        let thick = if self.limbs {
            limb.radius(0.0)
        } else {
            (0.012 + long * 0.012) * much
        };
        let long = long + trunk;
        let tip = if self.limbs { limb.radius(1.0) } else { 0.004 };
        let crook = Crook::new(self.tree, height, turn);
        let aside = unit(cross(along, [0.0, 1.0, 0.0]));
        let pieces = if self.detailed && crook.much > 0.2 {
            6
        } else {
            1
        };
        let path: Vec<_> = (0..=pieces)
            .map(|piece| {
                let part = piece as f32 / pieces as f32;
                let [side, higher] = crook.at(part).map(|much| much * long * 1.6);
                let place = add(add(from, along, long * part), aside, side);
                let radius = mix(thick, tip, part);
                (add(place, [0.0, 1.0, 0.0], higher), radius)
            })
            .collect();
        self.tube(&path, 3, Material::YoungBark, self.wood[1], 1.0);
        self.list_dead(&path, height);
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

    /// `luck` is from 0 to 1. A dead branch grows from the trunk at `height`.
    fn branch(&mut self, base: Base, height: f32, turn: f32, luck: f32) {
        let tree = self.tree;
        let Base {
            place: from, up, ..
        } = base;
        let mut long = base.long * mix(mix(0.8, 0.45, tree.age), 1.0, luck);
        if self.limbs && tree.alive {
            long *= self.sides.long(turn, up);
            // A few of an old tree's have got much longer than the others.
            long *= 1.0 + tree.age * 2.0 * (luck - 0.85).max(0.0);
            // Not on the strong side and in a thick part of the crown as well.
            long = long.min(base.long * 1.15);
        }
        if !tree.alive {
            long *= 0.2 + luck * luck * 0.9;
            // On thin trees, branches are more of what there is to see.
            let left_out = if tree.trunk < 0.5 { 0.25 } else { 0.5 };
            self.stub(height, turn, long, self.detailed || luck > left_out);
            return;
        }
        let habit = tree.habit;
        let out = outwards(turn);
        let across = [-out[2], 0.0, out[0]];
        // High branches rise towards the light, low ones hang under their own
        // weight, and the tips of all turn up a little.
        let years = base.years.unwrap_or_else(|| tree.limb_years(height));
        let wild = self.random.between(-0.12, 0.12);
        let rise = if self.limbs {
            // Old ones have had more time to go their own way.
            tree.rise(years, up) + wild * (1.0 + tree.age)
        } else {
            let usual = mix(habit.rise[0], habit.rise[1], up.powf(1.2));
            usual + wild - 0.15 * tree.age * (1.0 - up)
        };
        let sag = long * habit.sag * (1.0 - up);
        // Young branches are straight. They bend under their weight later.
        let bent = if self.limbs { tree.age } else { 1.0 };
        let sag = sag * bent;
        let inside = base.radius * 0.8;
        let crook = Crook::new(tree, from[1], turn);
        let place = |part: f32| {
            let far = inside + long * part;
            let lift = rise * long * (part - 0.35 * bent * part * part) - sag * (part * 4.0).sin();
            let up_turn = habit.tip_up * bent * long * part.powi(3);
            let [aside, higher] = crook.at(part).map(|much| much * long);
            let place = add(add(from, out, far * 0.96), across, aside);
            add(place, [0.0, 1.0, 0.0], lift + up_turn + higher)
        };
        let limbs = self.limbs;
        let limb = match base.years {
            Some(years) => tree.young_limb(years, luck, base.radius),
            None => tree.limb(height, luck, base.radius),
        };
        let thick = (0.008 + long * 0.0105) * mix(1.0, 1.25, tree.age);
        let thick_at = |part: f32| {
            if limbs {
                limb.radius(part)
            } else {
                thick * (1.0 - part) + 0.004
            }
        };
        let pieces = match long {
            // From afar, a bare one can have fewer bends.
            _ if limbs && !self.detailed => 2,
            2.0.. if crook.much > 0.2 => 7,
            2.0.. => 4,
            0.8.. => 3,
            _ => 2,
        };
        let path: Vec<_> = (0..=pieces)
            .map(|piece| {
                let part = piece as f32 / pieces as f32;
                let part_long = if piece == pieces { 0.92 } else { part };
                (place(part_long), thick_at(part))
            })
            .collect();
        let ends = [place(0.0), place(1.0)];
        self.branch = Some(ends);
        let uncut = [self.mesh.vertices.len(), self.mesh.indices.len()];
        // Any will do, if both meshes have the same and neighbours don't.
        self.moment = (turn * 1.7 + from[1] * 0.37).rem_euclid(1.0);
        // Leaves grow from the upper side of the wood.
        let lift = if limbs { CARD_LIFT } else { 0.0 };
        let place = |part: f32| {
            let radius = thick_at(part.min(1.0));
            add(place(part), [0.0, 1.0, 0.0], radius * lift)
        };
        // Some branches of older trees have few leaves left, or none.
        let leafy = if !self.limbs {
            1.0
        } else {
            match self.more_random.between(0.0, 1.0) / tree.age.max(0.01) {
                ..0.1 => 0.0,
                0.1..0.32 => 0.45,
                _ => 1.0,
            }
        };
        let bare = if limbs {
            tree.bare(years, up)
        } else {
            mix(0.12, 0.3, tree.age) * (1.0 - up)
        };
        if self.detailed || leafy == 0.0 {
            let sides = if limbs && self.detailed && thick_at(0.0) > 0.03 {
                4
            } else {
                3
            };
            self.tube(&path, sides, Material::YoungBark, self.wood[0], 1.0);
        } else {
            self.simple_branch(
                &place,
                across,
                [long, bare],
                luck,
                // Crooked ones have larger gaps between their tufts.
                leafy * (1.0 - 0.15 * tree.gnarled),
                tree.browned(up, 0.5),
            );
        }

        // Twigs to the left and right in turn. The part near the trunk is bare.
        let count = (3.0 + long * 1.25).round() as u32;
        if limbs {
            // As many as below, or the next branch would be elsewhere.
            for _ in 0..count * 6 + 5 {
                self.random.between(0.0, 1.0);
            }
            if leafy > 0.0 {
                let much = mix(1.55, 0.8, tree.age) * leafy;
                // Keeps the largest hemlocks within the limit for triangles.
                let much = much * 0.9;
                let count = (count as f32 * much).round().max(2.0) as u32;
                self.limb(&place, across, long, bare, count, up);
            }
            if let Some(cuts) = &mut self.cuts {
                self.mesh.vertices.truncate(uncut[0]);
                self.mesh.indices.truncate(uncut[1]);
                cuts.push(Cut {
                    ends,
                    leafy,
                    cards: std::mem::take(&mut self.cards),
                    wood: path,
                    brown: [0.0, 1.0].map(|part| tree.browned(up, part)),
                    years,
                    up,
                    hanging: self.hanging,
                });
            }
            self.branch = None;
            return;
        }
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
            let hang = habit.hang + tree.age * habit.old_hang;
            along[1] -= hang * self.random.between(0.05, 0.55);
            let along = unit(along);
            let size = (0.32 + long * mix(0.4, 0.22, part)) * self.random.between(0.85, 1.15);
            let size = size * habit.twigs;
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
        self.branch = None;
    }

    /// One corner of a card with leaves, that faces a little towards `face`.
    fn leaf_corner(
        &mut self,
        mut position: Vector,
        face: Vector,
        color: [u8; 3],
        material: Material,
        uv: [f32; 2],
    ) {
        let along_branch = self.along_branch(position);
        if self.hanging {
            position = self.tree.folded_place(position);
        }
        position[1] = position[1].max(0.0);
        let [x, _, z] = position;
        let away = x.hypot(z).max(0.05);
        let normal = [x / away, 0.25, z / away];
        self.mesh.vertices.push(TreeVertex {
            position,
            // Both halves of a folded one face their own way.
            normal: unit(add(normal, face, 0.8)),
            open_sky: self.open_sky(position),
            color,
            material: material as u8,
            uv,
            along_branch,
            moment: self.moment,
        });
    }

    /// A flat picture of a twig. `across` is 1 long and at a right angle to
    /// `along`, and `size` is its length and width.
    #[expect(
        clippy::too_many_arguments,
        reason = "all of them are different things"
    )]
    fn flat_card(
        &mut self,
        from: Vector,
        along: Vector,
        across: Vector,
        size: f32,
        material: Material,
        shade: u8,
        brown: f32,
    ) {
        let face = cross(along, across);
        let face = face.map(|part| part * face[1].signum());
        if self.cuts.is_some() {
            self.cards.push(CutCard {
                from,
                along: along.map(|part| part * size),
                across: across.map(|part| part * size),
                face,
                material,
                shade,
            });
        }
        let first = self.mesh.vertices.len() as u32;
        for [u, v] in OUTLINE {
            let place = add(add(from, along, v * size), across, (u - 0.5) * size);
            self.leaf_corner(place, face, browner(shade, brown), material, [u, v]);
        }
        self.mesh.indices.extend(fan(first));
    }

    /// The twigs of a branch: they hang down on both sides of it, like a roof.
    fn limb(
        &mut self,
        place: &dyn Fn(f32) -> Vector,
        across: Vector,
        long: f32,
        bare: f32,
        count: u32,
        up: f32,
    ) {
        let (tree, habit) = (self.tree, self.tree.habit);
        // How steeply twigs go down from the branch.
        let down = [0.75, 1.1];
        // How long and how level twigs are varies more on old trees.
        let uneven = tree.age + 0.2 * tree.gnarled;
        for number in 0..=count {
            let part = mix(bare, 0.9, number as f32 / count as f32);
            let start = place(part);
            let ahead = unit(add(place(part + 0.06), start, -1.0));
            let side = if number % 2 == 0 { 1.0 } else { -1.0 };
            let is_tip = number == count;
            let aside = side * self.more_random.between(0.7, 1.15);
            let mut along = add(ahead, across, if is_tip { 0.0 } else { aside });
            let hang = habit.hang + tree.age * habit.old_hang;
            along[1] -= hang * self.more_random.between(0.05, 0.55);
            if !is_tip {
                // Down on both sides of the branch, like a roof.
                along[1] -= self.more_random.between(down[0], down[1]);
            }
            let along = unit(along);
            // Shorter and shorter towards the tip, so that a branch gets narrow
            // little by little.
            let size = (0.32 + long * 0.44) * mix(1.0, 0.42, part) * habit.twigs;
            let size = size
                * self
                    .more_random
                    .between(0.9 - 0.4 * uneven, 1.1 + 0.15 * uneven);
            let flat = unit(cross([0.0, 1.0, 0.0], along));
            // Turned a little around its own length.
            let roll = self.more_random.between(-ROLL, ROLL);
            let rolled = |flat: Vector, along: Vector| {
                let (sin, cos) = roll.sin_cos();
                add(flat.map(|part| part * cos), cross(along, flat), sin)
            };
            let flat = rolled(flat, along);
            let kind = self.more_random.between(0.0, 1.0);
            let material = if kind < tree.age * 1.1 - 0.25 {
                Material::RoughTwig
            } else if kind * 7.0 % 1.0 < 0.5 {
                Material::Twig
            } else {
                Material::OtherTwig
            };
            let shade = self.more_random.between(205.0, 255.0) as u8;
            // Now and then a twig grows on top, across the others.
            let is_stray = self.more_random.between(0.0, 1.0) < 0.06 + 0.3 * tree.age;
            let stray_rise = self.more_random.between(0.25, 0.8);
            let chances = [0; 2].map(|_| self.lives.between(0.0, 1.0));
            // Twigs of old limbs stand in tufts, with bare wood between them.
            let tufts = ((part * 2.3 + self.moment * 7.0) * TAU).sin();
            let gaps = tree.age * (0.14 - 0.28 * tufts) - 0.12 * tree.gnarled * tufts;
            if !is_tip && chances[0] < gaps {
                continue;
            }
            let brown = f32::from(u8::from(chances[1] < tree.browned(up, part)));
            if !self.detailed {
                continue;
            }
            self.flat_card(start, along, flat, size, material, shade, brown);
            if is_stray {
                let along = add(
                    add(ahead, across, -aside * 0.6),
                    [0.0, 1.0, 0.0],
                    stray_rise,
                );
                let along = unit(along);
                let flat = unit(cross([0.0, 1.0, 0.0], along));
                let flat = rolled(flat, along);
                self.flat_card(start, along, flat, size * 0.7, material, shade, brown);
            }
        }
    }

    /// A whole branch that is folded along its middle: from its tip it looks
    /// like a ^.
    /// `fold` is how steeply both halves go down, in radians.
    #[expect(
        clippy::too_many_arguments,
        reason = "all of them are different things"
    )]
    fn folded_card(
        &mut self,
        from: Vector,
        along: Vector,
        across: Vector,
        [long, wide]: [f32; 2],
        fold: f32,
        material: Material,
        color: [u8; 3],
    ) {
        let up = cross(along, across);
        let up = if up[1] < 0.0 {
            up.map(|part| -part)
        } else {
            up
        };
        let (sin, cos) = fold.sin_cos();
        for side in [1.0, -1.0] {
            let first = self.mesh.vertices.len() as u32;
            // Down the roof, and out of it.
            let down = add(across.map(|part| part * side * cos), up, -sin);
            let face = add(across.map(|part| part * side * sin), up, cos);
            for [aside, v] in HALF {
                let mut position = add(add(from, along, v * long), down, aside * wide);
                position[1] -= 0.1 * long * v * v;
                self.leaf_corner(position, face, color, material, [0.5 + side * aside, v]);
            }
            let corners =
                (1..HALF.len() as u32 - 1).flat_map(|i| [first, first + i, first + i + 1]);
            self.mesh.indices.extend(corners);
        }
    }

    /// Two crossed cards with a picture of a whole branch. Both follow the
    /// straight line from where the branch begins to where it ends.
    fn simple_branch(
        &mut self,
        place: &dyn Fn(f32) -> Vector,
        across: Vector,
        [long, bare]: [f32; 2],
        luck: f32,
        leafy: f32,
        brown: f32,
    ) {
        let start = place(0.0);
        let along = unit(add(place(1.0), start, -1.0));
        let up = cross(along, across);
        // As far as the twigs of the near mesh reach, ahead and to both sides.
        let twig = (0.32 + long * 0.31) * self.tree.habit.twigs;
        let long = long * 0.9 + twig * 0.8;
        let habit = self.tree.habit;
        let wide = twig * mix(1.4, 1.7, self.tree.age) * habit.simple;
        let tilt = (luck - 0.5) * 0.4;
        let rough = self.limbs && (self.tree.age > 0.6 || leafy < 1.0);
        let material = if rough {
            Material::RoughBranch
        } else {
            Material::Branch
        };
        let wide = wide * mix(0.6, 1.0, leafy);
        if self.limbs {
            let flat = unit(add(across, up, tilt * 0.5));
            // Not where the near one has no twigs yet. They point ahead, so a little before.
            let out = long * bare * 0.35;
            let (start, long) = (add(start, along, out), long - out);
            // A steep roof, and a flatter one that begins a little further out.
            let wide = wide * mix(0.95, 1.12, self.tree.age);
            self.folded_card(
                start,
                along,
                flat,
                [long, wide],
                1.0,
                material,
                browner(222, brown),
            );
            let start = add(start, along, long * 0.08);
            let size = [long * 0.8, wide * 0.9];
            self.folded_card(start, along, flat, size, 0.6, material, browner(210, brown));
            return;
        }
        for (roll, size) in [(tilt + CROSSED, 1.0), (tilt - CROSSED, 0.85)] {
            let flat = unit(add(across, up, roll));
            let size = [long * size, wide * size];
            // The sag is for the twigs that hang below the branch.
            let sag = 0.12 + habit.hang * 0.2;
            self.card(start, along, flat, size, sag, material, 222);
        }
    }

    fn open_sky(&self, place: Vector) -> f32 {
        self.tree.open_sky(place)
    }

    /// How far a place is from where its branch begins. Trunks and dead wood are
    /// stiff, so 0 for those. Before a top is folded over, but that changes no
    /// distance.
    fn along_branch(&self, place: Vector) -> f32 {
        self.branch
            .map_or(0.0, |[start, _]| length(add(place, start, -1.0)))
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
        let is_grown = matches!(material, Material::GrownBark);
        let (material, bark_size) = if is_grown {
            (GROWN_BARK, bark::TALL)
        } else {
            (material as u8, BARK_SIZE)
        };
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
            // The same all the way around, so that the wind can't twist the bark.
            let along_branch = self.along_branch(*middle);
            let moment = if is_grown {
                // Not older where the foot of the trunk gets wide.
                let thick = (radius * 2.0).min(self.tree.trunk);
                bark::which(self.barks, thick) / BARK_STEPS
            } else {
                self.moment
            };
            // The first corner comes again at the end, with the bark's other
            // edge.
            for side in 0..=sides {
                let part = side as f32 / sides as f32;
                let (sin, cos) = (part * TAU).sin_cos();
                let outward: Vector =
                    std::array::from_fn(|axis| right[axis] * cos + up[axis] * sin);
                let mut normal = outward;
                let mut radius = *radius;
                if self.is_trunk {
                    let turn = normal[2].atan2(normal[0]) / TAU;
                    let [wider, change] = self.tree.buttress(middle[1], turn);
                    radius *= 1.0 + wider;
                    let [out, tilt, turned] = bumped(&self.bumps, middle[1], turn, radius);
                    // It faces away from where it gets wider.
                    let aside = [-normal[2], 0.0, normal[0]];
                    normal = add(normal, aside, -change / (1.0 + wider) - turned);
                    normal = unit(add(normal, [0.0, 1.0, 0.0], -tilt));
                    radius += out;
                }
                let mut position = add(*middle, outward, radius);
                if self.hanging {
                    position = self.tree.folded_place(position);
                    normal = self.tree.turned_over(normal);
                }
                self.mesh.vertices.push(TreeVertex {
                    position,
                    normal,
                    open_sky: self.open_sky(position).max(0.45),
                    color,
                    material,
                    uv: [part * around, far / bark_size],
                    along_branch,
                    moment,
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
            let along_branch = self.along_branch(position);
            if self.hanging {
                position = self.tree.folded_place(position);
            }
            position[1] = position[1].max(0.0);
            let [x, y, z] = position;
            // Away from the middle of the crown, and upwards near the top.
            let away = x.hypot(z).max(0.05);
            let start = self.tree.height * self.tree.crown;
            let up = ((y - start) / (self.tree.height - start)).clamp(0.0, 1.0);
            let normal = unit([x / away, 0.25 + up * 0.6, z / away]);
            self.mesh.vertices.push(TreeVertex {
                position,
                normal,
                open_sky: self.open_sky(position),
                color: [shade; 3],
                material: material as u8,
                uv: [u, v],
                along_branch,
                moment: self.moment,
            });
        }
        self.mesh.indices.extend(fan(first));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        leaf_files::{FOLDER, images},
        species::KINDS,
    };

    fn all() -> impl Iterator<Item = (&'static Kind, &'static Tree)> {
        let trees = |kind: &'static Kind| kind.trees.iter().map(move |tree| (kind, tree));
        KINDS.iter().flat_map(trees)
    }

    #[test]
    fn firs_have_the_size_they_were_given() {
        for (kind, tree) in all() {
            let shape = shape(kind, tree);
            let new_top = tree.folded.and_then(|fold| fold.new_top);
            let top = tree.upright() + new_top.unwrap_or(0.0);
            assert!(
                (top * 0.97..top * 1.08 + 1.5).contains(&shape.height),
                "{tree:?}"
            );
            assert!(
                shape.radius < tree.reach * 1.5 + 1.0,
                "{tree:?} {}",
                shape.radius
            );
            let lowest = shape.meshes.iter().flat_map(|mesh| &mesh.vertices);
            // Only the trunk goes into the ground.
            let lowest = lowest.map(|vertex| vertex.position[1]).fold(0.0, f32::min);
            assert!((-1.6..-0.1).contains(&lowest), "{tree:?} {lowest}");
        }
    }

    #[test]
    fn meshes_are_small_enough_to_draw_many() {
        for (kind, tree) in all() {
            let [near, middle] = shape(kind, tree).meshes.map(|mesh| mesh.indices.len() / 3);
            println!("{} m: {near} and {middle} triangles", tree.height);
            assert!(near < 16_000, "{near}");
            assert!(middle < 2_600 && middle * 2 < near, "{middle}");
        }
    }

    /// Bark must never move against the wood it is on.
    #[test]
    fn wind_moves_no_trunk_and_every_branch_in_one_piece() {
        for (kind, tree) in all().filter(|(_, tree)| tree.stems == 0) {
            for mesh in shape(kind, tree).meshes {
                let mut swinging = 0;
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let corners = corners.map(|index| &mesh.vertices[index as usize]);
                    let [first, ..] = corners;
                    // On trunks with grown bark this isn't a moment, and they don't
                    // move: see below.
                    let one_moment = corners.iter().all(|corner| corner.moment == first.moment);
                    assert!(one_moment || first.material >= GROWN_BARK);
                    // Old and grown bark are only on trunks.
                    let is_trunk =
                        first.material == Material::OldBark as u8 || first.material >= GROWN_BARK;
                    assert!(!is_trunk || corners.iter().all(|corner| corner.along_branch == 0.0));
                    swinging += u32::from(corners.iter().any(|corner| corner.along_branch > 0.0));
                }
                assert_eq!(swinging > 0, tree.alive, "{tree:?}");
                // The trunk comes first, whatever its bark.
                assert_eq!(mesh.vertices[0].along_branch, 0.0);
                let most = mesh.vertices.iter().map(|corner| corner.along_branch);
                assert!(most.fold(0.0, f32::max) < render::LONGEST_BRANCH);
            }
        }
    }

    #[test]
    fn outlines_of_trunks_tilt_a_little_all_the_way_up() {
        for (_, tree) in all().filter(|(_, tree)| tree.trunk >= BUMPY && tree.stems == 0) {
            let bumps = tree.bumps();
            let end = BUMPS_END.min(tree.upright() * 0.6);
            let mut tilts = Vec::new();
            for side in 0..16 {
                let mut height = 0.0;
                while height < end {
                    let radius = tree.trunk_radius(height);
                    let [out, tilt, _] = bumped(&bumps, height, side as f32 / 16.0, radius);
                    assert!(
                        out.abs() < radius * 0.4 && out.abs() < 0.12,
                        "{tree:?} {out}"
                    );
                    tilts.push(tilt.atan().to_degrees().abs());
                    height += 0.05;
                }
            }
            tilts.sort_by(f32::total_cmp);
            let mean = tilts.iter().sum::<f32>() / tilts.len() as f32;
            let steep = tilts[tilts.len() * 95 / 100];
            println!(
                "{} m, {} m thick: {mean:.2} on average, 5% over {steep:.1}",
                tree.height, tree.trunk
            );
            assert!((0.5..5.0).contains(&mean), "{tree:?} {mean}");
            assert!(steep < 10.0, "{tree:?} {steep}");
        }
    }

    #[test]
    fn a_douglas_fir_has_bark_as_grey_as_its_branches() {
        let look = &KINDS[0].look;
        let [dark, light] = look.young_bark.patches;
        let old = &look.old_bark;
        for [red, green, blue] in [dark, light, old.ridge, old.furrow, old.weathered] {
            // What `greyed` aims for.
            assert!((red / green - 1.03).abs() < 0.02, "{red} {green}");
            assert!((blue / green - 0.96).abs() < 0.02, "{blue} {green}");
        }
    }

    #[test]
    fn twigs_are_flat_and_hardly_turned() {
        let mesh = &shape(&KINDS[0], &KINDS[0].trees[1]).meshes[0];
        let twigs = [Material::Twig, Material::OtherTwig, Material::RoughTwig];
        let is_twig = |vertex: &TreeVertex| twigs.iter().any(|kind| *kind as u8 == vertex.material);
        let vertices: Vec<_> = mesh
            .vertices
            .iter()
            .filter(|vertex| is_twig(vertex))
            .collect();
        for corners in vertices.as_chunks::<8>().0 {
            let [a, b, c] = [0, 2, 7].map(|corner| corners[corner].position);
            // Those near the ground are cut off by it.
            if corners.iter().any(|corner| corner.position[1] == 0.0) {
                continue;
            }
            let out = unit(cross(add(b, a, -1.0), add(c, a, -1.0)));
            for corner in corners {
                let past = add(corner.position, a, -1.0);
                let off: f32 = (0..3).map(|axis| past[axis] * out[axis]).sum();
                assert!(off.abs() < 1e-3, "{off}");
            }
            // From one side to the other it is level, but for the turn.
            let across = unit(add(b, c, -1.0));
            assert!(across[1].abs() <= ROLL.sin() + 1e-3, "{across:?}");
        }
    }

    #[test]
    fn crowns_have_a_weak_side_and_branches_are_grey() {
        for (_, tree) in all() {
            let sides = Sides::new(tree);
            let [strong, weak] = [0.0, 0.5].map(|turn| sides.strong + turn);
            assert!(sides.long(strong, 0.99) > sides.long(weak, 0.99) * 1.2);
        }
        for kind in KINDS.iter().filter(|kind| kind.limbs) {
            let [dark, light] = kind.look.young_bark.patches;
            let color = greyed(&kind.look, 104.0);
            let seen: Vector = std::array::from_fn(|part| {
                (dark[part] + light[part]) / 2.0 * f32::from(color[part]) / 255.0
            });
            let [red, green, blue] = seen;
            assert!(red - blue < 10.0 && green > 75.0, "{} {seen:?}", kind.name);
        }
    }

    #[test]
    fn limbs_grow_fast_at_first_and_stop_before_they_die() {
        for (kind, tree) in all().filter(|(kind, tree)| kind.limbs && tree.branches > 0) {
            let start = tree.height * tree.crown;
            let across = |height: f32| {
                let limb = tree.limb(height, 1.0, tree.trunk_radius(height));
                limb.radius(0.0) * 2000.0
            };
            let sizes = [0.02, 0.25, 0.5, 0.75, 0.95].map(|up| across(mix(start, tree.height, up)));
            let grown = tree.grown();
            let years = grown.years(tree.height);
            let died = years - grown.years(start);
            let dead = across(start * 0.7);
            println!(
                "{} of {} m: {years:.0} years, limbs die at {died:.0}, {sizes:.0?} mm, dead {dead:.0}",
                kind.name, tree.height
            );
            // Thinner towards the top. Further down, old ones hardly grow any more, and the
            // lowest have stopped.
            assert!(sizes[2] > sizes[3] && sizes[3] > sizes[4], "{sizes:?}");
            assert!(sizes[0] > sizes[1] * 0.7, "{sizes:?}");
            assert!(sizes[0] < 150.0, "{sizes:?}");
        }
        // One of a tree in a forest, year by year.
        let tree = |height| Tree {
            height,
            ..crate::species::DOUGLAS_FIRS[2]
        };
        let grown = tree(33.0).grown();
        let from = 10.0;
        let after = |years: f32| {
            let tree = tree(grown.height(grown.years(from) + years));
            tree.limb(from, 1.0, 1.0).radius(0.0) * 2000.0
        };
        let sizes = [0.0, 6.0, 12.0, 18.0, 24.0, 30.0, 36.0, 60.0].map(after);
        println!("After 0, 6, 12, 18, 24, 30, 36 and 60 years: {sizes:.1?} mm");
        assert!(
            sizes[2] - sizes[0] > (sizes[4] - sizes[2]) * 1.2,
            "{sizes:?}"
        );
        // Dead wood stays as it is.
        assert_eq!(sizes[6], sizes[7]);
    }

    #[test]
    fn crowns_follow_age_and_crowding() {
        let [young, crowded, old] = [1, 3, 5].map(|number| crate::species::DOUGLAS_FIRS[number]);
        // Limbs die younger where trees are crowded.
        assert!(crowded.limb_years(10.0) < old.limb_years(10.0));
        // Low ones, weak ones, and old ones are the first to go.
        assert!(crowded.lives_on(30.0, 0.0, 0.5) < crowded.lives_on(30.0, 0.5, 0.5));
        assert!(crowded.lives_on(30.0, 0.0, 0.5) < young.lives_on(30.0, 0.0, 0.5));
        assert!(old.lives_on(200.0, 0.5, 0.0) < old.lives_on(200.0, 0.5, 1.0));
        assert!(old.lives_on(200.0, 0.5, 1.0) < old.lives_on(50.0, 0.5, 1.0));
        // New ones rise and old ones hang, and have more bare wood.
        assert!(old.rise(3.0, 0.9) > 0.5 && old.rise(200.0, 0.1) < -0.3);
        assert!(old.bare(200.0, 0.1) > old.bare(10.0, 0.1) * 2.0);
        // Needles get brown low in the crown and near the trunk.
        assert!(old.browned(0.0, 0.1) > old.browned(0.0, 0.9));
        assert!(old.browned(0.0, 0.1) > old.browned(0.8, 0.1) * 3.0);
        // Rings are closer together at the top of an old tree than further down.
        let apart = |up: f32| old.ring_height(up + 0.05) - old.ring_height(up);
        assert!(apart(0.1) > apart(0.9) * 1.3);
        let [red, green, blue] = browner(255, 1.0).map(|part| (f32::from(part) / 255.0).powi(2));
        let [leaf_red, leaf_green, leaf_blue] = [0.095, 0.156, 0.08];
        assert!(red * leaf_red > green * leaf_green && green * leaf_green > blue * leaf_blue);
        for (kind, tree) in all().filter(|(kind, tree)| kind.limbs && tree.alive) {
            let years = |up: f32| tree.limb_years(mix(tree.height * tree.crown, tree.height, up));
            let part = |up| (tree.lives_on(years(up), up, 0.5) * 100.0) as u32;
            println!(
                "{} of {} m: {:?}% of limbs live from the bottom up",
                kind.name,
                tree.height,
                [0.0, 0.25, 0.5, 0.75, 0.95].map(part)
            );
        }
    }

    #[test]
    fn old_trunks_have_buttresses() {
        for (_, tree) in all().filter(|(_, tree)| tree.stems == 0) {
            let around = (0..100).map(|turn| tree.buttress(0.0, turn as f32 / 100.0)[0]);
            let [least, most] = around.fold([f32::MAX, f32::MIN], |[least, most], wider| {
                [least.min(wider), most.max(wider)]
            });
            assert_eq!(most > least, tree.trunk > 0.4, "{tree:?}");
            // Never as deep as the wood.
            assert!(least > -0.4, "{least}");
            // Uphill they are strong, and downhill they get wide further down.
            if tree.trunk > 0.4 {
                let side = |height: f32, turn: f32| {
                    let around = (0..50).map(|step| turn - 0.25 + step as f32 / 100.0);
                    around
                        .map(|turn| tree.buttress(height, turn)[0])
                        .sum::<f32>()
                };
                let ground = [0.0, 0.5].map(|turn| side(0.0, turn));
                assert!(ground[0] > ground[1] * 1.5, "{tree:?} {ground:?}");
                assert!(side(-0.6 * tree.trunk, 0.5) > ground[1], "{tree:?}");
            }
            // Gone where the bark is measured on large ones, or nearly.
            assert!(tree.buttress(tree.trunk * 4.0, 0.0)[0].abs() < 0.02);
        }
    }

    #[test]
    fn most_dead_branches_have_broken_off() {
        let [mut whole, mut all_dead] = [0; 2];
        for (kind, tree) in all() {
            if !kind.limbs || !tree.alive || tree.age < 0.5 || tree.folded.is_some() {
                continue;
            }
            // Only whole ones still have twigs, on a card with 8 corners.
            let mut maker = Maker::new(kind, tree, true);
            maker.grow();
            let dead = |vertex: &&TreeVertex| vertex.material == Material::DeadTwig as u8;
            whole += maker.mesh.vertices.iter().filter(dead).count() / 8;
            all_dead += maker.stubs as usize;
        }
        let share = whole as f32 / all_dead as f32;
        println!("{whole} of {all_dead} are whole");
        assert!((0.15..0.25).contains(&share), "{share}");
    }

    #[test]
    fn the_simpler_mesh_looks_like_the_near_one() {
        // At the same time, because every one takes a while.
        std::thread::scope(|scope| {
            for kind in &KINDS {
                scope.spawn(|| looks_alike(kind));
            }
        });
    }

    fn looks_alike(kind: &Kind) {
        let species = bake(kind, images(kind, FOLDER).unwrap(), bark::blank(kind.barks));
        for (tree, shape) in kind.trees.iter().zip(&species.shapes) {
            // How much of every 8 x 8 pixels is covered, seen from one side.
            let covers = shape.meshes.each_ref().map(|mesh| {
                let materials = species.materials();
                let seen = render::pictures(mesh, &materials, shape.height, shape.radius);
                let mut cover = vec![0u32; 16 * 32];
                for (index, covered) in seen.outline(0).enumerate() {
                    cover[index / 128 / 8 * 16 + index % 128 / 8] += u32::from(covered);
                }
                cover
            });
            let [near, simple] = covers
                .each_ref()
                .map(|cover| cover.iter().sum::<u32>() as f32);
            assert!(
                (0.82..1.18).contains(&(simple / near)),
                "{tree:?} {}",
                simple / near
            );
            let both = covers[0].iter().zip(&covers[1]);
            let shared: u32 = both.map(|(near, simple)| near.min(simple)).sum();
            // Living trees had 0.56 to 0.69 when their branches were elsewhere.
            let shared = shared as f32 / near.max(simple);
            println!(
                "{} m: {shared:.2} shared, {:.2} covered",
                tree.height,
                simple / near
            );
            assert!(shared > 0.72, "{tree:?} {shared}");
        }
    }

    #[test]
    fn folded_tops_hang_beside_the_trunk() {
        for (_, tree) in all() {
            let Some(fold) = tree.folded else { continue };
            let [hinge, tip] = [tree.upright(), tree.height].map(|height| {
                let place = tree.folded_place(tree.trunk_at(height));
                (place[1], place[0].hypot(place[2]))
            });
            let long = tree.height - tree.upright();
            assert!(tip.0 < hinge.0 - long * 0.6, "{tip:?} {hinge:?}");
            // Beside the trunk, and not through it.
            assert!(tip.1 > tree.trunk_radius(tip.0) + 0.5, "{tip:?}");
            // Turning over doesn't change the size.
            let turned = tree.turned_over([0.6, 0.0, 0.8]);
            assert!((turned.map(|part| part * part).iter().sum::<f32>() - 1.0).abs() < 1e-5);
            assert!(fold.angle < PI);
        }
    }

    #[test]
    fn trunks_get_thinner_all_the_way_up() {
        for (_, tree) in all() {
            let radii: Vec<_> = (0..50)
                .map(|step| tree.trunk_radius(tree.height * step as f32 / 49.0))
                .collect();
            assert!(radii.is_sorted_by(|low, high| low > high));
            // At breast height it is as thick as it says, give or take a tenth
            // for the foot and the taper. The sapling is hardly taller than that.
            let there = tree.trunk_radius(1.3) * 2.0 / tree.trunk;
            assert!(
                tree.height < 10.0 || (0.88..1.25).contains(&there),
                "{there}"
            );
        }
    }

    #[test]
    fn the_files_in_the_game_come_from_this_code() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        for kind in &KINDS {
            let file = std::fs::read(format!("{folder}/{}.trees", kind.name)).unwrap();
            let shapes = Species::read(&file).unwrap().shapes;
            let grown: Vec<_> = if kind.trees.is_empty() {
                crate::vine_maple::shapes()
            } else {
                kind.trees.iter().map(|tree| shape(kind, tree)).collect()
            };
            assert_eq!(shapes.len(), grown.len());
            for (number, (shape, baked)) in grown.iter().zip(&shapes).enumerate() {
                let name = format!("{} {number}", kind.name);
                // Sines may differ in their last digit on another machine.
                assert!((shape.height - baked.height).abs() < 0.01, "{name}");
                for (new, old) in shape.meshes.iter().zip(&baked.meshes) {
                    assert_eq!(new.indices, old.indices, "bake the trees again: {name}");
                }
            }
        }
    }
}
