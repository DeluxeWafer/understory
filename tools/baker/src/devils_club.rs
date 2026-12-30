//! Devil's club for the game, from the recipe of the plant lab. It grows as salal does, in
//! shrubs.rs, with a few thick stems full of spines and large leaves at their tops. Such a leaf is
//! like a hand: veins.rs has its outline and its veins. The large picture has two halves of a
//! leaf. A leaf takes any two of them, one as in a mirror, which gives twice the detail for the
//! same memory. Far away, one card is a whole leaf.

use game::Random;
use render::{GROWN_BARK, TreeMesh, TreeShape, TreeVertex};
use std::sync::OnceLock;

use crate::{
    ferns::{LARGE, Recipe, even, root},
    floor::{both, tube},
    floor_images::{Color, Picture, step},
    shrubs::{Canvas, Leaf, Stem, grow, moment, open_sky, tint, wood},
    tree_images::{Image, SIDE, blend, mix},
    trees::{Vector, add, cross, length, unit},
    veins::{Hand, net},
};

pub const USUAL: Recipe = Recipe(include_str!("../../plant_lab/recipes/devils_club.json"));

/// Which of the large pictures it is: they come after those of rhododendron.
const LEAVES: u8 = GROWN_BARK + 20;
/// The halves are above each other in it, and below them is a strip with spines.
const HALVES: usize = 2;
const TALL: usize = 1008;
/// The rows of the tips of spines and of their feet.
const SPINES: [usize; 2] = [2020, 2046];
/// How much of a stem that strip shows, in metres. It repeats.
const SPINES_LONG: f32 = 0.25;
/// Along how many lines around a stem spines stand out.
const LINES: usize = 6;
/// How much of the other half is in a picture, so that no gap shows between them.
const SEAM: f32 = 0.02;
/// Of about 60 plants, the one closest to the average one in the lab.
pub const SEED: u64 = 40;

// ---------------------------------------------------------------- pictures

/// What a half of a leaf is like at one place.
#[derive(Clone, Copy)]
struct Dot {
    color: Color,
    /// How much it faces outwards and to its tip, as in the normal map.
    slope: [f32; 2],
}

struct Half {
    dots: Vec<Option<Dot>>,
}

/// How a half lies in its picture, in lengths of the leaf: its stalk is on the left edge, and its
/// tip points down.
struct Frame {
    wide: f32,
    back: f32,
    ahead: f32,
    /// The corners of the model, enough to hold both halves: how far out they are, from the
    /// middle of the front lobe to the back, in turns on a lobe and between two.
    rays: Vec<f32>,
    /// The angle between two.
    turn: f32,
}

/// The lightest colour of its leaves.
fn fresh() -> Color {
    let [new, old] = ["new", "old"].map(|name| USUAL.color(name));
    [0, 1, 2].map(|part| new[part].max(old[part]))
}

fn hands() -> [Hand; HALVES] {
    std::array::from_fn(|half| {
        let mut random = Random(810 + half as u64);
        let own: [f32; 8] = std::array::from_fn(|_| even(&mut random));
        // Both front lobes have to fit together.
        let front = (USUAL.number("palm") as usize - 1) / 2;
        Hand::new(&USUAL, |lobe| {
            if lobe == front {
                0.0
            } else {
                f64::from(own[lobe])
            }
        })
    })
}

/// How far out the edge is, `angle` away from the front. Halves show the lobes before the front
/// one.
fn edge(hand: &Hand, angle: f32) -> f32 {
    let (lobe, x) = lobe_at(hand, angle);
    hand.edge(lobe, x) as f32
}

/// Which lobe is at an angle, and where across it, from -1 to 1.
fn lobe_at(hand: &Hand, angle: f32) -> (usize, f64) {
    let turn = hand.half_angle * 2.0;
    let away = (f64::from(angle) / turn).round().min(hand.front as f64);
    let x = (away * turn - f64::from(angle)) / hand.half_angle;
    (hand.front - away as usize, x.clamp(-1.0, 1.0))
}

