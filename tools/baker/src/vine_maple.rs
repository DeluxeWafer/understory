//! Vine maple for the game, from the recipe of the plant lab. The game plants it as a small tree.
//! It grows as shrubs do, in shrubs.rs, with thousands of leaves like hands on thin, level twigs.
//! A card along each twig shows all of its leaves.

use game::Random;
use std::f32::consts::{PI, TAU};

use render::{Species, TreeMesh, TreeShape, TreeVertex};

use crate::{
    ferns::{Recipe, even},
    floor::{both, tube},
    floor_images::step,
    leaves::{fresh, whole},
    shrubs::{Canvas, Grown, Stem, between, grow, moment, open_sky, square, tint, wood},
    sprays::{Painter, layers},
    tree_images::{self, Image, Look, SIDE, mix},
    trees::{Material, Vector, add, cross, length, unit},
};

pub const USUAL: Recipe = Recipe(include_str!("../../plant_lab/recipes/vine_maple.json"));
/// The lower one first. Of 40 plants, two that are about as large as the lab's.
const SEEDS: [u64; 2] = [7, 32];
/// How much of a twig a picture shows, and how far it reaches to each side, in metres.
const LONG: f32 = 0.44;
const HALF: f32 = 0.11;
/// The end of a twig is this far from the edge of its picture.
const PAST: f32 = 0.08;

/// The share of leaves that are left at a place on a stem, from 0 to 1.
fn share(along: f32) -> f32 {
    let p = |name| USUAL.number(name);
    let gather = p("gather") * 1.1 * (1.0 - step(0.4, 1.0, along));
    (1.0 - p("lost")) * (1.0 - gather)
}

/// A piece of a twig from above, with its tip at the top or, for `is_tip` false, what comes
/// before that.
fn twig(is_tip: bool, seed: u64) -> Image {
    let p = |name| USUAL.number(name);
    let mut canvas = Canvas::new([SIDE; 2], 1.0, &USUAL, fresh(&USUAL));
    let side = SIDE as f32;
    let mut painter = Painter {
        canvas: &mut canvas,
        recipe: &USUAL,
        random: Random(seed),
        middle: side / 2.0,
        scale: [side / 2.0 / HALF, side / LONG],
        rows: [0, SIDE],
    };
    let thin = p("s1") / 2000.0;
    let first = if is_tip { PAST } else { 0.0 };
    painter.wood([([0.0, first], thin), ([0.0, LONG], thin * 1.6)]);
    let node = p("node") / 100.0 * 0.85;
    let (hold, long) = (p("hold") / 100.0, p("llong") / 100.0);
    let leaf = |painter: &mut Painter, from: f32, angle: f32, size: f32| {
        let size = size * (1.0 + even(&mut painter.random) * p("llvar") * 0.6);
        let end = [angle.sin() * hold * size, from + angle.cos() * hold * size];
        // Whole leaves only, or their other half would be missing.
        if end[1] < long * size * 0.8 || end[1] > LONG - long * size * 0.8 {
            return;
        }
        painter.wood([([0.0, from], 0.0006), (end, 0.0005)]);
        whole(painter, end, angle, long * size);
    };
    let count = ((LONG - first) / node) as u32;
    // From the oldest to the tip, whose leaves lie on top.
    for number in (0..count).rev() {
        let from = first + number as f32 * node;
        let along = if is_tip { 1.0 - from / LONG } else { 0.35 };
        for ring in 0..p("whorl") as u32 {
            if painter.random.between(0.0, 1.0) > share(along) {
                continue;
            }
            // One of three grows up or down, and lies over the twig or below it. The others are
            // at its sides.
            let turn = (p("lang") + even(&mut painter.random) * 25.0).to_radians();
            let way = if (number + ring).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let turn = if ring == 1 { turn * 0.4 } else { turn };
            // Down in the picture is back along the twig.
            let angle = PI - way * turn;
            let size = mix(1.0, 0.8, step(0.8, 1.0, along));
            leaf(&mut painter, from, angle, size);
        }
    }
    if is_tip {
        let top = p("top") as u32;
        for number in 0..top {
            let around = (number as f32 + 0.5) / top as f32 * TAU;
            leaf(&mut painter, first, around, 0.85);
        }
    }
    canvas.picture
}

/// A place so many metres before the end of a stem.
fn before_end(stem: &Stem, far: f32) -> Vector {
    let mut left = far;
    for pair in stem.path.windows(2).rev() {
        let long = length(add(pair[0].0, pair[1].0, -1.0));
        if left <= long {
            return between(pair[1].0, pair[0].0, left / long);
        }
        left -= long;
    }
    stem.path[0].0
}

/// One card, bent along the twig, from `ends[0]` metres before its end to `ends[1]`.
fn card(
    mesh: &mut TreeMesh,
    stem: &Stem,
    [start, end]: [f32; 2],
    (material, wider): (Material, f32),
    look: ([u8; 3], f32),
) {
    let first = mesh.vertices.len() as u32;
    let tip = before_end(stem, 0.0);
    let ahead = unit(add(tip, before_end(stem, end.max(0.05)), -1.0));
    let up = square(add(stem.up, [0.0, 1.0, 0.0], 1.0), ahead);
    let right = cross(ahead, up);
    let is_tip = material == Material::Twig;
    for row in 0..2 {
        let far = [start, end][row];
        let mut middle = before_end(stem, far);
        if is_tip && row == 0 {
            middle = add(middle, ahead, PAST);
        }
        let v = if is_tip {
            [0.0, (end + PAST) / LONG][row]
        } else {
            [0.0, (end - start) / LONG][row]
        };
        for way in [-1.0, 0.0, 1.0f32] {
            // Leaves hang a little to both sides.
            let place = add(middle, right, way * HALF * wider);
            let place = add(place, up, -way.abs() * HALF * 0.25);
            mesh.vertices.push(TreeVertex {
                position: [place[0], place[1].max(0.02), place[2]],
                normal: unit(add(up, right, way * 0.3)),
                open_sky: look.1,
                color: look.0,
                material: material as u8,
                uv: [0.5 + way * 0.499, v.clamp(0.002, 0.998)],
                along_branch: length(add(place, stem.path[0].0, -1.0)).min(1.0),
                moment: moment(stem.path[0].0),
            });
        }
    }
    for half in 0..2 {
        let corner = |at: u32| first + half + at;
        mesh.indices.extend([
            corner(0),
            corner(3),
            corner(1),
            corner(1),
            corner(3),
            corner(4),
        ]);
    }
}

