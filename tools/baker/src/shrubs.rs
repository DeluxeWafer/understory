//! Salal for the game, from the recipes of the plant lab. It grows here as it does in the lab:
//! `growShrub` in index.html. Close to the camera, the outer leaves are leaves of their own,
//! and what is behind them is on large cards that show many. Far away there are only cards.
//! sprays.rs uses the same growth for shrubs with many small leaves.

use game::Random;
use std::f32::consts::{PI, TAU};

use render::{GROWN_BARK, TreeMesh, TreeShape, TreeVertex, slope_pixel};

use crate::{
    ferns::{LARGE, Recipe, even, root},
    floor::{both, dot, scaled, tube},
    floor_images::{Color, Picture, step},
    tree_images::{Image, SIDE, blend, mix},
    trees::{Vector, add, cross, length, unit},
};

macro_rules! recipe {
    ($name:literal) => {
        Recipe(include_str!(concat!(
            "../../plant_lab/recipes/salal",
            $name,
            ".json"
        )))
    };
}

pub const USUAL: Recipe = recipe!("");
/// In the order of `kind::SALALS` in the game's floor.rs.
pub const FORMS: [Recipe; 4] = [
    recipe!("_thicket"),
    recipe!("_small"),
    recipe!("_sun"),
    recipe!("_shade"),
];

/// Towards the sun, for a plant that isn't turned. Must match `TO_SUN` in the game's floor.rs.
const SUN: Vector = [0.75, 0.66, 0.0];
/// What leaves in the sun fade to, as in the lab.
const PALE: Color = [0.27, 0.33, 0.085];
const PALER: f32 = 0.26;
/// The first of the large pictures: they come after those of ferns.
const LEAVES: u8 = GROWN_BARK + 4;
const CLUSTERS: u8 = GROWN_BARK + 6;
/// How many leaves or clusters are above each other in a large picture.
const TILES: usize = 4;
/// How wide a picture of a cluster is, in lengths of a leaf.
const CLUSTER: f32 = 5.0;
/// How much of such a picture is leaves. A test compares it with the pictures.
const CLUSTER_COVERS: f32 = 0.57;
/// An outline that touches a leaf has this part of its length and width as its area.
const LEAF_AREA: f32 = 0.7;
/// How many layers of leaves are drawn as leaves, from outside.
const LAYERS: f32 = 3.5;
/// Near cards are only where this many layers are outside of them.
const HIDDEN: f32 = 1.75;
/// Of a near model, like those of trees.
const MOST_TRIANGLES: usize = 15_000;

// ---------------------------------------------------------------- pictures

/// The outline and the surface of a leaf. `t` goes from its stalk to its tip.
pub struct LeafLook {
    /// Of the length.
    wide: f32,
    base: f32,
    tip: f32,
    drip: f32,
    belly: f32,
    bulge: f32,
    /// How steep both halves are, where the model doesn't show it.
    fold: f32,
    /// On the left and right.
    veins: [f32; 2],
    crowd: f32,
    sweep: f32,
    swap: f32,
    reach: f32,
    wander: f32,
    thin: f32,
    rib: f32,
    luck: f32,
    /// Waves in the edge: which side, where, how long, and how high, in lengths.
    waves: Vec<[f32; 4]>,
    /// How far the edge rolls down.
    rim: f32,
    /// How much of the edge's own colour is along it.
    border: f32,
}

/// How wide the rolled edge of a leaf is, in lengths, and how steep it gets.
const RIM: f32 = 0.022;
const RIM_STEEP: f32 = 1.3;
/// How much of the height of waves the normal map shows. All of it would be darker than what
/// the lab shows, where real waves stand in each other's light.
const WAVES: f32 = 0.45;

impl LeafLook {
    pub fn new(recipe: &Recipe, random: &mut Random, folded: bool) -> Self {
        let p = |name| recipe.number(name);
        let mut own = || 1.0 + 0.8 * p("bvary") * even(random);
        let [saddle, belly, bulge] = ["saddle", "belly", "bulge"].map(|name| p(name) * own());
        let mut veins = || (p("veins") + random.between(0.0, 1.0)).floor();
        Self {
            wide: p("lwid"),
            base: p("base"),
            tip: p("tip"),
            drip: p("drip"),
            belly,
            bulge,
            fold: if folded {
                p("fold") + saddle * 0.5
            } else {
                0.0
            },
            veins: [veins(), veins()],
            crowd: p("crowd"),
            sweep: p("sweep"),
            swap: p("swap"),
            reach: p("reach"),
            wander: p("wander"),
            thin: p("thin"),
            rib: p("vein"),
            luck: random.between(0.0, 1.0),
            waves: waves(recipe, random),
            rim: p("rim"),
            border: p("border"),
        }
    }

    /// Half of its width at a place, in lengths. `side` is -1 or 1.
    fn half(&self, t: f32, side: f32) -> f32 {
        let t = t.clamp(0.004, 0.998);
        let shape = |t: f32| t.powf(self.base) * (1.0 - t).powf(self.tip);
        let drip = 1.0 - self.drip * 0.85 * step(0.56, 0.93, t);
        // An edge that goes up or down looks pulled in from above.
        let pulled = (self.waves.iter().filter(|wave| wave[0] == side))
            .map(|[_, at, long, high]| {
                let away = (t - at) / long;
                high.abs() * (-0.7 * away * away).exp()
            })
            .sum::<f32>();
        let wave = 1.0 - 0.6 * pulled.min(0.2);
        self.wide / 2.0 * shape(t) / shape(self.base / (self.base + self.tip)) * drip * wave
    }

    /// How high waves lift the edge here.
    fn wave(&self, t: f32, v: f32) -> f32 {
        (self.waves.iter().filter(|wave| wave[0] * v > 0.0))
            .map(|[_, at, long, high]| {
                let away = (t - at) / long;
                high * v * v * (-0.7 * away * away).exp() * (1.7 * away).cos()
            })
            .sum()
    }

    /// How far it is to the edge, in lengths, `x` lengths beside the middle.
    fn edge_distance(&self, t: f32, x: f32) -> f32 {
        let side = x.signum();
        let slope = (self.half(t + 0.004, side) - self.half(t - 0.004, side)) / 0.008;
        (self.half(t, side) - x.abs()) / (1.0 + slope * slope).sqrt()
    }