fn frame() -> &'static Frame {
    static FRAME: OnceLock<Frame> = OnceLock::new();
    FRAME.get_or_init(|| {
        let hands = hands();
        let turn = hands[0].half_angle as f32;
        let count = hands[0].longs.len();
        const STEPS: usize = 60;
        // Where the edge is, from ray to ray.
        let edges: Vec<Vec<f32>> = (0..count)
            .map(|ray| {
                let at = |part: usize| (ray as f32 + part as f32 / STEPS as f32) * turn;
                let far = |angle| {
                    hands
                        .iter()
                        .map(|hand| edge(hand, angle))
                        .fold(0.0, f32::max)
                };
                (0..=STEPS).map(|part| far(at(part))).collect()
            })
            .collect();
        // With longer rays on lobes, those between them can be shorter. The smallest area wins.
        let rays = |more: f32| -> Option<Vec<f32>> {
            let mut rays = vec![0.0f32; count + 1];
            for ray in (0..=count).step_by(2) {
                rays[ray] = edges[ray.min(count - 1)][0] * more;
            }
            for (from, edges) in edges.iter().enumerate() {
                let (tip, between) = if from % 2 == 0 {
                    (from, from + 1)
                } else {
                    (from + 1, from)
                };
                let tip = rays[tip];
                for (part, far) in edges.iter().enumerate() {
                    let part = part as f32 / STEPS as f32;
                    let angle = turn * if from % 2 == 0 { part } else { 1.0 - part };
                    let left = tip * turn.sin() - far * (turn - angle).sin();
                    if left <= 0.0 {
                        return None;
                    }
                    rays[between] = rays[between].max(far * tip * angle.sin() / left * 1.01);
                }
            }
            Some(rays)
        };
        let area = |rays: &[f32]| rays.windows(2).map(|pair| pair[0] * pair[1]).sum::<f32>();
        let rays = (1..60)
            .filter_map(|more| rays(1.0 + more as f32 * 0.01))
            .min_by(|a, b| area(a).total_cmp(&area(b)))
            .unwrap();
        let most = |size: fn(f32) -> f32| {
            let places = edges.iter().enumerate().flat_map(|(ray, edges)| {
                let angle = move |part: usize| (ray as f32 + part as f32 / STEPS as f32) * turn;
                (edges.iter().enumerate()).map(move |(part, far)| far * size(angle(part)))
            });
            places.fold(0.0, f32::max)
        };
        Frame {
            wide: most(f32::sin) + 0.015,
            back: most(|angle| -angle.cos()) + 0.015,
            ahead: most(f32::cos) + 0.015,
            rays,
            turn,
        }
    })
}

/// Up to how far from veins their distance counts, for each octave, in lengths of a lobe.
const FAR: [f32; 4] = [0.12, 0.12, 0.06, 0.03];

/// A place of a half that is on the leaf: its lobe, and where along and across that, in its
/// lengths. The last numbers are the distances to the nearest veins of each octave.
struct Place {
    lobe: usize,
    at: [f32; 2],
    x: f32,
    veins: [f32; 4],
}

