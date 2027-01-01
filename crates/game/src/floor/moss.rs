//! How much moss there is on the ground, on logs and on rocks, for the floor in layers. It grows
//! where it is damp and has had time, and is lost where litter buries it, the ground slides or
//! water scours. docs/GROUND.md has the reasons, and docs/FLOOR_PLAN.md the measured amounts.
//!
//! Only uses maths that gives the same result on every computer.

use render::{Tree, set_moss};
use sim::{Hills, OPEN_WATER, STEPS_PER_METRE};

use super::{
    ALL, Planter, kind,
    litterfall::{FALLS_LEAVES, FALLS_NEEDLES, Fall, material},
    log_shape, luck, room,
};
use crate::{damp::TYPICAL, forest::History};

/// How well moss grows everywhere: **the one number to turn** for more or less of it. With 1, old
/// forest has about as much as the real plots at Wind River: 13.9% of what one sees from above. With
/// 0.7 it is 8.8%, and with 1.4 19.8%.
pub(super) const MUCH: f32 = 1.0;

/// How well it grows on the driest ground and on the dampest, where 1 just makes up for the usual fall
/// of needles. A guess, like all numbers here that don't say where they are from.
const GROWS: [f32; 2] = [0.9, 2.3];
/// How many years after a great fire it is half as good as in the end.
const YEARS_GROUND: f32 = 30.0;
const YEARS_ROCK: f32 = 60.0;
/// How much of it a weaker fire has burned, at most.
const BURNED: f32 = 0.35;
/// What the usual fall of needles buries, and what as much as below closed alder does: broad leaves
/// lie flat, and shut out the light for months.
const BURIES: [f32; 2] = [0.75, 3.2];
/// What falls without any trees near, or creeps and washes over it.
const ALWAYS_LOST: f32 = 0.25;
/// On slopes between these, in parts of `ALL` for 45 degrees, the ground begins to move, and how much
/// is lost to that at the end: 8 and 34 degrees.
const SLIDES: [f32; 2] = [45.0, 195.0];
const SLIDING: f32 = 1.3;

/// Most of where moss grows is chance, or nobody has measured what decides it: slope and plants
/// explain 18% of it in real forest. These are patches from 64 m down to 2 m.
pub(super) const CHANCE: Hills = Hills {
    widest_log2: 6,
    strength: 256,
    roughness: 170,
    octaves: 6,
};

/// How much of a log is below moss at each stage of decay, on typical ground. Bark that has just
/// fallen has none. From the third stage on wood soaks up water: it holds 0.9 times its own weight in
/// the second and 2.2 times in the last.
const LOGS: [f32; 5] = [0.0, 0.1, 0.46, 0.84, 0.88];
/// How much of what falls stays on them: they are round until they rot.
const LIES_ON_LOGS: [f32; 5] = [0.05, 0.05, 0.1, 0.2, 0.35];
/// How much of a rock is below moss on the driest and on the dampest ground: rock holds no water.
const ROCKS: [f32; 2] = [0.04, 0.92];

/// How well moss does on the ground at a place: how fast it grows compared to how fast it is lost.
/// Above 1 there is some. `steep` is that of `Site`.
pub(super) fn on_ground(damp: f32, fall: &Fall, steep: i32, history: History) -> f32 {
    let grows = MUCH * between(GROWS, damp) * since_fire(history, YEARS_GROUND);
    let slides = ((steep as f32 - SLIDES[0]) / (SLIDES[1] - SLIDES[0])).clamp(0.0, 1.0);
    grows / (ALWAYS_LOST + buried(fall) + SLIDING * slides)
}

/// How much of the ground is below moss that does so well: it spreads until as much is lost as grows.
pub(crate) fn cover(does: f32) -> f32 {
    1.0 - 1.0 / does.max(1.0)
}

fn between([dry, damp]: [f32; 2], here: f32) -> f32 {
    dry + (damp - dry) * here
}

/// How much of it has come back after fires, from 0 to 1.
fn since_fire(history: History, half: f32) -> f32 {
    let years = history.years.max(0) as f32;
    let burned = history.partly_burned() as f32 / ALL as f32;
    years / (years + half) * (1.0 - BURNED * burned)
}

fn buried(Fall(falls): &Fall) -> f32 {
    BURIES[0] * falls[material::NEEDLES] / FALLS_NEEDLES
        + BURIES[1] * falls[material::LEAVES] / FALLS_LEAVES[0]
}

