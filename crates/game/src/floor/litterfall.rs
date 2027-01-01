//! What the litter at a place is made of, and how much of it lies there: what falls from the trees
//! nearby, until it has rotted. If both go on for long enough, as much falls in a year as rots, so the
//! amount is fall / rot.
//!
//! Both are for a whole year. A season can later change what falls, without changing the steady
//! amount: a year has 180 days. docs/FLOOR_PLAN.md has the sources.

use super::{ALL, Planter, conditions::Here};
use crate::{
    damp,
    forest::{KINDS, Trunk},
};

/// Litter comes in these.
pub(super) mod material {
    pub const NEEDLES: usize = 0;
    pub const LEAVES: usize = 1;
    pub const BARK: usize = 2;
    pub const CONES: usize = 3;
    pub const TWIGS: usize = 4;
    pub const COUNT: usize = 5;
}
use material::{BARK, CONES, COUNT, LEAVES, NEEDLES, TWIGS};

struct Material {
    /// The part of it that rots in a year, on the driest ground and on the dampest. How large it is
    /// was measured, except for leaves. That dampness is what makes the difference is a guess.
    rots: [f32; 2],
    /// Square metres that a gram hides, if nothing lies on it. Guesses, from the size of one.
    hides: f32,
    /// How much room a gram takes, compared to needles. A guess.
    bulky: f32,
}

const MATERIALS: [Material; COUNT] = [
    Material {
        rots: [0.22, 0.31],
        hides: 0.0055,
        bulky: 1.0,
    },
    // Alder leaves are gone within about two years. The rates are guesses.
    Material {
        rots: [0.6, 0.9],
        hides: 0.0175,
        bulky: 1.3,
    },
    Material {
        rots: [0.005, 0.04],
        // Flakes gather on top of each other, and Ales wants few red things.
        hides: 0.0004,
        bulky: 0.0,
    },
    Material {
        rots: [0.047, 0.083],
        hides: 0.000_26,
        bulky: 0.4,
    },
    Material {
        rots: [0.059, 0.089],
        hides: 0.0003,
        bulky: 0.4,
    },
];

/// Grams that fall on a square metre in a year where trees shed as much as usual: needles and
/// twigs as caught at Wind River. It had 24 g of cones, bark and other wood together.
pub(super) const FALLS_NEEDLES: f32 = 117.0;
const FALLS_TWIGS: f32 = 27.0;
const FALLS_CONES: f32 = 10.0;
/// The same for leaves, below a closed roof of red alder and of vine maple. Guesses.
pub(super) const FALLS_LEAVES: [f32; 2] = [300.0, 130.0];
/// Wind carries this part of the usual needles into every gap. A guess.
const DRIFTS: f32 = 0.12;
/// Bark that falls right beside a trunk of 1 m, and how far from its bark that ends, in
/// sixteenths of a metre. So a hectare of old firs gets about 10 g on a square metre.
const FALLS_BARK: f32 = 100.0;
const BARK_REACH: i32 = 48;
/// Only old Douglas-firs shed thick flakes, from this radius in centimetres on.
const THICK_BARK: i32 = 35;

/// For each of `trees::SPECIES` how much foliage it has for the area of its trunk, and how much
/// of its cones lands in one piece, both compared to Douglas-fir. Those of true firs fall apart on
/// the tree. Thin trunks have more leaves for their area. All are guesses.
const TREES: [[f32; 2]; KINDS] = [
    [1.0, 1.0],
    [1.3, 0.8],
    [1.4, 0.3],
    [1.0, 0.4],
    [1.2, 0.3],
    [1.3, 1.0],
    [4.0, 0.4],
    [12.0, 0.0],
];
const DOUGLAS_FIR: u8 = 0;
/// The first one that sheds leaves. Vine maple comes after it.
const RED_ALDER: usize = 6;

/// Grams of each material that fall on a square metre in a year.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fall(pub [f32; COUNT]);