fn half(number: usize) -> Half {
    let hand = &hands()[number];
    let frame = frame();
    let p = |name| USUAL.number(name);
    let pixel = [
        (frame.wide + SEAM) / LARGE[0] as f32,
        (frame.back + frame.ahead) / TALL as f32,
    ];
    let mut places: Vec<Option<Place>> = (0..LARGE[0] * TALL)
        .map(|index| {
            let [x, y] = [index % LARGE[0], index / LARGE[0]].map(|at| at as f32 + 0.5);
            // Beyond the seam is the mirror image.
            let out = (x * pixel[0] - SEAM).abs();
            let ahead = y * pixel[1] - frame.back;
            let (far, angle) = (out.hypot(ahead), out.atan2(ahead));
            if angle > frame.turn * hand.longs.len() as f32 {
                return None;
            }
            let (lobe, x) = lobe_at(hand, angle);
            let (sin, cos) = (x as f32 * frame.turn).sin_cos();
            (far <= hand.edge(lobe, x) as f32).then(|| Place {
                lobe,
                at: [cos, sin].map(|part| far * part / hand.longs[lobe] as f32),
                x: x as f32,
                veins: FAR,
            })
        })
        .collect();
    for lobe in 0..=hand.front {
        let long = hand.longs[lobe] as f32;
        let middle = (hand.front - lobe) as f32 * 2.0 * frame.turn;
        // Where a place on the lobe is in the picture, in pixels.
        let on_picture = |[along, across]: [f32; 2]| {
            let far = along.hypot(across) * long;
            let angle = middle - across.atan2(along);
            [
                (far * angle.sin() + SEAM) / pixel[0],
                (far * angle.cos() + frame.back) / pixel[1],
            ]
        };
        for vein in net(&USUAL, lobe, number, lobe == hand.front) {
            let far = FAR[vein.octave];
            let reach = pixel.map(|size| (far + vein.thick[0] as f32) * long / size + 1.0);
            for index in 1..vein.at.len() {
                let [a, b] = [index - 1, index].map(|index| vein.at[index].map(|at| at as f32));
                let thick = [index - 1, index].map(|index| vein.thick[index] as f32);
                let ends = [on_picture(a), on_picture(b)];
                let range = |axis: usize, most: usize| {
                    let [low, high] = [
                        ends[0][axis].min(ends[1][axis]) - reach[axis],
                        ends[0][axis].max(ends[1][axis]) + reach[axis],
                    ];
                    low.max(0.0) as usize..(high.max(0.0) as usize).min(most)
                };
                let way = [b[0] - a[0], b[1] - a[1]];
                let size = (way[0] * way[0] + way[1] * way[1]).max(1e-9);
                for y in range(1, TALL) {
                    for x in range(0, LARGE[0]) {
                        let Some(place) = &mut places[y * LARGE[0] + x] else {
                            continue;
                        };
                        if place.lobe != lobe {
                            continue;
                        }
                        let off = [place.at[0] - a[0], place.at[1] - a[1]];
                        let part = (off[0] * way[0] + off[1] * way[1]) / size;
                        let part = part.clamp(0.0, 1.0);
                        let away = (off[0] - way[0] * part).hypot(off[1] - way[1] * part);
                        let away = away - mix(thick[0], thick[1], part);
                        let nearest = &mut place.veins[vein.octave];
                        *nearest = nearest.min(away);
                    }
                }
            }
        }
    }
    let mut random = Random(820 + number as u64);
    let bulges: Vec<_> = (hand.longs.iter())
        .map(|_| p("bulge") * (1.0 + 0.8 * p("bvary") * even(&mut random)))
        .collect();
    let groove = 0.75 * p("groove");
    // How high the surface is: between veins it bulges, and it sinks towards the main ones.
    let high = |place: &Place| {
        let long = hand.longs[place.lobe] as f32;
        let dome = |octave: usize, wide: f32| 1.0 - (-place.veins[octave].max(0.0) / wide).exp();
        let bulge = 0.021 * dome(0, 0.035).min(dome(1, 0.035))
            + 0.007 * dome(2, 0.016)
            + 0.0025 * dome(3, 0.008);
        let across = place.at[1].abs();
        let near = if across < 1.0 / 9.0 {
            across * across * 4.5
        } else {
            across - 0.5 / 9.0
        };
        let far = place.at[0].hypot(place.at[1]);
        long * (bulges[place.lobe] * bulge
            + groove * (near - 0.275 * across * across)
            + 0.1 * p("belly") * far * (place.x.abs() * std::f32::consts::PI).sin())
    };
    let heights: Vec<_> = (places.iter())
        .map(|place| place.as_ref().map(|place| (place.lobe, high(place))))
        .collect();
    // From one place to the next on the same lobe, or to only one of them at its edge.
    let slope = |index: usize, step_wide: usize, size: f32| {
        let (lobe, here) = heights[index].unwrap();
        let there = |index: Option<usize>| {
            let there = heights.get(index?).copied().flatten()?;
            (there.0 == lobe).then_some(there.1)
        };
        let before = there(index.checked_sub(step_wide));
        let after = there(index.checked_add(step_wide));
        let count = u8::from(before.is_some()) + u8::from(after.is_some());
        (after.unwrap_or(here) - before.unwrap_or(here)) / (size * f32::from(count.max(1)))
    };
    // Models make the whole picture darker, but the veins of an average leaf should be as in
    // the lab.
    let (new, old) = (USUAL.color("new"), USUAL.color("old"));
    let (most, vein) = (fresh(), USUAL.color("vein"));
    let vein = [0, 1, 2].map(|part| vein[part] * most[part] / mix(new[part], old[part], 0.5));
    let finer = 0.75 * 2.2 / p("vfine");
    let lines = [
        (0.7, 1.0),
        (0.45 * finer, 0.95),
        (0.45 * finer * finer, 0.8),
        (0.45 * finer * finer * finer, 0.6),
    ];
    let dots = (places.iter().enumerate())
        .map(|(index, place)| {
            let place = place.as_ref()?;
            let soft = pixel[1] / hand.longs[place.lobe] as f32 * 0.8 + 0.0003;
            let line = (lines.iter().zip(place.veins))
                .map(|((wide, strong), away)| {
                    let wide = p("thin") * 0.018 * wide;
                    // Where a pixel is wider than the line, it has less of it.
                    let part = (wide * 2.0 / (wide + soft)).min(1.0);
                    (1.0 - step(-soft, soft, away)) * part * strong
                })
                .fold(0.0, f32::max);
            Some(Dot {
                color: blend(most, vein, (line * 1.15 * 0.75).min(1.0) * p("vein")),
                slope: [
                    -slope(index, 1, pixel[0]),
                    -slope(index, LARGE[0], pixel[1]),
                ],
            })
        })
        .collect();
    Half { dots }
}

