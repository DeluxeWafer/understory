//! Thinleaf huckleberry for the game, from the recipes of the plant lab: one for most places,
//! one for full sun and one for deep shade. Oval-leaf huckleberry is close enough to be a fourth
//! form of it, but is larger and has one more generation of twigs. Both grow as salal does, in shrubs.rs. Its leaves of
//! about 3.5 cm are in two rows along thin twigs. Close to the camera each one is a shape of
//! its own: two triangles, folded along the middle, with the tip as low as in the lab. From further away, a card is a whole twig.

use game::Random;
use render::{GROWN_BARK, TreeMesh, TreeShape};

use crate::{
    ferns::{LARGE, Recipe, even},
    floor::{both, tube},
    floor_images::{Color, Picture, step},
    grape::{Bends, Diamond, Print, leaflet},
    shrubs::{
        Canvas, Grown, LeafLook, PALE, PALER, Spot, Stem, grow, open_sky, square, tint, wood,
    },
    sprays::{Half, Painter, layers, sizes},
    tree_images::{Image, SIDE, blend, mix},
    trees::{Vector, add, cross, length, unit},
};

/// The usual one, then in the order of `kind::HUCKLEBERRIES` in the game's floor.rs. The last
/// one is the other species.
pub const FORMS: [Recipe; 4] = [
    Recipe(include_str!("../../plant_lab/recipes/huckleberry.json")),
    Recipe(include_str!("../../plant_lab/recipes/huckleberry_sun.json")),
    Recipe(include_str!(
        "../../plant_lab/recipes/huckleberry_shade.json"
    )),
    Recipe(include_str!(
        "../../plant_lab/recipes/oval_huckleberry.json"
    )),
];

/// Which of the large pictures it is: they come after that of Oregon grape.
const LEAVES: u8 = GROWN_BARK + 12;
/// How many leaves are above each other in it, and where those of each form begin and end.
const TILES: usize = 10;
const OF_FORM: [[usize; 2]; FORMS.len()] = [[0, 4], [4, 6], [6, 8], [8, 10]];
/// How many twigs are beside each other in the picture for far ones, and those of each form.
const TWIGS: usize = 5;
const TWIGS_OF_FORM: [[usize; 2]; FORMS.len()] = [[0, 2], [2, 3], [3, 4], [4, 5]];
/// Of the many smallest twigs of oval-leaf huckleberry, far ones have one of four, and so much
/// longer and wider that there is about as much leaf.
const FEWER: usize = 4;
const LARGER: f32 = 2.45;
/// Close ones have two of three leaves there, larger by the root of 1.5: as much leaf again.
const THIRD: usize = 3;
const THIRD_LARGER: f32 = 1.225;

/// The lightest colour of any leaf, as in shrubs.rs.
fn fresh() -> Color {
    let colors = FORMS.iter().flat_map(|recipe| {
        ["new", "old"].map(|name| blend(recipe.color(name), PALE, PALER * recipe.number("sunny")))
    });
    colors.fold([0.0; 3], |most, color| {
        [0, 1, 2].map(|part| f32::max(most[part], color[part]))
    })
}

fn looks(form: usize) -> Vec<LeafLook> {
    (OF_FORM[form][0]..OF_FORM[form][1])
        .map(|tile| LeafLook::new(&FORMS[form], &mut Random(770 + tile as u64), false))
        .collect()
}

/// How long the twig of a form is in the picture for far ones, and how much longer the picture
/// is because of the leaf at its end, in metres.
fn twig(recipe: &Recipe) -> [f32; 2] {
    let p = |name| recipe.number(name);
    let long = p("tall") / 100.0 * p("blong").max(1.0 - p("bare") / 100.0);
    [long, p("llong") / 100.0]
}

// ---------------------------------------------------------------- pictures

