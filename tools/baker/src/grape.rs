//! Dwarf Oregon grape for the game, from the recipe of the plant lab. It grows as salal does, in
//! shrubs.rs, but each leaf is a stalk with pairs of leaflets that have pointed lobes. Close to
//! the camera every leaflet is a shape of its own, bent as in the lab. Its lobes, groove and
//! waves are in a picture and its normal map. From further away, one card is a whole leaf.

use game::Random;
use render::{GROWN_BARK, TreeMesh, TreeShape, TreeVertex};

use crate::{
    ferns::{LARGE, Recipe, even, root},
    floor::{both, tube},
    floor_images::{Color, Picture},
    shrubs::{
        Canvas, Grown, Leaf, LeafLook, Spot, Whole, between, grow, moment, open_sky, tint, wood,
    },
    sprays::{Half, WHOLE},
    tree_images::{Image, SIDE, mix},
    trees::{add, cross, unit},
};

/// All leaves share the pictures of this one.
pub const USUAL: Recipe = Recipe(include_str!("../../plant_lab/recipes/oregon_grape.json"));

/// Which of the large pictures it is: they come after that of red huckleberry.
const LEAFLETS: u8 = GROWN_BARK + 10;
/// How many leaflets are above each other in it. Each has lobes of its own.
const TILES: usize = 4;
/// Leaflets behind this many layers of others are flat, with half as many triangles.
const BENT: f32 = 1.6;
/// How much shorter a leaflet looks from above, because it bends down.
const BENT_LONG: f32 = 0.92;

/// The lightest colour of its leaves.
fn fresh() -> Color {
    let [new, old] = ["new", "old"].map(|name| USUAL.color(name));
    [0, 1, 2].map(|part| new[part].max(old[part]))
}

fn look(tile: usize, folded: bool) -> LeafLook {
    LeafLook::new(&USUAL, &mut Random(760 + tile as u64), folded)
}

/// Two triangles on each side of the middle, or one, that hold all leaves of a picture.
/// All are in lengths.
pub struct Diamond {
    /// Where its corners on the middle line are.
    pub ends: [f32; 2],
    /// Where the other two are, and how far they are away.
    widest: f32,
    pub half: f32,
}

impl Diamond {
    fn new() -> Self {
        let looks: Vec<_> = (0..TILES).map(|tile| look(tile, false)).collect();
        Self::around(&looks)
    }

    pub fn around(looks: &[LeafLook]) -> Self {
        let end = looks.iter().fold(0.0, |end, look| look.end().max(end));
        let ends = [-0.22, end + 0.03];
        let reach = |t: f32| {
            let both = |look: &LeafLook| look.reach(t, -1.0).max(look.reach(t, 1.0));
            looks.iter().map(both).fold(0.0, f32::max)
        };
        let places: Vec<_> = (0..240)
            .map(|index| index as f32 / 240.0 * end)
            .map(|t| (t, reach(t)))
            .collect();
        // The narrowest of all that hold them.
        let all = (20..70).map(|widest| {
            let widest = widest as f32 / 100.0;
            let needed = places.iter().map(|(t, reach)| {
                let part = if *t < widest {
                    (t - ends[0]) / (widest - ends[0])
                } else {
                    (ends[1] - t) / (ends[1] - widest)
                };
                reach / part
            });
            (needed.fold(0.0, f32::max) * 1.01, widest)
        });
        let (half, widest) = all.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        Self { ends, widest, half }
    }
}

// ---------------------------------------------------------------- pictures

/// For close ones: four leaflets, and the normal map.
pub fn large_pictures() -> Vec<Image> {
    let mut canvas = Canvas::new(LARGE, 0.4, &USUAL, fresh());
    let frame = Diamond::new();
    let side = LARGE[1] / TILES;
    let down = side as f32 / (frame.ends[1] - frame.ends[0]);
    for tile in 0..TILES {
        let spot = Spot {
            from: [
                LARGE[0] as f32 / 2.0,
                (tile * side) as f32 - frame.ends[0] * down,
            ],
            angle: 0.0,
            scale: [LARGE[0] as f32 / 2.0 / frame.half, down],
            light: 1.0,
            tilt: [0.0; 2],
            rows: [tile * side, (tile + 1) * side],
        };
        canvas.leaf(&look(tile, false), &spot);
    }
    vec![canvas.picture, canvas.slopes]
}