/// Painting them takes a while, and both pictures and tests need them.
fn halves() -> &'static [Half; HALVES] {
    static ALL: OnceLock<[Half; HALVES]> = OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(half))
}

/// For close ones: two halves of a leaf, spines, and the normal map.
pub fn large_pictures() -> Vec<Image> {
    let mut canvas = Canvas::new(LARGE, 0.4, &USUAL, fresh());
    for (number, half) in halves().iter().enumerate() {
        for (index, dot) in half.dots.iter().enumerate() {
            if let Some(dot) = dot {
                canvas.dot(number * TALL * LARGE[0] + index, dot.color, dot.slope);
            }
        }
    }
    spines(&mut canvas);
    vec![canvas.picture, canvas.slopes]
}

/// Spines beside each other, as seen from the side of a stem.
fn spines(canvas: &mut Canvas) {
    // What is between them has their colour, or their edges would be green.
    let [red, green, blue] = root(USUAL.color("twig")).map(|part| part as u8);
    for pixel in &mut canvas.picture[(SPINES[0] - 2) * LARGE[0]..] {
        *pixel = [red, green, blue, 0];
    }
    let mut random = Random(830);
    let size = SPINES_LONG / LARGE[0] as f32;
    let (twig, vein) = (USUAL.color("twig"), USUAL.color("vein"));
    // As many for each metre as in the lab, where they stand all around.
    let count = USUAL.number("spines") * 1600.0 * SPINES_LONG / LINES as f32;
    for _ in 0..count as usize {
        let long = USUAL.number("splong") / 1000.0 * random.between(0.5, 1.2) / size;
        let foot = random.between(0.0, LARGE[0] as f32);
        let lean = even(&mut random) * 0.3;
        for up in 0..(long as usize).min(SPINES[1] - SPINES[0]) {
            let part = up as f32 / long;
            // At least a pixel, or most of it would be gone.
            let half = (long * 0.07 * (1.0 - part)).max(0.6);
            let middle = foot + lean * up as f32;
            for x in (middle - half - 1.0).floor() as i32..=(middle + half + 1.0).ceil() as i32 {
                // How much of the pixel it covers, so that slanted ones have no steps.
                let covers = (half + 0.5 - (x as f32 + 0.5 - middle).abs()).clamp(0.0, 1.0);
                let x = x.rem_euclid(LARGE[0] as i32) as usize;
                let index = (SPINES[1] - up) * LARGE[0] + x;
                let before = canvas.picture[index][3];
                canvas.dot(index, blend(twig, vein, 0.5 * part), [0.0; 2]);
                canvas.picture[index][3] = before.max((covers * 255.0) as u8);
            }
        }
    }
}

