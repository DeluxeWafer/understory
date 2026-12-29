//! Red huckleberry for the game, from the recipe of the plant lab. It grows as salal does, in
//! shrubs.rs, but has about 10,000 leaves of 1.7 cm in two rows along thin branches. Drawn as
//! leaves of their own, each would soon be smaller than a pixel. So close to the camera, strips
//! with leafy twigs follow the branches, and from further away one card is a whole branch.

use game::Random;
use render::{GROWN_BARK, TreeMesh, TreeShape, TreeVertex};

use crate::{
    ferns::{LARGE, Recipe, even},
    floor::{both, scaled, tube},
    floor_images::{Color, Picture, step},
    shrubs::{
        Canvas, Grown, Leaf, LeafLook, Spot, Stem, between, grow, moment, open_sky, square, tint,
        wood,
    },
    tree_images::{Image, SIDE, blend, mix},
    trees::{Vector, add, cross, length, unit},
};

macro_rules! recipe {
    ($name:literal) => {
        Recipe(include_str!(concat!(
            "../../plant_lab/recipes/red_huckleberry",
            $name,
            ".json"
        )))
    };
}

/// In the order of `kind::RED_HUCKLEBERRIES` in the game's floor.rs. All share their pictures.
pub const FORMS: [Recipe; 2] = [recipe!(""), recipe!("_young")];
const USUAL: &Recipe = &FORMS[0];

/// Which of the large pictures it is: they come after those of salal.
const TWIGS: u8 = GROWN_BARK + 8;
/// How many pieces of twigs are above each other in it. The first ones are tips.
const TILES: usize = 4;
const TIPS: usize = 2;
/// A place on a twig is counted in nodes: one leaf is at each, left at even ones and right at
/// odd ones. A piece is this long, and continues in the next one.
const NODES: f32 = 16.0;
/// Where a piece begins on the left, between two leaves of that side. On the right it is one
/// node further, so that neither side cuts through a leaf.
const FIRST: f32 = -1.0;
/// So a tile has room for one node more.
const SPAN: f32 = NODES + 1.0;
/// The last node of a tip, and where the leaf at its end is over.
const LAST: f32 = 12.0;
const END: f32 = 14.0;
/// The leaf of [`TWIGS`] that single leaves show: its tile and node. It is on the right.
const SINGLE: (usize, i32) = (2, 7);
/// How far a card for a whole branch reaches to each side, and past its tip, in its lengths.
const BRANCH_HALF: f32 = 0.30;
const BRANCH_LONG: f32 = 1.05;

/// The lightest colour of its leaves.
fn fresh() -> Color {
    let [new, old] = ["new", "old"].map(|name| USUAL.color(name));
    [0, 1, 2].map(|part| new[part].max(old[part]))
}

/// How long the branch in [`picture`] is, in metres.
fn usual_branch() -> f32 {
    let p = |name| USUAL.number(name);
    p("tall") / 100.0 * p("blong") * 0.85
}

/// How far leaves reach to each side of a twig, and how far apart nodes are, in metres.
pub fn sizes(recipe: &Recipe) -> [f32; 2] {
    let p = |name| recipe.number(name);
    [
        p("llong") * 1.18 / 100.0 + p("lstalk") / 1000.0,
        p("node") / 100.0,
    ]
}

// ---------------------------------------------------------------- pictures

/// Draws twigs into a picture. Places are in metres.
pub struct Painter<'a> {
    pub canvas: &'a mut Canvas,
    pub recipe: &'a Recipe,
    pub random: Random,
    /// Where its x axis is, in pixels.
    pub middle: f32,
    /// Pixels for each metre, to the right and down.
    pub scale: [f32; 2],
    pub rows: [usize; 2],
}

