//! Builds the forest floor in the order that Ales described: around the trees, first rocks and
//! logs, then large plants, then sticks that come to rest on all of it, then the blanket of
//! litter over that, and low plants on top.
//!
//! Everything is the same wherever the camera is: things only depend on what is close to them.

use render::{Foot, MOSAIC_SIDE, Tree, tilt};
use sim::{GroundMaps, HeightMap, OPEN_WATER};

use super::{
    ALL, LIMB_HALF, LOG_TOPS, LOW_REACH, Litter, PICTURE_REACH, Planter, REACH, SEED, SHED_REACH,
    THIN_TRUNK, Undergrowth,
    conditions::Conditions,
    has_pictures, kind,
    lab_ground::{self, LAB_STICKS},
    litter::{self, Gathers},
    litterfall::more_twigs,
    luck,
    room::{self, Bodies, Body},
    squares,
    sticks::{Relief, rest},
};
use crate::{damp::TYPICAL, forest::Trunk, random::Random};

/// Things this much further away than what is planted can still take room from it, in metres: half
/// of the longest tree, how far a piece of it can roll, and half of what that touches.
const MARGIN: i32 = 40;
/// Sticks are laid down this far around the camera, in metres. The outermost ones may lie
/// differently from another place, so they are left out in the end.
const STICK_REACH: i32 = LOW_REACH + 8;
/// How wide the litter is that sticks lie on: more than the part that gets drawn, or they would
/// move when the camera does.
const LITTER_METRES: i32 = 2 * (STICK_REACH + 16);
/// How much of its reach a plant needs beside something hard: leaves bend around it.
const BENDS: f32 = 0.55;
/// The same beside another tree's low branches, and how much of those has to stay free.
const BELOW_BRANCHES: [f32; 2] = [0.4, 0.6];
/// A plant can stand this far from where it was sown, in metres, to get around something.
const MOST_MOVED: f32 = 1.5;
/// No stick lies higher above the ground than this at its middle, in metres.
const HIGHEST_STICK: f32 = 0.6;
/// How much of the space between sticks litter fills.
const FILLED: f32 = 0.6;
/// Where litter is this thick in metres, there are as many sticks as the lab's place wants. At
/// most so many of 256 times as many lie where it is thicker.
const USUALLY_THICK: f32 = 0.09;
const MOST_GATHERED: i32 = 384;
/// How many sticks stand up from the litter with one end in it, in parts of `ALL`, and how steep
/// they are at most.
const STANDING: i32 = 44;
const STEEPEST: f32 = 0.5;
/// How deep that end is in the litter, how much of the stick is near it, and how high the other
/// end gets at most. In metres.
const BURIED: [f32; 3] = [0.04, 0.25, 0.55];

/// How much fine debris gathers right beside a trunk, a rotten log and a plant on thin stalks: see
/// [`Gathers::much`]. One plant alone is hardly enough. All are guesses, by eye.
const AT_TRUNKS: f32 = 1.15;
const AT_LOGS: f32 = 0.6;
const AT_STALKS: f32 = 0.48;
/// The third stage of decay, when a log has seedlings on it and falls apart.
const ROTTEN: u8 = 2;
/// Between the pieces of a rotten log lies what crumbled off both.
const AT_BREAKS: f32 = 0.8;
/// Except at trunks, all of it stays up to the first slope and none from the second on, in parts of `ALL` for 45
/// degrees: about 7 and 17 degrees.
const LEVEL: [i32; 2] = [30, 80];

/// Plants with thin stalks, that small things blow between.
fn has_stalks(model: u8) -> bool {
    matches!(
        model,
        kind::LARGE_FERN | kind::SMALL_FERN | kind::FERNS
            ..=kind::UNEVEN_FERN | kind::LADY_FERN | kind::DEVILS_CLUB | kind::RED_HUCKLEBERRY
    )
}

pub(super) struct Layers {
    pub things: Vec<Tree>,
    pub litter: Litter,
    pub cells: Vec<[u16; 4]>,
    pub conditions: Conditions,
}

/// A rock or a log that would like to lie somewhere, with what grows on it.
pub(super) struct Solid {
    pub things: Vec<Tree>,
    pub body: Body,
    pub rank: (u8, u32),
}

/// A large plant that would like to stand somewhere.
struct Large {
    thing: Tree,
    reach: f32,
}

/// A stick before it has come to rest.
struct Stick {
    at: [f32; 2],
    model: usize,
    size: i32,
    /// How steeply it stands up from the litter, or 0 if it lies.
    stands: f32,
    random: Random,
}

pub(super) fn grow(
    map: &HeightMap,
    ground: &GroundMaps,
    undergrowth: &Undergrowth,
    around: [i32; 2],
) -> Layers {
    let corners = corners(around);
    let planter = Planter::in_layers(map, ground, undergrowth, corners[0], corners[1]);
    grow_in(planter, around)
}

/// The corners of everything that is planted for the floor around a place, in metres.
pub(super) fn corners(around: [i32; 2]) -> [[i32; 2]; 2] {
    let reach = PICTURE_REACH + MARGIN;
    [-reach - 16, reach + 16].map(|far| around.map(|at| (at + far) & !15))
}

