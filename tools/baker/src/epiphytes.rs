//! Moss and lichen on the limbs of old trees. What was measured, and what is a guess, is in
//! docs/EPIPHYTES.md.
//!
//! Each possible tuft gets one number: how damp a place has to be for it to grow there, or for
//! hanging lichen, how high above the sea. The game draws those that suit the place of a tree. So
//! one model does for the whole map.

use render::Tuft;

use crate::{
    species::{Kind, Tree},
    tree_images::{Canvas, Image, bumps, mix},
    trees::{self, Cut, Vector, add, cross, length, unit},
};
use game::Random;

/// Canopies of the study with heights in metres were 55 to 60 m tall.
const CANOPY: f32 = 57.0;

/// What grows on trees here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kinds {
    /// Pale green strands, *Alectoria sarmentosa*.
    WitchsHair,
    /// Dark brown ones, *Bryoria*.
    Horsehair,
    /// Furry mats, *Isothecium* and *Antitrichia*.
    Moss,
    /// Pale green leaves like lettuce, *Lobaria oregana*.
    Lettuce,
}

/// The pictures, in the order of `pictures`.
const HAIR: [usize; 2] = [0, 1];
const HORSEHAIR: usize = 2;
const MOSS: usize = 3;
const CUSHION: usize = 4;
const LETTUCE: usize = 5;
/// Strands on the bark of trunks.
const ON_BARK: usize = 6;

/// A limb, or a part of one, as something to grow on.
pub struct Limb {
    /// The middle and radius of its wood on the tree.
    wood: Vec<(Vector, f32)>,
    /// How many years ago each of those places lost its needles. 0 if it still has some.
    bare: Vec<f32>,
    /// Where it begins, if it is alive and moves in the wind.
    moves_from: Option<Vector>,
}

/// The dead limbs of a tree.
pub fn dead(kind: &Kind, tree: &Tree) -> Vec<Limb> {
    let mut random = Random(tree.seed + 11_000);
    let limbs = trees::dead_limbs(kind, tree).into_iter().map(|limb| {
        let below = tree.years_below_crown(limb.height);
        // Nobody knows when those in the crown died. Bare twigs last some decades.
        let years = below.max(random.between(5.0, 70.0));
        Limb {
            bare: vec![years; limb.wood.len()],
            wood: limb.wood,
            moves_from: None,
        }
    });
    limbs.collect()
}

/// A living one. `wood` is what the game draws in its place, which begins at `start`.
pub fn living(tree: &Tree, cut: &Cut, wood: Vec<(Vector, f32)>, start: Vector) -> Limb {
    let last = wood.len().saturating_sub(1).max(1) as f32;
    let bare = (0..wood.len()).map(|at| {
        if cut.leafy == 0.0 {
            cut.years * 0.3
        } else {
            tree.bare_years(cut.years, cut.up, at as f32 / last)
        }
    });
    Limb {
        bare: bare.collect(),
        wood,
        moves_from: Some(start),
    }
}

/// How much of something there is at an age, compared to 400 years, from the three stands
/// of McCune (1993): 95, 145 and over 400 years old.
fn by_age(measured: [f32; 2], years: f32) -> f32 {
    let points = [
        (50.0, 0.0),
        (95.0, measured[0]),
        (145.0, measured[1]),
        (400.0, 1.0),
    ];
    let after = points.partition_point(|(age, _)| *age <= years);
    match after {
        0 => 0.0,
        4 => 1.0,
        _ => {
            let [(from, low), (to, high)] = [points[after - 1], points[after]];
            mix(low, high, (years - from) / (to - from))
        }
    }
}

/// From 0 to 1 around `middle`, as if limits of height were spread like a bell curve with
/// this standard deviation.
fn above(at: f32, middle: f32, spread: f32) -> f32 {
    1.0 / (1.0 + (-1.7 * (at - middle) / spread).exp())
}

impl Kinds {
    /// Hanging lichen grows in every old forest, and more of it further up in the mountains.
    /// Everything else follows how damp a place is.
    fn needs_height(self) -> bool {
        matches!(self, Self::WitchsHair | Self::Horsehair)
    }

