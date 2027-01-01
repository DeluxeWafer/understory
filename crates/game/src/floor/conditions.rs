//! What a place on the forest floor is like, for the floor in layers: how damp it is, what fires
//! have left there, and which trees stand around it. Worked out once, before anything lies or
//! grows, so that everything in one spot agrees. docs/GROUND.md has the reasons.
//!
//! To use it: `Planter::conditions`, or [`Conditions::at`] and [`Conditions::history`].

use sim::{GroundMaps, PATCH};

use super::{SHED_REACH, Trunks, USUAL_TRUNKS};
use crate::{
    damp,
    forest::{Fires, History, KINDS},
    trees::SPECIES,
};

/// Metres between two points where the conditions are known. In between they change evenly.
const APART: i32 = 4;
/// How far away the ground is that tells whether a place is a small hollow, in metres. Wider ones
/// are part of the map's wetness.
const AROUND: f32 = 8.0;
/// With this part of the usual trees or less, ground counts as open, and from the second on not
/// at all. As in `Planter::light`.
const OPEN: [f32; 2] = [0.16, 0.51];

/// What one place is like.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Here {
    /// From 0 for the driest ridges to 1 at a stream: see damp.rs.
    pub damp: f32,
    pub trees: Mix,
}

/// The living trees around a place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Mix {
    /// For each of `trees::SPECIES`, how much its trees shed here, where 1 is what all trees
    /// together shed at a usual place. They shed as much as their trunks have area, less of it
    /// further away, and nothing beyond `SHED_REACH`.
    pub shed: [f32; KINDS],
}

impl Mix {
    /// Of all species together.
    pub fn all(&self) -> f32 {
        self.shed.iter().sum()
    }

    /// How much of that is from one species, from 0 to 1. 0 where there are no trees.
    pub fn share(&self, species: usize) -> f32 {
        let all = self.all();
        if all > 0.0 {
            self.shed[species] / all
        } else {
            0.0
        }
    }
}

/// The conditions in a part of the world.
pub(super) struct Conditions {
    /// The first point in steps of [`APART`], and how many there are along x.
    first: [i32; 2],
    across: i32,
    /// Row after row.
    points: Vec<Here>,
    /// The first patch, how many there are along x, and what each has seen.
    first_patch: [i32; 2],
    patches_across: i32,
    histories: Vec<History>,
}

/// Four values between which a place lies, and how much each counts. `along` is where it is,
/// counted in steps from the first one.
fn corners([x, z]: [f32; 2]) -> [([i32; 2], f32); 4] {
    let first = [x.floor(), z.floor()];
    let [right, down] = [x - first[0], z - first[1]];
    let [x, z] = first.map(|at| at as i32);
    [
        ([x, z], (1.0 - right) * (1.0 - down)),
        ([x + 1, z], right * (1.0 - down)),
        ([x, z + 1], (1.0 - right) * down),
        ([x + 1, z + 1], right * down),
    ]
}

impl Conditions {
    /// `from` and `to` are the corners in metres, and `height` that of the ground.
    pub fn new(
        ground: &GroundMaps,
        trunks: &Trunks,
        height: impl Fn([f32; 2]) -> f32,
        from: [i32; 2],
        to: [i32; 2],
    ) -> Self {
        // Patches around the points, because dampness changes evenly between their middles.
        let first_patch = from.map(|at| at.div_euclid(PATCH) - 2);
        let [patches_across, patches_down] =
            [0, 1].map(|axis| to[axis].div_euclid(PATCH) + 3 - first_patch[axis]);
        let patches = (0..patches_across * patches_down).map(|index| {
            [
                first_patch[0] + index % patches_across,
                first_patch[1] + index / patches_across,
            ]
        });
        let fires = Fires::new();
        let (histories, damp): (Vec<_>, Vec<_>) = patches
            .map(|patch| (fires.at(ground, patch), damp::of_patch(ground, patch)))
            .unzip();
        let first = from.map(|at| at.div_euclid(APART));
        let [across, down] = [0, 1].map(|axis| to[axis].div_euclid(APART) + 2 - first[axis]);
        let last = ground.side() as i32 * PATCH - 1;
        let points = (0..across * down).map(|index| {
            let whole = [first[0] + index % across, first[1] + index / across].map(|at| at * APART);
            let trees = mix(trunks, whole);
            let at = whole.map(|at| at as f32);
            // Between the middles of four patches.
            let in_patches =
                [0, 1].map(|axis| at[axis] / PATCH as f32 - 0.5 - first_patch[axis] as f32);
            let [mut damp_here, mut least] = [0.0; 2];
            for ([x, z], share) in corners(in_patches) {
                let [value, low] = damp[(z * patches_across + x) as usize];
                damp_here += value * share;
                least += low * share;
            }
            // Outside of the world there is nothing to look at.
            let is_inside = whole.iter().all(|at| (16..last - 16).contains(at));
            if is_inside {
                let sides = [[AROUND, 0.0], [-AROUND, 0.0], [0.0, AROUND], [0.0, -AROUND]];
                let around = sides.map(|[x, z]| height([at[0] + x, at[1] + z]));
                damp_here += damp::hollow(around.iter().sum::<f32>() / 4.0 - height(at));
            }
            let patch = whole.map(|at| (at.clamp(0, last) / PATCH) as usize);
            let patch = &ground.patches()[patch[1] * ground.side() + patch[0]];
            let open = ((OPEN[1] - trees.all()) / (OPEN[1] - OPEN[0])).clamp(0.0, 1.0);
            damp_here += damp::in_the_open(open, patch);
            Here {
                damp: damp_here.clamp(least, 1.0),
                trees,
            }
        });
        Self {
            first,
            across,
            points: points.collect(),
            first_patch,
            patches_across,
            histories,
        }
    }