/// The same with a planter for those corners.
pub(super) fn grow_in(mut planter: Planter, around: [i32; 2]) -> Layers {
    let (ground, corners) = (planter.ground, corners(around));
    let reach = PICTURE_REACH + MARGIN;
    for (corner, _) in squares(ground, around, reach) {
        planter.square(corner);
    }
    let (mut solids, plants, mut others) = planter.sorted();
    let logs = planter.broken_logs(&solids, corners);
    solids.extend(logs);
    let solids = strongest(solids, corners);
    let outlines = solids.iter().map(|solid| solid.body).collect();
    let bodies = Bodies::new(outlines, corners[0], corners[1]);
    let plants = planter.with_room(plants, &bodies, corners);

    let all_solid = solids.iter().flat_map(|solid| &solid.things);
    let first = litter::first_around(around, LITTER_METRES);
    let mut litter = planter.collect(first, LITTER_METRES, all_solid.clone());
    let mut relief = Relief::new(around, STICK_REACH + 8);
    all_solid.for_each(|thing| planter.cover_with(&mut relief, thing));
    let cells = planter.cells(around);
    let mut sticks = std::mem::take(&mut others.limbs);
    planter.lay_limbs(&mut sticks, &mut relief, &litter, &bodies, &plants);
    let near: Vec<_> = squares(ground, around, STICK_REACH)
        .map(|(corner, _)| corner)
        .collect();
    planter.lay_sticks(&near, &cells, &mut relief, &litter, &bodies, &plants);
    sticks.append(&mut planter.things);
    litter.fill(|at, thick| FILLED * relief.above(at, thick));
    let logs = solids.iter().flat_map(|solid| &solid.things);
    planter.gather_debris(&mut litter, logs, &plants);
    litter.grow_moss(SEED + 32, around);
    planter.litter = Some(litter);

    for corner in near {
        planter.ground_cover(corner, &bodies);
    }
    let mut things = std::mem::take(&mut planter.things);
    let away = |thing: &Tree| {
        let [x, z] = [0, 1].map(|axis| thing.at[axis] - around[axis] as f32);
        x.hypot(z)
    };
    let low = LOW_REACH as f32;
    things.extend(sticks);
    things.retain(|thing| away(thing) < low || is_limb(thing.model) && away(thing) < REACH as f32);
    let plants = plants.into_iter().map(|plant| plant.thing);
    for mut thing in plants.chain(others.held) {
        let reach = if has_pictures(thing.model) {
            PICTURE_REACH
        } else {
            REACH
        };
        if away(&thing) < reach as f32 {
            planter.raise(&mut thing);
            things.push(thing);
        }
    }
    let solids = solids.into_iter().flat_map(|solid| solid.things);
    things.extend(solids.filter(|thing| away(thing) < REACH as f32 + 8.0));
    for thing in &mut things {
        planter.grow_moss(thing);
    }
    Layers {
        things,
        litter: (planter.litter.as_ref())
            .expect("it was just made")
            .cropped(around),
        cells,
        conditions: (planter.conditions).expect("it is a floor in layers"),
    }
}

fn is_limb(model: u8) -> bool {
    (kind::LIMBS..kind::FERNS).contains(&model)
}

/// Only those that nothing stronger lies in the way of.
fn strongest(solids: Vec<Solid>, [from, to]: [[i32; 2]; 2]) -> Vec<Solid> {
    let bodies = Bodies::new(solids.iter().map(|solid| solid.body).collect(), from, to);
    let stays: Vec<_> = (solids.iter())
        .map(|solid| {
            !bodies.near(&solid.body, 0.0).any(|other| {
                // Rubble and boulders may lean on each other, but nothing lies inside of a log.
                let (other, body) = (&solids[other], &bodies.all[other]);
                let is_rubble = solid.rank.0 >= 4 && other.rank.0 >= 4;
                let lean = if is_rubble { 0.3 } else { 0.1 };
                let into = lean * solid.body.radius.min(body.radius);
                other.rank < solid.rank && solid.body.gap(body) < -into
            })
        })
        .collect();
    (solids.into_iter().zip(stays))
        .filter_map(|(solid, stays)| stays.then_some(solid))
        .collect()
}

/// What isn't a rock, a log or a large plant that stands by itself.
#[derive(Default)]
struct Others {
    limbs: Vec<Tree>,
    /// On trunks.
    held: Vec<Tree>,
}

