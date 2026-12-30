//! Pacific rhododendron for the game, from the recipes of the plant lab: the usual one, and a
//! thicket. It grows as salal does, in shrubs.rs, but has leaves only around the tips of its
//! stems. Close to the camera each leaf is a shape of its own, bent as in the lab. From further
//! away, one card is all leaves around a tip.

use game::Random;
use render::{GROWN_BARK, TreeMesh, TreeShape, TreeVertex};

use crate::{
    ferns::{LARGE, Recipe, even},
    floor::{both, tube},
    floor_images::{Color, Picture, step},
    grape::{Bends, Diamond, Print, leaflet},
    shrubs::{
        Canvas, LeafLook, PALE, PALER, Spot, Stem, grow, moment, open_sky, square, tint, wood,
    },
    sprays::layers,
    tree_images::{Image, SIDE, blend, mix},
    trees::{Vector, add, cross, unit},
};

/// The usual one and the thicket.
pub const FORMS: [Recipe; 2] = [
    Recipe(include_str!("../../plant_lab/recipes/rhododendron.json")),
    Recipe(include_str!(
        "../../plant_lab/recipes/rhododendron_thicket.json"
    )),
];

/// Which of the large pictures it is: they come after those of deer fern.
const LEAVES: u8 = GROWN_BARK + 18;
/// How many leaves are above each other in it.
const TILES: usize = 4;
/// Leaves behind this many layers of others are flat, with half as many triangles. Thickets
/// have most of their leaves inside.
const BENT: [f32; 2] = [1.0, 0.1];
/// Of about 55 plants, those closest to the size of the average one in the lab.
pub const SEEDS: [u64; 2] = [22, 18];
/// How far the picture for far ones reaches from its middle, in lengths of a leaf.
const REACH: f32 = 1.12;

/// The lightest colour of any leaf, as in shrubs.rs.
fn fresh() -> Color {
    let colors = FORMS.iter().flat_map(|recipe| {
        ["new", "old"].map(|name| blend(recipe.color(name), PALE, PALER * recipe.number("sunny")))
    });
    colors.fold([0.0; 3], |most, color| {
        [0, 1, 2].map(|part| f32::max(most[part], color[part]))
    })
}

fn looks() -> [LeafLook; TILES] {
    std::array::from_fn(|tile| LeafLook::new(&FORMS[0], &mut Random(800 + tile as u64), false))
}

/// For close ones: four leaves, and the normal map.
pub fn large_pictures() -> Vec<Image> {
    let mut canvas = Canvas::new(LARGE, 0.4, &FORMS[0], fresh());
    let looks = looks();
    let frame = Diamond::around(&looks);
    let side = LARGE[1] / TILES;
    let down = side as f32 / (frame.ends[1] - frame.ends[0]);
    for (tile, look) in looks.iter().enumerate() {
        let top = tile * side;
        let spot = Spot {
            from: [LARGE[0] as f32 / 2.0, top as f32 - frame.ends[0] * down],
            angle: 0.0,
            scale: [LARGE[0] as f32 / 2.0 / frame.half, down],
            light: 1.0,
            tilt: [0.0; 2],
            rows: [top, top + side],
        };
        canvas.leaf(look, &spot);
    }
    vec![canvas.picture, canvas.slopes]
}

/// All leaves around a tip from above, for those that are not close.
pub fn picture() -> Image {
    let recipe = &FORMS[0];
    let p = |name| recipe.number(name);
    let mut canvas = Canvas::new([SIDE; 2], 1.0, recipe, fresh());
    let mut random = Random(805);
    let count = p("top") as u32;
    let stalk = p("lstalk") / 10.0 / p("llong");
    let scale = SIDE as f32 / 2.0 / REACH;
    // The lowest first, so that the others lie on them.
    for number in (0..count).rev() {
        let part = number as f32 / (count - 1) as f32;
        let around = number as f32 * 2.399_963 + even(&mut random) * 0.15;
        let size = mix(0.75, 1.0, step(0.0, 0.4, part)) * random.between(0.85, 1.05);
        // Those that point up look shorter.
        let short = (p("topang") * mix(0.7, 1.15, part)).to_radians().sin();
        let long = scale * size * mix(short, 1.0, 0.5);
        let look = LeafLook::new(recipe, &mut random, true);
        let from = SIDE as f32 / 2.0;
        let spot = Spot {
            from: [
                from + around.sin() * stalk * scale,
                from + around.cos() * stalk * scale,
            ],
            angle: around,
            scale: [long; 2],
            light: mix(1.0, 0.8, part) * random.between(0.9, 1.05),
            tilt: [0; 2].map(|_| even(&mut random) * 0.2),
            rows: [0, SIDE],
        };
        canvas.leaf(&look, &spot);
    }
    canvas.picture
}

