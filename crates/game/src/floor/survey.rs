//! Counts what lies on top of the forest floor in layers, the way people do it at Wind River: for
//! many points, whatever one sees there when looking straight down. Plants are left out, because the
//! survey counts them separately. docs/FLOOR_PLAN.md has its numbers.

use std::fmt;

use render::{MOSAIC_SIDE, Tree};
use sim::{OPEN_WATER, PATCH};

use super::{
    Planter, kind,
    lab_ground::{self, LAB_STICKS, LAB_WOODS, NUMBERS, Wood},
    layers::{Layers, corners, grow_in},
    log_shape, luck, room,
    tests::{land, places},
    untilt,
};

/// Parts of the ground, which add up to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct Seen {
    pub soil: f32,
    pub litter: f32,
    /// From 5 mm, with bark and logs.
    pub wood: f32,
    pub moss: f32,
    pub rock: f32,
}

impl Seen {
    fn add(&mut self, other: Self, much: f32) {
        self.soil += other.soil * much;
        self.litter += other.litter * much;
        self.wood += other.wood * much;
        self.moss += other.moss * much;
        self.rock += other.rock * much;
    }

    fn average(all: &[Self]) -> Self {
        let mut sum = Self::default();
        for seen in all {
            sum.add(*seen, 1.0 / all.len() as f32);
        }
        sum
    }
}

impl fmt::Display for Seen {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let all = [self.litter, self.wood, self.moss, self.soil, self.rock];
        let [litter, wood, moss, soil, rock] = all.map(|part| part * 100.0);
        write!(
            out,
            "{litter:.1}% litter, {wood:.1}% wood, {moss:.1}% moss, {soil:.1}% soil, {rock:.1}% rock"
        )
    }
}

/// What a rock or a log shows, and how high it reaches at a place.
fn on_solid(planter: &Planter, thing: &Tree, at: [f32; 2]) -> Option<(f32, Seen)> {
    let (rank, body) = room::solid(thing, &planter.turns)?;
    if rank == 3 || body.away(at) > body.radius {
        return None;
    }
    let moss = render::moss_of(thing).expect("rocks and logs in layers say it");
    let mut seen = Seen {
        moss,
        ..Seen::default()
    };
    if log_shape(thing.model).is_some() {
        seen.wood = 1.0 - moss;
    } else {
        seen.rock = 1.0 - moss;
    }
    Some((planter.top_of(thing, &body, at), seen))
}

/// The same for sticks and branches.
fn on_stick(planter: &Planter, thing: &Tree, at: [f32; 2]) -> Option<(f32, Seen)> {
    let size = room::scale(thing);
    let mut seen = Seen::default();
    let [long, thick] = if let Some(model) = NUMBERS.iter().position(|own| *own == thing.model) {
        // About as much as in the pictures of them.
        seen.moss = if LAB_WOODS[model] == Wood::Mossy {
            0.6
        } else {
            0.0
        };
        let [long, thick] = LAB_STICKS[model];
        [long as f32 / 100.0, thick as f32 / 1000.0]
    } else if (kind::LIMBS..kind::FERNS).contains(&thing.model) {
        [[5.0, 0.1], [9.0, 0.16]][usize::from(thing.model - kind::LIMBS)]
    } else {
        return None;
    };
    seen.wood = 1.0 - seen.moss;
    let half = thick * size / 2.0;
    let body = room::along(thing, long * size / 2.0, half, &planter.turns);
    let off = body.away(at);
    if off > half {
        return None;
    }
    let [x, z] = planter.turns[usize::from(thing.turn) / 4];
    let far = (at[0] - thing.at[0]) * x + (at[1] - thing.at[1]) * z;
    // Sticks lie on their lower side.
    let top = thing.ground + untilt(thing.pull) * far + half + (half * half - off * off).sqrt();
    Some((top - planter.height(at), seen))
}