/// A whole leaf from above, for those that are not close.
pub fn picture() -> Image {
    const TIMES: usize = 4;
    let frame = frame();
    let mut canvas = Canvas::new([SIDE; 2], 1.0, &USUAL, fresh());
    for index in 0..SIDE * SIDE {
        let (mut color, mut slope, mut count) = ([0.0; 3], [0.0; 2], 0);
        for part in 0..TIMES * TIMES {
            let at = [index % SIDE, index / SIDE];
            let part = [part % TIMES, part / TIMES];
            let at = [0, 1].map(|axis| {
                (at[axis] as f32 + (part[axis] as f32 + 0.5) / TIMES as f32) / SIDE as f32
            });
            let out = (at[0] * 2.0 - 1.0) * frame.wide;
            let x = (out.abs() + SEAM) / (frame.wide + SEAM) * LARGE[0] as f32;
            let [x, y] = [
                (x as usize).min(LARGE[0] - 1),
                (at[1] * TALL as f32) as usize,
            ];
            let half = &halves()[usize::from(out > 0.0)];
            if let Some(dot) = half.dots[y * LARGE[0] + x] {
                color = add(color, dot.color, 1.0);
                slope = [
                    slope[0] + dot.slope[0] * out.signum(),
                    slope[1] + dot.slope[1],
                ];
                count += 1;
            }
        }
        if count * 2 >= TIMES * TIMES {
            let one = 1.0 / count as f32;
            canvas.dot(index, color.map(|c| c * one), slope.map(|s| s * one));
        }
    }
    canvas.picture
}

// ---------------------------------------------------------------- models

/// How one leaf is bent, as `palmLeaf` in the lab. Lengths are those of the leaf.
struct Bends {
    curl: f32,
    fold: f32,
    saddle: f32,
    wave: f32,
    turns: [f32; 2],
    /// Half the angle of a lobe.
    lobe: f32,
}

impl Bends {
    fn new(random: &mut Random, lobe: f32) -> Self {
        let p = |name| USUAL.number(name);
        Self {
            curl: 0.4 * p("curl"),
            fold: p("fold"),
            saddle: 0.16 * p("saddle"),
            wave: 0.07 * p("wavesize"),
            turns: [0; 2].map(|_| random.between(0.0, std::f32::consts::TAU)),
            lobe,
        }
    }

    /// How high it is, how far out and in which direction from the front.
    fn high(&self, far: f32, angle: f32) -> f32 {
        let lobe = self.lobe * 2.0;
        let off = (angle - (angle / lobe).round() * lobe).abs();
        let waves =
            (angle * 5.0 + self.turns[0]).sin() + 0.6 * (angle * 11.0 + self.turns[1]).sin();
        let bend = self.saddle * (angle * 2.0).cos() + self.wave * waves - self.curl;
        far * off.sin() * self.fold + bend * far * far
    }
}

/// Where a leaf is, and what all its corners share.
struct Pose<'a> {
    leaf: &'a Leaf,
    side: Vector,
    bends: Bends,
    corner: TreeVertex,
}

