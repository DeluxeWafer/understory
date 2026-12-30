//! The low plants of an old forest in the western Cascades, from the "Usual" recipes of the plant
//! lab, one model for each species, or two for those that cover the most ground. Those recipes are
//! Claude's first ones, made from docs/GROUND_PLANTS.md, and nobody has checked them yet. Each has
//! the name that `kind` in the game's floor.rs gives it.
//!
//! They grow as shrubs do, in shrubs.rs. From eye height one sees the outline of leaves, how they
//! are arranged, and how high they are held. So one card is a whole leaf with its leaflets, or a
//! ring of leaves around a stem, at its real size.

use game::{LOW_TALLEST, Random, floor_kind as kind};
use std::{f32::consts::TAU, sync::OnceLock};

use render::{TreeMesh, TreeShape, TreeVertex};

use crate::{
    ferns::{self, Recipe, even},
    floor::{both, scaled},
    floor_images::{Color, Picture, step},
    leaves::{fresh, whole},
    shrubs::{Canvas, Grown, Stem, grow, grow_thinning, moment, open_sky, square, tint},
    sprays::{Painter, layers},
    tree_images::{Image, SIDE, blend, mix},
    trees::{Vector, add, cross, length, unit},
};

/// What a card shows.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    /// A leaf with all of its leaflets, or one of three leaves around a stem. This many pieces
    /// along it, and whether it is bent along its middle.
    Leaf(u32, bool),
    /// All leaves around the end of a stem, and, further down, rings of so many.
    Ring(u32),
    /// Short shoots, and long pieces of stems on the ground, both with pairs of leaves.
    Creeping,
    /// Some blades of grass.
    Grass,
}

struct Herb {
    recipe: Recipe,
    picture: Picture,
    unit: Unit,
}

impl Herb {
    fn grow(&self, seed: u64) -> Grown {
        match self.unit {
            // Those stand alone, and don't creep.
            Unit::Grass | Unit::Leaf(_, true) => grow(&self.recipe, seed),
            _ => grow_thinning(&self.recipe, seed, 0.7),
        }
    }
}

macro_rules! herb {
    ($name:literal, $picture:ident, $unit:expr) => {
        Herb {
            recipe: Recipe(include_str!(concat!(
                "../../plant_lab/recipes/",
                $name,
                ".json"
            ))),
            picture: Picture::$picture,
            unit: $unit,
        }
    };
}

const WHOLE: Unit = Unit::Leaf(0, false);
const TWINFLOWER: Herb = herb!("twinflower", Twinflower, Unit::Creeping);
const BUNCHBERRY: Herb = herb!("bunchberry", Bunchberry, Unit::Ring(0));
const VANILLA_LEAF: Herb = herb!("vanilla_leaf", VanillaLeaf, WHOLE);
const OXALIS: Herb = herb!("oxalis", Oxalis, WHOLE);
const GOLDTHREAD: Herb = herb!("goldthread", Goldthread, WHOLE);
const INSIDE_OUT: Herb = herb!("inside_out", InsideOut, WHOLE);
const FOAMFLOWER: Herb = herb!("foamflower", Foamflower, WHOLE);
const TRILLIUM: Herb = herb!("trillium", Trillium, Unit::Leaf(4, true));
const PRINCES_PINE: Herb = herb!("princes_pine", PrincesPine, Unit::Ring(5));
const BEADLILY: Herb = herb!("beadlily", Beadlily, Unit::Leaf(4, false));
const VIOLET: Herb = herb!("violet", Violet, WHOLE);
const SOLOMONS_SEAL: Herb = herb!("solomons_seal", SolomonsSeal, Unit::Leaf(1, false));
const BLACKBERRY: Herb = herb!("blackberry", Blackberry, Unit::Leaf(1, false));
const BEARGRASS: Herb = herb!("beargrass", Beargrass, Unit::Grass);