/// The leaves around a tip as a shallow bowl.
fn card(mesh: &mut TreeMesh, stem: &Stem, half: f32, color: [u8; 3], sky: f32, turn: Vector) {
    let last = stem.path.len() - 1;
    let end = stem.path[last].0;
    let ahead = unit(add(end, stem.path[last - 1].0, -1.0));
    let right = square(turn, ahead);
    let down = cross(right, ahead);
    let first = mesh.vertices.len() as u32;
    let mut corner = |[x, y]: [f32; 2], up: f32| {
        let place = add(add(end, right, x * half), down, y * half);
        let mut place = add(place, ahead, up * half);
        place[1] = place[1].max(0.02);
        mesh.vertices.push(TreeVertex {
            position: place,
            normal: unit(add(add(ahead, right, x * 0.3), down, y * 0.3)),
            open_sky: sky,
            color,
            material: Picture::Rhododendron as u8,
            uv: [x, y].map(|at| at * 0.499 + 0.5),
            along_branch: end[1].max(0.0) * 0.5,
            moment: moment(end),
        });
    };
    for at in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
        corner(at, 0.08);
    }
    corner([0.0; 2], -0.12);
    for side in 0..4 {
        let next = (side + 1) % 4;
        mesh.indices
            .extend([side, next, 4].map(|corner| first + corner));
    }
}

pub fn rhododendron(form: usize) -> TreeShape {
    let seed = SEEDS[form];
    let recipe = &FORMS[form];
    let p = |name| recipe.number(name);
    let grown = grow(recipe, seed);
    let layers = layers(&grown);
    let frame = Diamond::around(&looks());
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
                (true, 0) => (8, 6),
                (true, 1) => (if form == 0 { 4 } else { 3 }, 3),
                (true, _) => (2 - form, 3),
                (false, 0) => (3, 3),
                (false, 1) if form == 0 => (1, 3),
                _ => (0, 0),
            };
            if pieces > 0 {
                let pieces = pieces.min(last);
                let path: Vec<_> = (0..=pieces)
                    .map(|piece| stem.path[piece * last / pieces])
                    .collect();
                tube(mesh, &path, sides, wood(recipe, stem));
            }
            let (color, count) = sums[number];
            if !near && count > 0.0 {
                let color = tint(color.map(|part| part / count), print.fresh);
                let half = p("llong") / 100.0 * REACH;
                let turn = [0; 3].map(|_| even(&mut random));
                card(mesh, stem, half, color, open_sky(layers[number]), turn);
            }
        }
        if !near {
            return;
        }
        let (saddle, curl, fold, varied) = (p("saddle"), p("curl"), p("fold"), p("bvary"));
        for leaf in &grown.leaves {
            let saddle = saddle * (1.0 + 0.8 * varied * even(&mut random));
            let bends = Bends {
                saddle,
                curl: curl * (1.0 + 0.3 * even(&mut random)),
                fold: fold + saddle * 0.5,
            };
            let tile = random.below(TILES as i32) as usize;
            let is_bent = usize::from(leaf.below < BENT[form]);
            leaflet(mesh, leaf, &frame, &bends, &print, [tile, is_bent]);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{huckleberry::tests::leaf_area, trees::length};

    /// How high and wide both forms are in the lab, in centimetres: the average of twelve.
    const LAB: [[f32; 2]; 2] = [[214.0, 267.0], [265.0, 417.0]];

    #[test]
    fn it_is_as_large_as_in_the_lab_and_cheap() {
        for (form, [lab_high, lab_wide]) in LAB.into_iter().enumerate() {
            let shape = rhododendron(form);
            let leaves = grow(&FORMS[form], SEEDS[form]).leaves.len();
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
            println!(
                "{high:.0} cm high, {wide:.0} wide, {near} and {far} triangles, {leaves} leaves"
            );
            assert!((high / lab_high - 1.0).abs() < 0.2, "{high}");
            assert!((wide / lab_wide - 1.0).abs() < 0.25, "{wide}");
            assert!(near < 14_000 && far < 1_300, "{near} {far}");
        }
    }

    #[test]
    fn far_ones_have_as_much_leaf_as_close_ones() {
        let (large, small) = (large_pictures(), picture());
        for form in 0..FORMS.len() {
            let shape = rhododendron(form);
            let near = leaf_area(&shape.meshes[0], LEAVES, &large[0], LARGE);
            let small = (&small, [SIDE; 2]);
            let far = Picture::Rhododendron as u8;
            let far = leaf_area(&shape.meshes[1], far, small.0, small.1);
            println!("{near:.2} and {far:.2} square metres");
            assert!((0.75..1.3).contains(&(far / near)));
        }
    }

    /// Ales wants leaves around the ends of branches, not along them.
    #[test]
    fn leaves_grow_only_at_tips() {
        let grown = grow(&FORMS[0], SEEDS[0]);
        assert!(grown.leaves.len() > 300);
        for leaf in &grown.leaves {
            let end = grown.stems[leaf.stem].path.last().unwrap().0;
            assert!(length(add(leaf.at, end, -1.0)) < 0.08);
        }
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