impl<'a> Pose<'a> {
    fn new(leaf: &'a Leaf, bends: Bends, material: u8) -> Self {
        Self {
            leaf,
            side: cross(leaf.towards, leaf.up),
            bends,
            corner: TreeVertex {
                position: leaf.at,
                normal: leaf.up,
                open_sky: open_sky(leaf.below),
                color: tint(leaf.color, fresh()),
                material,
                uv: [0.0; 2],
                along_branch: leaf.at[1].max(0.0) * 0.5,
                moment: moment(leaf.at),
            },
        }
    }

    /// A corner of the bent leaf.
    fn at(&self, far: f32, angle: f32, uv: [f32; 2]) -> TreeVertex {
        const TURN: f32 = 0.04;
        let leaf = self.leaf;
        let (sin, cos) = angle.sin_cos();
        let out = add(leaf.towards.map(|part| part * cos), self.side, sin);
        let around = add(leaf.towards.map(|part| part * -sin), self.side, cos);
        let high = |far: f32, angle: f32| self.bends.high(far, angle);
        let place = add(leaf.at, out, far * leaf.long);
        let near = far.max(0.05);
        let rises = (high(near + 0.02, angle) - high(near - 0.02, angle)) / 0.04;
        let turns = (high(near, angle + TURN) - high(near, angle - TURN)) / (2.0 * TURN * near);
        TreeVertex {
            position: add(place, leaf.up, high(far, angle) * leaf.long),
            normal: unit(add(add(leaf.up, out, -rises), around, -turns)),
            uv,
            ..self.corner
        }
    }
}

/// How far out a leaf bends. With only one bend before its edge, one sees a straight line where a
/// lobe turns down.
const BENT: [f32; 3] = [0.38, 0.7, 1.0];

/// Two halves, each with a fan of triangles.
fn leaf(mesh: &mut TreeMesh, pose: &Pose, tiles: [usize; 2]) {
    let frame = frame();
    for (tile, side) in tiles.into_iter().zip([-1.0, 1.0]) {
        let first = mesh.vertices.len() as u32;
        let corner = |far: f32, ray: usize| {
            let angle = ray as f32 * frame.turn;
            let (sin, cos) = angle.sin_cos();
            let right = (far * sin + SEAM) / (frame.wide + SEAM);
            let down = (far * cos + frame.back) / (frame.back + frame.ahead);
            // A little of what is outside is cut off, or the other half would show there.
            let down = (tile as f32 + down.clamp(0.001, 0.999)) * TALL as f32 / LARGE[1] as f32;
            pose.at(far, angle * side, [right.min(0.999), down])
        };
        mesh.vertices.push(corner(0.0, 0));
        for (ray, far) in frame.rays.iter().enumerate() {
            mesh.vertices
                .extend(BENT.map(|part| corner(far * part, ray)));
        }
        const BENDS: u32 = BENT.len() as u32;
        for ray in 0..frame.rays.len() as u32 - 1 {
            let mut add = |[a, b, c]: [u32; 3]| {
                let triangle = if side > 0.0 { [a, b, c] } else { [a, c, b] };
                mesh.indices.extend(triangle.map(|corner| first + corner));
            };
            // On this ray, and on the next one.
            let at = |bend: u32| [ray, ray + 1].map(|ray| 1 + ray * BENDS + bend);
            let [here, next] = at(0);
            add([0, next, here]);
            for bend in 1..BENDS {
                let ([a, b], [c, d]) = (at(bend - 1), at(bend));
                add([a, b, c]);
                add([b, d, c]);
            }
        }
    }
}

/// A whole leaf as a card that is bent where its stalk begins.
fn card(mesh: &mut TreeMesh, pose: &Pose) {
    let frame = frame();
    let first = mesh.vertices.len() as u32;
    let tall = frame.back + frame.ahead;
    for ahead in [-frame.back, 0.25, frame.ahead] {
        for side in [-1.0, 1.0] {
            let out = side * frame.wide;
            let uv = [
                0.5 + side * 0.499,
                ((ahead + frame.back) / tall).clamp(0.002, 0.998),
            ];
            // Its corners are far beyond the edge, where it would bend too much.
            let far = out.hypot(ahead);
            let mut corner = pose.at(far, out.atan2(ahead), uv);
            let less = far.min(0.7) / far;
            let high = pose.bends.high(far, out.atan2(ahead)) * (less * less - 1.0);
            corner.position = add(corner.position, pose.leaf.up, high * pose.leaf.long);
            mesh.vertices.push(corner);
        }
    }
    let corners = [0, 3, 1, 0, 2, 3, 2, 5, 3, 2, 4, 5];
    mesh.indices.extend(corners.map(|corner| first + corner));
}