    fn many(&self, v: f32) -> f32 {
        self.veins[usize::from(v > 0.0)]
    }

    /// Which side vein this place is at: `vein` in the lab's shader. Whole numbers are on one.
    fn vein(&self, t: f32, v: f32) -> f32 {
        let (a, way, luck) = (v.abs(), v.signum(), self.luck * TAU);
        let t = t + self.wander
            * 0.008
            * ((a * 8.0 + t * 11.0 + luck * 3.0 + way).sin()
                + 0.6 * (a * 19.0 - t * 17.0 + luck * 7.0 + way * 2.0).sin())
            * step(0.0, 0.2, a);
        let lean = self.sweep * a * (0.5 + 0.5 * a);
        let from = (1.0 - (t - lean) / (1.0 - lean)).max(0.0);
        let k = (1.0 - from.powf(1.0 / (1.0 + self.crowd))) * (self.many(v) + 0.7) + 0.7;
        let first = if (self.luck * 7.0).fract() < 0.5 {
            -1.0
        } else {
            1.0
        };
        let k = if way == first { k - self.swap * 0.5 } else { k };
        k + self.wander * 0.2 * (k * 2.3 + luck * 5.0 + way * 1.7).sin()
    }

    /// How high the surface is, in lengths, `x` lengths beside the middle.
    fn height(&self, t: f32, x: f32) -> f32 {
        let half = self.half(t, x.signum());
        let v = (x / half).clamp(-1.0, 1.0);
        let a = v.abs();
        let k = self.vein(t, v).clamp(0.5, self.many(v) + 0.5);
        let wave = ((k * PI).sin().powi(2) + 0.02).sqrt();
        let fades = step(0.0, 0.5, a)
            * (1.0 - step(self.reach - 0.25, self.reach + 0.2, a))
            * (1.0 - 0.7 * step(0.5, 1.0, t));
        half * (a * self.fold.sin() + 0.9 * self.belly * a * (1.0 - a))
            + self.bulge * 0.04 * wave * fades
            + WAVES * self.wave(t, v)
            - self.rim * RIM_STEEP / (2.0 * RIM) * (RIM - self.edge_distance(t, x)).max(0.0).powi(2)
    }

    /// How much of a vein is at a place, from 0 to 1. `pixel` is the size of one, in lengths.
    fn is_vein(&self, t: f32, v: f32, pixel: f32) -> f32 {
        let a = v.abs();
        let thin = self.thin * (0.012 + 0.03 * (1.0 - t));
        let soft = pixel / self.half(t, v.signum()).max(pixel);
        let middle = (1.0 - step(thin, thin * 1.5 + soft, a)) * thin / (thin + soft * 0.3) * 0.8;
        let k = self.vein(t, v);
        let near = (k - k.round()).abs();
        let rate = ((self.vein(t + 0.002, v) - k) / 0.002).abs().max(0.01);
        let ends = self.reach
            * (1.0 + 0.16 * self.wander * (k.round() * 4.1 + self.luck * 40.0 + v.signum()).sin());
        let wide = 0.0019 * (1.15 - a / ends).max(0.25);
        let line = if k > 0.75 && k < self.many(v) + 0.4 {
            (1.0 - step(wide, wide + 0.003 + pixel, near / rate))
                * (1.0 - step(ends - 0.3, ends, a))
                * wide
                / (wide + pixel * 0.5)
                * 1.7
        } else {
            0.0
        };
        (middle * 0.75 + line * 0.3).min(1.0) * self.rib
    }
}

/// As in `broadLeaf` in the lab.
fn waves(recipe: &Recipe, random: &mut Random) -> Vec<[f32; 4]> {
    let p = |name| recipe.number(name);
    let many = (p("waves") + 0.9 * even(random)).round().max(0.0) as usize;
    let mut one = || {
        let mut way = || if random.below(2) == 0 { -1.0 } else { 1.0 };
        let [side, up] = [way(), way()];
        let high = up * random.between(0.6, 1.2) * p("wavesize") * p("lwid") * 0.16;
        let at = random.between(0.18, 0.7);
        [side, at, random.between(0.07, 0.13), high]
    };
    (0..many).map(|_| one()).collect()
}

/// A picture and its normal map.
pub struct Canvas {
    pub size: [usize; 2],
    pub picture: Image,
    pub slopes: Image,
    /// How much light and shade is in the picture itself.
    shaded: f32,
    /// How much leaves shine in the sun.
    shine: f32,
    fresh: Color,
    vein: Color,
    edge: Color,
}

/// Where a leaf is in a picture: its stalk in pixels, its direction, where 0 points down, and
/// how many pixels one length of it is to the right and down.
pub struct Spot {
    pub from: [f32; 2],
    pub angle: f32,
    pub scale: [f32; 2],
    pub light: f32,
    /// How steep the whole leaf lies, to the right and down.
    pub tilt: [f32; 2],
    /// The first row and the first one after the picture's tile.
    pub rows: [usize; 2],
}

impl Canvas {
    /// `fresh` is the lightest colour of its leaves.
    pub fn new(size: [usize; 2], shaded: f32, recipe: &Recipe, fresh: Color) -> Self {
        let shine = recipe.number("gloss");
        let [red, green, blue] = root(fresh).map(|part| part as u8);
        Self {
            size,
            picture: vec![[red, green, blue, 0]; size[0] * size[1]],
            slopes: vec![slope_pixel([0.0; 2], shine); size[0] * size[1]],
            shaded,
            shine,
            fresh,
            vein: recipe.color("vein"),
            edge: recipe.color("edge"),
        }
    }

    pub fn dot(&mut self, index: usize, color: Color, slope: [f32; 2]) {
        // As if light came from the upper left.
        let light = 1.0 - self.shaded * 0.45 * (slope[0] * 0.6 + slope[1] * 0.8).clamp(-0.8, 0.8);
        let [red, green, blue] = root(color.map(|part| part * light)).map(|c| c.min(255.0) as u8);
        self.picture[index] = [red, green, blue, 255];
        self.slopes[index] = slope_pixel(slope, self.shine);
    }