    /// How much of it there is, from 0 to 1, at a part of the height of a canopy, and in a
    /// `place` from 0 to 1: how damp it is, or how high above the sea.
    fn share(self, high: f32, place: f32) -> f32 {
        // The limits are those of the Wind River forest. Zones move up where it is wetter.
        let metres = |metres: f32| metres / CANOPY;
        let higher = place - 0.5;
        match self {
            Self::WitchsHair => (0.35 + 0.65 * place) * mix(LOW_HAIR, 1.0, hair_zone(high)),
            Self::Horsehair => (0.12 + 0.5 * place) * above(high, metres(36.0), metres(7.0)),
            Self::Moss => place.powi(5) * above(-high, -metres(28.0) - 0.3 * higher, metres(6.0)),
            Self::Lettuce => {
                place.powi(4)
                    * above(high, metres(9.0), metres(6.0))
                    * above(-high, -metres(34.0) - 0.6 * higher, metres(6.0))
            }
        }
    }

    /// How damp, or how high above the sea, it has to be there for the luckiest `luck` of all
    /// places, if anywhere.
    fn needs(self, high: f32, luck: f32) -> Option<f32> {
        const STEPS: u32 = 50;
        (0..=STEPS)
            .map(|step| step as f32 / STEPS as f32)
            .find(|place| self.share(high, *place) > luck)
    }

    /// Compared to a tree of 400 years.
    fn on_tree(self, years: f32) -> f32 {
        match self {
            Self::WitchsHair | Self::Horsehair => by_age([0.17, 0.67], years),
            // Less at 145 years than at 95 there, so the average for both.
            Self::Moss => by_age([0.12, 0.12], years),
            Self::Lettuce => by_age([0.0, 0.0], years),
        }
    }

    /// The part of wood that it has reached, this many years after the needles fell.
    fn settled(self, years: f32) -> f32 {
        let usual = match self {
            Self::WitchsHair | Self::Horsehair => 30.0,
            Self::Moss => 50.0,
            Self::Lettuce => 60.0,
        };
        1.0 - (-years / usual).exp()
    }
}

/// Dead branches far below the crown have this part of the witch's hair that is up there, and
/// it is this much shorter. Both are guesses.
const LOW_HAIR: f32 = 0.25;
const SHORT: f32 = 0.35;

/// How much a part of the height of a canopy belongs to hair lichens, from 0 to 1.
fn hair_zone(high: f32) -> f32 {
    above(high, 22.0 / CANOPY, 11.0 / CANOPY)
}

/// How long something is that grows by `yearly` for `years`, and breaks off at a chance that
/// is always the same. Then the time since it last broke has an exponential distribution, and
/// so has its length, up to what it can have grown at all. `usual` is the average of very old
/// ones, and all are in metres.
fn grown(random: &mut Random, yearly: f32, usual: f32, years: f32) -> f32 {
    let luck = random.between(1e-4, 1.0);
    (-luck.ln() * usual).min(yearly * years)
}

/// Possible tufts for each metre of limb. What share of those there is comes on top.
const HAIR_TUFTS: f32 = 14.0;
const HORSEHAIR_TUFTS: f32 = 2.5;
const LETTUCE_TUFTS: f32 = 14.0;
/// Moss covers a limb in pieces of about this length.
const MOSS_PIECE: f32 = 0.35;
/// How much wider each piece is than its share of the limb, to overlap with the next.
const MOSS_WIDE: f32 = 1.35;
/// How far the sides of the picture can be bare, as a share of its width. Two pieces overlap
/// by more than twice that.
const MOSS_RAGGED: f32 = 0.11;
const _: () = assert!(MOSS_WIDE * (1.0 - 2.0 * MOSS_RAGGED) > 1.0);
/// And only wood at least this thick, in metres: it isn't on twigs.
const MOSS_WOOD: f32 = 0.05;

/// Everything on the limbs of a tree. `first_picture` is the number of the first of
/// `pictures`.
pub fn grow(tree: &Tree, limbs: &[Limb], first_picture: usize) -> Vec<Tuft> {
    let mut random = Random(tree.seed + 12_000);
    let years = tree.years();
    let mut tufts = Vec::new();
    for limb in limbs {
        // The same luck for all moss of a limb, or it would be in small pieces.
        let mossy = random.between(0.0, 1.0);
        for (ends, bare) in limb.wood.windows(2).zip(limb.bare.windows(2)) {
            let on = Piece {
                ends: [ends[0], ends[1]],
                bare: [bare[0], bare[1]],
                limb,
                tree,
                years,
                first_picture,
            };
            on.hair(&mut random, &mut tufts);
            on.lettuce(&mut random, &mut tufts);
            on.moss(mossy, &mut random, &mut tufts);
        }
    }
    on_faces(tree, first_picture, &mut tufts);
    tufts.sort_by(|a, b| a.order().total_cmp(&b.order()));
    tufts
}

