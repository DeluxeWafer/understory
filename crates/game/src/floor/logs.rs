//! Fallen trees on the floor in layers. One tree makes one line, which its stage of decay cuts into
//! pieces: a fresh one is often whole, and a rotten one lies there in short bits. On level ground
//! they stay in that line. On slopes, pieces that lie across have rolled downhill until something
//! stopped them, long before the player came: this only works out where they ended up, always in
//! the same way. docs/GROUND.md has the reasons, and docs/FLOOR_PLAN.md the survey behind them.

use render::{Foot, Tree, tilt};
use sim::{OPEN_WATER, STEPS_PER_METRE};

use super::{
    ALL, DECAYS, LOG_METRES, LOG_PIECES, Planter, kind,
    layers::Solid,
    log_shape, luck,
    room::{self, Bodies, Body},
    untilt,
};
use crate::{forest::History, random::Random};

/// A tree that lies on the ground.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fallen {
    /// Its middle in metres.
    pub at: [f32; 2],
    /// Which way its top points, in 64 steps, and how many metres it rises for each metre there.
    pub turn: i32,
    pub slope: f32,
    /// Like `Tree::size` and `Tree::tint`.
    pub size: i32,
    pub tint: i32,
    pub is_large: bool,
    /// From 0 for one that has just fallen, to 4.
    pub decay: u8,
}

impl Fallen {
    /// The model of the whole tree.
    pub fn whole(&self) -> u8 {
        if self.is_large {
            kind::LARGE_LOGS + self.decay.clamp(1, 3) - 1
        } else {
            kind::LOGS + self.decay
        }
    }
}

/// Of 256 squares of 16 m, how many have a large tree on the ground in old forest, and the same for
/// small ones and squares of 8 m. How many there are in others is in `HISTORIES`.
const TREES: [i32; 2] = [148, 206];
/// How much smaller small trees can be than on the usual floor, for `Tree::size`: more than half
/// of the wood in the survey is thinner than 50 cm.
const THINNER: i32 = 70;
/// How much that changes over about 100 m: of 256 for each step of the noise, and the least and
/// most there can be, in parts of `ALL`. Single plots of the survey have 45 to 360 cubic metres.
const PATCHY: i32 = 11;
const FEWEST: i32 = 24;
const MOST: i32 = 540;

/// The trees on the ground of a forest: how many, and how rotten they are.
#[derive(Clone, Copy, Debug)]
pub(super) struct DeadWood {
    /// Those that were there when the last great fire came, or that it killed, and those that have
    /// fallen since. Large and small ones, where `ALL` is as many as [`TREES`].
    left: [i32; 2],
    since: [i32; 2],
    /// Of 1000 of each, how many are in each stage of decay.
    decays: [[i32; 5]; 2],
}

/// By how many years ago the great fire was. In between, everything changes evenly. Volumes follow
/// table 2 of Spies and others: young forest has nearly as much as old one, and mature forest
/// half of that, because what the fire left has rotted, and few large trees have died since. They
/// also found hardly any wood of the second stage in young forest. Which part is left from
/// before, and how the stages are divided, are guesses. In old forest it is `DECAYS`.
const HISTORIES: [(i32, DeadWood); 5] = [
    (
        40,
        DeadWood {
            left: [390, 330],
            since: [0, 15],
            decays: [[0, 15, 420, 420, 145], [100, 300, 450, 130, 20]],
        },
    ),
    (
        75,
        DeadWood {
            left: [330, 270],
            since: [0, 70],
            decays: [[0, 0, 280, 470, 250], [80, 220, 450, 210, 40]],
        },
    ),
    (
        120,
        DeadWood {
            left: [40, 32],
            since: [5, 50],
            decays: [[0, 0, 80, 470, 450], [50, 150, 450, 270, 80]],
        },
    ),
    (
        250,
        DeadWood {
            left: [30, 20],
            since: [160, 185],
            decays: [[0, 0, 0, 200, 800], [35, 90, 410, 340, 125]],
        },
    ),
    (
        450,
        DeadWood {
            left: [0, 0],
            since: [ALL, ALL],
            decays: [[0, 0, 0, 200, 800], DECAYS],
        },
    ),
];
/// An old forest where a weaker fire has killed a part of the trees 100 to 200 years ago. What it
/// killed lies there in the last stages, and fewer old trees are left to fall. A guess.
const PARTLY_BURNED: DeadWood = DeadWood {
    left: [125, 105],
    since: [150, 170],
    decays: [[0, 0, 80, 470, 450], DECAYS],
};