/// What the blanket shows at a place: as in `blanket_floor` of ground.wgsl, on average.
fn on_blanket(layers: &Layers, at: [f32; 2]) -> Seen {
    let whole = at.map(|at| at as i32);
    let mut nearest = (f32::MAX, [0u16; 4]);
    for index in 0..9 {
        let there = [whole[0] + index % 3 - 1, whole[1] + index / 3 - 1];
        let [x, z] = there.map(|at| (at & (MOSAIC_SIDE as i32 - 1)) as usize);
        let cell = layers.cells[z * MOSAIC_SIDE + x];
        let away = [0, 1].map(|axis| {
            there[axis] as f32 + (f32::from(cell[2].to_le_bytes()[axis]) + 0.5) / 256.0 - at[axis]
        });
        let away = away[0].hypot(away[1]);
        if away < nearest.0 {
            nearest = (away, cell);
        }
    }
    let part = |[soil, litter, wood]: [f32; 3]| Seen {
        soil,
        litter,
        wood,
        ..Seen::default()
    };
    let debris = layers.litter.debris_at(at);
    let thin = ((0.055 - layers.litter.at(at)) / (0.055 - 0.012)).clamp(0.0, 1.0);
    let bare = thin * thin * (3.0 - 2.0 * thin) * (1.0 - 0.85 * debris);
    let mut seen = Seen::default();
    let [picture, red] = [usize::from(nearest.1[0]), render::DEBRIS_PICTURE];
    seen.add(
        part(lab_ground::SHOWS[picture]),
        (1.0 - debris) * (1.0 - bare),
    );
    seen.add(part(lab_ground::SHOWS[red]), debris * (1.0 - bare));
    seen.soil += bare;
    // Moss lies on that, and loose pieces on both. Bark counts as wood.
    let moss = layers.litter.moss_at(at);
    let mut mossy = Seen::default();
    mossy.add(seen, 1.0 - moss);
    mossy.moss += moss;
    let seen = mossy;
    let [kind, many] = nearest.1[3].to_le_bytes();
    let many = f32::from(many) / 255.0 * (1.0 - 0.6 * bare);
    let covered = 1.0 - (1.0 - render::LOOSE_COVERS[usize::from(kind)]).powf(many);
    let mut all = Seen::default();
    all.add(seen, 1.0 - covered);
    if kind == 1 {
        all.wood += covered;
    } else {
        all.litter += covered;
    }
    all
}

/// Looks down on about 1000 points around a place, and tells for how many years the forest there
/// has stood. `None` where there is much water.
fn look_down(place: [i32; 2]) -> Option<(i32, f32, Seen)> {
    look_down_after(place, None)
}

/// The same if moss has had this many years since the last great fire.
fn look_down_after(place: [i32; 2], years: Option<i32>) -> Option<(i32, f32, Seen)> {
    const SQUARE: f32 = 2.0;
    const ACROSS: i32 = 32;
    let (map, ground, undergrowth) = land();
    let [from, to] = corners(place);
    let mut planter = Planter::in_layers(map, ground, undergrowth, from, to);
    if let Some(years) = years {
        planter.conditions.as_mut().unwrap().make_as_old_as(years);
    }
    let layers = grow_in(planter, place);
    let planter = Planter::new(map, ground, undergrowth, from, to);
    let mut all = Vec::new();
    let mut squares: Vec<Vec<&Tree>> = vec![Vec::new(); (ACROSS * ACROSS) as usize];
    let first = place.map(|at| (at - ACROSS) as f32);
    for thing in &layers.things {
        let far = room::solid(thing, &planter.turns).map_or(6.0, |(_, body)| {
            let [a, b] = body.ends;
            (b[0] - a[0]).hypot(b[1] - a[1]) / 2.0 + body.radius
        });
        let range = |axis: usize| {
            let step = |far: f32| ((thing.at[axis] + far - first[axis]) / SQUARE).floor() as i32;
            step(-far).max(0)..=step(far).min(ACROSS - 1)
        };
        for (z, x) in range(1).flat_map(|z| range(0).map(move |x| (z, x))) {
            squares[(z * ACROSS + x) as usize].push(thing);
        }
    }
    let mut wet = 0;
    for index in 0..ACROSS * ACROSS {
        let steps = [index % ACROSS, index / ACROSS];
        let mut random = luck(99, [0, 1].map(|axis| place[axis] + steps[axis]));
        let at = [0, 1].map(|axis| {
            first[axis] + (steps[axis] as f32 + random.below(256) as f32 / 256.0) * SQUARE
        });
        let patch = at.map(|at| at as usize / PATCH as usize);
        if ground.patches()[patch[1] * ground.side() + patch[0]].wetness == OPEN_WATER {
            wet += 1;
            continue;
        }
        let blanket = (layers.litter.at(at), on_blanket(&layers, at));
        let things = squares[index as usize].iter().filter_map(|thing| {
            on_solid(&planter, thing, at).or_else(|| on_stick(&planter, thing, at))
        });
        let top = things.fold(
            blanket,
            |top, other| if other.0 > top.0 { other } else { top },
        );
        all.push(top.1);
    }
    let years = layers.conditions.history(place).years;
    (wet < ACROSS * ACROSS / 4).then(|| {
        (
            years,
            layers.conditions.damp(place.map(|at| at as f32)),
            Seen::average(&all),
        )
    })
}