/// How many patches of strands the trunk of an old tree can have, between which heights in
/// metres, and how many strands there are in each. Guesses: Ales wants them in some places.
const FACES: u32 = 15;
const FACES_HIGH: [f32; 2] = [1.6, 14.0];
const ON_FACE: u32 = 34;

/// Strands that hang from the bark of the trunk itself, in patches.
fn on_faces(tree: &Tree, first_picture: usize, tufts: &mut Vec<Tuft>) {
    let mut random = Random(tree.seed + 13_000);
    let grows = Kinds::WitchsHair.on_tree(tree.years());
    let highest = FACES_HIGH[1].min(tree.height * 0.4);
    for _ in 0..FACES {
        // More of them low, where someone on the ground sees them.
        let up = random.between(0.0, 1.0).powi(2);
        let middle = [mix(FACES_HIGH[0], highest, up), random.between(0.0, 1.0)];
        let is_there = random.between(0.0, 1.0) < grows;
        // Almost half of them grow everywhere, and the others only further up in the mountains.
        let from = random.between(-0.8, 1.0).max(0.0);
        let mut inner = Random(random.bits());
        if !is_there || tree.trunk < 0.5 {
            continue;
        }
        let around = std::f32::consts::TAU * tree.trunk_radius(middle[0]);
        let places: Vec<_> = (0..ON_FACE)
            .map(|_| {
                // Closer together in the middle of the patch.
                let [up, aside] =
                    [0.9, 0.55].map(|far| far * inner.between(-1.0, 1.0) * inner.between(0.2, 1.0));
                let height = (middle[0] + up).max(FACES_HIGH[0] - 0.4);
                [height, (middle[1] + aside / around).rem_euclid(1.0)]
            })
            .collect();
        for ([height, turn], bark) in places.iter().zip(tree.on_bark(&places)) {
            let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
            let long = (0.09 - 0.11 * inner.between(1e-3, 1.0).ln()).min(0.45);
            // Never into the ground.
            let long = long.min(height - 0.6);
            // Half of them show the picture the other way around.
            let wide = (0.08 + 0.5 * long)
                * if inner.bits().is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
            let wide = wide * inner.between(0.8, 1.25);
            let at = add(bark, [cos, 0.0, sin], 0.02);
            tufts.push(Tuft {
                at,
                along: [0.0, -long, 0.0],
                across: [-sin * wide, 0.0, cos * wide],
                picture: first_picture + ON_BARK,
                from,
                needs_height: true,
                light: tree.open_sky(at).max(0.6),
                bright: inner.between(0.8, 1.1),
                ..Tuft::default()
            });
        }
    }
}

/// A straight piece of a limb.
struct Piece<'a> {
    ends: [(Vector, f32); 2],
    bare: [f32; 2],
    limb: &'a Limb,
    tree: &'a Tree,
    /// Of the tree.
    years: f32,
    first_picture: usize,
}