impl Planter<'_> {
    /// Takes all things that `square` has planted, and sorts them.
    fn sorted(&mut self) -> (Vec<Solid>, Vec<Large>, Others) {
        let (mut solids, mut plants) = (Vec::<Solid>::new(), Vec::new());
        let mut others = Others::default();
        for thing in std::mem::take(&mut self.things) {
            if let Some((rank, body)) = room::solid(&thing, &self.turns) {
                // Trees were there first.
                if !self.hits_trunk(&body, -0.05) {
                    solids.push(Solid {
                        rank: (rank, room::strength(thing.at)),
                        things: vec![thing],
                        body,
                    });
                }
            } else if let Some(reach) = room::reach(&thing) {
                plants.push(Large { thing, reach });
            } else if is_limb(thing.model) {
                others.limbs.push(thing);
            } else if matches!(thing.model, kind::HALF_FERN | kind::YOUNG_RED_HUCKLEBERRY) {
                // They come right after the rock or the log that they grow on.
                let holds = |solid: &&mut Solid| {
                    solid.rank.0 < 3 && solid.body.away(thing.at) < solid.body.radius * 2.5
                };
                match solids.last_mut().filter(holds) {
                    Some(solid) => solid.things.push(thing),
                    None if thing.model == kind::HALF_FERN && self.is_at_trunk(thing.at, 48) => {
                        others.held.push(thing);
                    }
                    None => {}
                }
            }
        }
        (solids, plants, others)
    }

    /// Whether there is less than `room` between something and a trunk, in metres.
    pub(super) fn hits_trunk(&self, body: &Body, room: f32) -> bool {
        let [a, b] = body.ends;
        let middle = [0, 1].map(|axis| (a[axis] + b[axis]) / 2.0);
        // Trunks have a foot that is up to about 2 m wide.
        let far = (b[0] - a[0]).hypot(b[1] - a[1]) / 2.0 + body.radius + room + 2.0;
        let sixteenths = middle.map(|at| (at * 16.0) as i32);
        (self.trunks.near(sixteenths, (far * 16.0) as i32)).any(|trunk| {
            let at = trunk.at.map(|at| at as f32 / 16.0);
            body.away(at) < body.radius + trunk.radius as f32 / 100.0 + room
        })
    }

    /// Moves plants away from trunks, low branches, rocks and logs, and leaves out those that have
    /// no room there or are too close to a larger one.
    fn with_room(
        &self,
        plants: Vec<Large>,
        solids: &Bodies,
        [from, to]: [[i32; 2]; 2],
    ) -> Vec<Large> {
        let plants: Vec<_> = (plants.into_iter())
            .filter_map(|plant| self.moved(plant, solids))
            .collect();
        let outlines = plants
            .iter()
            .map(|plant| Body::round(plant.thing.at, plant.reach));
        let bodies = Bodies::new(outlines.collect(), from, to);
        let rank = |plant: &Large| {
            let wide = (plant.reach * 100.0) as i32;
            (wide, room::strength(plant.thing.at))
        };
        let stays: Vec<_> = (plants.iter().zip(&bodies.all))
            .map(|(plant, body)| {
                !bodies.near(body, 0.0).any(|number| {
                    let other = &plants[number];
                    let close = room::closeness(plant.thing.model, other.thing.model);
                    rank(other) > rank(plant)
                        && body.away(other.thing.at) < (plant.reach + other.reach) * close
                })
            })
            .collect();
        (plants.into_iter().zip(stays))
            .filter_map(|(plant, stays)| stays.then_some(plant))
            .collect()
    }

    /// A plant where it has room, close to where it was sown.
    fn moved(&self, mut plant: Large, solids: &Bodies) -> Option<Large> {
        let from = plant.thing.at;
        let reach = plant.reach;
        for _ in 0..4 {
            let at = plant.thing.at;
            // How far it has to go, and away from where.
            let mut worst = (0.02, at);
            let mut look = |other: [f32; 2], needs: f32| {
                let missing = needs - (at[0] - other[0]).hypot(at[1] - other[1]);
                if missing > worst.0 {
                    worst = (missing, other);
                }
            };
            for number in solids.near(&Body::round(at, reach), 0.0) {
                let body = &solids.all[number];
                look(body.closest(at), body.radius + reach.min(1.2) * BENDS);
            }
            let sixteenths = at.map(|at| (at * 16.0) as i32);
            for trunk in self.trunks.near(sixteenths, 6 * 16) {
                let there = trunk.at.map(|at| at as f32 / 16.0);
                look(
                    there,
                    trunk.radius as f32 / 100.0 * 1.2 + reach.min(1.2) * BENDS,
                );
                let [own, free] = BELOW_BRANCHES;
                if trunk.skirt > 0 {
                    look(there, trunk.skirt as f32 / 100.0 * free + reach * own);
                }
            }
            let (missing, other) = worst;
            if other == at {
                // Nothing is in the way, or it stands right on it.
                if missing > 0.02 {
                    return None;
                }
                if at != from {
                    plant.thing.ground = self.height(at);
                    if self.site(at).patch.wetness == OPEN_WATER {
                        return None;
                    }
                }
                return Some(plant);
            }
            let away = [at[0] - other[0], at[1] - other[1]];
            let long = away[0].hypot(away[1]).max(1e-3);
            let step = (missing + 0.02) / long;
            plant.thing.at = [at[0] + away[0] * step, at[1] + away[1] * step];
            let moved = [0, 1].map(|axis| plant.thing.at[axis] - from[axis]);
            if moved[0].hypot(moved[1]) > MOST_MOVED {
                return None;
            }
        }
        None
    }

    /// Adds a rock or a log to what sticks can lie on.
    fn cover_with(&self, relief: &mut Relief, thing: &Tree) {
        let Some((rank, body)) = room::solid(thing, &self.turns) else {
            return;
        };
        // What leans on a trunk is loose.
        if rank == 3 {
            return;
        }
        let [a, b] = body.ends;
        let wide = body.radius;
        let low = [0, 1].map(|axis| a[axis].min(b[axis]) - wide);
        let high = [0, 1].map(|axis| a[axis].max(b[axis]) + wide);
        relief.put(low, high, |at| self.top_of(thing, &body, at));
    }

    /// How high a rock or a log reaches above the ground at a place, given its outline.
    pub(super) fn top_of(&self, thing: &Tree, body: &Body, at: [f32; 2]) -> f32 {
        let size = room::scale(thing);
        let [x, z] = self.turns[usize::from(thing.turn) / 4];
        let slope = super::untilt(thing.pull);
        let log = super::log_shape(thing.model);
        let off = [at[0] - thing.at[0], at[1] - thing.at[1]];
        if let Some(super::LogShape {
            long, ends, decay, ..
        }) = log
        {
            let far = off[0] * x + off[1] * z;
            let beside = (off[1] * x - off[0] * z).abs();
            let part = (far / (long * size) + 0.5).clamp(0.0, 1.0);
            let radius = (ends[0] + (ends[1] - ends[0]) * part) / 2.0 * size;
            if beside >= radius || far.abs() > long * size / 2.0 {
                return 0.0;
            }
            // Round on top, and as high as its decay leaves it.
            let round = (1.0 - (beside / radius).powi(2)).sqrt();
            let top = radius * LOG_TOPS[usize::from(decay)] * (0.5 + 0.5 * round);
            thing.ground + slope * far + top - self.height(at)
        } else {
            let away = body.away(at) / body.radius;
            let round = (1.0 - away * away).max(0.0).sqrt();
            room::rock_height(thing.model) * size * round
        }
    }

    /// Lets something long come to rest at a place, towards one of a few turns. Then it is part of
    /// what others lie on. `sinks` is how much of the loose litter carries it, and `stands` how
    /// steeply it stands up with one end in the ground, or 0.
    #[expect(clippy::too_many_arguments, reason = "all of it is about one stick")]
    fn come_to_rest(
        &self,
        at: [f32; 2],
        [half, thick]: [f32; 2],
        [sinks, stands]: [f32; 2],
        random: &mut Random,
        relief: &mut Relief,
        litter: &Litter,
        is_free: impl Fn(&Body) -> bool,
    ) -> Option<(i32, f32, f32)> {
        const APART: f32 = 0.125;
        let steps = ((half / APART) as usize).clamp(2, 40);
        let step = half / steps as f32;
        let first = random.below(64);
        for number in 0..5 {
            let turn = (first + number * 13) % 64;
            let [x, z] = self.turns[turn as usize];
            let body = Body {
                ends: [-half, half].map(|far| [at[0] + x * far, at[1] + z * far]),
                radius: thick / 2.0,
            };
            if !is_free(&body) {
                continue;
            }
            let mut heights = [0.0; 81];
            let heights = &mut heights[..=2 * steps];
            let mut below = 0.0;
            for (index, height) in heights.iter_mut().enumerate() {
                let far = (index as f32 - steps as f32) * step;
                let there = [at[0] + x * far, at[1] + z * far];
                let ground = self.height(there);
                *height = ground + relief.at(there).max(litter.at(there) * sinks);
                if index == steps {
                    below = ground;
                }
            }
            if stands > 0.0 {
                let there = [at[0] - x * half, at[1] - z * half];
                let is_soft = (0..=2).all(|part| {
                    let far = BURIED[1] * part as f32 / 2.0;
                    relief.at([there[0] + x * far, there[1] + z * far]) < 0.03
                });
                let far_end = [at[0] + x * half, at[1] + z * half];
                let end = self.height(there) + litter.at(there) * sinks - BURIED[0];
                let slope = (self.height(far_end) - end) / (2.0 * half)
                    + stands.min(BURIED[2] / (2.0 * half));
                // Above everything but the litter that its end is in.
                let is_above = (heights.iter().enumerate()).all(|(index, height)| {
                    let far = index as f32 * step;
                    far < BURIED[1] || end + slope * far >= *height
                });
                let middle = end + slope * half;
                if !is_soft || !is_above || slope.abs() > 0.9 {
                    continue;
                }
                self.stamp(relief, at, &body, [middle, slope], thick);
                return Some((turn, middle, slope));
            }
            let [middle, rise] = rest(heights);
            let slope = rise / step;
            let hangs: f32 = (heights.iter().enumerate())
                .map(|(index, height)| middle + rise * (index as f32 - steps as f32) - height)
                .sum();
            let hangs = hangs / heights.len() as f32;
            if slope.abs() > 0.9 || middle - below > HIGHEST_STICK || hangs > 0.3 {
                continue;
            }
            self.stamp(relief, at, &body, [middle, slope], thick);
            return Some((turn, middle, slope));
        }
        None
    }

    /// Makes a stick part of what others lie on.
    fn stamp(
        &self,
        relief: &mut Relief,
        at: [f32; 2],
        body: &Body,
        [middle, slope]: [f32; 2],
        thick: f32,
    ) {
        let wide = thick.max(0.06);
        let [a, b] = body.ends;
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let [x, z] = [0, 1].map(|axis| (b[axis] - a[axis]) / long);
        let low = [0, 1].map(|axis| a[axis].min(b[axis]) - wide);
        let high = [0, 1].map(|axis| a[axis].max(b[axis]) + wide);
        relief.put(low, high, |place| {
            if body.away(place) > wide {
                return 0.0;
            }
            let far = (place[0] - at[0]) * x + (place[1] - at[1]) * z;
            middle + slope * far + thick * 0.9 - self.height(place)
        });
    }

    /// Whether a stick would go through a trunk, a rock's side or the stems of a plant.
    fn is_clear(&self, body: &Body, plants: &Bodies) -> bool {
        // The foot of a trunk is wider than the trunk.
        let is_at_foot = |trunk: &Trunk| {
            let at = trunk.at.map(|at| at as f32 / 16.0);
            body.away(at) < body.radius + trunk.radius as f32 / 100.0 * 1.4 + 0.02
        };
        let [a, b] = body.ends;
        let middle = [0, 1].map(|axis| ((a[axis] + b[axis]) * 8.0) as i32);
        let far = (b[0] - a[0]).hypot(b[1] - a[1]) / 2.0 + body.radius + 2.5;
        !(self.trunks.near(middle, (far * 16.0) as i32)).any(is_at_foot)
            && !(plants.near(body, 0.0)).any(|number| body.gap(&plants.all[number]) < 0.0)
    }

    /// The largest branches come down first.
    fn lay_limbs(
        &self,
        limbs: &mut Vec<Tree>,
        relief: &mut Relief,
        litter: &Litter,
        solids: &Bodies,
        plants: &[Large],
    ) {
        let stems = self.stems(plants);
        // Always in the same order, whatever the camera sees first.
        limbs.sort_by_key(|limb| {
            let square = limb.at.map(|at| at as i32 / 16);
            (
                colour(square),
                square[1],
                square[0],
                room::strength(limb.at),
            )
        });
        limbs.retain_mut(|limb| {
            let large = usize::from(limb.model - kind::LIMBS);
            let size = room::scale(limb);
            let half = LIMB_HALF[large] as f32 / 10.0 * size;
            let thick = [0.1, 0.16][large] * size;
            let mut random = luck(13, limb.at.map(|at| (at * 16.0) as i32));
            let is_free = |body: &Body| {
                // Branches lean on rocks and thin logs, but a whole log is too much to climb.
                let is_on_rock = solids.near(body, 0.0).any(|number| {
                    let solid = &solids.all[number];
                    solid.radius > 0.45 && body.gap(solid) < 0.0
                });
                !is_on_rock && self.is_clear(body, &stems)
            };
            let lies = self.come_to_rest(
                limb.at,
                [half, thick],
                [0.8, 0.0],
                &mut random,
                relief,
                litter,
                is_free,
            );
            let Some((turn, ground, slope)) = lies else {
                return false;
            };
            limb.turn = (turn * 4) as u8;
            limb.ground = ground;
            limb.pull = tilt(slope);
            true
        });
    }

    /// Where the stems of plants stand: leaves reach over sticks.
    fn stems(&self, plants: &[Large]) -> Bodies {
        let from = self.trunks.first.map(|at| at * 16);
        let down = self.trunks.squares.len() as i32 / self.trunks.across;
        let to = [from[0] + self.trunks.across * 16, from[1] + down * 16];
        let stems = plants.iter().map(|plant| {
            let radius = (plant.reach * 0.2).clamp(0.05, 0.25);
            Body::round(plant.thing.at, radius)
        });
        Bodies::new(stems.collect(), from, to)
    }

    /// Fine red debris, which Ales wants almost only where one would expect bare ground: on level
    /// places, against trunks and rotten logs, and between plants on thin stalks. Trunks have extra
    /// of it on slopes too, most of it on their lower side.
    fn gather_debris<'b>(
        &self,
        litter: &mut Litter,
        logs: impl Iterator<Item = &'b Tree>,
        plants: &[Large],
    ) {
        let mut all: Vec<_> = (self.trunks.squares.iter().flatten())
            .filter(|trunk| trunk.radius >= THIN_TRUNK)
            .map(|trunk| {
                let radius = trunk.radius as f32 / 100.0;
                let at = trunk.at.map(|at| at as f32 / 16.0);
                Gathers {
                    ends: [at; 2],
                    radius,
                    // About as wide as litter mounds up there.
                    reach: 0.5 + 1.1 * radius.min(1.0),
                    much: AT_TRUNKS,
                    rise: Some(self.uphill(at)),
                }
            })
            .collect();
        let mut breaks = Vec::new();
        all.extend(logs.filter_map(|log| {
            let is_rotten = super::log_shape(log.model).is_some_and(|log| log.decay >= ROTTEN);
            let body = self.obstacle(log).filter(|_| is_rotten)?;
            if log.model >= kind::PIECES {
                breaks.extend(body.ends.map(|end| Gathers {
                    ends: [end; 2],
                    radius: body.radius * 0.7,
                    reach: 0.8,
                    much: AT_BREAKS,
                    rise: None,
                }));
            }
            Some(Gathers {
                ends: body.ends,
                radius: body.radius,
                reach: 0.6,
                much: AT_LOGS,
                rise: None,
            })
        }));
        all.extend(breaks);
        let on_stalks = plants.iter().filter(|plant| has_stalks(plant.thing.model));
        all.extend(on_stalks.map(|plant| Gathers {
            ends: [plant.thing.at; 2],
            radius: 0.0,
            reach: plant.reach * 1.5,
            much: AT_STALKS,
            rise: None,
        }));
        litter.gather(SEED + 31, &all, |whole| {
            let last = self.ground.side() as i32 * sim::PATCH - 2;
            if !whole.iter().all(|at| (2..last).contains(at)) {
                return 0.0;
            }
            let steep = self.site(whole.map(|at| at as f32)).steep;
            let part = (LEVEL[1] - steep) as f32 / (LEVEL[1] - LEVEL[0]) as f32;
            part.clamp(0.0, 1.0)
        });
    }

    /// All smaller sticks: the thick ones first, and then thinner ones on top.
    fn lay_sticks(
        &mut self,
        corners: &[[i32; 2]],
        cells: &[[u16; 4]],
        relief: &mut Relief,
        litter: &Litter,
        solids: &Bodies,
        plants: &[Large],
    ) {
        let stems = self.stems(plants);
        let mut squares: Vec<_> = (corners.iter())
            .map(|corner| (*corner, self.sticks_in(*corner, cells, litter)))
            .collect();
        squares.sort_by_key(|(corner, _)| (colour(corner.map(|at| at / 16)), corner[1], corner[0]));
        for class in 0..3 {
            for (_, sticks) in &mut squares {
                for stick in &mut sticks[class] {
                    let [long, thick] = LAB_STICKS[stick.model];
                    let larger = (stick.size + 128) as f32 / 255.0;
                    let half = long as f32 / 200.0 * larger;
                    let thick = thick as f32 / 1000.0 * larger;
                    let sinks = 0.8 + stick.random.below(ALL) as f32 / 1024.0;
                    let is_free = |body: &Body| {
                        let is_in_rock = solids.near(body, 0.0).any(|number| {
                            let solid = &solids.all[number];
                            solid.radius > 1.0 && body.gap(solid) < 0.0
                        });
                        !is_in_rock && self.is_clear(body, &stems)
                    };
                    let lies = self.come_to_rest(
                        stick.at,
                        [half, thick],
                        [sinks, stick.stands],
                        &mut stick.random,
                        relief,
                        litter,
                        is_free,
                    );
                    if let Some((turn, ground, slope)) = lies {
                        let tint = 100 + stick.random.below(56);
                        self.things.push(Tree {
                            at: stick.at,
                            ground,
                            turn: (turn * 4) as u8,
                            size: stick.size as u8,
                            tint: tint as u8,
                            model: lab_ground::NUMBERS[stick.model],
                            pull: tilt(slope),
                            foot: Foot::default(),
                        });
                    }
                }
            }
        }
    }

    /// The sticks that come down in a square of 16 m, in three classes from thick to thin. How
    /// many depends on the lab's place there and on how much the trees around it shed, and how
    /// thick they are on the thickest of those trees.
    fn sticks_in(&self, corner: [i32; 2], cells: &[[u16; 4]], litter: &Litter) -> [Vec<Stick>; 3] {
        let near = self.trunks_near(corner);
        let mut all = [const { Vec::new() }; 3];
        for index in 0..256 {
            let whole = [corner[0] + index % 16, corner[1] + index / 16];
            let [x, z] = whole.map(|at| (at & (MOSAIC_SIDE as i32 - 1)) as usize);
            let picture = cells[z * MOSAIC_SIDE + x][0];
            let mut random = luck(12, whole);
            let sixteenths = whole.map(|at| at * 16 + 8);
            let fallen = self.fallen(&near, whole, sixteenths);
            let middle = whole.map(|at| at as f32);
            // Of 256 for each square metre.
            let many = lab_ground::sticks_for(picture) * fallen.clamp(ALL / 4, ALL * 3 / 2) / ALL;
            // More where they rot slowly.
            let damp = (self.conditions.as_ref()).map_or(TYPICAL, |here| here.damp(middle));
            let many = (many as f32 * more_twigs(damp)) as i32;
            let count = (many * MOST_GATHERED / ALL + random.below(ALL)) / ALL;
            if count == 0 || self.site(whole.map(|at| at as f32)).patch.wetness == OPEN_WATER {
                continue;
            }
            let reach = (SHED_REACH * 16).pow(2);
            let thickest = (near.iter())
                .filter(|trunk| {
                    let away = [0, 1].map(|axis| trunk.at[axis] - sixteenths[axis]);
                    away[0] * away[0] + away[1] * away[1] < reach
                })
                .map(|trunk| trunk.radius)
                .max();
            // In millimetres: a branch is about a twentieth as thick as its tree at most.
            let most = (thickest.unwrap_or(0) * 11 / 10).clamp(15, 85);
            let high = crate::damp::high_enough(self.height(middle));
            let patch = self.site(middle).patch;
            let mossy = lab_ground::mossy_at(self.moisture(middle, patch));
            for _ in 0..count {
                let at = whole.map(|at| at as f32 + random.below(ALL) as f32 / ALL as f32);
                // They end up where litter does: above what is in the way, and not below it.
                let gathered = (litter.at(at) / USUALLY_THICK).clamp(0.2, 1.5) * ALL as f32;
                if random.below(MOST_GATHERED) >= gathered as i32 {
                    continue;
                }
                // Many thin ones and few thick ones.
                let part = random.below(ALL) * random.below(ALL) / ALL;
                let thick = 12 + (most - 12) * part / ALL;
                let stands = if random.below(ALL) < STANDING {
                    STEEPEST * (0.3 + 0.7 * random.below(ALL) as f32 / ALL as f32)
                } else {
                    0.0
                };
                let model =
                    lab_ground::stick_as_thick_as(thick, stands > 0.0, [high, mossy], &mut random);
                let size = thick * 255 / LAB_STICKS[model][1] - 128;
                let class = match thick {
                    35.. => 0,
                    20.. => 1,
                    _ => 2,
                };
                all[class].push(Stick {
                    at,
                    model,
                    size: size.clamp(20, 240),
                    stands,
                    random: Random(random.bits()),
                });
            }
        }
        all
    }

    /// Low plants in a square of 16 m, on top of the litter.
    fn ground_cover(&mut self, corner: [i32; 2], solids: &Bodies) {
        for index in 0..256 {
            let whole = [corner[0] + index % 16, corner[1] + index / 16];
            // The same luck as without the lab's ground, so the same plants grow there.
            let mut random = luck(7, whole);
            let at = whole.map(|at| at as f32 + random.below(16) as f32 / 16.0);
            let [chance, _] = [0; 2].map(|_: i32| random.below(1000));
            let site = self.site(at);
            if site.patch.wetness == OPEN_WATER {
                continue;
            }
            let bare = i32::from(site.patch.rockiness);
            let growth = self.undergrowth.growth_at(whole);
            let green =
                (render::low_plants(at, growth) * 1000.0) as i32 * (ALL - bare * 3 / 4) / ALL;
            if chance >= green {
                continue;
            }
            let own = Body::round(at, 0.25);
            let is_in_the_way =
                (solids.near(&own, 0.0)).any(|number| own.gap(&solids.all[number]) < 0.0);
            // Little light reaches the foot of a trunk.
            if is_in_the_way || self.hits_trunk(&own, 0.15) {
                continue;
            }
            let model = (self.low_plants).choose(whole, site.height, site.patch, &mut random);
            let Some(litter) = &self.litter else { return };
            let top = |x: f32, z: f32| {
                let there = [at[0] + x, at[1] + z];
                self.height(there) + litter.at(there)
            };
            const FAR: f32 = 0.35;
            let [east, south] = [
                (top(FAR, 0.0) - top(-FAR, 0.0)) / (2.0 * FAR),
                (top(0.0, FAR) - top(0.0, -FAR)) / (2.0 * FAR),
            ];
            let along = |turn: i32| {
                let [x, z] = self.turns[turn as usize];
                x * east + z * south
            };
            // There is one tilt, along its own length: that has to follow the slope.
            let any = random.below(64);
            let turn = if east * east + south * south > 0.01 {
                let steepest = (0..64).max_by_key(|turn| (along(*turn) * 1000.0) as i32);
                (steepest.unwrap_or(0) + random.below(2) * 32) % 64
            } else {
                any
            };
            let around = [top(FAR, 0.0), top(-FAR, 0.0), top(0.0, FAR), top(0.0, -FAR)];
            let ground = (top(0.0, 0.0) * 2.0 + around.iter().sum::<f32>()) / 6.0;
            let [size, tint] = [90 + random.below(80), 90 + random.below(80)];
            let slope = along(turn);
            self.add(model, at, ground, turn, size, tint);
            if let Some(plant) = self.things.last_mut() {
                plant.pull = tilt(slope);
            }
        }
    }
}