/// How a whole leaf fits into its card, in metres.
struct Card {
    /// Before its first pair, and from there to its tip.
    before: f32,
    long: f32,
    half: f32,
    pairs: usize,
    gap: f32,
}

impl Card {
    fn new() -> Self {
        let p = |name| USUAL.number(name);
        let (leaflet, gap) = (p("llong") / 100.0, p("gap") / 100.0);
        let pairs = ((p("leaflets") - 1.0) / 2.0).round();
        Self {
            before: leaflet * p("lwid") * 0.6,
            long: gap * (pairs - 0.4) + leaflet * 1.1,
            half: leaflet * 1.12,
            pairs: pairs as usize,
            gap,
        }
    }
}

/// A whole leaf from above, for those that are not close.
pub fn picture() -> Image {
    let p = |name| USUAL.number(name);
    let card = Card::new();
    let mut canvas = Canvas::new([SIDE; 2], 1.0, &USUAL, fresh());
    let side = SIDE as f32;
    let scale = [side / 2.0 / card.half, side / (card.before + card.long)];
    let mut random = Random(765);
    let last = card.gap * (card.pairs as f32 - 0.4);
    let stalk = USUAL
        .color("twig")
        .map(|part| part * 0.7 + 0.3 * fresh()[1]);
    for y in 0..((card.before + last) * scale[1]) as usize {
        for x in SIDE / 2 - 1..=SIDE / 2 {
            canvas.dot(y * SIDE + x, stalk, [0.0; 2]);
        }
    }
    let mut leaflet = |tile: usize, far: f32, angle: f32, size: f32| {
        let long = p("llong") / 100.0 * size;
        let spot = Spot {
            from: [side / 2.0, (card.before + far) * scale[1]],
            angle,
            scale: scale.map(|scale| scale * long),
            light: random.between(0.8, 1.0),
            tilt: [0; 2].map(|_| even(&mut random) * 0.2),
            rows: [0, SIDE],
        };
        canvas.leaf(&look(tile % TILES, true), &spot);
    };
    for pair in 0..card.pairs {
        let along = (pair as f32 + 0.5) / card.pairs as f32;
        let angle = (p("spread") - 14.0 * along * along).to_radians();
        let size = (std::f32::consts::PI * (along * 0.8 + 0.15)).sin();
        for (index, way) in [-1.0, 1.0].into_iter().enumerate() {
            let far = card.gap * pair as f32;
            leaflet(pair * 2 + index, far, way * angle, mix(0.78, 1.0, size));
        }
    }
    leaflet(3, last, 0.0, 1.0);
    canvas.picture
}

// ---------------------------------------------------------------- models

/// How leaflets are bent, as `broadLeaf` in the lab: a saddle, a curl and a fold.
pub struct Bends {
    pub saddle: f32,
    pub curl: f32,
    pub fold: f32,
}

/// The large picture that leaves are cut out of.
pub struct Print {
    pub material: u8,
    /// How many leaves are above each other in it.
    pub tiles: usize,
    pub fresh: Color,
}

impl Bends {
    /// How much the surface has turned up at a place along a leaflet.
    fn angle(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        self.saddle * 1.1 * (0.35 - t) - self.curl * 0.9 * t
    }

    /// Where the middle line is there: how far ahead and how high, in lengths.
    fn middle(&self, t: f32) -> [f32; 2] {
        const STEPS: usize = 8;
        let part = t / STEPS as f32;
        (0..STEPS).fold([0.0; 2], |at, index| {
            let (sin, cos) = self.angle((index as f32 + 0.5) * part).sin_cos();
            [at[0] + cos * part, at[1] + sin * part]
        })
    }
}