/// Things on the ground are drawn as far as their height says, and low plants are only
/// planted up to 48 m away. So the tallest of them have to say that they are only as tall as
/// `LOW_TALLEST`.
///
/// In the order of the game's `kind`, and each with its number there.
pub fn shapes() -> Vec<(u8, TreeShape)> {
    let mut shapes = vec![
        (kind::TWINFLOWER, model(100, &TWINFLOWER)),
        (kind::TWINFLOWER + 1, model(101, &TWINFLOWER)),
        (kind::BUNCHBERRY, model(102, &BUNCHBERRY)),
        (kind::BUNCHBERRY + 1, model(103, &BUNCHBERRY)),
        (kind::VANILLA_LEAF, model(104, &VANILLA_LEAF)),
        (kind::VANILLA_LEAF + 1, model(105, &VANILLA_LEAF)),
        (kind::MORE_OXALIS, oxalis(106)),
        (kind::GOLDTHREAD, model(107, &GOLDTHREAD)),
        (kind::INSIDE_OUT, model(108, &INSIDE_OUT)),
        (kind::DEER_FERN, ferns::fern(&ferns::DEER, 109)),
        (kind::FOAMFLOWER, model(110, &FOAMFLOWER)),
        (kind::TRILLIUM, model(111, &TRILLIUM)),
        (kind::PRINCES_PINE, model(112, &PRINCES_PINE)),
        (kind::BEADLILY, model(113, &BEADLILY)),
        (kind::VIOLET, model(114, &VIOLET)),
        (kind::SOLOMONS_SEAL, model(115, &SOLOMONS_SEAL)),
        (kind::BLACKBERRY, model(124, &BLACKBERRY)),
        (kind::BEARGRASS, model(117, &BEARGRASS)),
    ];
    for (_, shape) in &mut shapes {
        shape.height = shape.height.min(LOW_TALLEST);
    }
    shapes
}

/// In the order of [`Picture`], from the twinflower on.
pub fn pictures() -> Vec<Image> {
    let mut all: Vec<_> = [
        &TWINFLOWER,
        &BUNCHBERRY,
        &VANILLA_LEAF,
        &GOLDTHREAD,
        &INSIDE_OUT,
        &FOAMFLOWER,
        &TRILLIUM,
        &PRINCES_PINE,
        &BEADLILY,
        &VIOLET,
        &SOLOMONS_SEAL,
        &BLACKBERRY,
        &BEARGRASS,
    ]
    .iter()
    .map(|herb| sheet(herb).picture.clone())
    .collect();
    all.insert(5, ferns::deer_picture());
    all
}

pub fn oxalis(seed: u64) -> TreeShape {
    model(seed, &OXALIS)
}

pub fn oxalis_picture() -> Image {
    sheet(&OXALIS).picture.clone()
}

// ---------------------------------------------------------------------------------------
// Pictures

/// A picture is divided into four: two columns and two rows.
const TILES: usize = 4;
const TILE: usize = SIDE / 2;

/// The part of the ground that a tile shows, in metres: its middle, and half its size. The
/// stalk of what it shows is at 0, and its tip is down.
#[derive(Clone, Copy, Debug)]
struct Frame {
    middle: [f32; 2],
    half: [f32; 2],
}

struct Sheet {
    picture: Image,
    /// Of the first and the last two tiles.
    frames: [Frame; 2],
}

/// Models need the frames of pictures, and painting takes a while.
fn sheet(herb: &Herb) -> &'static Sheet {
    static ALL: [OnceLock<Sheet>; 64] = [const { OnceLock::new() }; 64];
    ALL[herb.picture as usize].get_or_init(|| paint_sheet(herb))
}