/// How much of a log is below moss. `luck` is from 0 to 1.
fn on_log(decay: u8, damp: f32, fall: &Fall, history: History, luck: f32) -> f32 {
    let stage = usize::from(decay);
    // As much as usual on typical ground, half on the driest, and more where it is damper.
    let wet = (0.5 + 0.5 * damp / TYPICAL).min(1.3);
    let grown = LOGS[stage] * MUCH * wet * since_fire(history, YEARS_GROUND);
    let buried = 1.0 + LIES_ON_LOGS[stage] * buried(fall);
    (grown / buried * (0.7 + 0.8 * luck)).clamp(0.0, 1.0)
}

/// The same for rocks. `high` is how far one reaches out of the ground, in metres.
fn on_rock(model: u8, high: f32, damp: f32, is_stream: bool, history: History, luck: f32) -> f32 {
    let part = ((damp - 0.2) / 0.6).clamp(0.0, 1.0);
    let wet = between(ROCKS, part * part * (3.0 - 2.0 * part));
    // Litter lies as high as small stones.
    let free = high / (high + 0.06);
    let still = match model {
        // Worn ones have been there the longest.
        kind::MOSSY_STONE | kind::MOSSY_BOULDER => 1.25,
        // It still moves.
        kind::RUBBLE => 0.5,
        _ => 0.85,
    };
    // Floods take it away.
    let scoured = if is_stream { 0.45 } else { 1.0 };
    let grown = wet * MUCH * free * still * scoured * since_fire(history, YEARS_ROCK);
    (grown * (0.6 + 0.8 * luck)).clamp(0.0, 1.0)
}

impl Planter<'_> {
    /// Says for a rock or a log how much moss it has. Everything else keeps that of its model.
    pub(super) fn grow_moss(&self, thing: &mut Tree) {
        let at = thing.at;
        let log = log_shape(thing.model);
        if log.is_none() && thing.model >= kind::LOGS {
            set_moss(thing, None);
            return;
        }
        let conditions = self.conditions.as_ref();
        let conditions = conditions.expect("only the floor in layers has them");
        let history = conditions.history(at.map(|at| at as i32));
        let sixteenths = at.map(|at| (at * 16.0) as i32);
        let luck = luck(16, sixteenths).below(ALL) as f32 / ALL as f32;
        let cover = if let Some(log) = log {
            let here = conditions.at(at);
            // Bark and twigs bury little.
            let fall = Fall::at(&here, 1.0, 0.0);
            on_log(log.decay, here.damp, &fall, history, luck)
        } else {
            let high = room::rock_height(thing.model) * room::scale(thing);
            let is_stream = self.site(at).patch.wetness == OPEN_WATER;
            let damp = conditions.damp(at);
            on_rock(thing.model, high, damp, is_stream, history, luck)
        };
        set_moss(thing, Some(cover));
    }

    /// How well moss does on the ground at a whole metre, with chance: see [`on_ground`].
    pub(super) fn moss_does(&self, whole: [i32; 2], fall: &Fall, damp: f32, steep: i32) -> f32 {
        let conditions = self.conditions.as_ref();
        let history = conditions
            .expect("only the floor in layers has them")
            .history(whole);
        let chance = self.moss_chance.height(whole[0], whole[1]) as f32 / STEPS_PER_METRE as f32;
        on_ground(damp, fall, steep, history) * lucky(chance / 1000.0)
    }
}

/// Turns noise, mostly from -1 to 1, into something to multiply with: as often half as twice.
pub(crate) fn lucky(chance: f32) -> f32 {
    if chance < 0.0 {
        1.0 / (1.0 - chance)
    } else {
        1.0 + chance
    }
}

#[cfg(test)]
mod tests {
    use render::moss_of;

    use super::super::{
        layers::{Layers, corners, grow_in},
        tests::{land, places},
    };
    use super::*;

    const OLD: History = History {
        years: 500,
        burned: 0,
    };

    /// The usual fall of needles, and leaves as below closed alder, this many times.
    fn falls(needles: f32, leaves: f32) -> Fall {
        let mut fall = Fall([0.0; _]);
        fall.0[material::NEEDLES] = needles * FALLS_NEEDLES;
        fall.0[material::LEAVES] = leaves * FALLS_LEAVES[0];
        fall
    }

    fn grown(place: [i32; 2], damp: Option<f32>) -> Layers {
        let (map, ground, undergrowth) = land();
        let [from, to] = corners(place);
        let mut planter = Planter::in_layers(map, ground, undergrowth, from, to);
        if let Some(damp) = damp {
            planter.conditions.as_mut().unwrap().make_as_damp_as(damp);
        }
        grow_in(planter, place)
    }

    /// How much of the ground around a place is below moss.
    fn share(layers: &Layers, place: [i32; 2]) -> f32 {
        let all = (0..56 * 56).map(|index| {
            let away = [index % 56 - 28, index / 56 - 28];
            let at = [0, 1].map(|axis| (place[axis] + away[axis]) as f32);
            layers.litter.moss_at(at)
        });
        all.sum::<f32>() / (56.0 * 56.0)
    }