/// Squares of the same colour never touch, so sticks in them can't reach each other. One colour
/// after the other keeps what a stick depends on close to it.
fn colour([x, z]: [i32; 2]) -> i32 {
    (x & 1) + (z & 1) * 2
}

#[cfg(test)]
mod tests {
    use super::super::{
        lab_ground::NUMBERS,
        tests::{land, places},
    };
    use super::*;

    fn away(thing: &Tree, from: [i32; 2]) -> f32 {
        let [x, z] = [0, 1].map(|axis| thing.at[axis] - from[axis] as f32);
        x.hypot(z)
    }

    fn is_stick(thing: &Tree) -> bool {
        NUMBERS.contains(&thing.model)
    }

    /// All things that `keeps`, always in the same order.
    fn sorted(things: &[Tree], keeps: impl Fn(&Tree) -> bool) -> Vec<Tree> {
        let mut some: Vec<_> = things
            .iter()
            .filter(|thing| keeps(thing))
            .copied()
            .collect();
        some.sort_by(|a, b| {
            let key = |thing: &Tree| (thing.at.map(f32::to_bits), thing.model, thing.turn);
            key(a).cmp(&key(b))
        });
        some
    }

    #[test]
    fn everything_is_the_same_from_everywhere() {
        let (map, ground, undergrowth) = land();
        for place in places().step_by(9) {
            let there = [place[0] + 24, place[1] + 9];
            let [one, other] = [place, there].map(|at| grow(map, ground, undergrowth, at).things);
            let near = |thing: &Tree| away(thing, place) < 28.0;
            let [one_near, other_near] = [&one, &other].map(|things| sorted(things, near));
            assert!(one_near.len() > 500);
            assert!(one_near == other_near, "{place:?}");
            // Far away plants are where they are close up, too.
            let far = [place[0] + 130, place[1]];
            let distant = grow(map, ground, undergrowth, far).things;
            let has_picture = |thing: &Tree| has_pictures(thing.model) && away(thing, place) < 40.0;
            let [close, distant] = [&one, &distant].map(|things| sorted(things, has_picture));
            assert_eq!(close.len(), distant.len());
            for (close, distant) in close.iter().zip(&distant) {
                assert_eq!((close.at, close.model), (distant.at, distant.model));
            }
        }
    }