    pub fn leaf(&mut self, look: &LeafLook, spot: &Spot) {
        let (sin, cos) = spot.angle.sin_cos();
        let pixel = 1.0 / spot.scale[0].min(spot.scale[1]);
        let reach = spot.scale.map(|scale| scale * 1.1 + 2.0);
        let range = |axis: usize, low: usize, high: usize| {
            let first = (spot.from[axis] - reach[axis]).max(low as f32) as usize;
            first..((spot.from[axis] + reach[axis]).max(0.0) as usize).min(high)
        };
        for y in range(1, spot.rows[0], spot.rows[1]) {
            for x in range(0, 0, self.size[0]) {
                let right = (x as f32 + 0.5 - spot.from[0]) / spot.scale[0];
                let down = (y as f32 + 0.5 - spot.from[1]) / spot.scale[1];
                let [t, beside] = [right * sin + down * cos, right * cos - down * sin];
                let half = look.half(t, beside.signum());
                if !(0.0..1.0).contains(&t) || beside.abs() > half {
                    continue;
                }
                let v = beside / half;
                let far = pixel.max(0.004);
                let rise = |t: f32, x: f32| look.height(t, x);
                let ahead = (rise(t + far, beside) - rise(t - far, beside)) / (2.0 * far);
                let across = (rise(t, beside + far) - rise(t, beside - far)) / (2.0 * far);
                let slope = [
                    spot.tilt[0] - (ahead * sin + across * cos),
                    spot.tilt[1] - (ahead * cos - across * sin),
                ];
                let edge = mix(1.0, 0.86, step(0.8, 1.0, v.abs()));
                let color = blend(self.fresh, self.vein, look.is_vein(t, v, pixel));
                // Where a pixel is wider than the line, it has less of it.
                let line = 1.0 - step(0.006, 0.014 + pixel, look.edge_distance(t, beside));
                let line = look.border * line * 0.01 / (0.01 + pixel * 0.5);
                let color = blend(color, self.edge, line);
                self.dot(
                    y * self.size[0] + x,
                    color.map(|part| part * spot.light * edge),
                    slope,
                );
            }
        }
    }

    /// Many leaves around the end of a branch, from above. `rows` are those of a square.
    fn cluster(&mut self, rows: [usize; 2], seed: u64) {
        let mut random = Random(seed);
        let side = self.size[0] as f32;
        let middle = [side / 2.0, (rows[0] + rows[1]) as f32 / 2.0];
        let long = side / CLUSTER;
        const LEAVES: u32 = 46;
        let turn = random.between(0.0, TAU);
        for number in 0..LEAVES {
            // From outside to the middle, where the highest ones are.
            let part = 1.0 - (number as f32 + 0.5) / LEAVES as f32;
            let around = turn + number as f32 * 2.399_963;
            let far = side * 0.36 * part.sqrt();
            let long = long * random.between(0.85, 1.12);
            let look = LeafLook::new(&USUAL, &mut random, true);
            self.leaf(
                &look,
                &Spot {
                    from: [
                        middle[0] + around.sin() * far - around.sin() * long * 0.25,
                        middle[1] + around.cos() * far - around.cos() * long * 0.25,
                    ],
                    angle: around + even(&mut random) * 0.8,
                    scale: [long; 2],
                    light: mix(1.0, 0.5, part) * random.between(0.85, 1.1),
                    tilt: [0.0; 2],
                    rows,
                },
            );
        }
    }
}

/// The lightest colour of any leaf. Pictures have it, and models make it darker.
fn brightest() -> Color {
    let all = [&USUAL].into_iter().chain(&FORMS);
    all.map(|recipe| blend(recipe.color("new"), PALE, PALER))
        .fold([0.0; 3], |most, color| {
            [0, 1, 2].map(|part| f32::max(most[part], color[part]))
        })
}

/// For salal that is not close.
pub fn picture() -> Image {
    let mut canvas = Canvas::new([SIDE; 2], 1.0, &USUAL, brightest());
    canvas.cluster([0, SIDE], 710);
    canvas.picture
}

/// For close ones: four leaves and four clusters, each with a normal map.
pub fn large_pictures() -> Vec<Image> {
    let side = LARGE[1] / TILES;
    let rows = |tile: usize| [tile * side, (tile + 1) * side];
    let mut leaves = Canvas::new(LARGE, 0.4, &USUAL, brightest());
    let frame = Frame::new(&USUAL);
    for tile in 0..TILES {
        let look = LeafLook::new(&USUAL, &mut Random(720 + tile as u64), false);
        let down = side as f32 / (frame.ends[1] - frame.ends[0]);
        leaves.leaf(
            &look,
            &Spot {
                from: [
                    LARGE[0] as f32 / 2.0,
                    rows(tile)[0] as f32 - frame.ends[0] * down,
                ],
                angle: 0.0,
                scale: [LARGE[0] as f32 / 2.0 / frame.half, down],
                light: 1.0,
                tilt: [0.0; 2],
                rows: rows(tile),
            },
        );
    }
    let mut clusters = Canvas::new(LARGE, 0.4, &USUAL, brightest());
    for tile in 0..TILES {
        clusters.cluster(rows(tile), 730 + tile as u64);
    }
    let both = [leaves, clusters];
    both.into_iter()
        .flat_map(|canvas| [canvas.picture, canvas.slopes])
        .collect()
}

/// Two triangles that share the middle of a leaf and hold all of it.
struct Frame {
    /// Where its corners on the middle line are, in lengths.
    ends: [f32; 2],
    /// Where the other two are, and how far they are away.
    widest: f32,
    half: f32,
}

impl Frame {
    fn new(recipe: &Recipe) -> Self {
        let mut look = LeafLook::new(recipe, &mut Random(1), false);
        look.waves.clear();
        let (ends, widest) = ([-0.2, 1.03], 0.34);
        let needed = (1..200).map(|index| {
            let t = index as f32 / 200.0;
            let part = if t < widest {
                (t - ends[0]) / (widest - ends[0])
            } else {
                (ends[1] - t) / (ends[1] - widest)
            };
            look.half(t, 1.0) / part
        });
        let half = needed.fold(0.0, f32::max) * 1.01;
        Self { ends, widest, half }
    }
}