impl Fall {
    /// `fallen` is what trees and storms bring down in wood, where 1 is usual, and `bark` that of
    /// [`bark_near`].
    pub fn at(here: &Here, fallen: f32, bark: f32) -> Self {
        let foliage: [f32; KINDS] =
            std::array::from_fn(|kind| here.trees.shed[kind] * TREES[kind][0]);
        let all: f32 = foliage.iter().sum();
        // Trees that stand close share the light, so foliage grows less than their number: 1 where
        // Douglas-firs shed as much as usual, and never above 1.5.
        let roof = 1.5 / (all + 0.5);
        let needles: f32 = foliage[..RED_ALDER].iter().sum();
        let leaves =
            foliage[RED_ALDER] * FALLS_LEAVES[0] + foliage[RED_ALDER + 1] * FALLS_LEAVES[1];
        let cones: f32 = (0..KINDS)
            .map(|kind| here.trees.share(kind) * TREES[kind][1])
            .sum();
        let mut fall = [0.0; COUNT];
        fall[NEEDLES] = FALLS_NEEDLES * (DRIFTS + (1.0 - DRIFTS) * needles * roof);
        fall[LEAVES] = leaves * roof;
        fall[BARK] = FALLS_BARK * bark;
        fall[CONES] = FALLS_CONES * cones * fallen;
        fall[TWIGS] = FALLS_TWIGS * fallen;
        Self(fall)
    }

    /// What lies there in the end, if as much rots as falls.
    pub fn steady(&self, damp: f32) -> Lies {
        Lies(std::array::from_fn(|kind| self.0[kind] / rots(kind, damp)))
    }
}

/// The part of a material that rots in a year. `damp` is that of [`Here`].
fn rots(material: usize, damp: f32) -> f32 {
    let [dry, wet] = MATERIALS[material].rots;
    dry + (wet - dry) * damp
}

/// How many more twigs lie at a place than at one of typical dampness where as many fall.
pub(super) fn more_twigs(damp: f32) -> f32 {
    rots(TWIGS, damp::TYPICAL) / rots(TWIGS, damp)
}

/// Grams of each material on a square metre.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lies(pub [f32; COUNT]);

impl Lies {
    fn room(&self) -> f32 {
        let all = self.0.iter().zip(&MATERIALS);
        all.map(|(grams, material)| grams * material.bulky).sum()
    }

    /// How thick the litter is, where 1 is that below usual Douglas-firs on typical ground. How many
    /// centimetres that is wasn't found.
    pub fn thick(&self) -> f32 {
        let usual =
            |kind: usize, falls: f32| falls / rots(kind, damp::TYPICAL) * MATERIALS[kind].bulky;
        let usual =
            usual(NEEDLES, FALLS_NEEDLES) + usual(CONES, FALLS_CONES) + usual(TWIGS, FALLS_TWIGS);
        self.room() / usual
    }

    /// How much of what one sees each material is, together 1.
    pub fn shows(&self) -> [f32; COUNT] {
        let hides: [f32; COUNT] = std::array::from_fn(|kind| self.0[kind] * MATERIALS[kind].hides);
        let all: f32 = hides.iter().sum();
        hides.map(|hides| hides / all)
    }
}

/// How much bark the old Douglas-firs around a place shed there: 1 right beside one of 1 m, dead ones
/// too. In sixteenths of a metre.
pub(super) fn bark_near(near: &[Trunk], at: [i32; 2]) -> f32 {
    let old = near
        .iter()
        .filter(|trunk| trunk.species == DOUGLAS_FIR && trunk.radius >= THICK_BARK);
    old.map(|trunk| {
        let away = [0, 1].map(|axis| (trunk.at[axis] - at[axis]) as f32);
        let away = (away[0] * away[0] + away[1] * away[1]).sqrt();
        let past = away - trunk.radius as f32 * 0.16;
        let left = (1.0 - past.max(0.0) / BARK_REACH as f32).max(0.0);
        left * trunk.radius as f32 / 50.0
    })
    .sum()
}