    /// Whatever the ground maps say: if the shared dampness changes, everything that grows or lies
    /// where it is damp follows it.
    #[test]
    fn everything_follows_the_same_dampness() {
        let (map, ground, undergrowth) = land();
        // How many of all sticks, stones, trunks and rocks have moss or half ferns, and how much
        // of the ground is a wet hollow.
        let counts = |damp: f32| {
            let (mut sticks, mut stones, mut ferns, mut hollows) = ([0; 2], [0; 2], 0, [0; 2]);
            for place in [[9800, 2300], [6800, 6800]] {
                let [from, to] = corners(place);
                let mut planter = Planter::in_layers(map, ground, undergrowth, from, to);
                (planter.conditions.as_mut().unwrap()).make_as_damp_as(damp);
                let Layers { things, cells, .. } = grow_in(planter, place);
                for thing in &things {
                    if let Some(model) = NUMBERS.iter().position(|kind| *kind == thing.model) {
                        let wood = lab_ground::LAB_WOODS[model];
                        sticks[0] += usize::from(wood == lab_ground::Wood::Mossy);
                        sticks[1] += 1;
                    }
                    let at = ecs::WorldPosition::from_metres(0, 0.0, 0);
                    let at = at.translated([thing.at[0], 0.0, thing.at[1]]);
                    // Those in streams stay as they are.
                    if ground.at(&at).wetness == OPEN_WATER {
                        continue;
                    }
                    let is_mossy = matches!(thing.model, kind::MOSSY_STONE | kind::MOSSY_BOULDER);
                    stones[0] += usize::from(is_mossy);
                    stones[1] += usize::from(thing.model <= kind::BASALT);
                    ferns += usize::from(thing.model == kind::HALF_FERN);
                }
                hollows[0] += cells.iter().filter(|cell| cell[0] / 3 == 2).count();
                hollows[1] += cells.len();
            }
            let share = |[some, all]: [usize; 2]| some as f32 / all as f32;
            println!("damp {damp}: {sticks:?} {stones:?} {ferns} {hollows:?}");
            ([sticks, stones, hollows].map(share), ferns)
        };
        let ([sticks, stones, hollows], ferns) = counts(0.0);
        assert!(sticks == 0.0 && stones < 0.1 && hollows < 0.05);
        let ([damp_sticks, damp_stones, damp_hollows], damp_ferns) = counts(1.0);
        assert!(damp_sticks > 0.1 && damp_stones > 0.7 && damp_hollows > 0.6);
        assert!(damp_ferns > 2 * ferns, "{ferns} {damp_ferns}");
    }