// ---------------------------------------------------------------- growing

pub struct Leaf {
    pub at: Vector,
    pub towards: Vector,
    pub up: Vector,
    pub long: f32,
    pub color: Color,
    /// How many layers of leaves are outside of it.
    pub below: f32,
    /// The way out of the plant: mostly where there are the fewest layers.
    out: Vector,
    /// Which of the stems it grows on.
    pub stem: usize,
}

pub struct Stem {
    /// Where it bends, which is where leaves grow, and how thick it is there.
    pub path: Vec<(Vector, f32)>,
    /// Square to its end, on the upper side.
    pub up: Vector,
    /// 0 for those that come out of the ground.
    pub order: u32,
    pub is_dead: bool,
}

#[derive(Default)]
pub struct Grown {
    pub leaves: Vec<Leaf>,
    pub stems: Vec<Stem>,
}

/// `v` without what of it points along `d`.
pub fn square(v: Vector, d: Vector) -> Vector {
    let flat = add(v, d, -dot(v, d));
    if length(flat) < 1e-4 {
        unit(cross(d, [0.3, 0.1, 0.9]))
    } else {
        unit(flat)
    }
}

pub fn turned(v: Vector, axis: Vector, angle: f32) -> Vector {
    let (sin, cos) = angle.sin_cos();
    let turned = add(scaled(v, cos), cross(axis, v), sin);
    add(turned, axis, dot(axis, v) * (1.0 - cos))
}

pub fn between(a: Vector, b: Vector, part: f32) -> Vector {
    [0, 1, 2].map(|axis| mix(a[axis], b[axis], part))
}

struct Bud {
    at: Vector,
    ahead: Vector,
    up: Vector,
    out: Vector,
    along: f32,
    radius: f32,
}

struct Shoot {
    from: Vector,
    towards: Vector,
    long: f32,
    radius: f32,
    order: u32,
    /// Where it is level, how much it rises for each metre.
    rise: f32,
    is_dead: bool,
}

/// Reading a recipe takes long, and a thicket has thousands of leaves.
struct Shrub<'a> {
    recipe: &'a Recipe,
    tall: f32,
    sunny: f32,
    dense: f32,
    /// How much branches spread out level.
    flat: f32,
    /// How far down their tips point then, and how much each one rises or falls.
    sag: f32,
    tilt: f32,
    light: f32,
    hangs: f32,
    long: f32,
    varied: f32,
    stalk: f32,
    greens: [Color; 2],
    random: Random,
    grown: Grown,
}

pub const UP: Vector = [0.0, 1.0, 0.0];