/// What people measured at Wind River: 55% litter, 16% wood and 14% moss, hardly any soil or rock.
/// Moss has from 3% to 25% in most places there, and more where there is less litter.
#[test]
fn what_lies_on_top_is_as_in_real_forest() {
    // Making the land needs the same threads, so not from inside of them.
    land();
    let mut all: Vec<_> = places().step_by(3).map(|place| (place, None)).collect();
    jobs::background().for_each_chunk(&mut all, 1, |_, one| one[0].1 = look_down(one[0].0));
    let mut old = Vec::new();
    for (place, seen) in &all {
        if let Some((years, damp, seen)) = seen {
            println!("{place:?}, {years} years, damp {damp:.2}: {seen}");
            if *years >= 200 {
                old.push((*damp, *seen));
            }
        }
    }
    let of = |those: &[(f32, Seen)]| {
        Seen::average(&those.iter().map(|(_, seen)| *seen).collect::<Vec<_>>())
    };
    let average = of(&old);
    println!("{} old places on average: {average}", old.len());
    let most = |part: fn(&Seen) -> f32| {
        let mut all: Vec<_> = old.iter().map(|(_, seen)| part(seen)).collect();
        all.sort_by(f32::total_cmp);
        [all.len() / 10, all.len() * 9 / 10].map(|at| all[at] * 100.0)
    };
    let [litter, moss] = [most(|seen| seen.litter), most(|seen| seen.moss)];
    println!("in most of them: litter {litter:.0?}%, moss {moss:.0?}%");
    old.sort_by(|a, b| a.0.total_cmp(&b.0));
    let third = old.len() / 3;
    let [dry, damp] = [&old[..third], &old[old.len() - third..]].map(of);
    println!("the driest third: {dry}\nthe dampest third: {damp}");

    assert!((0.58..0.70).contains(&average.litter));
    assert!((0.12..0.21).contains(&average.wood));
    assert!((0.11..0.17).contains(&average.moss));
    assert!(average.soil + average.rock < 0.03);
    // Not the same everywhere.
    assert!(litter[1] - litter[0] > 8.0 && moss[1] - moss[0] > 12.0);
    assert!(damp.moss > 1.6 * dry.moss && damp.litter < dry.litter);
}

/// The same places with forest of other ages, and nothing else changed.
#[test]
fn young_forest_has_less_moss() {
    land();
    let mut all: Vec<_> = (places().step_by(11))
        .flat_map(|place| [30, 100, 500].map(|years| (place, years, None)))
        .collect();
    jobs::background().for_each_chunk(&mut all, 1, |_, one| {
        one[0].2 = look_down_after(one[0].0, Some(one[0].1));
    });
    let shares = [30, 100, 500].map(|years| {
        let those = all.iter().filter(|one| one.1 == years);
        let seen: Vec<_> = those.filter_map(|one| Some(one.2?.2)).collect();
        let average = Seen::average(&seen);
        println!("{years} years: {average}");
        average.moss
    });
    assert!(
        shares.is_sorted() && shares[0] < 0.7 * shares[2],
        "{shares:?}"
    );
}