    #[test]
    fn nothing_stands_in_anything_stronger() {
        let (map, ground, undergrowth) = land();
        let (mut plants, mut usual) = (0, 0);
        let mut most = 0;
        for place in places().step_by(4) {
            let things = grow(map, ground, undergrowth, place).things;
            most = most.max(things.len());
            let corners = [-REACH - 32, REACH + 32].map(|far| place.map(|at| at + far));
            let planter = Planter::new(map, ground, undergrowth, corners[0], corners[1]);
            let close: Vec<_> = things
                .iter()
                .filter(|thing| away(thing, place) < 60.0)
                .collect();
            let solids: Vec<_> = (close.iter())
                .filter_map(|thing| room::solid(thing, &planter.turns))
                .collect();
            for (number, (_, body)) in solids.iter().enumerate() {
                assert!(!planter.hits_trunk(body, -0.06), "{body:?}");
                for (_, other) in &solids[..number] {
                    let into = 0.31 * body.radius.min(other.radius);
                    assert!(body.gap(other) > -into, "{body:?} {other:?}");
                }
            }
            for thing in &close {
                let size = room::scale(thing);
                if is_stick(thing) {
                    let long = LAB_STICKS[NUMBERS.iter().position(|n| *n == thing.model).unwrap()];
                    let half = long[0] as f32 / 200.0 * size;
                    let body = room::along(thing, half, 0.01, &planter.turns);
                    assert!(!planter.hits_trunk(&body, 0.0), "{thing:?}");
                    let lies = thing.ground - planter.height(thing.at);
                    assert!((-0.01..=HIGHEST_STICK + 0.01).contains(&lies), "{lies}");
                } else if let Some(reach) = room::reach(thing) {
                    plants += 1;
                    let stem = Body::round(thing.at, reach.min(1.0) * 0.3);
                    assert!(!planter.hits_trunk(&stem, 0.0), "{thing:?}");
                    for (_, solid) in &solids {
                        assert!(stem.gap(solid) > 0.0, "{thing:?} {solid:?}");
                    }
                }
            }
            let before = super::super::grow(map, ground, undergrowth, place);
            usual += (before.iter())
                .filter(|thing| away(thing, place) < 60.0 && room::reach(thing).is_some())
                .count();
        }
        let kept = plants as f32 / usual as f32;
        println!("{kept} of the large plants have room, and at most {most} things");
        assert!(kept > 0.4 && most < 60_000);
    }