impl Shrub<'_> {
    fn even(&mut self) -> f32 {
        even(&mut self.random)
    }

    fn luck(&mut self) -> f32 {
        self.random.between(0.0, 1.0)
    }

    fn leaf(&mut self, stem: usize, at: Vector, [d, u]: [Vector; 2], size: f32, age: f32) {
        let likely = if self.luck() < 0.2 + 0.7 * self.sunny {
            1.0
        } else {
            0.25
        };
        let lit = self.sunny * step(0.3, 0.85, at[1] / self.tall) * likely;
        let light = mix(self.light, 1.0, lit);
        let flat = unit([d[0], d[1] * (1.0 - light * 0.75), d[2]]);
        let hangs = -self.hangs * 0.55 * (1.0 - 0.7 * lit) + self.even() * 0.12;
        let towards = unit(add(flat, UP, hangs));
        let long = self.long * size * (1.0 + self.even() * self.varied * 0.6);
        let sky = between(UP, SUN, 0.6 * lit);
        let any = [self.even(), 0.0, self.even()];
        let up = square(add(between(u, sky, light), any, 0.22), towards);
        let age = (age + self.even() * 0.2).clamp(0.0, 1.0);
        let shade = 0.86 + 0.28 * self.luck();
        let color = blend(self.greens[0], self.greens[1], age);
        let color = blend(color, PALE, PALER * lit).map(|part| part * shade);
        self.grown.leaves.push(Leaf {
            at: add(at, towards, self.stalk * size),
            towards,
            up,
            long,
            color,
            below: 0.0,
            out: UP,
            stem,
        });
    }

    fn shoot(&mut self, shoot: &Shoot) {
        let recipe = self.recipe;
        let p = |name| recipe.number(name);
        let (order, long) = (shoot.order, shoot.long);
        let node = p("node") / 100.0 * if order > 1 { 0.85 } else { 1.0 };
        let count = (long / node).round().max(2.0) as usize;
        let step_long = long / count as f32;
        let [zig, crook, spiral] = [p("zig").to_radians(), p("crook"), p("around") * 2.399_963];
        let bend = -p("arch").to_radians() / count as f32 * if order > 0 { 0.5 } else { 1.0 };
        let thin = p("s1") / 2000.0;
        let (mut at, mut d) = (shoot.from, shoot.towards);
        let flat = if order > 0 { self.flat } else { 0.0 };
        let any = [self.even(), 0.0, self.even()];
        let mut u = square(add(UP, any, 0.3 * (1.0 - 0.8 * flat)), d);
        let start = if order == 0 { add(at, UP, -0.06) } else { at };
        let mut path = vec![(start, shoot.radius)];
        let mut buds = Vec::new();
        for index in 0..count {
            let along = (index + 1) as f32 / count as f32;
            let way = if index % 2 == 0 { -1.0 } else { 1.0 };
            let axis = cross(d, UP);
            if length(axis) > 0.05 {
                d = turned(d, unit(axis), bend * 2.0 * along);
            }
            let any = [self.even(), self.even() * 0.5, self.even()];
            let lift = if at[1] < 0.06 && order > 0 { 0.25 } else { 0.0 };
            d = unit(add(add(d, any, crook * 0.22), UP, lift));
            let sunny = self.sunny * if order > 0 { 1.1 } else { 0.3 } / count as f32;
            d = unit(add(d, SUN, sunny));
            if flat > 0.0 {
                let rise = shoot.rise - (self.sag * along).sin();
                d = unit([d[0], mix(d[1], rise, 0.6 * flat), d[2]]);
            }
            u = square(u, d);
            let side = cross(d, u);
            let ahead = turned(d, u, way * zig / 2.0);
            at = add(at, ahead, step_long);
            at[1] = at[1].max(0.01);
            let radius = mix(shoot.radius, thin, along.powf(0.8));
            path.push((at, radius));
            let around = if way > 0.0 { 0.0 } else { PI };
            let out = turned(side, ahead, around + index as f32 * spiral);
            buds.push(Bud {
                at: add(at, out, radius * 0.7),
                ahead,
                up: u,
                out,
                along,
                radius,
            });
        }
        let stem = self.grown.stems.len();
        self.grown.stems.push(Stem {
            path,
            up: u,
            order,
            is_dead: shoot.is_dead,
        });
        if shoot.is_dead {
            return;
        }
        if order < p("gens") as u32 {
            let from = p("bfrom") / 100.0;
            let first = if order > 0 { 0.15 } else { from };
            let many = p("bcount") * if order > 0 { 0.55 } else { 1.0 };
            let many = (many.round() as i32).max(i32::from(order > 0));
            for number in 0..many {
                let part = (number as f32 + 0.5 + self.even() * 0.35) / many as f32;
                let along = mix(first, 0.96, part.max(0.0).powf(1.0 / (1.0 + self.dense)));
                let index = (along * count as f32).round() as usize;
                let bud = &buds[index.clamp(1, count) - 1];
                let angle = (p("bang") + self.even() * 10.0).to_radians();
                let out = turned(bud.out, bud.ahead, self.even() * 0.7);
                let aim = add(scaled(bud.ahead, angle.cos()), out, angle.sin());
                let aim = unit(add(aim, UP, 0.18));
                // Without it, no luck is used up, and salal stays as it is.
                let rise = if self.tilt > 0.0 {
                    (self.tilt * self.even()).sin()
                } else {
                    0.0
                };
                let level = aim[1] * (1.0 - 0.95 * self.flat) + rise * self.flat;
                let aim = unit([aim[0], level, aim[2]]);
                let towards = unit(add(aim, SUN, self.sunny * 0.9 * self.luck()));
                let shorter = mix(1.15, 0.55, (along - from) / (1.001 - from));
                let new = Shoot {
                    from: bud.at,
                    towards,
                    long: long * p("blong") * shorter * (0.75 + 0.5 * self.luck()),
                    radius: thin.max(bud.radius * 0.68),
                    order: order + 1,
                    rise,
                    is_dead: false,
                };
                self.shoot(&new);
            }
        }
        let bare = p("bare") / 100.0 * if order > 0 { 0.25 / order as f32 } else { 1.0 };
        let [lost, gather, lang] = [p("lost"), p("gather"), p("lang")];
        for bud in &buds {
            let up = bud.at[1] / self.tall;
            let gone = [
                lost,
                gather * (1.0 - step(0.4, 1.0, bud.along)) * 1.1,
                self.dense * (1.0 - step(0.2, 0.75, up)),
            ];
            // All three have their luck, whatever the first says.
            let is_gone = gone.map(|share| self.luck() < share);
            if bud.along < bare || is_gone.contains(&true) {
                continue;
            }
            let angle = (lang + self.even() * 12.0).to_radians();
            let d = add(scaled(bud.ahead, angle.cos()), bud.out, angle.sin());
            let size = mix(0.8, 1.0, step(0.0, 0.3, bud.along))
                * mix(1.0, 0.72, step(0.8, 1.0, bud.along));
            let age = 1.0 - 0.85 * step(0.68, 1.08, bud.along);
            self.leaf(stem, bud.at, [unit(d), bud.up], size, age);
        }
        let end = &buds[count - 1];
        let ahead = unit(add(end.ahead, UP, -0.1));
        self.leaf(stem, end.at, [ahead, end.up], 0.7, 0.0);
    }
}

pub fn grow(recipe: &Recipe, seed: u64) -> Grown {
    let p = |name| recipe.number(name);
    let mut shrub = Shrub {
        recipe,
        tall: p("tall") / 100.0,
        sunny: p("sunny"),
        dense: p("dense"),
        flat: recipe.number_or_none("flat"),
        sag: recipe.number_or_none("sag").to_radians(),
        tilt: recipe.number_or_none("tilt").to_radians(),
        light: p("light"),
        hangs: p("ldrop"),
        long: p("llong") / 100.0,
        varied: p("llvar"),
        stalk: p("lstalk") / 1000.0,
        greens: [recipe.color("new"), recipe.color("old")],
        random: Random(seed),
        grown: Grown::default(),
    };
    let [count, dead] = [p("count") as u32, p("dead") as u32];
    for number in 0..count + dead {
        let is_dead = number >= count;
        let around = number as f32 * 2.399_963 + shrub.even() * 0.6;
        let part = ((number % count) as f32 + 0.5) / count as f32;
        let far = p("foot") / 200.0 * part.sqrt() * (0.8 + 0.4 * shrub.luck());
        let lean = p("lean").to_radians() * (0.45 + 1.1 * shrub.luck());
        let way = around + shrub.even() * 1.4;
        let long = shrub.tall * (1.0 - p("lvar") * 0.75 * shrub.luck());
        let long = long * if is_dead { 0.6 } else { 1.0 };
        shrub.shoot(&Shoot {
            from: [around.cos() * far, 0.0, around.sin() * far],
            towards: [way.cos() * lean.sin(), lean.cos(), way.sin() * lean.sin()],
            long,
            radius: p("s0") / 2000.0 * (long / shrub.tall).sqrt(),
            order: 0,
            rise: 0.0,
            is_dead,
        });
    }
    let mut grown = shrub.grown;
    find_layers(&mut grown.leaves, p("lwid"));
    grown
}