fn long(stem: &Stem) -> f32 {
    let pairs = stem.path.windows(2);
    pairs
        .map(|pair| length(add(pair[1].0, pair[0].0, -1.0)))
        .sum()
}

fn shape(grown: &Grown, seed: u64) -> TreeShape {
    let layers = layers(grown);
    let mut sums = vec![([0.0f32; 3], 0.0f32); grown.stems.len()];
    for leaf in &grown.leaves {
        let sum = &mut sums[leaf.stem];
        *sum = (add(sum.0, leaf.color, 1.0), sum.1 + 1.0);
    }
    both(|mesh, near| {
        let mut random = Random(seed + 1);
        for (number, stem) in grown.stems.iter().enumerate() {
            let last = stem.path.len() - 1;
            let (pieces, sides) = match (near, stem.order) {
                (true, 0) => (14, 7),
                (true, 1) => (8, 4),
                (true, 2) => (3, 3),
                (false, 0) => (6, 4),
                (false, 1) => (3, 3),
                _ => (0, 0),
            };
            if pieces > 0 {
                let pieces = pieces.min(last);
                let path: Vec<_> = (0..=pieces)
                    .map(|piece| stem.path[piece * last / pieces])
                    .collect();
                let first = mesh.vertices.len();
                tube(mesh, &path, sides, wood(&USUAL, stem));
                let bark = if stem.order == 0 {
                    Material::OldBark
                } else {
                    Material::YoungBark
                };
                for vertex in &mut mesh.vertices[first..] {
                    vertex.material = bark as u8;
                    vertex.along_branch = if stem.order == 0 { 0.0 } else { 0.1 };
                }
            }
            let (color, count) = sums[number];
            if stem.order == 0 || stem.is_dead || count == 0.0 {
                continue;
            }
            // From further away, every second twig, twice as wide.
            let is_kept = near || stem.order < 3 || number % 2 == 0;
            if !is_kept {
                continue;
            }
            let wider = if near || stem.order < 3 { 1.0 } else { 1.6 };
            let shade = random.between(0.92, 1.05);
            let color = color.map(|part| part / count * shade);
            let look = (tint(color, fresh(&USUAL)), open_sky(layers[number]));
            let all = long(stem);
            let tip = all.min(LONG - PAST);
            card(mesh, stem, [0.0, tip], (Material::Twig, wider), look);
            let mut from = tip;
            while near && all * 0.9 - from > 0.15 {
                let to = (from + LONG).min(all * 0.9);
                card(mesh, stem, [from, to], (Material::OtherTwig, 1.0), look);
                from = to;
            }
        }
    })
}

pub fn shapes() -> Vec<TreeShape> {
    let all = SEEDS.map(|seed| shape(&grow(&USUAL, seed), seed));
    all.into()
}

/// The whole species, as the game reads it.
pub fn bake(look: &Look) -> Species {
    let mut images = tree_images::all(look);
    images[Material::Twig as usize] = twig(true, 840);
    images[Material::OtherTwig as usize] = twig(false, 841);
    // No model uses the others.
    images.truncate(Material::OtherTwig as usize + 1);
    Species {
        shapes: shapes(),
        images,
        image_side: SIDE,
        bark_size: [0; 2],
        barks: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{huckleberry::tests::leaf_area, veins::Hand};

    #[test]
    fn cards_show_as_much_leaf_as_the_lab_grows() {
        let picture = twig(true, 840);
        // How much of the square around it one leaf fills, from all of its lobes.
        let hand = Hand::new(&USUAL, |_| 0.0);
        let half = hand.half_angle as f32;
        let sectors = (0..hand.longs.len()).flat_map(|lobe| {
            let hand = &hand;
            (0..20).map(move |part| hand.edge(lobe, (f64::from(part) + 0.5) / 10.0 - 1.0) as f32)
        });
        let one = sectors.map(|far| far * far * half / 20.0).sum::<f32>();
        for seed in SEEDS {
            let grown = grow(&USUAL, seed);
            let shape = shape(&grown, seed);
            let real = grown
                .leaves
                .iter()
                .map(|leaf| leaf.long * leaf.long * one)
                .sum::<f32>();
            let area = [0, 1].map(|mesh| {
                leaf_area(
                    &shape.meshes[mesh],
                    Material::Twig as u8,
                    &picture,
                    [SIDE; 2],
                )
            });
            let count = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            println!(
                "{real:.2} and {area:.2?} square metres, {count:?} triangles, {:.2} high, {:.2}",
                shape.height, shape.radius
            );
            // Leaves of a twig hide each other in part, as they do from above in the lab.
            assert!((0.5..1.2).contains(&(area[0] / real)), "{real} {area:?}");
            assert!((0.7..1.3).contains(&(area[1] / area[0])), "{area:?}");
            assert!(count[0] < 7_000 && count[1] < 2_000, "{count:?}");
            // As in the lab: 230 to 390 cm.
            assert!((2.3..4.1).contains(&shape.height), "{}", shape.height);
        }
    }
}