    /// Nearly as many as without the layers: some have no room here.
    #[test]
    fn more_than_half_of_the_ground_is_below_plants() {
        let (map, ground, undergrowth) = land();
        let shares: Vec<_> = (places().step_by(3))
            .map(|place| {
                let mut things = grow(map, ground, undergrowth, place).things;
                // Sticks have the numbers of other models.
                things.retain(|thing| !is_stick(thing));
                super::super::tests::below_plants(&things)
            })
            .collect();
        let share = shares.iter().sum::<f64>() / shares.len() as f64;
        println!("{share:.3} of the ground is below plants, in layers");
        assert!((0.48..0.62).contains(&share), "{share}");
    }

    #[test]
    fn more_and_thicker_sticks_lie_where_trees_shed_more() {
        let (map, ground, undergrowth) = land();
        let (mut piled, mut all) = (0, 0);
        let mut many = Vec::new();
        for place in places().step_by(4) {
            let things = grow(map, ground, undergrowth, place).things;
            let corners = [-REACH, REACH].map(|far| place.map(|at| at + far));
            let planter = Planter::new(map, ground, undergrowth, corners[0], corners[1]);
            let sticks =
                || (things.iter()).filter(|thing| is_stick(thing) && away(thing, place) < 50.0);
            many.push(sticks().count() as f32 / 7854.0);
            all += sticks().count();
            piled += sticks()
                .filter(|stick| stick.ground - planter.height(stick.at) > 0.12)
                .count();
        }
        many.sort_by(f32::total_cmp);
        println!("sticks for each square metre: {many:.2?}, {piled} of {all} lie high");
        assert!(many[many.len() - 1] > 2.0 * many[0] && many[many.len() / 2] > 0.2);
        assert!(piled > all / 50);
    }