/// For close ones: ten leaves, and the normal map.
pub fn large_pictures() -> Vec<Image> {
    let mut canvas = Canvas::new(LARGE, 0.4, &FORMS[0], fresh());
    // Not a whole number of pixels, so each begins where its corners expect it.
    let side = LARGE[1] as f32 / TILES as f32;
    for (form, [first, _]) in OF_FORM.into_iter().enumerate() {
        let looks = looks(form);
        let frame = Diamond::around(&looks);
        let down = side / (frame.ends[1] - frame.ends[0]);
        for (number, look) in looks.iter().enumerate() {
            let top = (first + number) as f32 * side;
            let spot = Spot {
                from: [LARGE[0] as f32 / 2.0, top - frame.ends[0] * down],
                angle: 0.0,
                scale: [LARGE[0] as f32 / 2.0 / frame.half, down],
                light: 1.0,
                tilt: [0.0; 2],
                rows: [top, top + side].map(|row| row.round() as usize),
            };
            canvas.leaf(look, &spot);
        }
    }
    vec![canvas.picture, canvas.slopes]
}

/// Twigs beside each other, for those that are not close.
pub fn picture() -> Image {
    let mut canvas = Canvas::new([SIDE; 2], 1.0, &FORMS[0], fresh());
    let column = SIDE as f32 / TWIGS as f32;
    for (recipe, [first, end]) in FORMS.iter().zip(TWIGS_OF_FORM) {
        let p = |name| recipe.number(name);
        let [long, more] = twig(recipe);
        let [half, node] = sizes(recipe);
        let thin = p("s1") / 2000.0;
        let count = (long / node).round() as usize;
        for number in first..end {
            let mut painter = Painter {
                canvas: &mut canvas,
                recipe,
                random: Random(780 + number as u64),
                middle: (number as f32 + 0.5) * column,
                scale: [column / 2.0 / half, SIDE as f32 / (long + more)],
                rows: [0, SIDE],
            };
            painter.wood([([0.0; 2], thin * 1.4), ([0.0, long], thin)]);
            for index in 0..count {
                let along = (index as f32 + 0.5) / count as f32;
                let way = if index % 2 == 0 { -1.0 } else { 1.0 };
                if painter.random.between(0.0, 1.0) >= p("lost") {
                    let size = mix(1.0, 0.72, step(0.8, 1.0, along));
                    let angle = way * p("lang").to_radians();
                    painter.leaf([0.0, along * long], angle, size);
                }
            }
            painter.leaf([0.0, long], 0.0, 0.7);
        }
    }
    canvas.picture
}

// ---------------------------------------------------------------- models

/// Where the leaves of each stem begin, as a number of its path.
fn first_leaves(grown: &Grown) -> Vec<Option<usize>> {
    let mut first = vec![None; grown.stems.len()];
    for leaf in &grown.leaves {
        let path = &grown.stems[leaf.stem].path;
        let away = |index: &usize| length(add(path[*index].0, leaf.at, -1.0));
        let near = (0..path.len()).min_by(|a, b| away(a).total_cmp(&away(b)));
        let first: &mut Option<usize> = &mut first[leaf.stem];
        *first = first.map_or(near, |first| near.map(|near| near.min(first)));
    }
    first
}