impl Piece<'_> {
    fn long(&self) -> f32 {
        length(add(self.ends[1].0, self.ends[0].0, -1.0))
    }

    fn along(&self) -> Vector {
        unit(add(self.ends[1].0, self.ends[0].0, -1.0))
    }

    /// The middle and radius of the wood, and for how long it has been bare.
    fn at(&self, part: f32) -> (Vector, f32, f32) {
        let [(from, thick), (to, thin)] = self.ends;
        let place = std::array::from_fn(|axis| mix(from[axis], to[axis], part));
        let bare = mix(self.bare[0], self.bare[1], part);
        (place, mix(thick, thin, part), bare)
    }

    /// Limbs begin inside of the trunk.
    fn is_inside(&self, place: Vector) -> bool {
        let middle = self.tree.trunk_at(place[1].max(0.0));
        let away = (place[0] - middle[0]).hypot(place[2] - middle[2]);
        away < self.tree.trunk_radius(place[1].max(0.0)) + 0.04
    }

    /// `luck` decides whether something grows here, and how damp or high it has to be for that.
    fn needs(&self, kind: Kinds, place: Vector, bare: f32, luck: f32) -> Option<f32> {
        let chance = kind.on_tree(self.years) * kind.settled(bare);
        if self.is_inside(place) || luck >= chance {
            return None;
        }
        kind.needs(place[1] / self.tree.height, luck / chance)
    }

    /// A tuft without a shape.
    fn tuft(&self, at: Vector, on: Vector, picture: usize, from: f32) -> Tuft {
        let (out, moment) = self.limb.moves_from.map_or((0.0, 0.0), |start| {
            // As the shader has it for the branch: see `branch_corner` in branches.wgsl.
            let [x, y, z] = start;
            let moment = (x * 3.7 + y * 7.3 + z * 5.9).rem_euclid(1.0);
            (length(add(on, start, -1.0)), moment)
        });
        Tuft {
            at,
            picture: self.first_picture + picture,
            from,
            // Wood in the crown is never darker than this either.
            light: self.tree.open_sky(at).max(0.45),
            out,
            moment,
            bright: 1.0,
            ..Tuft::default()
        }
    }

    fn hair(&self, random: &mut Random, tufts: &mut Vec<Tuft>) {
        for (kind, rate) in [
            (Kinds::WitchsHair, HAIR_TUFTS),
            (Kinds::Horsehair, HORSEHAIR_TUFTS),
        ] {
            let count = (self.long() * rate + random.between(0.0, 1.0)) as u32;
            for _ in 0..count {
                let part = random.between(0.0, 1.0);
                let luck = random.between(0.0, 1.0);
                let [aside, bright, wide] = [(-0.9, 0.9), (0.8, 1.1), (0.8, 1.25)]
                    .map(|(low, high)| random.between(low, high));
                let mut inner = Random(random.bits());
                let (place, radius, bare) = self.at(part);
                let Some(from) = self.needs(kind, place, bare, luck) else {
                    continue;
                };
                // Wind breaks them off sooner where more of the sky is open.
                let sheltered = 1.0 - self.tree.open_sky(place);
                let (long, picture) = if kind == Kinds::WitchsHair {
                    let zone = hair_zone(place[1] / self.tree.height);
                    let usual = mix(0.14, 0.34, sheltered) * mix(SHORT, 1.0, zone);
                    let long = grown(&mut inner, 0.02, usual, bare).min(1.1);
                    (long, HAIR[(inner.bits() % 2) as usize])
                } else {
                    let usual = mix(0.07, 0.15, sheltered);
                    let long = grown(&mut inner, 0.01, usual, bare).min(0.4);
                    (long, HORSEHAIR)
                };
                if long < 0.05 {
                    continue;
                }
                // Mostly along the limb, so that neighbours make a curtain.
                let [x, _, z] = self.along();
                let (sin, cos) = aside.sin_cos();
                let across = unit([x * cos - z * sin, 0.0, x * sin + z * cos + 1e-6]);
                let wide = (0.05 + 0.4 * long) * wide;
                let start = add(place, [0.0, 1.0, 0.0], radius * 0.3);
                tufts.push(Tuft {
                    along: [0.0, -long - radius, 0.0],
                    across: across.map(|part| part * wide),
                    bright,
                    needs_height: kind.needs_height(),
                    // Light comes through thin strands from all sides.
                    light: self.tree.open_sky(start).max(0.8),
                    ..self.tuft(start, place, picture, from)
                });
            }
        }
    }

    fn lettuce(&self, random: &mut Random, tufts: &mut Vec<Tuft>) {
        let count = (self.long() * LETTUCE_TUFTS + random.between(0.0, 1.0)) as u32;
        for number in 0..count {
            let part = random.between(0.0, 1.0);
            let luck = random.between(0.0, 1.0);
            let [fall, bright, aside] =
                [(0.5, 1.3), (0.8, 1.1), (-0.5, 0.5)].map(|(low, high)| random.between(low, high));
            let mut inner = Random(random.bits());
            let (place, radius, bare) = self.at(part);
            let Some(from) = self.needs(Kinds::Lettuce, place, bare, luck) else {
                continue;
            };
            // Lobes grow up to 9 mm a year, on both sides. Several make a wad.
            let size = grown(&mut inner, 0.012, 0.1, bare).min(0.3) + 0.06;
            // It lies over the limb and hangs down on one side.
            let along = self.along();
            let side = if number % 2 == 0 { 1.0 } else { -1.0 };
            let out = unit(cross(along, [0.0, 1.0, 0.0])).map(|part| part * side);
            let (sin, cos) = fall.sin_cos();
            let down = add(out.map(|part| part * cos), [0.0, 1.0, 0.0], -sin);
            // Half of them show the picture the other way around.
            let across = unit(add(along, down, aside)).map(|part| part * side);
            let top = add(place, [0.0, 1.0, 0.0], radius + 0.02);
            tufts.push(Tuft {
                along: down.map(|part| part * size),
                across: across.map(|part| part * size),
                flat: 0.7,
                bright,
                ..self.tuft(add(top, down, -size * 0.25), place, LETTUCE, from)
            });
        }
    }

    /// In pieces: two cards like a roof on the limb, and what hangs down on both sides.
    fn moss(&self, mossy: f32, random: &mut Random, tufts: &mut Vec<Tuft>) {
        let count = (self.long() / MOSS_PIECE).ceil().max(1.0);
        let wide = self.long() / count;
        for number in 0..count as u32 {
            let part = (number as f32 + 0.5) / count;
            let luck = (mossy * 0.85 + random.between(0.0, 0.15)).min(1.0);
            let mut inner = Random(random.bits());
            let (place, radius, bare) = self.at(part);
            if radius * 2.0 < MOSS_WOOD {
                continue;
            }
            let Some(from) = self.needs(Kinds::Moss, place, bare, luck) else {
                continue;
            };
            let along = self.along();
            let out = unit(cross(along, [0.0, 1.0, 0.0]));
            let thick = 0.015 + grown(&mut inner, 0.001, 0.02, bare).min(0.05);
            let around = radius + thick;
            // At right angles to the limb, or steep wood would stick out of its moss.
            let over = cross(out, along);
            let at =
                |aside: f32, high: f32| add(add(place, out, aside * around), over, high * around);
            let bright = inner.between(0.85, 1.1);
            for side in [-1.0, 1.0] {
                let hangs = grown(&mut inner, 0.004, 0.07, bare).min(0.22);
                // The roof touches the wood halfway down. A steeper one would be inside of it.
                let cards = [
                    (CUSHION, at(0.0, 1.35), at(1.25 * side, 0.1), 0.7),
                    (
                        MOSS,
                        at(side, 0.45),
                        add(at(side, -0.6), [0.0, -1.0, 0.0], hangs),
                        0.2,
                    ),
                ];
                for (picture, top, bottom, flat) in cards {
                    tufts.push(Tuft {
                        along: add(bottom, top, -1.0),
                        across: along.map(|part| part * wide * MOSS_WIDE * side),
                        flat,
                        bright,
                        is_wrapped: true,
                        ..self.tuft(top, place, picture, from)
                    });
                }
            }
        }
    }
}