/// The stalk of a leaf. It moves with the leaf in the wind, but not at its foot.
fn stalk(mesh: &mut TreeMesh, pose: &Pose) {
    const SIDES: u32 = 3;
    let leaf = pose.leaf;
    let path = [
        (leaf.foot, 0.0007 + leaf.long * 0.007),
        (leaf.at, 0.0006 + leaf.long * 0.005),
    ];
    let color = root(USUAL.color("twig").map(|part| part * 6.0)).map(|part| part.min(255.0) as u8);
    let first = mesh.vertices.len();
    tube(mesh, &path, SIDES, color);
    for (index, vertex) in mesh.vertices[first..].iter_mut().enumerate() {
        vertex.moment = pose.corner.moment;
        if index > SIDES as usize {
            vertex.along_branch = pose.corner.along_branch;
        }
    }
}

/// Spines on a stem: strips that stand out from it on all sides.
fn spiny(mesh: &mut TreeMesh, path: &[(Vector, f32)], open_sky: f32) {
    let ahead = unit(add(path[path.len() - 1].0, path[0].0, -1.0));
    let right = unit(cross(ahead, [0.31, 0.1, 0.95]));
    let up = cross(right, ahead);
    let high = (SPINES[1] - SPINES[0]) as f32 * SPINES_LONG / LARGE[0] as f32;
    let rows = [SPINES[1] as f32 + 0.5, SPINES[0] as f32 + 0.5].map(|row| row / LARGE[1] as f32);
    for line in 0..LINES {
        let (sin, cos) = (line as f32 / LINES as f32 * std::f32::consts::TAU).sin_cos();
        let out = add(right.map(|part| part * cos), up, sin);
        let first = mesh.vertices.len() as u32;
        // Every line begins at another place of the strip.
        let mut far = line as f32 * 0.37 * SPINES_LONG;
        for (index, (at, radius)) in path.iter().enumerate() {
            if index > 0 {
                far += length(add(*at, path[index - 1].0, -1.0));
            }
            for (row, away) in rows.into_iter().zip([radius * 0.85, radius * 0.85 + high]) {
                mesh.vertices.push(TreeVertex {
                    position: add(*at, out, away),
                    normal: out,
                    open_sky,
                    color: [255; 3],
                    material: LEAVES,
                    uv: [far / SPINES_LONG, row],
                    along_branch: 0.0,
                    moment: 0.0,
                });
            }
        }
        for piece in 0..path.len() as u32 - 1 {
            let corners = [0, 2, 1, 1, 2, 3].map(|corner| first + piece * 2 + corner);
            mesh.indices.extend(corners);
        }
    }
}

/// Some of the places where a stem bends.
fn path(stem: &Stem, pieces: usize) -> Vec<(Vector, f32)> {
    let last = stem.path.len() - 1;
    let pieces = pieces.min(last);
    (0..=pieces)
        .map(|piece| stem.path[piece * last / pieces])
        .collect()
}

/// The bud at the end of a stem, which would be an open pipe without it.
fn bud(path: &[(Vector, f32)]) -> [(Vector, f32); 2] {
    let [(before, _), (end, radius)] = [path[path.len() - 2], path[path.len() - 1]];
    let ahead = unit(add(end, before, -1.0));
    [(1.0, 0.75), (2.2, 0.0)].map(|(far, part)| (add(end, ahead, radius * far), radius * part))
}