/// A card along a stem, in as many pieces as it needs to follow it.
fn card(
    mesh: &mut TreeMesh,
    form: usize,
    stem: &Stem,
    first: usize,
    look: ([u8; 3], f32),
    random: &mut Random,
) {
    let recipe = &FORMS[form];
    let [usual, more] = twig(recipe);
    let last = stem.path.len() - 1;
    let first = first.min(last - 1);
    let pieces = (if stem.order == 0 { 2 } else { 1 }).min(last - first);
    let mut places: Vec<Vector> = (0..=pieces)
        .map(|piece| stem.path[first + (last - first) * piece / pieces].0)
        .collect();
    let longs: Vec<_> = (places.windows(2))
        .map(|ends| length(add(ends[1], ends[0], -1.0)).max(1e-4))
        .collect();
    let long = longs.iter().sum::<f32>();
    // The leaf at the end is part of the last piece.
    let ahead = add(places[pieces], places[pieces - 1], -1.0);
    places[pieces] = add(places[pieces], ahead, more / longs[pieces - 1]);
    // Shorter ones show only its tip, so that leaves keep their size.
    let shown = long.max(usual) + more;
    let [from, to] = TWIGS_OF_FORM[form];
    let column = from + random.below((to - from) as i32) as usize;
    let hangs = [0; 2].map(|_| 0.25 + even(random) * 0.35);
    let mut far = 0.0;
    for piece in 0..pieces {
        let start = far;
        far += longs[piece] + if piece + 1 == pieces { more } else { 0.0 };
        let down = [start, far].map(|at| (1.0 - (long + more - at) / shown).clamp(0.002, 0.998));
        let ends = [places[piece], places[piece + 1]];
        let middle = (column as f32 + 0.5) / TWIGS as f32;
        let edge = 0.49 / TWIGS as f32;
        let half = sizes(recipe)[0];
        let half = |way: f32, hangs: f32| Half {
            ends,
            up: stem.up,
            way,
            wide: half,
            hangs,
            material: Picture::Huckleberry as u8,
            across: [middle, edge],
            down,
            colors: [look.0; 2],
            open_sky: open_sky(look.1),
        };
        if stem.order < 2 {
            half(-1.0, hangs[0]).add(mesh);
            half(1.0, hangs[1]).add(mesh);
            continue;
        }
        // The many short twigs are flat: one half that is as wide as both.
        let mut whole = half(1.0, 0.0);
        let ahead = unit(add(ends[1], ends[0], -1.0));
        let out = cross(ahead, square(stem.up, ahead));
        whole.ends = ends.map(|end| add(end, out, -whole.wide));
        whole.wide *= 2.0;
        whole.across = [middle - edge, edge * 2.0];
        if stem.order > 2 {
            // Larger around its middle.
            let more = (LARGER - 1.0) / 2.0;
            let along = add(whole.ends[1], whole.ends[0], -1.0);
            whole.ends = [(whole.ends[0], -more), (whole.ends[1], more)]
                .map(|(end, by)| add(add(end, along, by), out, -whole.wide * more));
            whole.wide *= LARGER;
        }
        whole.add(mesh);
    }
}