/// How many layers of leaves are outside of each one, on the way out with the fewest, and
/// which way out is.
fn find_layers(leaves: &mut [Leaf], wide: f32) {
    const CELL: f32 = 0.1;
    let cell = |at: Vector| at.map(|at| (at / CELL).floor() as i32);
    let mut covers = std::collections::BTreeMap::<[i32; 3], f32>::new();
    for leaf in leaves.iter() {
        let middle = add(leaf.at, leaf.towards, leaf.long / 2.0);
        // Seen from any side, a leaf covers about two thirds of its area.
        let area = leaf.long * leaf.long * wide * LEAF_AREA * 0.67;
        *covers.entry(cell(middle)).or_default() += area / (CELL * CELL);
    }
    let ways: Vec<Vector> = (0..8)
        .map(|index| index as f32 / 8.0 * TAU)
        .flat_map(|turn| [-0.5, 0.15, 0.9].map(|up| unit([turn.cos(), up, turn.sin()])))
        .chain([UP])
        .collect();
    for leaf in leaves {
        let middle = add(leaf.at, leaf.towards, leaf.long / 2.0);
        let mut out = scaled(UP, 1e-3);
        leaf.below = f32::MAX;
        for way in &ways {
            // No model is wider than 4 m from its middle.
            let steps = (1..60).map(|index| cell(add(middle, *way, index as f32 * CELL)));
            let layers = steps.filter_map(|cell| covers.get(&cell)).sum::<f32>();
            leaf.below = leaf.below.min(layers);
            out = add(out, *way, (-layers).exp());
        }
        leaf.out = unit(out);
    }
}

// ---------------------------------------------------------------- models

/// What to multiply a picture with whose leaves have the colour `most`.
pub fn tint(color: Color, most: Color) -> [u8; 3] {
    let [mine, most] = [root(color), root(most)];
    [0, 1, 2].map(|part| (mine[part] / most[part] * 255.0).min(255.0) as u8)
}

/// How much sky is seen below some layers of leaves.
pub fn open_sky(below: f32) -> f32 {
    mix(0.32, 1.0, (-0.45 * below).exp())
}

impl Leaf {
    /// What to multiply the pictures with.
    fn tint(&self) -> [u8; 3] {
        tint(self.color, brightest())
    }

    fn open_sky(&self) -> f32 {
        open_sky(self.below)
    }

    /// Two triangles, bent along the middle, with the tip and the stalk below that.
    fn add(&self, mesh: &mut TreeMesh, frame: &Frame, bend: [f32; 2], tile: usize) {
        let [fold, saddle] = bend;
        let side = cross(self.towards, self.up);
        let first = mesh.vertices.len() as u32;
        let [low, high] = frame.ends;
        let drop = |t: f32| -saddle * 0.55 * (t - frame.widest).powi(2);
        let corners = [
            (low, 0.0, 0.0),
            (high, 0.0, 1.0),
            (frame.widest, -1.0, 0.0),
            (frame.widest, 1.0, 0.0),
        ];
        let color = self.tint();
        for (t, across, _) in corners {
            let far = across * frame.half * self.long;
            let up = drop(t) * self.long + far.abs() * fold.sin();
            let place = add(self.at, self.towards, t * self.long);
            let place = add(add(place, side, far * fold.cos()), self.up, up);
            let normal = add(self.up, side, -across * fold.sin());
            // The surface of a saddle faces its ends more and more.
            let normal = add(normal, self.towards, saddle * 1.1 * (t - frame.widest));
            let down = (t - low) / (high - low);
            mesh.vertices.push(TreeVertex {
                position: place,
                normal: unit(normal),
                open_sky: self.open_sky(),
                color,
                material: LEAVES,
                uv: [
                    0.5 + across * 0.499,
                    (tile as f32 + mix(0.002, 0.998, down)) / TILES as f32,
                ],
                along_branch: self.at[1].max(0.0) * 0.5,
                moment: moment(self.at),
            });
        }
        mesh.indices
            .extend([0, 3, 1, 0, 1, 2].map(|corner| first + corner));
    }

    /// A card with a cluster of leaves instead of this one.
    fn add_card(&self, mesh: &mut TreeMesh, half: f32, near: bool, random: &mut Random) {
        let any = [0; 3].map(|_| even(random));
        // It faces outwards, or its edge would stick out of the side.
        let up = unit(add(add(scaled(self.up, 0.3), any, 0.3), self.out, 1.0));
        let right = square(any, up);
        let down = cross(right, up);
        let first = mesh.vertices.len() as u32;
        let tile = random.below(TILES as i32) as f32;
        let color = self.tint();
        // Behind the single leaves around it, which hide its outline, but not below the ground.
        let deeper = if near { -0.8 * half } else { 0.0 };
        let mut middle = add(self.at, self.out, deeper);
        middle[1] = middle[1].max(half * 0.35);
        for corner in 0..4 {
            let [x, y] = [corner & 1, corner >> 1].map(|side| side as f32 * 2.0 - 1.0);
            let place = add(add(middle, right, x * half), down, y * half);
            let v = mix(0.002, 0.998, y * 0.5 + 0.5);
            mesh.vertices.push(TreeVertex {
                position: place,
                normal: unit(add(add(up, right, x * 0.4), down, y * 0.4)),
                open_sky: self.open_sky(),
                color,
                material: if near { CLUSTERS } else { Picture::Salal as u8 },
                uv: [
                    x * 0.499 + 0.5,
                    if near { (tile + v) / TILES as f32 } else { v },
                ],
                along_branch: middle[1] * 0.5,
                moment: moment(middle),
            });
        }
        if !near {
            mesh.indices
                .extend([0, 1, 3, 0, 3, 2].map(|corner| first + corner));
            return;
        }
        // A small mound, so that nobody sees a flat card from the side.
        mesh.vertices.push(TreeVertex {
            position: add(middle, up, half * 0.4),
            normal: up,
            uv: [0.5, (tile + 0.5) / TILES as f32],
            ..mesh.vertices[first as usize]
        });
        mesh.indices
            .extend([0, 1, 4, 1, 3, 4, 3, 2, 4, 2, 0, 4].map(|corner| first + corner));
    }
}

/// Neighbours move together in the wind.
pub fn moment([x, _, z]: Vector) -> f32 {
    (x * 0.31 + z * 0.23).rem_euclid(1.0)
}