fn paint_sheet(herb: &Herb) -> Sheet {
    let paint = |tile: usize, frame: Frame, side: usize| {
        let mut canvas = Canvas::new([side; 2], 1.0, &herb.recipe, fresh(&herb.recipe));
        let scale = frame.half.map(|half| side as f32 / 2.0 / half);
        let mut painter = Painter {
            canvas: &mut canvas,
            recipe: &herb.recipe,
            random: Random(850 + herb.picture as u64 * 8 + tile as u64),
            middle: side as f32 / 2.0 - frame.middle[0] * scale[0],
            scale,
            rows: [0, side],
        };
        // Up to where its rows would begin at 0.
        let above = frame.half[1] - frame.middle[1];
        paint_tile(herb, tile, &mut painter, above);
        canvas.picture
    };
    let p = |name| herb.recipe.number(name);
    // First on a large tile, to see how much room it needs.
    let frames = [0, 1].map(|pair| {
        let half = match herb.unit {
            Unit::Creeping if pair == 1 => PIECE / 2.0,
            Unit::Grass => p("tall") / 100.0 * 1.05,
            Unit::Creeping => 0.06,
            _ => p("llong") / 100.0 * 4.5,
        };
        if herb.unit == Unit::Creeping && pair == 1 {
            let wide = p("llong") / 100.0 * 1.35;
            return Frame {
                middle: [0.0, half],
                half: [wide, half],
            };
        }
        let first = Frame {
            middle: [0.0; 2],
            half: [half; 2],
        };
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for tile in [pair * 2, pair * 2 + 1] {
            for (index, pixel) in paint(tile, first, SIDE).iter().enumerate() {
                if pixel[3] > 0 {
                    let at = [index % SIDE, index / SIDE]
                        .map(|at| ((at as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0) * half);
                    low = [0, 1].map(|axis| low[axis].min(at[axis]));
                    high = [0, 1].map(|axis| high[axis].max(at[axis]));
                }
            }
        }
        Frame {
            middle: [0, 1].map(|axis| (low[axis] + high[axis]) / 2.0),
            half: [0, 1].map(|axis| (high[axis] - low[axis]) / 2.0 * 1.03),
        }
    });
    let mut picture = vec![[0; 4]; SIDE * SIDE];
    for tile in 0..TILES {
        let painted = paint(tile, frames[tile / 2], TILE);
        for (row, pixels) in painted.chunks(TILE).enumerate() {
            let from = (tile / 2 * TILE + row) * SIDE + tile % 2 * TILE;
            picture[from..from + TILE].copy_from_slice(pixels);
        }
    }
    Sheet { picture, frames }
}

/// How long a piece of a stem on the ground is in its picture, in metres.
const PIECE: f32 = 0.21;
/// How many blades of grass are in a tile.
const BLADES: usize = 16;

/// `above` is where 0 is, below the first row.
fn paint_tile(herb: &Herb, tile: usize, painter: &mut Painter, above: f32) {
    let recipe = &herb.recipe;
    let p = |name| recipe.number(name);
    let long = p("llong") / 100.0;
    let varied = |random: &mut Random| 1.0 + even(random) * p("llvar") * 0.4;
    match herb.unit {
        Unit::Leaf(..) => whole(painter, [0.0, above], 0.0, long),
        Unit::Ring(side) => {
            // At their ends stems have more of them, that point up more.
            let is_top = side == 0 || tile < 2;
            let (count, angle) = if is_top {
                (p("top") as u32, p("topang"))
            } else {
                (side, p("lang"))
            };
            let short = mix(angle.to_radians().sin(), 1.0, p("light") * 0.6);
            for number in 0..count {
                let around = number as f32 / count as f32 * TAU;
                let around = around + even(&mut painter.random) * 0.15;
                let size = varied(&mut painter.random) * short;
                whole(painter, [0.0, above], around, long * size);
            }
        }
        Unit::Creeping => {
            let node = p("node") / 100.0;
            let thin = p("s0") / 2000.0;
            let stalk = p("lstalk") / 1000.0;
            if tile < 2 {
                // A short shoot from above: pairs that are turned against each other.
                for pair in 0..3u32 {
                    let size = [1.0, 0.9, 0.62][pair as usize];
                    for way in 0..2u32 {
                        let around = pair as f32 * 1.35 + way as f32 * TAU / 2.0;
                        let around = around + even(&mut painter.random) * 0.3;
                        let far = stalk + if pair == 0 { 0.004 } else { 0.001 };
                        let from = [around.sin() * far, above + around.cos() * far];
                        let size = size * varied(&mut painter.random);
                        whole(painter, from, around, long * size);
                    }
                }
                return;
            }
            painter.wood([([0.0, 0.0], thin), ([0.0, PIECE], thin)]);
            for number in 0..(PIECE / node) as u32 {
                let from = (number as f32 + 0.5) * node;
                for way in [-1.0, 1.0f32] {
                    if painter.random.between(0.0, 1.0) < p("lost") {
                        continue;
                    }
                    let around = way * (p("lang") + even(&mut painter.random) * 14.0).to_radians();
                    let from = [around.sin() * stalk, from + around.cos() * stalk];
                    let size = varied(&mut painter.random);
                    whole(painter, from, around, long * size);
                }
            }
        }
        Unit::Grass => blades(recipe, tile, painter, above),
    }
}

/// Some blades that start close together. Each is as wide as in the lab.
fn blades(recipe: &Recipe, tile: usize, painter: &mut Painter, above: f32) {
    let p = |name| recipe.number(name);
    let light = fresh(recipe);
    // The last tile has dead ones, and models can only make them darker.
    let colors = if tile == TILES - 1 {
        [recipe.color("dead"); 2]
    } else {
        ["new", "old"].map(|name| recipe.color(name))
    };
    let side = painter.canvas.size;
    for blade in 0..BLADES {
        let random = &mut painter.random;
        let foot = (blade as f32 + 0.5) / BLADES as f32 - 0.5;
        let lean = foot * 0.06 + even(random) * 0.02;
        let long = p("tall") / 100.0 * (1.0 - p("lvar") * 0.75 * random.between(0.0, 1.0));
        let wide = p("blade") / 1000.0 * random.between(0.8, 1.3);
        let color = blend(colors[0], colors[1], random.between(0.0, 1.0));
        let color = [0, 1, 2].map(|part| color[part].min(light[part].max(colors[0][part])));
        for y in 0..side[1] {
            let far = (y as f32 + 0.5) / painter.scale[1] - above;
            let part = far / long;
            if !(0.0..1.0).contains(&part) {
                continue;
            }
            let middle = painter.middle
                + (foot * 0.05 + lean * part + 0.02 * foot * part * part) * painter.scale[0];
            // Never thinner than a pixel, or most of it would be gone.
            let half = wide / 2.0 * (1.0 - part.powi(3)).powf(0.8) * painter.scale[0];
            let half = half.max(0.55);
            for x in (middle - half).round() as i32..(middle + half).round() as i32 {
                if (0..side[0] as i32).contains(&x) {
                    let across = (x as f32 + 0.5 - middle) / half;
                    let dark = 1.0 - 0.22 * p("groove") * (1.0 - across.abs());
                    let index = y * side[0] + x as usize;
                    let color = color.map(|part| part * dark * mix(0.75, 1.0, step(0.0, 0.3, far)));
                    painter.canvas.dot(index, color, [0.0; 2]);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Models

/// Where a card is: the end of its stalk, which way its tip points, and its upper side.
struct Place {
    at: Vector,
    towards: Vector,
    up: Vector,
    /// Compared to the picture.
    size: f32,
    color: [u8; 3],
    sky: f32,
    tile: usize,
}

/// Cards of the simpler model at most.
const FAR: usize = 64;

fn place_on(tile: usize, [x, y]: [f32; 2]) -> [f32; 2] {
    // A little inside, so that no neighbour shows at the edge.
    let at = [x, y].map(|at| mix(0.006, 0.994, at * 0.5 + 0.5));
    [
        ((tile % 2) as f32 + at[0]) / 2.0,
        ((tile / 2) as f32 + at[1]) / 2.0,
    ]
}

impl Place {
    /// `pieces` along it, or 0 for a shallow roof of four triangles. `curl` is how far its tip
    /// hangs, in its lengths, and `fold` how steep both halves are.
    fn add(&self, mesh: &mut TreeMesh, frame: &Frame, pieces: u32, is_folded: bool, bends: Bends) {
        let side = cross(self.towards, self.up);
        let first = mesh.vertices.len() as u32;
        let long = (frame.middle[1] + frame.half[1]).max(frame.half[1]);
        let mut corner = |x: f32, y: f32, more: f32| {
            let across = (frame.middle[0] + x * frame.half[0]) * self.size;
            let along = (frame.middle[1] + y * frame.half[1]) * self.size;
            let part = along / (long * self.size);
            // Its tip hangs, and both sides rise from the middle or hang from it.
            let up = -bends.curl * 0.4 * part * along.abs() + bends.fold * across.abs() + more;
            let place = add(self.at, self.towards, along);
            let mut place = add(add(place, side, across), self.up, up);
            place[1] = place[1].max(0.006);
            let normal = add(self.up, self.towards, bends.curl * 0.8 * part);
            let tilt = if is_folded || pieces == 0 {
                -bends.fold * x
            } else {
                0.0
            };
            mesh.vertices.push(TreeVertex {
                position: place,
                normal: unit(add(normal, side, tilt)),
                open_sky: self.sky,
                color: self.color,
                material: 0,
                uv: place_on(self.tile, [x, y]),
                along_branch: 0.1,
                moment: moment(self.at),
            });
        };
        if pieces == 0 {
            for [x, y] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                corner(x, y, 0.0);
            }
            corner(0.0, 0.0, 0.0);
            for side in 0..4 {
                mesh.indices
                    .extend([side, (side + 1) % 4, 4].map(|corner| first + corner));
            }
            return;
        }
        let columns: &[f32] = if is_folded {
            &[-1.0, 0.0, 1.0]
        } else {
            &[-1.0, 1.0]
        };
        let wide = columns.len() as u32;
        for piece in 0..=pieces {
            for x in columns {
                corner(*x, piece as f32 / pieces as f32 * 2.0 - 1.0, 0.0);
            }
        }
        for piece in 0..pieces {
            for column in 0..wide - 1 {
                let from = first + piece * wide + column;
                mesh.indices.extend([
                    from,
                    from + 1,
                    from + wide + 1,
                    from,
                    from + wide + 1,
                    from + wide,
                ]);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Bends {
    curl: f32,
    fold: f32,
}

/// Flat strips along a stem, because nobody sees that such thin ones aren't round.
fn stalk(mesh: &mut TreeMesh, stem: &Stem, pieces: usize, color: [u8; 3]) {
    let last = stem.path.len() - 1;
    let pieces = pieces.min(last);
    let from = stem.path[0].0;
    let heading = (from[0] * 91.0 + from[2] * 57.0).sin() * 3.0;
    let end = unit(add(stem.path[last].0, from, -1.0));
    let across = square([heading.cos(), 0.0, heading.sin()], end);
    let first = mesh.vertices.len() as u32;
    for piece in 0..=pieces {
        let (at, radius) = stem.path[piece * last / pieces];
        for side in [-1.0, 1.0] {
            mesh.vertices.push(TreeVertex {
                position: add(at, across, side * radius),
                normal: [0.0, 1.0, 0.0],
                open_sky: mix(0.7, 1.0, piece as f32 / pieces as f32),
                color,
                material: Picture::Bark as u8,
                uv: [0.1 + side * 0.01, 0.1 + piece as f32 * 0.05],
                along_branch: 0.05,
                moment: moment(from),
            });
        }
    }
    for piece in 0..pieces as u32 {
        let from = first + piece * 2;
        mesh.indices
            .extend([from, from + 1, from + 3, from, from + 3, from + 2]);
    }
}

/// The way a stem goes at one of its places.
fn ahead(stem: &Stem, index: usize) -> Vector {
    let from = index.max(1);
    unit(add(stem.path[from].0, stem.path[from - 1].0, -1.0))
}

/// Every card of a plant.
fn places(herb: &Herb, grown: &Grown, random: &mut Random) -> Vec<Place> {
    let recipe = &herb.recipe;
    let p = |name| recipe.number(name);
    let long = p("llong") / 100.0;
    let most = fresh(recipe);
    if let Unit::Leaf(..) = herb.unit {
        let place = |leaf: &crate::shrubs::Leaf| Place {
            at: leaf.at,
            towards: leaf.towards,
            up: leaf.up,
            size: leaf.long / long,
            color: tint(leaf.color, most),
            sky: open_sky(leaf.below),
            tile: 0,
        };
        let mut all: Vec<_> = grown.leaves.iter().map(place).collect();
        for place in &mut all {
            place.tile = random.below(TILES as i32) as usize;
        }
        return all;
    }
    // The colour of all leaves on a stem.
    let mut sums = vec![([0.0f32; 3], 0.0f32); grown.stems.len()];
    for leaf in &grown.leaves {
        let sum = &mut sums[leaf.stem];
        *sum = (add(sum.0, leaf.color, 1.0), sum.1 + 1.0);
    }
    let layers = layers(grown);
    let mut all = Vec::new();
    for (number, stem) in grown.stems.iter().enumerate() {
        let last = stem.path.len() - 1;
        let (sum, count) = sums[number];
        let color = |random: &mut Random| {
            let shade = random.between(0.92, 1.06) / count.max(1.0);
            tint(sum.map(|part| part * shade), most)
        };
        // Which way is up for a ring: partly along the stem, and partly to the light.
        let ring = |at: usize, tile: usize, color: [u8; 3], random: &mut Random| {
            let up = unit(add(
                scaled(ahead(stem, at), 1.0 - p("light")),
                [0.0, 1.0, 0.0],
                p("light"),
            ));
            let any = [even(random), 0.0, even(random)];
            Place {
                at: stem.path[at].0,
                towards: square(any, up),
                up,
                size: 1.0 + even(random) * p("llvar") * 0.4,
                color,
                sky: open_sky(layers[number]) * mix(0.75, 1.0, at as f32 / last as f32),
                tile,
            }
        };
        match herb.unit {
            Unit::Ring(side) => {
                let own = color(random);
                all.push(ring(
                    last,
                    random.below(if side == 0 { 4 } else { 2 }) as usize,
                    own,
                    random,
                ));
                for index in 1..last {
                    if side > 0 && index as f32 / last as f32 >= p("bare") / 100.0 {
                        // Older leaves are darker.
                        let own = own.map(|part| (f32::from(part) * 0.85) as u8);
                        all.push(ring(index, 2 + random.below(2) as usize, own, random));
                    }
                }
            }
            Unit::Creeping if stem.order > 0 => {
                let own = color(random);
                all.push(ring(last, random.below(2) as usize, own, random));
            }
            Unit::Creeping => {
                let node = p("node") / 100.0;
                let nodes = (PIECE / node) as usize;
                for from in (0..last).step_by(nodes) {
                    let to = (from + nodes).min(last);
                    let way = add(stem.path[to].0, stem.path[from].0, -1.0);
                    let part = length(way) / PIECE;
                    if part < 0.5 {
                        continue;
                    }
                    let at = stem.path[from].0;
                    let towards = unit([way[0], 0.0, way[2]]);
                    all.push(Place {
                        at: [at[0], 0.014 + 0.008 * random.between(0.0, 1.0), at[2]],
                        towards,
                        up: square([even(random) * 0.15, 1.0, even(random) * 0.15], towards),
                        size: part,
                        color: color(random),
                        sky: 0.8,
                        tile: 2 + random.below(2) as usize,
                    });
                }
            }
            _ => {}
        }
    }
    all
}

/// A card that follows a blade of grass, with some more beside it.
fn tuft(
    mesh: &mut TreeMesh,
    stem: &Stem,
    frame: &Frame,
    pieces: usize,
    wider: f32,
    tile: usize,
    color: [u8; 3],
) {
    let last = stem.path.len() - 1;
    let first = mesh.vertices.len() as u32;
    let across = {
        let way = add(stem.path[last].0, stem.path[0].0, -1.0);
        unit(cross(way, [0.0, 1.0, 0.0]))
    };
    for piece in 0..=pieces {
        let part = piece as f32 / pieces as f32;
        let at = part * last as f32;
        let index = (at as usize).min(last - 1);
        let middle = crate::shrubs::between(
            stem.path[index].0,
            stem.path[index + 1].0,
            at - index as f32,
        );
        for side in [-1.0, 1.0] {
            let place = add(middle, across, side * frame.half[0] * wider);
            mesh.vertices.push(TreeVertex {
                position: [place[0], place[1].max(0.005), place[2]],
                normal: unit(add(
                    cross(across, ahead(stem, index + 1)),
                    [0.0, 1.0, 0.0],
                    1.0,
                )),
                open_sky: mix(0.55, 1.0, part),
                color,
                material: Picture::Beargrass as u8,
                uv: place_on(tile, [side, part * 2.0 - 1.0]),
                along_branch: part * 0.3,
                moment: moment(stem.path[last].0),
            });
        }
    }
    for piece in 0..pieces as u32 {
        let from = first + piece * 2;
        mesh.indices
            .extend([from, from + 1, from + 3, from, from + 3, from + 2]);
    }
}

fn model(seed: u64, herb: &Herb) -> TreeShape {
    let recipe = &herb.recipe;
    let p = |name| recipe.number(name);
    let grown = herb.grow(seed);
    let sheet = sheet(herb);
    if herb.unit == Unit::Grass {
        return both(|mesh, near| {
            let mut random = Random(seed + 1);
            // Each card stands for as many blades as its picture has.
            let every = if near { BLADES } else { BLADES * 2 };
            for stem in grown.stems.iter().step_by(every) {
                let tile = if stem.is_dead {
                    TILES - 1
                } else {
                    random.below(3) as usize
                };
                let shade = random.between(0.85, 1.0) * 255.0;
                let (pieces, wider) = if near { (7, 1.0) } else { (2, 1.6) };
                tuft(
                    mesh,
                    stem,
                    &sheet.frames[tile / 2],
                    pieces,
                    wider,
                    tile,
                    [shade as u8; 3],
                );
            }
        });
    }
    // The picture of bark reflects about a sixth of the light.
    let twig: Color = recipe.color("twig").map(|part| part * 6.0);
    let twig = ferns::root(twig).map(|part| part.min(255.0) as u8);
    let bends = Bends {
        curl: p("curl") + p("ldrop"),
        fold: if herb.unit == WHOLE || matches!(herb.unit, Unit::Ring(_)) {
            -0.12
        } else {
            p("fold")
        },
    };
    both(|mesh, near| {
        let places = places(herb, &grown, &mut Random(seed + 1));
        // Fewer are larger, to cover as much.
        let every = if near { 1 } else { places.len().div_ceil(FAR) };
        let larger = (every as f32).sqrt().min(2.25);
        for place in places.iter().step_by(every) {
            let first = mesh.vertices.len();
            let place = Place {
                size: place.size * larger,
                ..*place
            };
            let frame = &sheet.frames[place.tile / 2];
            let is_piece = herb.unit == Unit::Creeping && place.tile > 1;
            match herb.unit {
                Unit::Leaf(pieces, is_folded) if near => {
                    place.add(mesh, frame, pieces, is_folded, bends);
                }
                Unit::Ring(_) if near => place.add(mesh, frame, 0, false, bends),
                Unit::Creeping if near && !is_piece => place.add(mesh, frame, 0, false, bends),
                _ => place.add(mesh, frame, 1, false, Bends { fold: 0.0, ..bends }),
            }
            for vertex in &mut mesh.vertices[first..] {
                vertex.material = herb.picture as u8;
            }
        }
        if near && herb.unit != Unit::Creeping {
            for stem in &grown.stems {
                let pieces = match herb.unit {
                    Unit::Leaf(1, _) if p("creep") > 0.5 => 6,
                    Unit::Leaf(1, _) => 4,
                    Unit::Ring(5) => 2,
                    _ => 1,
                };
                stalk(mesh, stem, pieces, twig);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::huckleberry::tests::leaf_area;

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

    /// Otherwise patches would look like round mats, and could not grow into each other.
    #[test]
    fn creeping_plants_thin_out_towards_an_uneven_edge() {
        let creeping = [
            &TWINFLOWER,
            &BUNCHBERRY,
            &VANILLA_LEAF,
            &OXALIS,
            &GOLDTHREAD,
            &INSIDE_OUT,
            &FOAMFLOWER,
            &PRINCES_PINE,
            &BEADLILY,
            &VIOLET,
            &SOLOMONS_SEAL,
            &BLACKBERRY,
        ];
        for herb in creeping {
            let number = herb.picture as u8;
            let mut counts = [0.0f32; 2];
            for seed in 0..20 {
                let grown = herb.grow(seed);
                let places: Vec<_> = grown.leaves.iter().map(|leaf| leaf.at).collect();
                let far = |at: &Vector| at[0].hypot(at[2]);
                let reach = places.iter().map(far).fold(0.0, f32::max);
                for at in &places {
                    counts[usize::from(far(at) > reach / 2.0)] += 1.0;
                }
                // How far it reaches in each of eight directions.
                let mut edge = [0.0f32; 8];
                for at in &places {
                    let side = ((at[2].atan2(at[0]) / TAU + 1.0) * 8.0) as usize % 8;
                    edge[side] = edge[side].max(far(at));
                }
                let low = edge.iter().copied().fold(f32::MAX, f32::min);
                let high = edge.iter().copied().fold(0.0, f32::max);
                assert!(high - low > 0.06, "{number}: {edge:?}");
            }
            // The outer ring is three times as large as the inner circle.
            let denser = counts[0] / (counts[1] / 3.0);
            println!("{number}: {denser:.2} times as dense inside");
            assert!(denser > 1.3, "{number}: {denser}");
        }
    }

    /// How high and wide each is in the lab with its usual recipe, in metres: from the lab's own
    /// numbers for one plant.
    #[test]
    fn plants_are_as_large_as_in_the_lab() {
        let lab = [
            (&TWINFLOWER, 0.095, 0.95),
            (&BUNCHBERRY, 0.129, 0.63),
            (&VANILLA_LEAF, 0.263, 0.80),
            (&OXALIS, 0.128, 0.64),
            (&GOLDTHREAD, 0.106, 0.61),
            (&INSIDE_OUT, 0.329, 0.75),
            (&FOAMFLOWER, 0.137, 0.60),
            (&TRILLIUM, 0.253, 0.25),
            (&PRINCES_PINE, 0.221, 0.54),
            (&BEADLILY, 0.141, 0.63),
            (&VIOLET, 0.062, 0.47),
            (&SOLOMONS_SEAL, 0.379, 0.90),
            (&BLACKBERRY, 0.062, 1.20),
            (&BEARGRASS, 0.382, 0.64),
        ];
        for (herb, high, wide) in lab {
            let shape = model(5, herb);
            let size = [shape.height / high, shape.radius / wide];
            let number = herb.picture as u8;
            assert!(
                size.iter().all(|size| (0.65..1.4).contains(size)),
                "{number}: {size:?}"
            );
            // Far ones have about as much leaf, or patches would change with distance.
            let sheet = &sheet(herb).picture;
            let area = [0, 1].map(|mesh| leaf_area(&shape.meshes[mesh], number, sheet, [SIDE; 2]));
            println!("{number}: {size:.2?} {area:.3?}");
            assert!(
                (0.7..1.4).contains(&(area[1] / area[0])),
                "{number}: {area:?}"
            );
        }
    }
}