pub fn huckleberry(form: usize, seed: u64) -> TreeShape {
    let recipe = &FORMS[form];
    let p = |name| recipe.number(name);
    let grown = grow(recipe, seed);
    let layers = layers(&grown);
    let first = first_leaves(&grown);
    let frame = Diamond::around(&looks(form));
    let print = Print {
        material: LEAVES,
        tiles: TILES,
        fresh: fresh(),
    };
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
                (true, 0) => (4, 4),
                (true, 1) => (2, 3),
                (true, 2) => (1, 3),
                // A millimetre thick, and there are a thousand.
                (true, _) => (1, 2),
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
            let is_left_out = stem.order > 2 && !number.is_multiple_of(FEWER);
            if let (false, false, Some(first)) = (near, is_left_out, first[number]) {
                let (color, count) = sums[number];
                let color = tint(color.map(|part| part / count), print.fresh);
                card(
                    mesh,
                    form,
                    stem,
                    first,
                    (color, layers[number]),
                    &mut random,
                );
            }
        }
        if !near {
            return;
        }
        let [from, to] = OF_FORM[form];
        let (saddle, curl, fold, varied) = (p("saddle"), p("curl"), p("fold"), p("bvary"));
        for (number, leaf) in grown.leaves.iter().enumerate() {
            // Thinleaf huckleberry has fewer leaves, and keeps all of them.
            let is_small_twig = grown.stems[leaf.stem].order > 2;
            if is_small_twig && number % THIRD == 0 {
                continue;
            }
            let mut leaf = leaf.clone();
            leaf.long *= if is_small_twig { THIRD_LARGER } else { 1.0 };
            let leaf = &leaf;
            let saddle = saddle * (1.0 + 0.8 * varied * even(&mut random));
            let bends = Bends {
                saddle,
                curl: curl * (1.0 + 0.3 * even(&mut random)),
                fold: fold + saddle * 0.5,
            };
            let tile = from + random.below((to - from) as i32) as usize;
            leaflet(mesh, leaf, &frame, &bends, &print, [tile, 0]);
        }
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Sizes are in centimetres, the average of twelve plants in the lab.
    #[test]
    fn it_is_as_large_as_in_the_lab_and_cheap() {
        let sizes = [[82.0, 161.0], [71.0, 131.0], [74.0, 232.0], [124.0, 206.0]];
        for (form, [lab_high, lab_wide]) in sizes.into_iter().enumerate() {
            let shape = huckleberry(form, 66);
            let leaves = grow(&FORMS[form], 66).leaves.len();
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
            println!(
                "{high:.0} cm high, {wide:.0} wide, {near} and {far} triangles, {leaves} leaves"
            );
            assert!((high / lab_high - 1.0).abs() < 0.2, "{high}");
            assert!((wide / lab_wide - 1.0).abs() < 0.25, "{wide}");
            let most = if form == 3 {
                [19_000, 1_500]
            } else {
                [9_000, 1_100]
            };
            assert!(near < most[0] && far < most[1], "{near} {far}");
        }
    }

    /// The sum of the triangles' sizes, times how much of the picture is leaf in their part.
    pub fn leaf_area(mesh: &TreeMesh, material: u8, image: &Image, size: [usize; 2]) -> f32 {
        let corner = |index: u32| mesh.vertices[index as usize];
        let areas = mesh.indices.chunks(3).map(|triangle| {
            let [a, b, c] = [0, 1, 2].map(|at| corner(triangle[at]));
            if a.material != material {
                return 0.0;
            }
            let sides = [b, c].map(|other| add(other.position, a.position, -1.0));
            const STEPS: usize = 16;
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
            length(cross(sides[0], sides[1])) / 2.0 * hits[1] as f32 / hits[0] as f32
        });
        areas.sum()
    }

    #[test]
    fn far_ones_have_as_much_leaf_as_close_ones() {
        let (large, small) = (large_pictures(), picture());
        for form in 0..FORMS.len() {
            let shape = huckleberry(form, 66);
            let near = leaf_area(&shape.meshes[0], LEAVES, &large[0], LARGE);
            let far = leaf_area(
                &shape.meshes[1],
                Picture::Huckleberry as u8,
                &small,
                [SIDE; 2],
            );
            println!("{near:.2} and {far:.2} square metres");
            assert!((0.75..1.3).contains(&(far / near)));
        }
    }

    #[test]
    fn it_is_yellower_in_the_sun_and_darker_in_the_shade() {
        let [usual, sun, shade] = [0, 1, 2].map(|form| {
            let leaves = grow(&FORMS[form], 66).leaves;
            let sum = (leaves.iter()).fold([0.0; 3], |sum, leaf| add(sum, leaf.color, 1.0));
            sum.map(|part| part / leaves.len() as f32)
        });
        assert!(sun[0] / sun[1] > usual[0] / usual[1] * 1.2);
        assert!(sun[1] > usual[1] && usual[1] > shade[1]);
    }

    /// All forms share the pictures, so all have to shine as much.
    #[test]
    fn pictures_know_how_much_leaves_shine() {
        let shine = FORMS[0].number("gloss");
        assert!(FORMS.iter().all(|form| form.number("gloss") == shine));
        let is_right = |pixel: &[u8; 4]| (f32::from(pixel[2]) / 255.0 - shine).abs() < 0.01;
        assert!(large_pictures()[1].iter().all(is_right));
    }
}