/// As many cards as cover what these leaves do, spread evenly among them. Near ones leave out
/// leaves that have too few others outside of them: there, a card would show.
fn cards(mesh: &mut TreeMesh, leaves: &[&Leaf], half: f32, near: bool, wide: f32, seed: u64) {
    let mut random = Random(seed);
    let card = 4.0 * half * half * CLUSTER_COVERS;
    // Neighbours one after the other: in blocks as large as a card.
    let block = |leaf: &Leaf| leaf.at.map(|at| (at / (half * 1.5)).floor() as i32);
    let least = if near { HIDDEN } else { 0.0 };
    let mut sorted: Vec<_> = (leaves.iter().filter(|leaf| leaf.below >= least)).collect();
    sorted.sort_by_key(|leaf| block(leaf));
    let covers = |leaf: &Leaf| leaf.long * leaf.long * wide * LEAF_AREA;
    let mut area = card / 2.0;
    for leaf in sorted {
        area += covers(leaf);
        if area >= card {
            area -= card;
            leaf.add_card(mesh, half, near, &mut random);
        }
    }
}

pub fn wood(recipe: &Recipe, stem: &Stem) -> [u8; 3] {
    let name = match (stem.is_dead, stem.order) {
        (true, _) => "dead",
        (_, 0) => "wood",
        _ => "twig",
    };
    // The picture of bark reflects about a sixth of the light.
    root(recipe.color(name).map(|part| part * 6.0)).map(|part| part.min(255.0) as u8)
}