/// Everything there is a picture of. They hang from the first row of pixels.
pub fn pictures() -> Vec<Image> {
    vec![
        // Pale yellowish green, which stands out from needles even in the shade.
        hair(700, [186.0, 194.0, 146.0], 170, 0.0),
        hair(701, [178.0, 188.0, 136.0], 130, 0.0),
        hair(702, [66.0, 50.0, 38.0], 80, 0.0),
        moss([0.42, 0.72]),
        moss([0.95, 1.1]),
        lettuce(),
        hair(703, [150.0, 158.0, 122.0], 60, 0.5),
    ]
}

/// Strands with side branches. Most are short: see `grown`. They begin along a line, as on a
/// branch, or at any height down to a `ragged` part of the picture, as on bark.
pub fn hair(seed: u64, color: Vector, strands: u32, ragged: f32) -> Image {
    let mut canvas = Canvas::new();
    let mut random = Random(seed);
    for strand in 0..strands {
        // One goes all the way down.
        let long = if strand == 0 {
            0.96
        } else {
            grown(&mut random, 1.0, 0.42, 0.96).max(0.12)
        };
        // Together where they are attached, and apart further down.
        let from = random.between(0.22, 0.78);
        let from = if strand == 0 { 0.5 } else { from };
        let to = 0.5 + (from - 0.5) * random.between(1.0, 1.7);
        let top = if ragged > 0.0 && strand > 0 {
            ragged * random.between(0.0, 1.0)
        } else {
            0.0
        };
        let color = color.map(|part| part * random.between(0.72, 1.12));
        let waves = [(7.0, 0.02), (23.0, 0.008)].map(|(fast, much)| {
            let start = random.between(0.0, std::f32::consts::TAU);
            (fast * random.between(0.7, 1.4), much, start)
        });
        let bend = |down: f32| {
            let wave = |(fast, much, start): (f32, f32, f32)| (down * fast + start).sin() * much;
            let grows = (down * 6.0).min(1.0);
            mix(from, to, down) + waves.map(wave).iter().sum::<f32>() * grows
        };
        let steps = (long * 40.0) as u32 + 2;
        let at = |step: u32| {
            let down = long * step as f32 / steps as f32;
            [bend(down), top + down * (1.0 - top)]
        };
        for step in 0..steps {
            let thin = 1.0 - step as f32 / steps as f32;
            let width = 0.0045 + 0.006 * thin;
            canvas.line(at(step), at(step + 1), [width; 2], color);
            if random.between(0.0, 1.0) < 0.35 {
                // A side branch soon hangs down as well.
                let from = at(step);
                let long = random.between(0.03, 0.14) * (0.3 + thin);
                let aside = random.between(-0.45, 0.45) * long;
                let knee = [from[0] + aside, from[1] + long * 0.35];
                let end = [knee[0] + aside * 0.3, (from[1] + long).min(0.98)];
                canvas.line(from, knee, [0.004, 0.0035], color);
                canvas.line(knee, end, [0.0035, 0.002], color);
            }
        }
    }
    canvas.finish(color.map(|part| part * 0.85))
}