impl Planter<'_> {
    /// What lies at a place on the floor in layers. `near` are the trunks around it, and `fallen` that
    /// of [`Planter::fallen`].
    pub(super) fn lies(&self, near: &[Trunk], sixteenths: [i32; 2], fallen: i32) -> Lies {
        let (fall, damp) = self.falls(near, sixteenths, fallen);
        fall.steady(damp)
    }

    /// The same for what falls there in a year, and how damp it is.
    pub(super) fn falls(&self, near: &[Trunk], sixteenths: [i32; 2], fallen: i32) -> (Fall, f32) {
        let at = sixteenths.map(|at| at as f32 / 16.0);
        let conditions = self.conditions.as_ref();
        let here = conditions
            .expect("only the floor in layers has them")
            .at(at);
        let fallen = fallen as f32 / ALL as f32;
        let fall = Fall::at(&here, fallen, bark_near(near, sixteenths));
        (fall, here.damp)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{land, places},
        *,
    };

    fn below(kind: usize, shed: f32, damp: f32) -> Lies {
        let mut here = Here {
            damp,
            ..Here::default()
        };
        here.trees.shed[kind] = shed;
        Fall::at(&here, shed, 0.0).steady(damp)
    }

    #[test]
    fn amounts_follow_fall_and_rot() {
        const TYPICAL: f32 = damp::TYPICAL;
        let usual = below(0, 1.0, TYPICAL);
        assert!((usual.thick() - 1.0).abs() < 1e-4, "{}", usual.thick());
        assert!((usual.0[NEEDLES] * rots(NEEDLES, TYPICAL) - FALLS_NEEDLES).abs() < 1e-2);
        // More trees shed more, but not without end.
        let [few, many, crowded] = [0.3, 2.0, 8.0].map(|shed| below(0, shed, TYPICAL).0[NEEDLES]);
        assert!(few < 0.75 * usual.0[NEEDLES] && many > 1.1 * usual.0[NEEDLES]);
        assert!(crowded < 1.5 * usual.0[NEEDLES]);
        // What is dry lasts longer, and bark the longest.
        for kind in 0..COUNT {
            assert!(rots(kind, 0.0) < rots(kind, 1.0));
            assert!(rots(kind, 0.5) >= rots(BARK, 0.5));
        }
        let [dry, wet] = [0.0, 1.0].map(|damp| below(0, 1.0, damp).thick());
        assert!(dry > 1.1 && wet < 0.9, "{dry} {wet}");
        assert!(more_twigs(0.0) > 1.1 && more_twigs(1.0) < 0.9);
    }

    /// The baskets at Wind River caught 117 g of needles, 27 of twigs, and 24 of cones, bark and other
    /// wood together.
    #[test]
    fn as_much_falls_in_old_forest_as_was_caught() {
        let (map, ground, undergrowth) = land();
        let mut sum = [0.0; COUNT];
        let mut count = 0.0;
        for place in places().step_by(2) {
            let [from, to] = [-16, 16].map(|far| place.map(|at| at + far));
            let planter = Planter::in_layers(map, ground, undergrowth, from, to);
            let conditions = planter.conditions.as_ref().expect("it has layers");
            if conditions.history(place).years < 200 {
                continue;
            }
            for index in 0..256 {
                let whole = [index % 16, index / 16].map(|at| at * 2);
                let whole = [0, 1].map(|axis| from[axis] + whole[axis]);
                let at = whole.map(|at| at * 16);
                let near: Vec<_> = planter.trunks.near(at, 160).copied().collect();
                let fallen = planter.fallen(&near, whole, at) as f32 / ALL as f32;
                let here = conditions.at(whole.map(|at| at as f32));
                let Fall(falls) = Fall::at(&here, fallen, bark_near(&near, at));
                for (sum, falls) in sum.iter_mut().zip(falls) {
                    *sum += falls;
                }
                count += 1.0;
            }
        }
        let [needles, leaves, bark, cones, twigs] = sum.map(|sum| sum / count);
        println!(
            "grams in a year: {needles:.0} needles, {leaves:.1} leaves, {bark:.1} bark, {cones:.1} cones, {twigs:.0} twigs"
        );
        assert!((95.0..140.0).contains(&needles) && (20.0..35.0).contains(&twigs));
        assert!((10.0..24.0).contains(&(bark + cones)) && leaves < 30.0);
    }

    #[test]
    fn every_tree_has_its_own_litter() {
        for kind in 0..KINDS {
            let shows = below(kind, 1.0, 0.4).shows();
            assert!((shows.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            let most = if kind < RED_ALDER { NEEDLES } else { LEAVES };
            assert!(shows[most] > 0.7, "{kind}: {shows:?}");
        }
        // Needles blow into gaps.
        assert!(below(0, 0.0, 0.4).0[NEEDLES] > 40.0);
        let trunk = |species: u8, radius: i32| Trunk {
            at: [0; 2],
            radius,
            skirt: 0,
            species,
            is_dead: false,
        };
        let bark = |trunk: Trunk, away: i32| bark_near(&[trunk], [away, 0]);
        let fir = trunk(DOUGLAS_FIR, 60);
        assert!(bark(fir, 12) > bark(fir, 30) && bark(fir, 30) > 0.0);
        assert_eq!(bark(fir, 60), 0.0);
        assert_eq!(
            bark(trunk(1, 60), 12) + bark(trunk(DOUGLAS_FIR, 20), 12),
            0.0
        );
    }
}