impl Painter<'_> {
    fn pixel(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            self.middle + x * self.scale[0],
            self.rows[0] as f32 + y * self.scale[1],
        ]
    }

    /// `angle` is 0 for down and positive to the right.
    pub fn leaf(&mut self, from: [f32; 2], angle: f32, size: f32) {
        let recipe = self.recipe;
        let p = |name| recipe.number(name);
        let random = &mut self.random;
        let long = p("llong") / 100.0 * size * (1.0 + even(random) * p("llvar") * 0.6);
        let angle = angle + even(random) * 0.12;
        let stalk = p("lstalk") / 1000.0;
        let look = LeafLook::new(recipe, random, true);
        let tilt = [0; 2].map(|_| even(random) * 0.3);
        let light = random.between(0.8, 1.0);
        let spot = Spot {
            from: self.pixel([from[0] + angle.sin() * stalk, from[1] + angle.cos() * stalk]),
            angle,
            scale: self.scale.map(|scale| scale * long),
            light,
            tilt,
            rows: self.rows,
        };
        self.canvas.leaf(&look, &spot);
    }

    /// A round piece of wood. Both ends have a place and half of a thickness.
    pub fn wood(&mut self, [(a, thick), (b, thin)]: [([f32; 2], f32); 2]) {
        let color = self.recipe.color("twig");
        let ahead = [b[0] - a[0], b[1] - a[1]];
        let long = ahead[0].hypot(ahead[1]);
        let ahead = ahead.map(|part| part / long);
        let (from, to) = (self.pixel(a), self.pixel(b));
        let more = self.scale[0].max(self.scale[1]) * thick + 1.0;
        let range = |axis: usize, low: usize, high: usize| {
            let first = (from[axis].min(to[axis]) - more).max(low as f32) as usize;
            first..((from[axis].max(to[axis]) + more).max(0.0) as usize).min(high)
        };
        for y in range(1, self.rows[0], self.rows[1]) {
            for x in range(0, 0, self.canvas.size[0]) {
                let right = (x as f32 + 0.5 - self.middle) / self.scale[0] - a[0];
                let down = (y as f32 + 0.5 - self.rows[0] as f32) / self.scale[1] - a[1];
                let along = right * ahead[0] + down * ahead[1];
                let beside = right * ahead[1] - down * ahead[0];
                let radius = mix(thick, thin, (along / long).clamp(0.0, 1.0));
                // Never thinner than a pixel.
                let radius = radius.max(0.6 / self.scale[0]);
                if (0.0..=long).contains(&along) && beside.abs() < radius {
                    let part = (beside / radius).clamp(-0.8, 0.8);
                    let lean = part / (1.0 - part * part).sqrt();
                    let slope = [lean * ahead[1], -lean * ahead[0]];
                    self.canvas.dot(y * self.canvas.size[0] + x, color, slope);
                }
            }
        }
    }
}

/// For close ones: four pieces of twigs, and the normal map.
pub fn large_pictures() -> Vec<Image> {
    let p = |name| USUAL.number(name);
    let mut canvas = Canvas::new(LARGE, 0.4, USUAL, fresh());
    let [half, node] = sizes(USUAL);
    let side = LARGE[1] / TILES;
    let bend = node * (p("zig").to_radians() / 2.0).tan() / 2.0;
    let thin = p("s1") / 2000.0;
    for tile in 0..TILES {
        let mut painter = Painter {
            canvas: &mut canvas,
            recipe: USUAL,
            middle: LARGE[0] as f32 / 2.0,
            random: Random(740 + tile as u64),
            scale: [LARGE[0] as f32 / 2.0 / half, side as f32 / (SPAN * node)],
            rows: [tile * side, (tile + 1) * side],
        };
        let is_tip = tile < TIPS;
        // From one node before the first to one after the last, to go on in the next piece.
        let last = if is_tip { LAST as i32 } else { NODES as i32 };
        let place = |number: i32| {
            let way = if number.rem_euclid(2) == 0 { -1.0 } else { 1.0 };
            ([way * bend, (number as f32 - FIRST) * node], way)
        };
        let radius = |number: i32| {
            let part = (number as f32 / LAST).clamp(0.0, 1.0);
            thin * if is_tip { mix(1.3, 0.7, part) } else { 1.3 }
        };
        for number in -1..=last {
            if number < last || !is_tip {
                let ends = [number, number + 1].map(|at| (place(at).0, radius(at)));
                painter.wood(ends);
            }
        }
        for number in 0..=last {
            let (at, way) = place(number);
            let is_lost = painter.random.between(0.0, 1.0) < p("lost");
            if is_lost && (tile, number) != SINGLE {
                continue;
            }
            let size = if is_tip {
                mix(1.0, 0.72, step(8.0, 13.0, number as f32))
            } else {
                1.0
            };
            painter.leaf(at, way * p("lang").to_radians(), size);
        }
        if is_tip {
            painter.leaf(place(last).0, 0.0, 0.7);
        }
    }
    vec![canvas.picture, canvas.slopes]
}