    #[test]
    fn moss_on_the_ground_wants_dampness_age_and_stillness() {
        let usual = cover(on_ground(0.7, &falls(1.0, 0.0), 0, OLD));
        assert!((0.1..0.6).contains(&usual), "{usual}");
        let less = |what: &str, does: f32| {
            assert!(cover(does) < 0.6 * usual, "{what}: {} {usual}", cover(does));
        };
        less("dry", on_ground(0.1, &falls(1.0, 0.0), 0, OLD));
        less("much falls", on_ground(0.7, &falls(2.0, 0.0), 0, OLD));
        less("alder", on_ground(0.7, &falls(0.2, 1.0), 0, OLD));
        less("35 degrees", on_ground(0.7, &falls(1.0, 0.0), 199, OLD));
        let young = History { years: 25, ..OLD };
        less("young", on_ground(0.7, &falls(1.0, 0.0), 0, young));
        // Never everything, even at the best place with the best luck.
        assert!(cover(4.0 * on_ground(1.0, &falls(0.3, 0.0), 0, OLD)) < 1.0);
    }

    #[test]
    fn moss_on_logs_comes_with_rot_and_is_about_as_much_as_measured() {
        let needles = falls(1.0, 0.0);
        let on = |stage, damp| on_log(stage, damp, &needles, OLD, 0.5);
        for damp in [0.1, TYPICAL, 0.9] {
            let stages = [0, 1, 2, 3].map(|stage| on(stage, damp));
            assert!(stages.is_sorted() && stages[0] == 0.0, "{stages:?}");
        }
        // In the Cascades, from 53% of the third stage to 78% of the last ones.
        assert!((0.35..0.6).contains(&on(2, TYPICAL)));
        assert!((0.6..0.9).contains(&on(3, TYPICAL)));
        assert!(on(4, 0.05) < 0.65 * on(4, 0.8));
        let young = History { years: 25, ..OLD };
        assert!(on_log(3, TYPICAL, &needles, young, 0.5) < 0.6 * on(3, TYPICAL));
    }

    #[test]
    fn moss_on_rocks_wants_more_dampness_than_on_wood() {
        let on = |model, high, damp, is_stream, history| {
            on_rock(model, high, damp, is_stream, history, 0.5)
        };
        let usual = on(kind::BOULDER, 0.6, 0.8, false, OLD);
        assert!(usual > 0.5, "{usual}");
        let young = History { years: 40, ..OLD };
        for (less, by) in [
            (on(kind::BOULDER, 0.6, 0.1, false, OLD), 0.1),
            (on(kind::BOULDER, 0.6, 0.8, true, OLD), 0.6),
            (on(kind::BOULDER, 0.6, 0.8, false, young), 0.6),
            (on(kind::RUBBLE, 0.6, 0.8, false, OLD), 0.7),
            (on(kind::BOULDER, 0.05, 0.8, false, OLD), 0.6),
        ] {
            assert!(less < by * usual, "{less} {usual}");
        }
    }

    #[test]
    fn moss_is_the_same_from_everywhere() {
        for place in places().step_by(23) {
            let there = [place[0] + 24, place[1] + 9];
            let [one, other] = [place, there].map(|at| grown(at, None).litter);
            for index in 0..160 * 160 {
                let at = [index % 160 - 80, index / 160 - 80];
                let at = [0, 1].map(|axis| place[axis] as f32 + at[axis] as f32 / 4.0);
                assert_eq!(one.moss_at(at), other.moss_at(at), "{at:?}");
            }
        }
    }

    #[test]
    fn all_moss_follows_the_shared_dampness() {
        let place = [9800, 2300];
        let [dry, damp] = [0.1, 0.9].map(|damp| {
            let layers = grown(place, Some(damp));
            let mut solids = [0.0f32; 2];
            for cover in layers.things.iter().filter_map(moss_of) {
                solids[0] += cover;
                solids[1] += 1.0;
            }
            [share(&layers, place), solids[0] / solids[1]]
        });
        assert!(damp[0] > 3.0 * dry[0] && dry[0] < 0.08, "{dry:?} {damp:?}");
        assert!(damp[1] > 1.5 * dry[1], "{dry:?} {damp:?}");
    }

    #[test]
    fn rocks_and_logs_say_how_much_moss_they_have_and_nothing_else_does() {
        let layers = grown([13320, 4770], None);
        for thing in &layers.things {
            let is_solid = thing.model < kind::LOGS || log_shape(thing.model).is_some();
            assert_eq!(moss_of(thing).is_some(), is_solid, "{}", thing.model);
        }
    }
}