pub fn salal(recipe: &Recipe, seed: u64) -> TreeShape {
    let p = |name| recipe.number(name);
    let grown = grow(recipe, seed);
    let wide = p("lwid");
    let frame = Frame::new(recipe);
    // Small plants have no room for large cards.
    let half = (p("llong") / 100.0 * CLUSTER / 2.0).min(p("tall") / 100.0 * 0.4);
    both(|mesh, near| {
        for (number, stem) in grown.stems.iter().enumerate() {
            let last = stem.path.len() - 1;
            let pieces = match (near, stem.order) {
                (true, 0) => 5,
                (true, 1) => 1,
                (false, 0) if number % 2 == 0 && !stem.is_dead => 1,
                _ => continue,
            };
            let pieces = pieces.min(last);
            let path: Vec<_> = (0..=pieces)
                .map(|piece| stem.path[piece * last / pieces])
                .collect();
            tube(mesh, &path, 3, wood(recipe, stem));
        }
        if !near {
            let all: Vec<_> = grown.leaves.iter().collect();
            cards(mesh, &all, half * 1.15, false, wide, seed);
            return;
        }
        // The outermost ones are leaves, as many as there is room for. In big thickets, that
        // isn't even all of the first layer, so luck decides which: in the order in which they
        // grew, the middle would get them all, and cards would stick out of the sides.
        let mut luck = Random(seed + 2);
        let mut order: Vec<_> = (grown.leaves.iter())
            .map(|leaf| (leaf.below + luck.between(0.0, 1.0), leaf))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut outside: Vec<_> = order.into_iter().map(|(_, leaf)| leaf).collect();
        let layers = outside.partition_point(|leaf| leaf.below < LAYERS);
        let left = MOST_TRIANGLES.saturating_sub(mesh.indices.len() / 3);
        // What is left over needs some for cards.
        let inside = outside.split_off(layers.min(left * 9 / 20));
        let mut random = Random(seed + 1);
        for leaf in outside {
            let own = 1.0 + 0.8 * p("bvary") * even(&mut random);
            let saddle = p("saddle") * own;
            let bend = [p("fold") + saddle * 0.5, saddle];
            leaf.add(mesh, &frame, bend, random.below(TILES as i32) as usize);
        }
        cards(mesh, &inside, half, true, wide, seed);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = &'static Recipe> {
        [&USUAL].into_iter().chain(&FORMS)
    }

    /// In centimetres, from the lab's table.
    #[test]
    fn salal_is_as_high_as_in_the_lab_and_cheap_enough() {
        for (recipe, expected) in all().zip([111.0, 207.0, 26.0, 70.0, 209.0]) {
            let shape = salal(recipe, 60);
            let grown = grow(recipe, 60);
            let outside = grown.leaves.iter().filter(|leaf| leaf.below < LAYERS);
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            let single = shape.meshes[0].vertices.iter();
            let single = single.filter(|corner| corner.material == LEAVES).count() / 4;
            let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
            println!(
                "{high:.0} cm high, {wide:.0} wide, {near} and {far} triangles, {} leaves, {} \
                 outside, {single} drawn",
                grown.leaves.len(),
                outside.count(),
            );
            assert!(
                (high / expected - 1.0).abs() < 0.25,
                "{high}, not {expected}"
            );
            assert!(near < 16_000 && far < 1_600, "{near} {far}");
        }
    }

    /// Cards are as many as leaves need, so both have to agree on how much a card covers.
    #[test]
    fn clusters_cover_as_much_as_cards_are_counted_for() {
        let covers = |pixels: &[[u8; 4]]| {
            pixels.iter().filter(|pixel| pixel[3] > 127).count() as f32 / pixels.len() as f32
        };
        let large = large_pictures();
        let shares: Vec<_> = (large[2].chunks(LARGE[0] * LARGE[1] / TILES))
            .chain([&picture()[..]])
            .map(covers)
            .collect();
        println!("{shares:.2?}");
        assert!(
            shares
                .iter()
                .all(|share| (share - CLUSTER_COVERS).abs() < 0.08)
        );
    }

    #[test]
    fn a_leaf_fits_into_its_two_triangles() {
        let large = large_pictures();
        let [wide, tall] = LARGE;
        let frame = Frame::new(&USUAL);
        let widest = (frame.widest - frame.ends[0]) / (frame.ends[1] - frame.ends[0]);
        for (index, pixel) in large[0].iter().enumerate() {
            let x = (((index % wide) as f32 + 0.5) / wide as f32 - 0.5).abs() * 2.0;
            let y = ((index / wide) as f32 + 0.5) / (tall / TILES) as f32;
            let y = y.fract();
            let room = if y < widest {
                y / widest
            } else {
                (1.0 - y) / (1.0 - widest)
            };
            assert!(pixel[3] == 0 || x <= room + 0.02, "{x} {y}");
        }
    }

    /// Across the widest part of each leaf: the outermost pixels lean outwards more than those
    /// further in, and are yellower.
    #[test]
    fn the_edge_of_a_leaf_rolls_down_and_is_yellower() {
        let large = large_pictures();
        let [wide, tall] = [LARGE[0], LARGE[1] / TILES];
        for tile in 0..TILES {
            // Above all waves.
            let row = (tile * tall + tall * 32 / 100) * wide;
            let is_leaf = |x: &usize| large[0][row + x][3] > 0;
            let first = (0..wide).find(is_leaf).unwrap();
            let last = (0..wide).rfind(is_leaf).unwrap();
            for (edge, way) in [(first, 1_isize), (last, -1)] {
                let at = |far: isize| row + (edge as isize + way * far) as usize;
                // Slopes are 128 where the leaf is flat.
                let out = |far| -way as f32 * (f32::from(large[1][at(far)][3]) - 128.0);
                let yellow = |far| {
                    let [red, green, ..] = large[0][at(far)];
                    f32::from(red) / f32::from(green)
                };
                assert!(out(1) > out(20) + 30.0, "{} {}", out(1), out(20));
                assert!(yellow(1) > yellow(20) + 0.05);
            }
        }
    }

    /// All forms share the pictures, so all have to shine as much.
    #[test]
    fn pictures_know_how_much_leaves_shine() {
        let shine = USUAL.number("gloss");
        assert!(all().all(|recipe| recipe.number("gloss") == shine));
        let large = large_pictures();
        for slopes in [&large[1], &large[3]] {
            let is_right = |pixel: &[u8; 4]| (f32::from(pixel[2]) / 255.0 - shine).abs() < 0.01;
            assert!(slopes.iter().all(is_right));
        }
    }

    #[test]
    fn leaves_are_paler_in_the_sun_and_face_it() {
        let mean = |recipe: &Recipe, what: fn(&Leaf) -> f32| {
            let leaves = grow(recipe, 60).leaves;
            leaves.iter().map(what).sum::<f32>() / leaves.len() as f32
        };
        let [sun, shade] = [&FORMS[2], &FORMS[3]].map(|recipe| {
            [
                mean(recipe, |leaf| leaf.color[1]),
                mean(recipe, |leaf| dot(leaf.up, SUN)),
            ]
        });
        assert!(
            sun[0] > shade[0] * 1.15 && sun[1] > shade[1] + 0.05,
            "{sun:?} {shade:?}"
        );
    }

    /// What is in front, seen from one side or from above: 0 for nothing, or a material.
    /// One pixel is a centimetre.
    fn seen(mesh: &TreeMesh, large: &[Image], way: usize) -> Vec<u8> {
        let mut seen = vec![(f32::MIN, 0); SEEN * SEEN];
        let place = |[x, y, z]: Vector| {
            let half = SEEN as f32 / 200.0;
            let [right, up, near] = match way {
                0 => [x, y - half * 0.8, z],
                1 => [-z, y - half * 0.8, x],
                2 => [-x, y - half * 0.8, -z],
                3 => [z, y - half * 0.8, -x],
                _ => [x, -z, y],
            };
            [(right + half) * 100.0, (half - up) * 100.0, near]
        };
        for triangle in mesh.indices.chunks(3) {
            let corners = [0, 1, 2].map(|corner| mesh.vertices[triangle[corner] as usize]);
            let [a, b, c] = corners.map(|corner| place(corner.position));
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let range = |axis: usize| {
                let [low, high] = [f32::min, f32::max].map(|f| f(a[axis], f(b[axis], c[axis])));
                low.max(0.0) as usize..(high.max(0.0) as usize + 1).min(SEEN)
            };
            for y in range(1) {
                for x in range(0) {
                    let [px, py] = [x, y].map(|at| at as f32 + 0.5);
                    let part = |a: Vector, b: Vector| {
                        ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area
                    };
                    let parts = [part(b, c), part(c, a), part(a, b)];
                    if !parts.iter().all(|part| *part >= 0.0) {
                        continue;
                    }
                    let mix = |values: [f32; 3]| dot(values, parts);
                    let material = corners[0].material;
                    let image = match material {
                        LEAVES => Some(&large[0]),
                        CLUSTERS => Some(&large[2]),
                        _ => None,
                    };
                    let [u, v] = [0, 1].map(|axis| mix(corners.map(|corner| corner.uv[axis])));
                    let [column, row] = [(u, LARGE[0]), (v, LARGE[1])]
                        .map(|(at, size)| ((at * size as f32).max(0.0) as usize).min(size - 1));
                    if image.is_some_and(|image| image[row * LARGE[0] + column][3] < 128) {
                        continue;
                    }
                    let near = mix([a[2], b[2], c[2]]);
                    let pixel = &mut seen[y * SEEN + x];
                    if near > pixel.0 {
                        *pixel = (near, material);
                    }
                }
            }
        }
        seen.into_iter().map(|(_, material)| material).collect()
    }

    const SEEN: usize = 420;

    #[test]
    fn single_leaves_are_in_front_of_clusters_on_every_side() {
        let large = large_pictures();
        for (form, seed) in [(0, 60), (0, 61)] {
            let shape = salal(&FORMS[form], seed);
            let mut all = Vec::new();
            for way in 0..5 {
                let seen = seen(&shape.meshes[0], &large, way);
                let count = |material| seen.iter().filter(|at| **at == material).count() as f32;
                let [leaves, clusters] = [LEAVES, CLUSTERS].map(count);
                let share = clusters / (leaves + clusters);
                println!("{form} from {way}: {:.0}% clusters", share * 100.0);
                assert!(share < 0.4, "{share}");
                all.extend(seen.iter().map(|material| match *material {
                    0 => [255; 3],
                    LEAVES => [60, 140, 50],
                    CLUSTERS => [220, 60, 40],
                    _ => [120, 90, 60],
                }));
            }
            // To look at them, in rows of `SEEN` pixels, one side below the other.
            if let Ok(folder) = std::env::var("SEEN") {
                let bytes: Vec<u8> = all.concat();
                std::fs::write(format!("{folder}/seen-{form}-{seed}.rgb"), bytes).unwrap();
            }
        }
    }
}