    /// Ales wants red ground to be rare, and almost only on level places where small things gather.
    #[test]
    fn red_debris_is_rare_and_lies_where_things_gather() {
        let (map, ground, undergrowth) = land();
        let (mut red, mut all, mut steep, mut in_the_open) = (0.0, 0.0, 0.0, 0.0);
        for place in places().step_by(2) {
            let Layers { things, litter, .. } = grow(map, ground, undergrowth, place);
            let corners = [-REACH, REACH].map(|far| place.map(|at| at + far));
            let planter = Planter::new(map, ground, undergrowth, corners[0], corners[1]);
            let near: Vec<_> = (things.iter())
                .filter(|thing| away(thing, place) < 40.0)
                .filter(|thing| {
                    has_stalks(thing.model) || room::solid(thing, &planter.turns).is_some()
                })
                .collect();
            let (mut here, mut stalks) = (0.0, 0.0);
            for index in 0..60 * 60 {
                let at = [0, 1].map(|axis| {
                    let step = [index % 60, index / 60][axis];
                    (place[axis] - 30 + step) as f32 + 0.25
                });
                let much = litter.debris_at(at);
                here += much / 3600.0;
                if much == 0.0 {
                    continue;
                }
                // Trunks have it on slopes too, out to about 4 m from the thickest.
                let is_at_trunk = planter.is_at_trunk(at, 64);
                if planter.site(at.map(f32::floor)).steep > 2 * LEVEL[1] && !is_at_trunk {
                    steep += much;
                }
                let is_close = |thing: &&&Tree| {
                    let [x, z] = [0, 1].map(|axis| thing.at[axis] - at[axis]);
                    x.hypot(z) < 2.0
                };
                stalks +=
                    much * f32::from(u8::from(near.iter().any(|thing| is_close(&thing)))) / 3600.0;
                let is_bare = litter.at(at) < 0.08;
                if !near.iter().any(|thing| is_close(&thing))
                    && !planter.is_at_trunk(at, 40)
                    && !is_bare
                {
                    in_the_open += much;
                }
            }
            println!(
                "{place:?}: {:.1}% red, {:.1}% near things",
                here * 100.0,
                stalks * 100.0
            );
            red += here * 3600.0;
            all += 3600.0;
        }
        let shares = [red / all, steep / red, in_the_open / red];
        println!("red, and of that on slopes and in the open: {shares:.3?}");
        assert!((0.005..0.12).contains(&shares[0]), "{shares:?}");
        assert!(shares[1] < 0.02 && shares[2] < 0.2, "{shares:?}");
    }

    #[test]
    fn moss_is_only_on_some_sticks_in_damp_places() {
        let (map, ground, undergrowth) = land();
        // Sticks and mossy ones in dry places, and in damp ones.
        let mut counts = [[0; 2]; 2];
        for place in places().step_by(2) {
            let mut here = [0; 2];
            let Layers {
                things, conditions, ..
            } = grow(map, ground, undergrowth, place);
            for stick in &things {
                let Some(model) = NUMBERS.iter().position(|number| *number == stick.model) else {
                    continue;
                };
                let is_mossy = lab_ground::LAB_WOODS[model] == lab_ground::Wood::Mossy;
                let damp = conditions.damp(stick.at.map(f32::floor));
                let kind = match damp {
                    ..crate::damp::TYPICAL => 0,
                    0.7.. => 1,
                    _ => continue,
                };
                counts[kind][0] += 1;
                counts[kind][1] += usize::from(is_mossy);
                here[0] += 1;
                here[1] += usize::from(is_mossy);
            }
            println!("{place:?}: {here:?}");
        }
        println!("sticks and mossy ones in dry places, and in damp ones: {counts:?}");
        assert!(counts[0][0] > 100 && counts[0][1] == 0, "{counts:?}");
        let mossy = counts[1][1] as f32 / counts[1][0] as f32;
        assert!((0.05..0.5).contains(&mossy), "{counts:?}");
    }

    #[test]
    fn sticks_that_reach_up_are_pale_more_often() {
        let (map, ground, undergrowth) = land();
        // Pale ones and all of them, among those that reach up out of the litter, whether they stand
        // in it or lean on something, and among the others.
        // The same for lichen.
        let mut lichen = [0; 2];
        let mut counts = [[0; 2]; 2];
        for place in places().step_by(4) {
            let Layers { things, litter, .. } = grow(map, ground, undergrowth, place);
            let corners = [-REACH, REACH].map(|far| place.map(|at| at + far));
            let planter = Planter::new(map, ground, undergrowth, corners[0], corners[1]);
            for stick in &things {
                let Some(model) = NUMBERS.iter().position(|number| *number == stick.model) else {
                    continue;
                };
                let half = LAB_STICKS[model][0] as f32 / 200.0 * room::scale(stick);
                let [x, z] = planter.turns[usize::from(stick.turn) / 4];
                let slope = super::super::untilt(stick.pull);
                let above = [-half, half].map(|far| {
                    let at = [stick.at[0] + x * far, stick.at[1] + z * far];
                    stick.ground + slope * far - planter.height(at) - litter.at(at)
                });
                let stands = above[0] < 0.0 && above[1] > 0.1;
                let wood = lab_ground::LAB_WOODS[model];
                lichen[usize::from(!stands)] += usize::from(wood == lab_ground::Wood::Lichen);
                let kind = &mut counts[usize::from(!stands)];
                kind[0] += usize::from(wood == lab_ground::Wood::Pale);
                kind[1] += 1;
            }
        }
        println!("pale and all sticks, reaching up and others: {counts:?}, lichen {lichen:?}");
        let grown = [0, 1].map(|kind| lichen[kind] as f32 / counts[kind][1] as f32);
        assert!(grown[0] > 2.0 * grown[1] && grown[1] > 0.0, "{grown:?}");
        let [stand, lie] = counts.map(|[pale, all]| pale as f32 / all as f32);
        assert!(counts[0][1] > counts[1][1] / 10 && counts[0][1] < counts[1][1] / 2);
        assert!(stand > 2.5 * lie && lie < 0.1, "{stand} {lie}");
    }
}