/// A whole branch with its twigs from above, for those that are not close.
pub fn picture() -> Image {
    let p = |name| USUAL.number(name);
    let mut canvas = Canvas::new([SIDE; 2], 1.0, USUAL, fresh());
    let long = usual_branch();
    let node = p("node") / 100.0;
    let thin = p("s1") / 2000.0;
    let side = SIDE as f32;
    let mut painter = Painter {
        canvas: &mut canvas,
        recipe: USUAL,
        middle: side / 2.0,
        random: Random(745),
        scale: [
            side / 2.0 / (BRANCH_HALF * long),
            side / (BRANCH_LONG * long),
        ],
        rows: [0, SIDE],
    };
    let mut twig = |from: [f32; 2], angle: f32, long: f32, node: f32, thick: f32| {
        let at = |far: f32| [from[0] + angle.sin() * far, from[1] + angle.cos() * far];
        painter.wood([(from, thick), (at(long), thin)]);
        let count = (long / node).round().max(2.0) as usize;
        for index in 0..count {
            let along = (index + 1) as f32 / count as f32;
            let way = if index % 2 == 0 { -1.0 } else { 1.0 };
            if painter.random.between(0.0, 1.0) >= p("lost") {
                let size = mix(1.0, 0.72, step(0.8, 1.0, along));
                painter.leaf(at(along * long), angle + way * p("lang").to_radians(), size);
            }
        }
        painter.leaf(at(long), angle, 0.7);
    };
    let many = (p("bcount") * 0.55).round();
    for number in 0..many as usize {
        // As in `Shrub::shoot`.
        let part = (number as f32 + 0.5) / many;
        let along = mix(0.15, 0.96, part.powf(1.0 / (1.0 + p("dense"))));
        let from = p("bfrom") / 100.0;
        let shorter = mix(1.15, 0.55, (along - from) / (1.001 - from));
        let way = if number % 2 == 0 { -1.0 } else { 1.0 };
        twig(
            [0.0, along * long],
            way * p("bang").to_radians(),
            long * p("blong") * shorter,
            node * 0.85,
            thin * 1.2,
        );
    }
    twig([0.0; 2], 0.0, long, node, thin * 2.0);
    canvas.picture
}

// ---------------------------------------------------------------- models

/// Reading a recipe takes long.
struct Look {
    half: f32,
    node: f32,
    long: f32,
    /// How far leaves hang below their branch, as an angle.
    hangs: f32,
    bare: f32,
    greens: [Color; 2],
    fresh: Color,
}

impl Look {
    fn new(recipe: &Recipe) -> Self {
        let [half, node] = sizes(recipe);
        let p = |name| recipe.number(name);
        Self {
            half,
            node,
            long: p("llong") / 100.0,
            // Half of how much they curl is what the middle of a leaf shows.
            hangs: p("ldrop") * 0.55 + p("curl") * 0.45,
            bare: p("bare") / 100.0 * 0.25,
            greens: ["new", "old"].map(|name| recipe.color(name)),
            fresh: fresh(),
        }
    }

    /// The colour of leaves at a place along a branch, from 0 to 1: the youngest are at its tip.
    fn tint(&self, along: f32, light: f32) -> [u8; 3] {
        let age = 1.0 - 0.85 * step(0.68, 1.08, along);
        let color = blend(self.greens[0], self.greens[1], age);
        tint(color.map(|part| part * light), self.fresh)
    }
}

/// A place on a branch, counted in its nodes. Goes on straight past its end.
fn along(stem: &Stem, at: f32) -> Vector {
    let last = stem.path.len() - 1;
    let index = (at.max(0.0) as usize).min(last - 1);
    let part = at.max(0.0) - index as f32;
    between(stem.path[index].0, stem.path[index + 1].0, part)
}

/// All of a picture for a strip, see [`Half::across`].
pub const WHOLE: [f32; 2] = [0.5, 0.499];