/// A mat of feathery stems that hang over each other, and end between two heights.
fn moss([least, most]: [f32; 2]) -> Image {
    let mut canvas = Canvas::new();
    let mut random = Random(710);
    const STEMS: u32 = 900;
    for stem in 0..STEMS {
        // The upper ones lie on the lower ones.
        let high = 1.0 - stem as f32 / STEMS as f32;
        let across = random.between(0.0, 1.0);
        // It hangs further down in some places.
        let deep = mix(least, most, bumps([across, 0.3], [7, 1], 711));
        let y = high * deep - 0.04;
        // Its sides are ragged, or the last piece on a limb would end like a cut carpet.
        let ragged = |seed| MOSS_RAGGED * bumps([0.3, y.rem_euclid(1.0)], [1, 6], seed);
        let x = mix(ragged(712), 1.0 - ragged(713), across);
        let long = random.between(0.1, 0.24);
        let lean = random.between(-0.35, 0.35);
        let dry = random.between(0.0, 1.0);
        let color = [mix(54.0, 96.0, dry), mix(78.0, 108.0, dry), 38.0];
        // Darker deep between the stems.
        let color = color.map(|part| part * random.between(0.6, 1.1));
        let end = [x + lean * long, y + long];
        canvas.line([x, y], end, [0.007, 0.004], color);
        for number in 0..12 {
            let part = number as f32 / 12.0;
            let from = [mix(x, end[0], part), mix(y, end[1], part)];
            let side = if number % 2 == 0 { 1.0 } else { -1.0 };
            let small = 0.032 * (1.1 - part) * random.between(0.7, 1.2);
            let to = [from[0] + side * small, from[1] + small * 0.75];
            canvas.line(from, to, [0.006, 0.003], color.map(|part| part * 1.1));
        }
    }
    canvas.finish([66.0, 84.0, 36.0])
}