    /// What a place in metres is like. Outside of the part that is known, its edge counts.
    pub fn at(&self, at: [f32; 2]) -> Here {
        let down = self.points.len() as i32 / self.across;
        let in_steps = [0, 1].map(|axis| at[axis] / APART as f32 - self.first[axis] as f32);
        let mut here = Here::default();
        for ([x, z], share) in corners(in_steps) {
            let x = x.clamp(0, self.across - 1);
            let point = &self.points[(z.clamp(0, down - 1) * self.across + x) as usize];
            here.damp += point.damp * share;
            for (all, shed) in here.trees.shed.iter_mut().zip(point.trees.shed) {
                *all += shed * share;
            }
        }
        here
    }

    /// Only how damp it is.
    pub fn damp(&self, at: [f32; 2]) -> f32 {
        let down = self.points.len() as i32 / self.across;
        let in_steps = [0, 1].map(|axis| at[axis] / APART as f32 - self.first[axis] as f32);
        let part = |([x, z], share): ([i32; 2], f32)| {
            let x = x.clamp(0, self.across - 1);
            self.points[(z.clamp(0, down - 1) * self.across + x) as usize].damp * share
        };
        corners(in_steps).into_iter().map(part).sum()
    }

    /// What fires have left there: the same that the trees follow, for whole patches.
    pub fn history(&self, at: [i32; 2]) -> History {
        let down = self.histories.len() as i32 / self.patches_across;
        let [x, z] = [0, 1].map(|axis| at[axis].div_euclid(PATCH) - self.first_patch[axis]);
        let x = x.clamp(0, self.patches_across - 1);
        self.histories[(z.clamp(0, down - 1) * self.patches_across + x) as usize]
    }

    /// For the menu.
    pub fn describe(&self, at: [f32; 2]) -> [String; 3] {
        let here = self.at(at);
        let history = self.history(at.map(|at| at as i32));
        let mut species: Vec<_> = (0..KINDS)
            .map(|kind| (here.trees.share(kind), kind))
            .collect();
        species.sort_by(|a, b| b.0.total_cmp(&a.0));
        let trees: Vec<_> = (species.iter().take(3))
            .filter(|(share, _)| *share >= 0.01)
            .map(|(share, kind)| format!("{:.0}% {}", share * 100.0, SPECIES[*kind].0))
            .collect();
        [
            format!("damp {:.0}%", here.damp * 100.0),
            format!(
                "{} years since a great fire, {}% changed by a weaker one",
                history.years,
                history.partly_burned() * 100 / 256
            ),
            if trees.is_empty() {
                format!("no living trees within {SHED_REACH} m")
            } else {
                trees.join(", ")
            },
        ]
    }
}

/// What the living trees within `SHED_REACH` shed at a place in metres. Like `shed` in floor.rs,
/// but by species and without the dead.
fn mix(trunks: &Trunks, whole: [i32; 2]) -> Mix {
    const REACH: i32 = (SHED_REACH * 16).pow(2);
    let at = whole.map(|at| at * 16);
    let mut sums = [0i64; KINDS];
    for trunk in trunks.near(at, SHED_REACH * 16) {
        let away = [0, 1].map(|axis| trunk.at[axis] - at[axis]);
        let left = REACH - away[0] * away[0] - away[1] * away[1];
        if left > 0 && !trunk.is_dead {
            let left = i64::from(left);
            sums[usize::from(trunk.species)] +=
                i64::from(trunk.radius * trunk.radius) * (left * left / i64::from(REACH));
        }
    }
    let usual = REACH as f32 * SHED_REACH.pow(2) as f32 * USUAL_TRUNKS as f32 / 3.0;
    Mix {
        shed: sums.map(|sum| sum as f32 / usual),
    }
}