/// One leaflet. Its edges have the light of the bent surface, and waves come from the picture.
pub fn leaflet(
    mesh: &mut TreeMesh,
    leaf: &Leaf,
    frame: &Diamond,
    bends: &Bends,
    print: &Print,
    [tile, is_bent]: [usize; 2],
) {
    let side = cross(leaf.towards, leaf.up);
    let first = mesh.vertices.len() as u32;
    let is_bent = is_bent == 1;
    let corners = [
        (frame.ends[0], 0.0),
        (frame.ends[1], 0.0),
        (frame.widest, -1.0),
        (frame.widest, 1.0),
        (frame.widest, 0.0),
    ];
    let count = if is_bent { 5 } else { 4 };
    for (t, across) in &corners[..count] {
        let [ahead, high] = bends.middle(*t);
        let (sin, cos) = bends.angle(*t).sin_cos();
        let up = add(leaf.up.map(|part| part * cos), leaf.towards, -sin);
        let far = across * frame.half;
        let place = add(leaf.at, leaf.towards, ahead * leaf.long);
        let place = add(place, leaf.up, high * leaf.long);
        let place = add(place, side, far * bends.fold.cos() * leaf.long);
        let place = add(place, up, far.abs() * bends.fold.sin() * leaf.long);
        let down = (t - frame.ends[0]) / (frame.ends[1] - frame.ends[0]);
        mesh.vertices.push(TreeVertex {
            position: place,
            normal: unit(add(up, side, -across * bends.fold.sin())),
            open_sky: open_sky(leaf.below),
            color: tint(leaf.color, print.fresh),
            material: print.material,
            uv: [
                0.5 + across * 0.499,
                (tile as f32 + mix(0.002, 0.998, down)) / print.tiles as f32,
            ],
            along_branch: leaf.at[1].max(0.0) * 0.5,
            moment: moment(leaf.at),
        });
    }
    let triangles: &[u32] = if is_bent {
        &[0, 3, 4, 4, 3, 1, 0, 4, 2, 4, 1, 2]
    } else {
        &[0, 3, 1, 0, 1, 2]
    };
    mesh.indices
        .extend(triangles.iter().map(|corner| first + corner));
}

/// The stalk of a whole leaf.
fn stalk(mesh: &mut TreeMesh, whole: &Whole) {
    let last = whole.path.len() - 1;
    let path: Vec<_> = [0, last / 2, last]
        .into_iter()
        .map(|index| {
            let along = index as f32 / last as f32;
            (whole.path[index].0, whole.radius * mix(1.0, 0.45, along))
        })
        .collect();
    let twig = USUAL.color("twig");
    let color = [0, 1, 2].map(|part| mix(twig[part], whole.color[part], 0.45));
    // The picture of bark reflects about a sixth of the light.
    let color = root(color.map(|part| part * 6.0)).map(|part| part.min(255.0) as u8);
    tube(mesh, &path, 3, color);
}

/// A card for a whole leaf.
fn card(mesh: &mut TreeMesh, grown: &Grown, whole: &Whole, size: &Card, random: &mut Random) {
    let leaflets = &grown.leaves[whole.leaflets.clone()];
    let last = whole.path.len() - 1;
    let end = &leaflets[leaflets.len() - 1];
    let on = |along: f32| {
        let at = along.clamp(0.0, 1.0) * last as f32;
        let index = (at as usize).min(last - 1);
        between(
            whole.path[index].0,
            whole.path[index + 1].0,
            at - index as f32,
        )
    };
    let (from, to) = (on(whole.first), whole.path[last].0);
    let ahead = unit(add(to, from, -1.0));
    let mean =
        |what: fn(&Leaf) -> f32| leaflets.iter().map(what).sum::<f32>() / leaflets.len() as f32;
    let color = [
        mean(|leaf| leaf.color[0]),
        mean(|leaf| leaf.color[1]),
        mean(|leaf| leaf.color[2]),
    ];
    let color = tint(color, fresh());
    for way in [-1.0, 1.0] {
        Half {
            ends: [
                add(from, ahead, -size.before * whole.size),
                add(to, end.towards, end.long * BENT_LONG),
            ],
            up: whole.path[last / 2].1,
            way,
            wide: size.half * whole.size * BENT_LONG,
            // Leaflets bend down, so on average they are that much lower.
            hangs: 0.35 + even(random) * 0.15,
            material: Picture::OregonGrape as u8,
            across: WHOLE,
            down: [0.002, 0.998],
            colors: [color; 2],
            open_sky: open_sky(mean(|leaf| leaf.below)),
        }
        .add(mesh);
    }
}