/// One half of a strip, on one side of a branch.
pub struct Half {
    pub ends: [Vector; 2],
    pub up: Vector,
    /// -1 for left and 1 for right.
    pub way: f32,
    pub wide: f32,
    /// How far it hangs down, as an angle.
    pub hangs: f32,
    pub material: u8,
    /// Where its middle is in the picture, and how far its edge is away.
    pub across: [f32; 2],
    /// Where its ends are in the picture.
    pub down: [f32; 2],
    pub colors: [[u8; 3]; 2],
    pub open_sky: f32,
}

impl Half {
    pub fn add(&self, mesh: &mut TreeMesh) {
        let ahead = unit(add(self.ends[1], self.ends[0], -1.0));
        let up = square(self.up, ahead);
        let out = scaled(cross(ahead, up), self.way);
        let (sin, cos) = self.hangs.sin_cos();
        let normal = add(scaled(up, cos), out, sin);
        let edge = add(scaled(out, cos), up, -sin);
        let first = mesh.vertices.len() as u32;
        for corner in 0..4 {
            let [end, far] = [corner >> 1, corner & 1];
            let at = self.ends[end];
            mesh.vertices.push(TreeVertex {
                position: add(at, edge, self.wide * far as f32),
                normal,
                open_sky: self.open_sky,
                color: self.colors[end],
                material: self.material,
                uv: [
                    self.across[0] + self.way * self.across[1] * far as f32,
                    self.down[end],
                ],
                along_branch: at[1].max(0.0) * 0.5,
                moment: moment(at),
            });
        }
        let corners = if self.way > 0.0 {
            [0, 1, 3, 0, 3, 2]
        } else {
            [0, 3, 1, 0, 2, 3]
        };
        mesh.indices
            .extend(corners.map(|corner: u32| first + corner));
    }
}

/// Pieces of twigs along a branch, from its tip back to where its leaves begin.
fn strips(mesh: &mut TreeMesh, stem: &Stem, look: &Look, below: f32, random: &mut Random) {
    let count = (stem.path.len() - 1) as f32;
    let bare = look.bare / stem.order as f32 * count;
    let light = random.between(0.9, 1.1);
    let mut is_tip = true;
    // Which node of the branch is at 0 in the picture.
    let mut offset = count - LAST;
    while offset + NODES + FIRST > bare {
        let kinds = if is_tip { [0, TIPS] } else { [TIPS, TILES] };
        let tile = kinds[0] + random.below((kinds[1] - kinds[0]) as i32) as usize;
        // Only whole pairs are left out, or left and right would be swapped.
        let start = (((bare - offset - FIRST) / 2.0).round() * 2.0 + FIRST).max(FIRST);
        for way in [-1.0, 1.0] {
            let later = f32::from(way > 0.0);
            let end = if is_tip { END } else { NODES + FIRST + later };
            let ends = [start + later, end];
            if ends[1] - ends[0] < 0.5 {
                continue;
            }
            Half {
                ends: ends.map(|at| along(stem, offset + at)),
                up: stem.up,
                way,
                wide: look.half,
                hangs: look.hangs + even(random) * 0.25,
                material: TWIGS,
                across: WHOLE,
                down: ends.map(|at| {
                    let part = (at - FIRST) / SPAN;
                    (tile as f32 + part.clamp(0.002, 0.998)) / TILES as f32
                }),
                colors: ends.map(|at| look.tint((offset + at) / count, light)),
                open_sky: open_sky(below),
            }
            .add(mesh);
        }
        offset -= NODES;
        is_tip = false;
    }
}

/// One leaf, cut out of the picture of twigs.
fn single(mesh: &mut TreeMesh, leaf: &Leaf, look: &Look) {
    let size = leaf.long / look.long;
    // In the picture it points to the right, so what is down there is beside it.
    let beside = cross(leaf.up, leaf.towards);
    let first = mesh.vertices.len() as u32;
    for corner in 0..4 {
        let [down, far] = [corner >> 1, corner & 1].map(|side| side as f32);
        let at = add(leaf.at, leaf.towards, far * look.half * size);
        let at = add(at, beside, (down * 2.0 - 1.0) * look.node * size);
        let row = (SINGLE.1 as f32 + down * 2.0 - 1.0 - FIRST) / SPAN;
        mesh.vertices.push(TreeVertex {
            position: at,
            normal: leaf.up,
            open_sky: open_sky(leaf.below),
            color: tint(leaf.color, look.fresh),
            material: TWIGS,
            uv: [0.5 + 0.499 * far, (SINGLE.0 as f32 + row) / TILES as f32],
            along_branch: leaf.at[1].max(0.0) * 0.5,
            moment: moment(leaf.at),
        });
    }
    mesh.indices
        .extend([0, 1, 3, 0, 3, 2].map(|corner| first + corner));
}