/// A wad of lobes, the outer ones first.
fn lettuce() -> Image {
    let mut canvas = Canvas::new();
    let mut random = Random(720);
    const LOBES: u32 = 150;
    for lobe in 0..LOBES {
        let out = 1.0 - lobe as f32 / LOBES as f32;
        let turn = lobe as f32 * 2.4 + random.between(-0.3, 0.3);
        // Wads are ragged: they reach further out in some directions.
        let ragged = 0.62 + 0.24 * (turn * 2.0 + 1.0).sin() + 0.14 * (turn * 5.0).sin();
        let far = out.sqrt() * 0.4 * ragged * random.between(0.8, 1.05);
        let middle = [0.5 + turn.cos() * far, 0.5 + turn.sin() * far];
        let size = random.between(0.035, 0.075);
        // Here and there an edge shows its pale underside.
        let is_turned = random.between(0.0, 1.0) < 0.14;
        let color = if is_turned {
            [164.0, 158.0, 122.0]
        } else {
            [132.0, 150.0, 92.0].map(|part| part * random.between(0.78, 1.1))
        };
        canvas.lobe(middle, size, 7200 + u64::from(lobe), color);
    }
    canvas.finish([140.0, 150.0, 100.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::KINDS;

    /// How much of something there is on average between two parts of the height.
    fn average(kind: Kinds, [low, high]: [f32; 2], damp: f32) -> f32 {
        let at = |step: u32| kind.share(mix(low, high, (step as f32 + 0.5) / 20.0), damp);
        (0..20).map(at).sum::<f32>() / 20.0
    }

    /// A tree with only its dead limbs.
    fn on(number: usize) -> Vec<Tuft> {
        let kind = &KINDS[0];
        let tree = &kind.trees[number];
        grow(tree, &dead(kind, tree), 0)
    }

    #[test]
    fn zones_follow_each_other_from_the_ground_up() {
        let [low, middle, top] = [[0.0, 0.33], [0.33, 0.66], [0.66, 1.0]];
        let share = |kind, zone| average(kind, zone, 1.0);
        assert!(share(Kinds::Moss, low) > 3.0 * share(Kinds::Moss, top));
        let lettuce = [low, middle, top].map(|zone| share(Kinds::Lettuce, zone));
        assert!(
            lettuce[1] > lettuce[0] && lettuce[1] > lettuce[2],
            "{lettuce:?}"
        );
        assert!(share(Kinds::WitchsHair, top) > 2.0 * share(Kinds::WitchsHair, low));
        assert!(share(Kinds::Horsehair, top) > 5.0 * share(Kinds::Horsehair, low));
    }

    #[test]
    fn large_ones_are_rare_except_where_it_is_very_wet() {
        for kind in [Kinds::Moss, Kinds::Lettuce] {
            let [typical, wet] = [0.4, 1.0].map(|damp| average(kind, [0.2, 0.7], damp));
            assert!(typical < 0.05 * wet, "{kind:?} {typical} {wet}");
        }
        // Whoever is there in a dry place is also there in a wetter one, or in a low forest and a
        // higher one. A third of the hanging lichen grows everywhere.
        for (kind, high, lucks) in [
            (Kinds::Moss, 0.3, [0.01, 0.1, 0.4]),
            (Kinds::WitchsHair, 0.6, [0.35, 0.45, 0.55]),
        ] {
            for luck in lucks {
                assert!(
                    kind.needs(high, luck) < kind.needs(high, luck * 1.5),
                    "{kind:?} {luck}"
                );
            }
        }
        assert_eq!(Kinds::WitchsHair.needs(0.6, 0.1), Some(0.0));
        assert_eq!(Kinds::Lettuce.needs(0.5, 1.0), None);
    }

    #[test]
    fn hanging_lichen_grows_in_every_old_forest_and_most_of_it_high_up() {
        let hair = |zone, place| average(Kinds::WitchsHair, zone, place);
        let [low, top] = [[0.0, 0.33], [0.66, 1.0]];
        // In the lowest forests too, and more in the mountains.
        assert!(hair(top, 0.0) > 0.3 && hair(top, 1.0) > 2.0 * hair(top, 0.0));
        // Some of it on dead branches far down.
        assert!(hair(low, 0.5) > 0.2 * hair(top, 0.5));
        let old = on(5);
        let long = |is_low: bool| {
            let strands = old.iter().filter(|tuft| HAIR.contains(&tuft.picture));
            let height = KINDS[0].trees[5].height;
            let there = strands.filter(|tuft| (tuft.at[1] < height * 0.3) == is_low);
            let all: Vec<f32> = there.map(|tuft| -tuft.along[1]).collect();
            assert!(all.len() > 20, "{is_low} {}", all.len());
            all.iter().sum::<f32>() / all.len() as f32
        };
        assert!(
            long(true) < 0.8 * long(false),
            "{} {}",
            long(true),
            long(false)
        );
        for tuft in &old {
            let is_hair = tuft.picture <= HORSEHAIR || tuft.picture == ON_BARK;
            assert_eq!(tuft.needs_height, is_hair);
        }
    }

    #[test]
    fn strands_have_the_lengths_that_growth_and_breaking_give() {
        let mut random = Random(1);
        let mut lengths = |years| {
            let all = (0..4000).map(|_| grown(&mut random, 0.02, 0.3, years));
            all.collect::<Vec<f32>>()
        };
        let old = lengths(1000.0);
        let average = old.iter().sum::<f32>() / 4000.0;
        assert!((average - 0.3).abs() < 0.02, "{average}");
        // Half as many for every 21 cm more.
        let longer = |than: f32| old.iter().filter(|long| **long > than).count() as f32;
        assert!((longer(0.416) / longer(0.208) - 0.5).abs() < 0.05);
        // Those on a limb that has been bare for 5 years can't be longer than 10 cm.
        let young = lengths(5.0);
        assert!(young.iter().all(|long| *long <= 0.1));
    }

    #[test]
    fn only_old_trees_have_leafy_lichens() {
        assert_eq!(Kinds::Lettuce.on_tree(140.0), 0.0);
        assert!(Kinds::Lettuce.on_tree(300.0) > 0.5);
        assert_eq!(Kinds::WitchsHair.on_tree(500.0), 1.0);
        // A sapling and a young tree have next to nothing.
        assert!(on(0).is_empty() && on(1).len() < 20, "{}", on(1).len());
        let old = on(5);
        assert!(old.iter().any(|tuft| tuft.picture == LETTUCE));
        assert!(old.is_sorted_by(|a, b| a.order() <= b.order()));
        assert_eq!(old, on(5));
    }

    #[test]
    fn dead_limbs_are_where_their_wood_gets_drawn() {
        let kind = &KINDS[0];
        // One that stands, and one whose top hangs down.
        for number in [5, 9] {
            let tree = &kind.trees[number];
            let mesh = &trees::shape(kind, tree).meshes[0];
            let limbs = trees::dead_limbs(kind, tree);
            assert!(limbs.len() > 20);
            for (place, radius) in limbs.iter().flat_map(|limb| &limb.wood) {
                let around = mesh.vertices.iter().filter(|vertex| {
                    let away = length(add(vertex.position, *place, -1.0));
                    (away - radius).abs() < 2e-3
                });
                let count = around.count();
                assert!(count >= 3, "{number}: {count} corners around {place:?}");
            }
        }
    }

    #[test]
    fn moss_covers_the_wood_of_steep_limbs_too() {
        let tree = &KINDS[0].trees[5];
        const RADIUS: f32 = 0.08;
        for steep in [0.0, 1.0, -2.0] {
            let along = unit([1.0, steep, 0.0]);
            let start = [3.0, tree.height * 0.2, 0.0];
            let limb = |_| Limb {
                wood: vec![(start, RADIUS), (add(start, along, 2.0), RADIUS)],
                bare: vec![200.0; 2],
                moves_from: None,
            };
            let limbs: Vec<Limb> = (0..20).map(limb).collect();
            let tufts = grow(tree, &limbs, 0);
            let mut roofs = tufts
                .iter()
                .filter(|tuft| tuft.picture == CUSHION)
                .peekable();
            assert!(roofs.peek().is_some());
            for roof in roofs {
                // All along the card, from its top to its lower edge.
                for part in 0..=10 {
                    let place = add(roof.at, roof.along, part as f32 / 10.0);
                    let away = add(place, start, -1.0);
                    let away = length(cross(away, along));
                    assert!(away > RADIUS, "{steep} {part} {away}");
                }
                // The mat on its side begins further up than the roof ends.
                let side = tufts
                    .iter()
                    .filter(|tuft| tuft.picture == MOSS)
                    .find(|tuft| tuft.across == roof.across && tuft.from == roof.from);
                let over = cross(unit(cross(along, [0.0, 1.0, 0.0])), along);
                let high = |place: Vector| {
                    let away = add(place, start, -1.0);
                    (0..3).map(|axis| away[axis] * over[axis]).sum::<f32>()
                };
                let side = side.expect("both have the same width and luck");
                assert!(high(side.at) > high(add(roof.at, roof.along, 1.0)));
                assert!(roof.is_wrapped && side.is_wrapped);
            }
        }
    }

    #[test]
    fn strands_hang_from_the_faces_of_some_old_trunks() {
        let faces = |number: usize| {
            let mut tufts = Vec::new();
            on_faces(&KINDS[0].trees[number], 0, &mut tufts);
            tufts
        };
        assert!(faces(0).is_empty() && faces(1).is_empty());
        let tree = &KINDS[0].trees[5];
        let old = faces(5);
        assert!(old.len() > 50, "{}", old.len());
        // More of them where it is higher.
        let low = old.iter().filter(|tuft| tuft.from == 0.0).count();
        assert!(low < old.len(), "{low}");
        for tuft in &old {
            let [x, y, z] = tuft.at;
            let middle = tree.trunk_at(y);
            let away = (x - middle[0]).hypot(z - middle[2]) / tree.trunk_radius(y);
            assert!(tuft.needs_height && (0.7..1.9).contains(&away), "{away}");
            assert!(y + tuft.along[1] > 0.5);
        }
    }

    #[test]
    fn hair_hangs_straight_down_outside_of_the_trunk() {
        let tree = &KINDS[0].trees[5];
        let mut count = 0;
        for tuft in on(5) {
            let middle = tree.trunk_at(tuft.at[1]);
            let away = (tuft.at[0] - middle[0]).hypot(tuft.at[2] - middle[2]);
            assert!(away > tree.trunk_radius(tuft.at[1]) * 0.9, "{away}");
            assert!((0.0..=1.0).contains(&tuft.from));
            if HAIR.contains(&tuft.picture) {
                count += 1;
                assert_eq!([tuft.along[0], tuft.along[2]], [0.0; 2]);
                assert!((0.05..1.2).contains(&-tuft.along[1]));
            }
        }
        assert!(count > 100, "{count}");
    }
}