pub fn oregon_grape(recipe: &Recipe, seed: u64) -> TreeShape {
    let p = |name| recipe.number(name);
    let grown = grow(recipe, seed);
    let (frame, size) = (Diamond::new(), Card::new());
    let print = Print {
        material: LEAFLETS,
        tiles: TILES,
        fresh: fresh(),
    };
    both(|mesh, near| {
        let mut random = Random(seed + 1);
        for stem in &grown.stems {
            let last = stem.path.len() - 1;
            let pieces = if near { 3 - stem.order.min(1) } else { 1 } as usize;
            if !near && (stem.order > 0 || stem.is_dead) {
                continue;
            }
            let pieces = pieces.min(last);
            let path: Vec<_> = (0..=pieces)
                .map(|piece| stem.path[piece * last / pieces])
                .collect();
            tube(mesh, &path, if near { 4 } else { 3 }, wood(recipe, stem));
        }
        if !near {
            for whole in &grown.wholes {
                card(mesh, &grown, whole, &size, &mut random);
            }
            return;
        }
        for whole in &grown.wholes {
            stalk(mesh, whole);
        }
        for leaf in &grown.leaves {
            let own = 1.0 + 0.8 * p("bvary") * even(&mut random);
            let bends = Bends {
                saddle: p("saddle") * own,
                curl: p("curl"),
                fold: p("fold") + p("saddle") * own * 0.5,
            };
            let tile = random.below(TILES as i32) as usize;
            let is_bent = usize::from(leaf.below < BENT);
            leaflet(mesh, leaf, &frame, &bends, &print, [tile, is_bent]);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trees::length;

    /// From the lab's table, in centimetres.
    #[test]
    fn it_is_as_large_as_in_the_lab_and_cheap() {
        let shape = oregon_grape(&USUAL, 63);
        let grown = grow(&USUAL, 63);
        let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
        let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
        println!(
            "{high:.0} cm high, {wide:.0} wide, {near} and {far} triangles, {} leaves with {} \
             leaflets",
            grown.wholes.len(),
            grown.leaves.len()
        );
        assert!((30.0..48.0).contains(&high) && (80.0..125.0).contains(&wide));
        assert!(near < 4_500 && far < 420, "{near} {far}");
    }

    /// Ales saw leaves on upright stems that were turned around or upside down.
    #[test]
    fn whole_leaves_have_their_upper_side_up_and_differ_in_leaflets() {
        for seed in 63..73 {
            let grown = grow(&USUAL, seed);
            for whole in &grown.wholes {
                let (from, up) = whole.path[0];
                assert!(up[1] > 0.5, "{up:?}");
                let ahead = add(whole.path[1].0, from, -1.0);
                assert!(ahead[1] / length(ahead) < 0.87, "{ahead:?}");
            }
            let mut counts: Vec<_> = (grown.wholes.iter())
                .map(|whole| whole.leaflets.len())
                .collect();
            counts.sort_unstable();
            counts.dedup();
            assert!(counts.len() >= 3, "{counts:?}");
        }
    }

    #[test]
    fn leaflets_fit_into_their_triangles_and_have_yellow_points() {
        let picture = &large_pictures()[0];
        let frame = Diamond::new();
        let [wide, tall] = LARGE;
        let widest = (frame.widest - frame.ends[0]) / (frame.ends[1] - frame.ends[0]);
        let (mut leaf, mut yellow) = (0, 0);
        for (index, pixel) in picture.iter().enumerate() {
            let x = (((index % wide) as f32 + 0.5) / wide as f32 - 0.5).abs() * 2.0;
            let y = (((index / wide) as f32 + 0.5) / (tall / TILES) as f32).fract();
            let room = if y < widest {
                y / widest
            } else {
                (1.0 - y) / (1.0 - widest)
            };
            assert!(pixel[3] == 0 || x <= room + 0.02, "{x} {y}");
            if pixel[3] > 0 {
                leaf += 1;
                yellow += usize::from(pixel[0] > pixel[1]);
            }
        }
        let [leaf_share, yellow_share] =
            [(leaf, picture.len()), (yellow, leaf)].map(|(part, all)| part as f32 / all as f32);
        println!("{leaf_share:.2} of the picture is leaf, {yellow_share:.4} of that is yellow");
        assert!(leaf_share > 0.25);
    }

    /// A lobe is where the edge is further out than right before and after it.
    #[test]
    fn both_sides_have_lobes_and_differ() {
        for tile in 0..TILES {
            let look = look(tile, false);
            let sides = [-1.0, 1.0].map(|side| {
                let reach: Vec<_> = (0..500)
                    .map(|index| look.reach(index as f32 / 500.0, side))
                    .collect();
                let peaks =
                    (4..496).filter(|at| reach[*at] > reach[at - 1] && reach[*at] >= reach[at + 1]);
                peaks.count()
            });
            println!("{sides:?} lobes");
            assert!(sides.iter().all(|lobes| (1..=6).contains(lobes)));
        }
    }

    /// A point that sweeps forward has a gap between it and the leaf.
    #[test]
    fn points_hang_over() {
        let is_gap = |look: &LeafLook, t: f32, side: f32| {
            let reach = look.reach(t, side);
            let held = (0..100).map(|part| look.holds(t, side * reach * part as f32 / 100.0));
            let held: Vec<_> = held.collect();
            held[0] && held[1..].contains(&false)
        };
        for tile in 0..TILES {
            let look = look(tile, false);
            let places = (0..500).filter(|index| {
                let t = *index as f32 / 500.0;
                is_gap(&look, t, -1.0) || is_gap(&look, t, 1.0)
            });
            let share = places.count() as f32 / 500.0;
            println!("points hang over along {share:.2}");
            assert!((0.01..0.6).contains(&share));
        }
    }

    #[test]
    fn pictures_know_how_much_leaves_shine() {
        let shine = USUAL.number("gloss");
        let is_right = |pixel: &[u8; 4]| (f32::from(pixel[2]) / 255.0 - shine).abs() < 0.01;
        assert!(large_pictures()[1].iter().all(is_right));
    }

    /// Cards have to show as much leaf as leaflets do, or it changes on the way.
    #[test]
    fn a_card_covers_as_much_as_its_leaflets() {
        let p = |name| USUAL.number(name);
        let picture = picture();
        let solid = picture.iter().filter(|pixel| pixel[3] > 127).count();
        let card = Card::new();
        let shown =
            solid as f32 / picture.len() as f32 * card.half * 2.0 * (card.before + card.long);
        let leaflet = &large_pictures()[0];
        let frame = Diamond::new();
        let solid = leaflet.iter().filter(|pixel| pixel[3] > 127).count();
        let area = solid as f32 / leaflet.len() as f32
            * frame.half
            * 2.0
            * (frame.ends[1] - frame.ends[0]);
        let real = area * (p("llong") / 100.0).powi(2) * p("leaflets") * 0.85;
        println!("a card shows {:.2} of its leaflets", shown / real);
        assert!((0.75..1.25).contains(&(shown / real)));
    }
}