/// How many layers of leaves are outside of each stem's own ones, on average.
pub fn layers(grown: &Grown) -> Vec<f32> {
    let mut sums = vec![[0.0f32; 2]; grown.stems.len()];
    for leaf in &grown.leaves {
        let sum = &mut sums[leaf.stem];
        *sum = [sum[0] + leaf.below, sum[1] + 1.0];
    }
    sums.into_iter()
        .map(|[sum, count]| sum / count.max(1.0))
        .collect()
}

pub fn red_huckleberry(recipe: &Recipe, seed: u64) -> TreeShape {
    let grown = grow(recipe, seed);
    let look = Look::new(recipe);
    let layers = layers(&grown);
    let usual = usual_branch();
    both(|mesh, near| {
        let mut random = Random(seed + 1);
        for (stem, below) in grown.stems.iter().zip(&layers) {
            let last = stem.path.len() - 1;
            let (pieces, sides) = match (near, stem.order) {
                (true, 0) => (6, 5),
                (true, 1) => (2, 3),
                (false, 0) => (2, 3),
                _ => (0, 0),
            };
            if pieces > 0 {
                let pieces = pieces.min(last);
                let path: Vec<_> = (0..=pieces)
                    .map(|piece| stem.path[piece * last / pieces])
                    .collect();
                tube(mesh, &path, sides, wood(recipe, stem));
            }
            if near && stem.order > 0 {
                strips(mesh, stem, &look, *below, &mut random);
            } else if stem.order == 1 {
                let ends = [stem.path[0].0, stem.path[last].0];
                let long = length(add(ends[1], ends[0], -1.0));
                let light = random.between(0.9, 1.1);
                // Shorter ones show only its tip, so that leaves keep their size.
                let shown = long.max(usual);
                let start = 1.0 - long / shown;
                for way in [-1.0, 1.0] {
                    Half {
                        ends,
                        up: stem.up,
                        way,
                        wide: BRANCH_HALF * shown,
                        // Its leaves hang and turn in all directions, which gives the flat
                        // card some height.
                        hangs: 0.15 + even(&mut random) * 0.35,
                        material: Picture::RedHuckleberry as u8,
                        across: WHOLE,
                        down: [start.max(0.002), 1.0].map(|at| at / BRANCH_LONG),
                        colors: [0.3, 0.9].map(|along| look.tint(along, light)),
                        open_sky: open_sky(*below),
                    }
                    .add(mesh);
                }
            }
        }
        if near {
            let on_stems = |leaf: &&Leaf| grown.stems[leaf.stem].order == 0;
            for leaf in grown.leaves.iter().filter(on_stems) {
                single(mesh, leaf, &look);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much leaf there is in a mesh, in square metres.
    fn leaf_area(mesh: &TreeMesh) -> f32 {
        let (large, small) = (large_pictures(), picture());
        let corner = |index: u32| mesh.vertices[index as usize];
        let triangles = mesh.indices.chunks(3);
        let areas = triangles.map(|triangle| {
            let [a, b, c] = [0, 1, 2].map(|at| corner(triangle[at]));
            let (image, size) = match a.material {
                TWIGS => (&large[0], LARGE),
                far if far == Picture::RedHuckleberry as u8 => (&small, [SIDE; 2]),
                _ => return 0.0,
            };
            let sides = [b, c].map(|other| add(other.position, a.position, -1.0));
            let area = length(cross(sides[0], sides[1])) / 2.0;
            const STEPS: usize = 24;
            let mut hits = [0; 2];
            for x in 0..STEPS {
                for y in 0..STEPS - x {
                    let [x, y] = [x, y].map(|at| (at as f32 + 0.33) / STEPS as f32);
                    let at = [0, 1].map(|axis| {
                        let uv = a.uv[axis]
                            + (b.uv[axis] - a.uv[axis]) * x
                            + (c.uv[axis] - a.uv[axis]) * y;
                        ((uv * size[axis] as f32) as usize).min(size[axis] - 1)
                    });
                    hits[0] += 1;
                    hits[1] += usize::from(image[at[1] * size[0] + at[0]][3] > 127);
                }
            }
            area * hits[1] as f32 / hits[0] as f32
        });
        areas.sum()
    }

    /// Heights are in centimetres, the average of twelve plants in the lab.
    #[test]
    fn it_is_as_large_as_in_the_lab_and_cheap() {
        for (recipe, expected, most) in [(&FORMS[0], 149.0, 9_000), (&FORMS[1], 57.0, 9_000)] {
            let shape = red_huckleberry(recipe, 105);
            let grown = grow(recipe, 105);
            let real: f32 = (grown.leaves.iter())
                .map(|leaf| leaf.long * leaf.long * recipe.number("lwid") * 0.7)
                .sum();
            let areas = [0, 1].map(|mesh| leaf_area(&shape.meshes[mesh]) / real);
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
            println!(
                "{high:.0} cm high, {wide:.0} wide, {} leaves with {real:.2} m2, {near} and {far} \
                 triangles with {areas:.2?} of that",
                grown.leaves.len()
            );
            assert!((high / expected - 1.0).abs() < 0.25, "{high} {expected}");
            assert!(near < most && far < 900, "{near} {far}");
            assert!(areas.iter().all(|area| (0.75..1.3).contains(area)));
        }
    }

    /// Ales wants branches to sag a little, and not to be parallel.
    #[test]
    fn branches_sag_and_differ() {
        let grown = grow(USUAL, 104);
        let falls: Vec<_> = (grown.stems.iter().filter(|stem| stem.order == 1))
            .map(|stem| {
                let last = stem.path.len() - 1;
                let rise = |from: usize, to: usize| {
                    let way = add(stem.path[to].0, stem.path[from].0, -1.0);
                    (way[1] / length(way)).asin().to_degrees()
                };
                [rise(0, last / 3), rise(last * 2 / 3, last)]
            })
            .collect();
        let mean = |end: usize| falls.iter().map(|fall| fall[end]).sum::<f32>();
        let mean = [0, 1].map(|end| mean(end) / falls.len() as f32);
        let spread = falls.iter().map(|fall| (fall[1] - mean[1]).powi(2));
        let spread = (spread.sum::<f32>() / falls.len() as f32).sqrt();
        println!(
            "from {:.1} to {:.1} degrees, give or take {spread:.1}",
            mean[0], mean[1]
        );
        // Evenly spread angles are on average 0.58 of the largest one away from the middle.
        let [sag, tilt] = ["sag", "tilt"].map(|name| USUAL.number(name));
        assert!(mean[1] < mean[0] - 0.4 * sag);
        assert!((0.35..0.8).contains(&(spread / tilt)));
    }

    #[test]
    fn pictures_know_how_much_leaves_shine() {
        let shine = USUAL.number("gloss");
        assert!(FORMS.iter().all(|form| form.number("gloss") == shine));
        let is_right = |pixel: &[u8; 4]| (f32::from(pixel[2]) / 255.0 - shine).abs() < 0.01;
        assert!(large_pictures()[1].iter().all(is_right));
    }

    /// Where strips are cut, on either side, only few pixels of leaves may be.
    #[test]
    fn strips_are_not_cut_through_leaves() {
        let picture = &large_pictures()[0];
        let [wide, tall] = [LARGE[0], LARGE[1] / TILES];
        let covered = |node: f32, right: bool| {
            let rows = (TIPS..TILES).map(|tile| {
                let down = (node - FIRST) / SPAN * tall as f32;
                tile * tall + (down as usize).clamp(1, tall - 2)
            });
            let columns = if right { wide / 2..wide } else { 0..wide / 2 };
            let solid = rows.flat_map(|row| columns.clone().map(move |x| row * wide + x));
            let solid = solid.filter(|at| picture[*at][3] > 127).count();
            solid as f32 / wide as f32
        };
        // At both ends of a piece, and through the middle of leaves to compare.
        let cut = [covered(7.0, false), covered(8.0, true)];
        let through = [covered(8.0, false), covered(7.0, true)];
        println!("{cut:.2?} and {through:.2?}");
        assert!((0..2).all(|side| cut[side] < through[side]));
    }
}