impl DeadWood {
    /// Everything in between two of them. `amount` is how much there is of the other, of `ALL`.
    fn mix(&self, other: &Self, amount: i32) -> Self {
        let mix = |a: i32, b: i32| a + (b - a) * amount / ALL;
        let both = |a: [i32; 2], b: [i32; 2]| [0, 1].map(|size| mix(a[size], b[size]));
        Self {
            left: both(self.left, other.left),
            since: both(self.since, other.since),
            decays: std::array::from_fn(|part| {
                std::array::from_fn(|stage| {
                    mix(self.decays[part][stage], other.decays[part][stage])
                })
            }),
        }
    }

    fn after(history: History) -> Self {
        let years = history.years;
        let next = HISTORIES.iter().position(|(at, _)| years < *at);
        let wood = match next {
            Some(0) => HISTORIES[0].1,
            Some(next) => {
                let [(from, a), (to, b)] = [&HISTORIES[next - 1], &HISTORIES[next]];
                a.mix(b, (years - from) * ALL / (to - from))
            }
            None => HISTORIES[HISTORIES.len() - 1].1,
        };
        wood.mix(&PARTLY_BURNED, history.partly_burned())
    }

    /// Of 256 squares, how many have a large and a small tree: see [`TREES`].
    pub fn chances(&self) -> [i32; 2] {
        [0, 1].map(|size| TREES[size] * (self.left[size] + self.since[size]) / ALL)
    }

    /// Whether most trees here were on the ground before those that stand there now. Then trunks
    /// have grown up through the line of a fallen tree, where a piece of it is gone.
    pub fn is_older_than_forest(&self) -> bool {
        self.left[0] > self.since[0]
    }

    /// How rotten a tree is, from 0 to 4. Always the same for the same tree.
    pub fn decay(&self, tree: &Fallen) -> u8 {
        let mut random = luck(15, tree.at.map(|at| (at * 16.0) as i32));
        let size = usize::from(!tree.is_large);
        let all = (self.left[size] + self.since[size]).max(1);
        let is_since = random.below(all) >= self.left[size];
        let mut left = random.below(1000);
        let decay = self.decays[usize::from(is_since)].iter().position(|share| {
            left -= share;
            left < 0
        });
        // Rounding can leave a few of 1000 without one.
        decay.unwrap_or(3) as u8
    }
}

/// Of `ALL` trees in each stage of decay, how many are still whole, and how many have only broken
/// once. The rest lies in many pieces.
const WHOLE: [i32; 5] = [230, 145, 14, 4, 0];
const ONCE: [i32; 5] = [16, 56, 14, 4, 0];
/// Of `ALL` pieces of the others, how many are long runs of the trunk, and how many are short.
/// The rest is in between.
const RUNS: [i32; 5] = [50, 50, 46, 34, 0];
const SHORT: [i32; 5] = [100, 170, 80, 70, 150];
/// How much more often a break comes where the ground bends, for each metre that it bends by.
const AT_BENDS: f32 = 500.0;
/// Pieces thinner than this at their foot are always runs, in metres: tops are long and thin.
const THIN: f32 = 0.44;
/// Runs from this thickness on have the model of a large tree.
const THICK_RUN: f32 = 0.65;
/// Less than this at the end of a tree has rotted away, in metres.
const LEAST: f32 = 1.5;
/// The longest gap between two pieces in each stage of decay, in metres.
const GAPS: [f32; 5] = [0.3, 0.4, 0.7, 0.9, 1.2];
/// How far a piece can lie beside the line of its tree on level ground, in metres.
const ASIDE: f32 = 0.3;