#[cfg(test)]
impl Conditions {
    pub fn make_as_damp_as(&mut self, damp: f32) {
        for point in &mut self.points {
            point.damp = damp;
        }
    }

    pub fn make_as_old_as(&mut self, years: i32) {
        for history in &mut self.histories {
            history.years = years;
        }
    }
}

#[cfg(test)]
mod tests {
    use sim::OPEN_WATER;

    use super::super::{
        Planter,
        tests::{land, places},
    };
    use super::*;

    fn around(place: [i32; 2]) -> Conditions {
        let (map, ground, undergrowth) = land();
        let [from, to] = [-40, 40].map(|far| place.map(|at| at + far));
        let planter = Planter::in_layers(map, ground, undergrowth, from, to);
        planter.conditions.expect("it has layers")
    }

    #[test]
    fn conditions_are_the_same_from_everywhere() {
        for place in places().step_by(7) {
            // Not a whole number of patches or points away.
            let [here, there] = [place, [place[0] + 21, place[1] - 13]].map(around);
            for index in 0..400 {
                let at = [index % 20, index / 20].map(|at| at as f32 * 1.7 - 17.0);
                let at = [0, 1].map(|axis| place[axis] as f32 + at[axis]);
                assert_eq!(here.at(at), there.at(at), "{at:?}");
                assert_eq!(here.at(at).damp, here.damp(at));
                let whole = at.map(|at| at as i32);
                assert_eq!(here.history(whole), there.history(whole));
            }
        }
    }

    /// The scale stays the one that rules for moss were made for: see `damp::TYPICAL`.
    #[test]
    fn half_of_the_ground_is_less_damp_than_a_typical_place() {
        let (_, ground, _) = land();
        let mut all = Vec::new();
        // How much sun and soil the dampest and driest places have, and the same for the air.
        let mut pairs = Vec::new();
        for place in places() {
            let here = around(place);
            for index in 0..64 {
                let at = [index % 8, index / 8].map(|at| at as f32 * 10.0 - 35.0);
                let at = [0, 1].map(|axis| place[axis] as f32 + at[axis]);
                let patch = at.map(|at| at as usize / PATCH as usize);
                let patch = ground.patches()[patch[1] * ground.side() + patch[0]];
                if patch.wetness == OPEN_WATER {
                    assert!(here.damp(at) > 0.8, "{at:?} {}", here.damp(at));
                    continue;
                }
                all.push(here.damp(at));
                pairs.push([here.damp(at), damp::at(ground, at)]);
            }
        }
        all.sort_by(f32::total_cmp);
        let part = |part: f32| all[(all.len() as f32 * part) as usize];
        let parts = [0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.99].map(part);
        println!("damp ground: {parts:.2?}");
        assert!((parts[3] - damp::TYPICAL).abs() < 0.05, "{parts:.2?}");
        // Moss on a trunk and at its foot should rarely disagree.
        let off = pairs.iter().map(|[a, b]| (a - b).abs()).sum::<f32>() / pairs.len() as f32;
        let far = pairs.iter().filter(|[a, b]| (a - b).abs() > 0.25).count();
        println!(
            "{off:.3} from the air, more than 0.25 at {far} of {}",
            pairs.len()
        );
        assert!(off < 0.12 && far < pairs.len() / 10);
    }

    #[test]
    fn the_mix_of_trees_follows_the_height() {
        const SILVER_FIR: usize = 2;
        let (map, ..) = land();
        let (mut low, mut high) = (Vec::new(), Vec::new());
        for place in places() {
            let height = map.height_at(&ecs::WorldPosition::from_metres(place[0], 0.0, place[1]));
            let trees = around(place).at(place.map(|at| at as f32)).trees;
            let sum: f32 = (0..KINDS).map(|kind| trees.share(kind)).sum();
            assert!(trees.all() == 0.0 || (sum - 1.0).abs() < 1e-4, "{sum}");
            match height {
                ..800.0 => low.push(trees.share(SILVER_FIR)),
                1200.0..1500.0 => high.push(trees.share(SILVER_FIR)),
                _ => {}
            }
        }
        let [low, high] = [low, high].map(|all| all.iter().sum::<f32>() / all.len() as f32);
        println!("{low:.2} silver fir below 800 m, {high:.2} from 1200 to 1500 m");
        assert!(low < 0.02 && high > 0.2);
    }
}