pub fn devils_club(seed: u64) -> TreeShape {
    let grown = grow(&USUAL, seed);
    both(|mesh, near| {
        let mut random = Random(seed + 1);
        for stem in &grown.stems {
            let (pieces, sides) = match (near, stem.order) {
                (true, 0) => (10, 7),
                (true, _) => (5, 5),
                (false, 0) => (3, 3),
                (false, _) => (1, 3),
            };
            let mut path = path(stem, pieces);
            let spiny_path = path.clone();
            if near {
                path.extend(bud(&path));
            }
            tube(mesh, &path, sides, wood(&USUAL, stem));
            if near && !stem.is_dead {
                spiny(mesh, &spiny_path, 0.8);
            }
        }
        for leaf_here in &grown.leaves {
            let bends = Bends::new(&mut random, frame().turn);
            let tiles = [0; 2].map(|_| random.below(HALVES as i32) as usize);
            if near {
                let pose = Pose::new(leaf_here, bends, LEAVES);
                stalk(mesh, &pose);
                leaf(mesh, &pose, tiles);
            } else {
                card(
                    mesh,
                    &Pose::new(leaf_here, bends, Picture::DevilsClub as u8),
                );
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::huckleberry::tests::leaf_area;

    /// How high and wide it is in the lab, in centimetres, and how many leaves it has: the
    /// average of twelve.
    const LAB: [f32; 3] = [164.0, 201.0, 30.6];

    #[test]
    fn it_is_as_large_as_in_the_lab_and_cheap() {
        let shape = devils_club(SEED);
        let leaves = grow(&USUAL, SEED).leaves.len();
        let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
        let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
        println!("{high:.0} cm high, {wide:.0} wide, {near} and {far} triangles, {leaves} leaves");
        for (mine, lab) in [high, wide, leaves as f32].into_iter().zip(LAB) {
            assert!((mine / lab - 1.0).abs() < 0.2, "{mine} and not {lab}");
        }
        assert!(near < 3_600 && far < 250, "{near} {far}");
    }

    #[test]
    fn far_ones_have_as_much_leaf_as_close_ones() {
        let shape = devils_club(SEED);
        let near = leaf_area(&shape.meshes[0], LEAVES, &large_pictures()[0], LARGE);
        let far = Picture::DevilsClub as u8;
        let far = leaf_area(&shape.meshes[1], far, &picture(), [SIDE; 2]);
        println!("{near:.2} and {far:.2} square metres");
        assert!((0.8..1.2).contains(&(far / near)));
    }

    /// Nothing of a leaf may be cut off by its triangles, or lobes would have straight edges.
    #[test]
    fn models_hold_whole_leaves() {
        let frame = frame();
        for hand in &hands() {
            for part in 0..1000 {
                let angle = part as f32 / 1000.0 * frame.turn * hand.longs.len() as f32;
                let ray = (angle / frame.turn) as usize;
                let (a, b) = (frame.rays[ray], frame.rays[ray + 1]);
                let off = angle - ray as f32 * frame.turn;
                let line =
                    a * b * frame.turn.sin() / (b * (frame.turn - off).sin() + a * off.sin());
                assert!(edge(hand, angle) <= line * 1.001, "at {angle}");
            }
        }
    }

    /// Any half has to fit to any other: they meet in the middle of the front lobe.
    #[test]
    fn halves_fit_together() {
        let [a, b] = halves();
        let seam = (SEAM / (frame().wide + SEAM) * LARGE[0] as f32) as usize;
        let filled = |half: &Half, row: usize| half.dots[row * LARGE[0] + seam].is_some();
        for row in 0..TALL {
            assert_eq!(filled(a, row), filled(b, row), "row {row}");
        }
        let count = (0..TALL).filter(|row| filled(a, *row)).count();
        assert!(count > TALL / 2, "{count}");
    }

    #[test]
    fn pictures_know_how_much_leaves_shine() {
        let shine = USUAL.number("gloss");
        let is_right = |pixel: &[u8; 4]| (f32::from(pixel[2]) / 255.0 - shine).abs() < 0.01;
        assert!(large_pictures()[1].iter().all(is_right));
    }
}