/// From this stage on pieces have rolled. Before, stubs of branches hold them. Those of the last
/// two did it while they were still round.
const ROLLED: u8 = 2;
/// From this slope on something round begins to roll, and below the second it stops: 10 and 6
/// degrees. All of the numbers about rolling are guesses.
const ROLLS: f32 = 0.18;
const STOPS: f32 = 0.10;
/// Pieces roll if the sine of the angle between them and the line across the slope is less.
const ACROSS: f32 = 0.7;
/// How many metres they roll at most: for each unit of slope above `ROLLS`, and in any case.
const FURTHER: f32 = 16.0;
const FURTHEST: f32 = 6.5;
const STEP: f32 = 0.25;
/// If one end meets something, the other one swings around it by up to so many of 64 steps.
const SWINGS: i32 = 4;

/// A part of a tree, before it is known where it ended up.
struct Piece {
    model: u8,
    size: i32,
    /// Its middle, in metres from the foot of the tree.
    middle: f32,
}

/// How large a thing has to be to be `scale` times its model, for [`Tree::size`].
fn size_for(scale: f32) -> i32 {
    ((scale * 255.0) as i32 - 128).clamp(0, 255)
}

fn scale_of(size: i32) -> f32 {
    (size + 128) as f32 / 255.0
}

impl Planter<'_> {
    /// The fallen trees in a square of 16 m, or `None` on the usual floor.
    pub(super) fn dead_wood(&self, corner: [i32; 2]) -> Option<DeadWood> {
        let history = self.conditions.as_ref()?.history(corner);
        let noise = self.wood_noise.height(corner[0], corner[1]) / STEPS_PER_METRE;
        let much = (ALL + noise * PATCHY).clamp(FEWEST, MOST);
        let mut wood = DeadWood::after(history);
        for amount in wood.left.iter_mut().chain(&mut wood.since) {
            *amount = *amount * much / ALL;
        }
        Some(wood)
    }

    /// The pieces of all trees in `Planter::fallen`, with what grows on them. `rocks` stop them.
    pub(super) fn broken_logs(&mut self, rocks: &[Solid], [from, to]: [[i32; 2]; 2]) -> Vec<Solid> {
        let mut lying = Vec::new();
        for mut tree in self.fallen.take().into_iter().flatten() {
            let mut random = luck(14, tree.at.map(|at| (at * 16.0) as i32));
            if !tree.is_large {
                tree.size -= random.below(THINNER);
            }
            let pieces = self.cut(&tree, &mut random);
            let is_whole = pieces.len() == 1 && pieces[0].model == tree.whole();
            for piece in &pieces {
                let (aligned, thing) = self.in_line(&tree, piece, is_whole, &mut random);
                let rolls = tree.decay >= ROLLED && piece.model >= kind::PIECES;
                let far = random.between(0.3, 1.0);
                lying.push((aligned, thing, rolls.then_some(far)));
            }
        }
        let body = |thing: &Tree| room::solid(thing, &self.turns).expect("it is a log");
        // What never moved, and so can stop what did.
        let still = (lying.iter())
            .filter(|(_, _, rolls)| rolls.is_none())
            .map(|(_, thing, _)| body(thing).1);
        let still = (rocks.iter())
            .filter(|rock| rock.rank.0 == 0)
            .map(|rock| rock.body)
            .chain(still);
        let still = Bodies::new(still.collect(), from, to);
        let mut logs = Vec::new();
        for (aligned, mut thing, rolls) in lying {
            if let Some(far) = rolls {
                self.roll(&mut thing, far, &still);
            }
            if self.hits_trunk(&body(&thing).1, -0.05) {
                // The line of the tree has room between the trunks.
                thing = aligned;
                if self.hits_trunk(&body(&thing).1, -0.05) {
                    continue;
                }
            }
            self.lay(&mut thing);
            logs.push(thing);
        }
        (logs.into_iter())
            .map(|thing| {
                let (rank, body) = room::solid(&thing, &self.turns).expect("it is a log");
                let decay = log_shape(thing.model).map_or(0, |log| log.decay);
                if decay >= 2 {
                    self.shrubs_on_log(&thing, untilt(thing.pull));
                }
                let mut things = vec![thing];
                things.append(&mut self.things);
                Solid {
                    rank: (rank, room::strength(thing.at)),
                    things,
                    body,
                }
            })
            .collect()
    }

    /// Cuts a tree from its foot to its top. How long a piece is depends on how thick it is, so
    /// it breaks more often towards the thin end.
    fn cut(&self, tree: &Fallen, random: &mut Random) -> Vec<Piece> {
        let stage = usize::from(tree.decay);
        let (long, ends) = LOG_METRES[usize::from(tree.is_large)];
        let larger = scale_of(tree.size);
        let (long, ends) = (long * larger, ends.map(|end| end * larger));
        let breaks = random.below(ALL);
        if breaks < WHOLE[stage] {
            return vec![Piece {
                model: tree.whole(),
                size: tree.size,
                middle: long / 2.0,
            }];
        }
        let long_tree = long;
        let breaks_once = breaks < WHOLE[stage] + ONCE[stage];
        let thick = |at: f32| ends[0] + (ends[1] - ends[0]) * at / long;
        let mut pieces: Vec<Piece> = Vec::new();
        let mut from = 0.0;
        while long - from > LEAST {
            let [luck, bends, gap] = [0; 3].map(|_: i32| random.below(ALL));
            let left = long - from;
            let foot = thick(from);
            // The model of a whole tree without roots, from here to the top. The large one has
            // roots in the second stage, and there is none for the first and the last.
            let is_thick = foot > THICK_RUN && matches!(tree.decay, 2 | 3);
            let (run, [run_foot, _]) = LOG_METRES[usize::from(is_thick)];
            let run_scale = (foot / run_foot).min(left / run).clamp(0.5, 1.5);
            let has_room = |long: f32| long < left + 0.5;
            let is_last_of_two = breaks_once && !pieces.is_empty();
            let is_run = foot < THIN || is_last_of_two || luck < RUNS[stage] && !breaks_once;
            let piece = |number: usize| {
                let (long, ends) = LOG_PIECES[number];
                // As thick as the tree is at its middle.
                let near = foot / ends[0];
                let there = thick((from + long * near / 2.0).min(long_tree));
                let scale = (there * 2.0 / (ends[0] + ends[1])).clamp(0.5, 1.5);
                (long * scale, scale)
            };
            let (model, scale, size) = if is_run && has_room(run * run_scale) {
                let model = if is_thick {
                    kind::LARGE_LOGS + tree.decay - 1
                } else {
                    kind::LOGS + tree.decay
                };
                (model, run_scale, run * run_scale)
            } else {
                let [short, middle] = [piece(0), piece(1)];
                // It breaks where the ground bends.
                let bend = |far: f32| self.bend(tree, from + far - long / 2.0);
                let more = (bend(short.0) - bend(middle.0)) * AT_BENDS;
                let is_short = bends < SHORT[stage] + (more as i32).clamp(-ALL, ALL);
                let is_short = !has_room(middle.0) || is_short && !breaks_once;
                let (long, scale) = if is_short { short } else { middle };
                if !has_room(long) {
                    break;
                }
                // Models begin with the second stage, and have two lengths each.
                let decay = tree.decay.max(1) - 1;
                let model = kind::PIECES + decay * 2 + u8::from(!is_short);
                (model, scale, long)
            };
            pieces.push(Piece {
                model,
                size: size_for(scale),
                middle: from + size / 2.0,
            });
            // Gravity pulls the ends apart.
            let gap = GAPS[stage] * gap as f32 / ALL as f32 * (1.0 + tree.slope.abs());
            from += size + gap;
        }
        pieces
    }

    /// How far the ground is from a straight line, so many metres from the middle of a tree.
    fn bend(&self, tree: &Fallen, far: f32) -> f32 {
        let [x, z] = self.turns[tree.turn as usize];
        let height = |far: f32| self.height([tree.at[0] + x * far, tree.at[1] + z * far]);
        (height(far - 1.5) + height(far + 1.5) - 2.0 * height(far)).abs() / 2.0
    }

    /// A piece exactly in the line of its tree, and as it lies on level ground.
    fn in_line(
        &self,
        tree: &Fallen,
        piece: &Piece,
        is_whole: bool,
        random: &mut Random,
    ) -> (Tree, Tree) {
        let (long, _) = LOG_METRES[usize::from(tree.is_large)];
        let far = piece.middle - long * scale_of(tree.size) / 2.0;
        // Along the slope, and not from above.
        let far = far / (1.0 + tree.slope * tree.slope).sqrt();
        let [x, z] = self.turns[tree.turn as usize];
        let tint = tree.tint + random.below(21) - 10;
        let aligned = Tree {
            at: [tree.at[0] + x * far, tree.at[1] + z * far],
            ground: 0.0,
            turn: (tree.turn * 4) as u8,
            size: piece.size as u8,
            tint: tint.clamp(0, 255) as u8,
            model: piece.model,
            pull: [0; 2],
            foot: Foot::default(),
        };
        if is_whole {
            return (aligned, aligned);
        }
        let is_short =
            piece.model >= kind::PIECES && (piece.model - kind::PIECES).is_multiple_of(2);
        let most = 1 + i32::from(is_short);
        let mut turn = tree.turn + random.below(2 * most + 1) - most;
        // Short ones look the same from both ends, so that gives two of each.
        if is_short {
            turn += random.below(2) * 32;
        }
        let aside = random.between(-ASIDE, ASIDE);
        let thing = Tree {
            at: [aligned.at[0] - z * aside, aligned.at[1] + x * aside],
            turn: (turn.rem_euclid(64) * 4) as u8,
            ..aligned
        };
        (aligned, thing)
    }

    /// How much the ground rises around a place, to the east and south.
    fn rises(&self, [x, z]: [f32; 2]) -> [f32; 2] {
        [
            (self.height([x + 1.0, z]) - self.height([x - 1.0, z])) / 2.0,
            (self.height([x, z + 1.0]) - self.height([x, z - 1.0])) / 2.0,
        ]
    }

    /// Lets a piece roll downhill, if it lies across the slope. `share` is its luck.
    fn roll(&self, thing: &mut Tree, share: f32, still: &Bodies) {
        let [x, z] = self.turns[usize::from(thing.turn) / 4];
        let [east, south] = self.rises(thing.at);
        let steep = (east * east + south * south).sqrt();
        // How much of that is along the piece, and how much across.
        let along = (x * east + z * south).abs();
        if steep < ROLLS || along > steep * ACROSS {
            return;
        }
        let far = (((steep - ROLLS) * FURTHER + 1.0) * share).min(FURTHEST);
        let body = |thing: &Tree| room::solid(thing, &self.turns).expect("it is a log").1;
        // What it touches already doesn't stop it.
        let start = body(thing);
        let is_free = |body: &Body| {
            !self.hits_trunk(body, 0.0)
                && !(still.near(body, 0.0)).any(|number| {
                    let other = &still.all[number];
                    body.gap(other) < 0.0 && start.gap(other) >= 0.0
                })
        };
        for _ in 0..(far / STEP) as i32 {
            let [east, south] = self.rises(thing.at);
            if east * east + south * south < STOPS * STOPS
                || self.site(thing.at).patch.wetness == OPEN_WATER
            {
                return;
            }
            // It only rolls across its own length.
            let down = if z * east - x * south > 0.0 {
                STEP
            } else {
                -STEP
            };
            let mut next = *thing;
            next.at = [thing.at[0] - z * down, thing.at[1] + x * down];
            if is_free(&body(&next)) {
                *thing = next;
                continue;
            }
            self.swing(thing, is_free);
            return;
        }
    }

    /// Something holds one half of a piece, so the other one goes on until the piece points
    /// further downhill.
    fn swing(&self, thing: &mut Tree, is_free: impl Fn(&Body) -> bool) {
        let shape = log_shape(thing.model).expect("it is a log");
        let half = shape.half * room::scale(thing);
        let from = *thing;
        for side in [-1, 1] {
            let mut last = from;
            for step in 1..=SWINGS {
                let turn = (i32::from(from.turn) / 4 + side * step).rem_euclid(64);
                let [x, z] = self.turns[turn as usize];
                let [before_x, before_z] = self.turns[usize::from(from.turn) / 4];
                // Around the point a third of its length from the middle, on the lower side.
                let [east, south] = self.rises(from.at);
                let goes_down = (x - before_x) * east + (z - before_z) * south;
                let held = if goes_down < 0.0 { -half } else { half } * 0.6;
                let next = Tree {
                    at: [
                        from.at[0] + (before_x - x) * held,
                        from.at[1] + (before_z - z) * held,
                    ],
                    turn: (turn * 4) as u8,
                    ..from
                };
                let (_, body) = room::solid(&next, &self.turns).expect("it is a log");
                if self.height(next.at) > self.height(last.at) || !is_free(&body) {
                    break;
                }
                last = next;
            }
            if last != from {
                *thing = last;
                return;
            }
        }
    }

    /// Puts it on the ground where it is, tilted like that.
    fn lay(&self, thing: &mut Tree) {
        let shape = log_shape(thing.model).expect("it is a log");
        let half = shape.half * room::scale(thing);
        let turn = i32::from(thing.turn) / 4;
        let [x, z] = self.turns[turn as usize];
        let end = |far: f32| self.height([thing.at[0] + x * far, thing.at[1] + z * far]);
        let slope = ((end(half) - end(-half)) / (2.0 * half)).clamp(-1.0, 1.0);
        thing.ground = self.height(thing.at) + self.lift(thing.at, half, turn, slope);
        thing.pull = tilt(slope);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::{
        layers::{Layers, grow},
        tests::{land, places},
    };
    use super::*;

    /// How far around a place logs are counted, in metres.
    const AROUND: f32 = 80.0;

    /// Everything that is a log, with its length, its thickness at the middle, and its stage
    /// from 0.
    fn logs(place: [i32; 2]) -> Vec<(Tree, f32, f32, usize)> {
        let (map, ground, undergrowth) = land();
        let Layers { things, .. } = grow(map, ground, undergrowth, place);
        (things.iter())
            .filter_map(|thing| {
                let away = [0, 1].map(|axis| thing.at[axis] - place[axis] as f32);
                let shape = log_shape(thing.model)?;
                let scale = room::scale(thing);
                let thick = (shape.ends[0] + shape.ends[1]) / 2.0 * scale;
                (away[0].hypot(away[1]) < AROUND).then_some((
                    *thing,
                    shape.long * scale,
                    thick,
                    usize::from(shape.decay),
                ))
            })
            .collect()
    }

    /// In cubic metres.
    fn volume(long: f32, thick: f32) -> f32 {
        std::f32::consts::PI / 4.0 * thick * thick * long
    }

    fn on_all<T: Default + Send>(what: impl Fn([i32; 2]) -> T + Sync) -> Vec<T> {
        // First of all: a worker of the pool that waits for the land blocks the work that makes it.
        land();
        let mut all: Vec<_> = (places().step_by(2))
            .map(|place| (place, T::default()))
            .collect();
        jobs::background().for_each_chunk(&mut all, 1, |_, place| {
            place[0].1 = what(place[0].0);
        });
        all.into_iter().map(|(_, value)| value).collect()
    }

    /// Two forests of the survey have 177 and 193 cubic metres per hectare, and single plots
    /// 45 to about 360: see docs/FLOOR_PLAN.md. Lengths and stages are of logs from 50 cm on, as
    /// in its tables.
    #[test]
    fn logs_have_the_volume_and_lengths_of_the_survey() {
        let hectares = std::f32::consts::PI * AROUND * AROUND / 10_000.0;
        let all = on_all(logs);
        let mut volumes: Vec<_> = (all.iter())
            .map(|logs| logs.iter().map(|log| volume(log.1, log.2)).sum::<f32>() / hectares)
            .collect();
        volumes.sort_by(f32::total_cmp);
        let count = volumes.len();
        let average = volumes.iter().sum::<f32>() / count as f32;
        let [few, many] = [volumes[count / 10], volumes[count - 1 - count / 10]];
        println!("{average:.0} cubic metres per hectare, mostly from {few:.0} to {many:.0}");
        // How many there are in each stage, and of those the long and the short ones.
        let mut stages = [[0.0f32; 3]; 5];
        for (_, long, thick, stage) in all.iter().flatten() {
            // The survey measures the thicker end or the middle: this is in between.
            if *thick >= 0.5 {
                stages[*stage][0] += 1.0;
                stages[*stage][1] += f32::from(u8::from(*long >= 20.0));
                stages[*stage][2] += f32::from(u8::from(*long < 6.0));
            }
        }
        let thick: f32 = stages.iter().map(|stage| stage[0]).sum();
        println!(
            "{:.0} thick logs per hectare",
            thick / hectares / count as f32
        );
        for (stage, [all, long, short]) in stages.iter().enumerate() {
            println!(
                "stage {}: {:.2} of all, {:.2} from 20 m, {:.2} below 6 m",
                stage + 1,
                all / thick,
                long / all,
                short / all
            );
        }
        assert!((165.0..205.0).contains(&average), "{average}");
        assert!(few > 20.0 && few < 120.0 && many > 240.0 && many < 420.0);
        let fresh = [0, 1, 2].map(|part| stages[0][part] + stages[1][part]);
        let shares = |[all, long, short]: [f32; 3]| [long / all, short / all];
        let [long, short] = shares(fresh);
        assert!((0.30..0.70).contains(&long) && (0.15..0.45).contains(&short));
        for (stage, longest, shortest) in [
            (2, [0.03, 0.18], [0.38, 0.55]),
            (3, [0.02, 0.10], [0.36, 0.52]),
            (4, [0.0, 0.02], [0.60, 0.86]),
        ] {
            let [long, short] = shares(stages[stage]);
            assert!((longest[0]..=longest[1]).contains(&long), "{stage}: {long}");
            assert!(
                (shortest[0]..=shortest[1]).contains(&short),
                "{stage}: {short}"
            );
        }
    }

    /// Places all over the map, with a forest around each that is all young, mature or old, and
    /// that no weaker fire has changed much.
    fn places_by_age() -> [Vec<[i32; 2]>; 3] {
        let (_, ground, _) = land();
        let fires = crate::forest::Fires::new();
        let mut all = [const { Vec::new() }; 3];
        for index in 0..70 * 70 {
            // Not in rows from north to south, so that taking every so many of them is fair.
            let place = [index * 29 % 70, index / 70].map(|at| 600 + at * 200);
            let ages = (0..25).map(|near| {
                let at = [0, 1].map(|axis| place[axis] + ([near % 5, near / 5][axis] - 2) * 40);
                let history = fires.at(ground, at.map(|at| at / sim::PATCH));
                match history.years {
                    _ if history.partly_burned() > 40 => None,
                    ..80 => Some(0),
                    80..195 => Some(1),
                    _ => Some(2),
                }
            });
            let ages: HashSet<_> = ages.collect();
            if let (1, Some(Some(age))) = (ages.len(), ages.iter().next()) {
                all[*age].push(place);
            }
        }
        all.map(|places| {
            let step = (places.len() / 24).max(1);
            places.into_iter().step_by(step).take(24).collect()
        })
    }

    /// Spies and others 1988 found 223, 124 and 266 cubic metres per hectare in young, mature and
    /// old forest. All of the game's are smaller by the same part, because Ales wants fewer logs.
    #[test]
    fn logs_follow_the_age_of_the_forest() {
        let hectares = std::f32::consts::PI * AROUND * AROUND / 10_000.0;
        let ages = places_by_age().map(|places| {
            assert!(places.len() >= 12, "{}", places.len());
            let mut all: Vec<_> = places
                .into_iter()
                .map(|place| (place, Vec::new()))
                .collect();
            jobs::background().for_each_chunk(&mut all, 1, |_, place| {
                place[0].1 = logs(place[0].0);
            });
            let count = all.len() as f32;
            let mut stages = [0.0; 5];
            for (_, long, thick, stage) in all.iter().flat_map(|(_, logs)| logs) {
                stages[*stage] += volume(*long, *thick) / hectares / count;
            }
            stages
        });
        for (age, stages) in ["young", "mature", "old"].iter().zip(&ages) {
            let all: f32 = stages.iter().sum();
            println!("{age}: {all:.0} cubic metres per hectare, by stage {stages:.0?}");
        }
        let [young, mature, old] = ages.map(|stages| stages.iter().sum::<f32>());
        assert!((0.70..0.98).contains(&(young / old)), "{young} {old}");
        assert!((0.37..0.57).contains(&(mature / old)), "{mature} {old}");
        // Of the second stage, 2.0 of 223, 8.3 of 124 and 16 of 266.
        let second = [0, 1, 2].map(|age| ages[age][1] / ages[age].iter().sum::<f32>());
        assert!(second[0] < 0.03 && second[1] < 0.12 && (0.02..0.12).contains(&second[2]));
    }

    #[test]
    fn logs_are_the_same_from_everywhere() {
        let places: Vec<_> = places().step_by(7).collect();
        let found = on_all(|place| {
            if !places.contains(&place) {
                return 0;
            }
            let there = [place[0] + 40, place[1] - 25];
            let near = |from: [i32; 2]| {
                (logs(from).into_iter())
                    .filter(|(log, ..)| {
                        let away = [0, 1].map(|axis| log.at[axis] - place[axis] as f32);
                        away[0].hypot(away[1]) < 30.0
                    })
                    .map(|(log, ..)| format!("{log:?}"))
                    .collect::<HashSet<_>>()
            };
            let [here, there] = [near(place), near(there)];
            assert!(here == there, "{place:?}");
            here.len()
        });
        assert!(found.iter().sum::<usize>() > 100, "{found:?}");
    }

    /// Fallen trees around a place, with the pieces of each before and after they moved.
    fn moved(place: [i32; 2]) -> Vec<(f32, f32, f32, f32)> {
        let (map, ground, undergrowth) = land();
        let corners = [-64, 64].map(|far| place.map(|at| at + far));
        let mut planter = Planter::in_layers(map, ground, undergrowth, corners[0], corners[1]);
        for index in 0..36 {
            planter.square(
                [0, 1].map(|axis| (place[axis] & !15) - 48 + [index % 6, index / 6][axis] * 16),
            );
        }
        planter.things.clear();
        let still = Bodies::new(Vec::new(), corners[0], corners[1]);
        let mut all = Vec::new();
        for tree in planter.fallen.take().unwrap() {
            let mut random = Random(7);
            for piece in planter.cut(&tree, &mut random) {
                if tree.decay < ROLLED || piece.model < kind::PIECES {
                    continue;
                }
                let (_, start) = planter.in_line(&tree, &piece, false, &mut random);
                let mut end = start;
                planter.roll(&mut end, 1.0, &still);
                let far = (end.at[0] - start.at[0]).hypot(end.at[1] - start.at[1]);
                let [east, south] = planter.rises(start.at);
                let steep = east.hypot(south);
                let [x, z] = planter.turns[usize::from(start.turn) / 4];
                let along = (x * east + z * south).abs() / steep.max(1e-6);
                let down = planter.height(start.at) - planter.height(end.at);
                all.push((steep, along, far, down));
            }
        }
        all
    }

    /// Ales: on level ground pieces lie in a line, and on slopes some have rolled downhill.
    #[test]
    fn only_pieces_across_a_slope_roll_and_only_downhill() {
        let all: Vec<_> = on_all(moved).into_iter().flatten().collect();
        let (mut rolled, mut across) = (0, 0);
        for (steep, along, far, down) in all {
            assert!(far <= FURTHEST + 3.0, "{far}");
            if steep < ROLLS || along > ACROSS {
                assert_eq!(far, 0.0, "{steep} {along}");
                continue;
            }
            across += 1;
            rolled += u32::from(far > 1.0);
            assert!(down > -0.05, "{down} up after {far}");
        }
        println!("{rolled} of {across} pieces across a slope have rolled over 1 m");
        assert!(across > 50 && rolled * 3 > across);
    }
}
