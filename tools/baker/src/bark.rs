//! Bark of Douglas-fir that comes from how a trunk grows, as height maps to look
//! at and to paint over. Not in the game yet.
//!
//! New bark forms beneath the old, and pushes it outwards. A layer from when the
//! trunk was thinner can't reach around it any more, so it covers a part of every
//! ridge, and the rest is a crack. How wide cracks are, how deep, and which layer
//! shows where all follow from that. The rule, and what happens at which age, are
//! from pages 53 to 57 of Van Pelt: see docs/CREDITS.md. The numbers are guesses
//! that fit it, unless it says otherwise.

use std::{fs, io, path::Path};

use crate::{
    leaf_files,
    tree_images::{Random, blend, bumps, mix},
};

/// Pixels along each side of a map, and how many metres of trunk it shows.
pub const SIDE: usize = 1024;
const METRES: f32 = 1.6;

/// How much bark a year adds, in metres. That makes 3 cm in 50 years, as measured
/// by Quilhó and others (2018), and 36 cm in 600 years, close to the most that
/// Van Pelt names.
const PER_YEAR: f32 = 0.0006;
/// The first cracks open when the trunk is this thick, in metres. Before that the
/// bark is thin enough to stretch.
const FIRST_CRACKS: f32 = 0.16;
/// How many large cracks there are around a trunk. They get further apart as it
/// grows, but there are never more of them.
const CRACKS_AROUND: f32 = 32.0;
/// A trunk makes hard bark until this age, and soft, papery bark after it. High
/// up it begins later: so many years for every metre.
const SOFT_FROM: f32 = 200.0;
const SOFT_LATER: f32 = 5.0;
/// Bark comes in thin sheets, each made in about this many years.
const SHEET_YEARS: f32 = 9.0;

/// A place on a trunk.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub name: &'static str,
    /// Of the tree, in years.
    pub age: f32,
    /// How thick the trunk is here, in metres.
    pub thick: f32,
    /// Metres above the ground.
    pub height: f32,
    /// How much falls on it: 0 for the lower side of a tree that leans, 0.5 for an
    /// upright one, and 1 for the upper side.
    pub worn: f32,
}

pub const PLACES: [Place; 7] = [
    place("1_smooth_20_years", 20.0, 0.14, 1.5, 0.5),
    place("2_small_cracks_80_years", 80.0, 0.5, 1.5, 0.5),
    place("3_deep_cracks_180_years", 180.0, 1.0, 1.5, 0.5),
    place("4_flaky_330_years", 330.0, 1.5, 1.5, 0.5),
    place("5_same_tree_30_m_up", 330.0, 0.95, 30.0, 0.5),
    place("6_sheltered_side_600_years", 600.0, 2.4, 1.5, 0.0),
    place("7_worn_side_600_years", 600.0, 2.4, 1.5, 1.0),
];

const fn place(name: &'static str, age: f32, thick: f32, height: f32, worn: f32) -> Place {
    Place {
        name,
        age,
        thick,
        height,
        worn,
    }
}

impl Place {
    /// How long there has been a trunk here. Trees grow up fast, and then slower.
    fn years(&self) -> f32 {
        (self.age - self.height * 1.5).max(5.0)
    }

    /// In which year the trunk was so thick, as a part of today. Trunks thicken
    /// fast at first, so their thickness goes with the years to the power of 0.7.
    fn year(&self, grown: f32) -> f32 {
        self.years() * grown.clamp(0.0, 1.0).powf(1.0 / 0.7)
    }

    /// The first year with soft bark.
    fn soft_from(&self) -> f32 {
        SOFT_FROM + self.height * SOFT_LATER
    }

    /// How many years of bark have fallen off from the outside, where it is
    /// neither more nor less than usual, and the most there can be. Soft bark lets
    /// go of the hard bark on top of it, and whatever falls on a trunk wears it
    /// down. But worn trunks still have plenty of bark.
    fn shed(&self) -> [f32; 2] {
        let soft = (self.years() - self.soft_from()).max(0.0);
        [
            soft * mix(0.35, 3.0, self.worn),
            (self.years() - 90.0).max(0.0),
        ]
    }

    /// How far large cracks are apart, in metres. Rounded, so that the map
    /// repeats without a seam.
    fn cracks(&self) -> usize {
        let apart = std::f32::consts::PI * self.thick / CRACKS_AROUND;
        ((METRES / apart).round() as usize).max(2)
    }
}

/// What a map says about one pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    /// Metres above the bottom of the deepest crack.
    pub high: f32,
    /// The year in which the bark that shows here was made.
    pub year: f32,
    /// How lately it came to light, from 0 for long ago to 1.
    pub fresh: f32,
    /// Stands for the flake it is on, from 0 to 1.
    pub flake: f32,
}

/// Cells around random points, that repeat without a seam. Which one a place is
/// in, and how far its edge is, as a part of the size of a cell.
fn cell([x, y]: [f32; 2], count: [usize; 2], seed: u64) -> (u64, f32) {
    let at = [x * count[0] as f32, y * count[1] as f32];
    let mut nearest = [(f32::MAX, 0); 2];
    for down in -1..=1 {
        for right in -1..=1 {
            let square = [at[0].floor() + right as f32, at[1].floor() + down as f32];
            let [column, row] =
                [0, 1].map(|axis| square[axis].rem_euclid(count[axis] as f32) as u64);
            let id = row * 4096 + column;
            let mut random = Random(seed ^ (id << 20));
            let point = square.map(|corner| corner + random.between(0.12, 0.88));
            let away = (point[0] - at[0]).hypot(point[1] - at[1]);
            if away < nearest[0].0 {
                nearest = [(away, id), nearest[0]];
            } else if away < nearest[1].0 {
                nearest[1] = (away, id);
            }
        }
    }
    (nearest[0].1, nearest[1].0 - nearest[0].0)
}

/// A number from 0 to 1 that belongs to a cell.
fn luck(id: u64, seed: u64) -> f32 {
    Random(id.wrapping_mul(7919) ^ (seed << 40)).between(0.0, 1.0)
}

/// A map, row by row.
pub fn grow(place: &Place) -> Vec<Spot> {
    (0..SIDE).flat_map(|row| grow_row(place, row)).collect()
}

fn grow_row(place: &Place, row: usize) -> Vec<Spot> {
    let y = (row as f32 + 0.5) / SIDE as f32;
    let cracks = place.cracks();
    // Growth pulls cracks apart, but makes no ridge longer.
    let long = 0.09 + METRES / cracks as f32 * 2.6;
    let ridges = [cracks, ((METRES / long).round() as usize).max(2)];
    // Which ridge every pixel is on. Ridges bend, more so if they are wide.
    let bend = 0.55 / cracks as f32;
    let ids: Vec<_> = (0..SIDE)
        .map(|column| {
            let x = (column as f32 + 0.5) / SIDE as f32;
            let sway = (bumps([x, y], [cracks, 7], 101) - 0.5) * 2.0
                + (bumps([x, y], [cracks * 3, 23], 102) - 0.5) * 0.8;
            let lift = bumps([x, y], [cracks * 2, 9], 104) - 0.5
                + (bumps([x, y], [cracks * 5, 19], 105) - 0.5) * 0.5;
            cell([x + sway * bend, y + lift * long * 0.4], ridges, 103).0
        })
        .collect();
    let edges: Vec<_> = (0..SIDE)
        .filter(|column| ids[*column] != ids[(column + SIDE - 1) % SIDE])
        .collect();
    (0..SIDE)
        .map(|column| {
            // How far from the crack on either side, from 0 to 1 in the middle.
            let next = edges.iter().find(|edge| **edge > column);
            let last = edges.iter().rev().find(|edge| **edge <= column);
            let middle = match (last, next, edges.first(), edges.last()) {
                (Some(last), Some(next), ..) => [column - last, next - column],
                (None, Some(next), _, Some(last)) => [column + SIDE - last, next - column],
                (Some(last), None, Some(first), _) => [column - last, first + SIDE - column],
                _ => [1; 2],
            };
            let [left, right] = middle.map(|pixels| pixels as f32 + 0.5);
            let part = 2.0 * left.min(right) / (left + right);
            spot(place, [(column as f32 + 0.5) / SIDE as f32, y], part)
        })
        .collect()
}

/// `part` is 0 in the middle of a crack and 1 in the middle of a ridge.
fn spot(place: &Place, at: [f32; 2], part: f32) -> Spot {
    let [x, y] = at;
    let years = place.years();
    // Small flakes, a little taller than wide, with ragged edges.
    let ragged = |seed, count: [usize; 2]| bumps(at, count, seed) - 0.5;
    let moved = [
        x + ragged(111, [38, 24]) * 0.04 + ragged(120, [130, 90]) * 0.012,
        y + ragged(112, [24, 30]) * 0.05 + ragged(121, [90, 110]) * 0.012,
    ];
    let (flake, gap) = cell(moved, [24, 11], 113);
    let lucky = luck(flake, 1);

    // A layer reaches as far as the trunk was thick when it was made. The outermost
    // one that gets here is the one that shows. Rough edges, but only of cracks:
    // everything reaches the middle of its ridge.
    let rough = ragged(114, [70, 35]) * 0.28 + ragged(115, [200, 90]) * 0.12;
    let part = (part + rough * (1.0 - part) + (lucky - 0.5) * 0.12).clamp(0.0, 1.0);
    let start = (FIRST_CRACKS / place.thick).min(1.0);
    let needed = 1.0 - part;
    let from_crack = if needed <= start {
        0.0
    } else {
        // Nothing is thinner than the first bark that cracked.
        place.year(needed)
    };

    // Flakes that have fallen off show what was beneath.
    let patches = bumps(at, [5, 4], 116);
    let [usual, most] = place.shed();
    let shed = usual * (0.2 + 1.1 * lucky * patches + 0.7 * patches);
    let shed = shed.min(most * (0.86 + 0.14 * lucky));
    let year = from_crack.max(shed);
    // In whole sheets.
    let begin = luck(flake, 2);
    let year = (((year / SHEET_YEARS + begin).floor() - begin) * SHEET_YEARS).max(0.0);

    let grain = ragged(117, [260, 120]) * 0.0016 + ragged(118, [90, 40]) * 0.0016;
    // Edges of flakes stand a little apart, once there are cracks at all.
    let cracked = ((place.thick - FIRST_CRACKS) / 0.2).clamp(0.0, 1.0);
    let split = (1.0 - gap * 6.0).max(0.0) * 0.004 * cracked;
    // Young bark has blisters with resin, wider than tall.
    let blister = (bumps(at, [60, 110], 119) - 0.74).max(0.0) * 0.012;
    let blister = if year < 40.0 { blister } else { 0.0 };
    let high = (years - year) * PER_YEAR + grain - split + blister;
    Spot {
        high: high.max(0.0),
        year,
        // Only where something fell off, and not everywhere at the same time.
        fresh: if shed >= from_crack && shed > 0.0 {
            luck(flake, 3)
        } else {
            0.0
        },
        flake: luck(flake, 4),
    }
}

/// What soft bark looks like where a flake has just come off: rust, tan, a dull
/// purple and cream.
const FACETS: [[f32; 3]; 4] = [
    [150.0, 92.0, 66.0],
    [168.0, 126.0, 92.0],
    [122.0, 92.0, 92.0],
    [184.0, 158.0, 128.0],
];
/// Hard bark, and soft bark that has been in the weather for long.
const HARD: [f32; 3] = [106.0, 101.0, 94.0];
const WEATHERED: [f32; 3] = [116.0, 100.0, 88.0];
const DEEP: [f32; 3] = [38.0, 31.0, 27.0];

/// The colour of a pixel. `highest` is the top of the map in metres.
fn color(place: &Place, spot: &Spot, highest: f32) -> [f32; 3] {
    let softness = ((spot.year - place.soft_from()) / 30.0).clamp(0.0, 1.0);
    let facet = FACETS[(spot.flake * 3.999) as usize];
    // Colours fade within some decades.
    let soft = blend(WEATHERED, facet, spot.fresh * spot.fresh * 1.1);
    let bark = blend(HARD, soft, softness);
    let light = 0.86 + 0.26 * (spot.flake * 7.0).fract();
    // Little light gets into a crack.
    let deep = (1.0 - spot.high / highest.max(1e-4)).powi(2) * (highest / 0.03).min(1.0);
    blend(bark, DEEP, deep).map(|part| part * light)
}

/// As if the sun came from the upper left, to judge the shape.
fn lit(spots: &[Spot], colors: &[[f32; 3]]) -> Vec<[u8; 4]> {
    let pixel = METRES / SIDE as f32;
    let at = |x: usize, y: usize| spots[y % SIDE * SIDE + x % SIDE].high;
    (0..SIDE * SIDE)
        .map(|index| {
            let [x, y] = [index % SIDE, index / SIDE];
            let right = (at(x + 2, y) - at(x + SIDE - 2, y)) / (4.0 * pixel);
            let down = (at(x, y + 2) - at(x, y + SIDE - 2)) / (4.0 * pixel);
            let long = (right * right + down * down + 1.0).sqrt();
            let sun = ((right * 0.62 + down * 0.45 + 0.64) / long).max(0.0);
            let [r, g, b] = colors[index].map(|part| (part * (0.45 + sun)).min(255.0) as u8);
            [r, g, b, 255]
        })
        .collect()
}

fn highest(spots: &[Spot]) -> f32 {
    spots.iter().map(|spot| spot.high).fold(0.0, f32::max)
}

/// Writes a height map and colours for every place, and one picture of them all.
pub fn export(folder: &str) -> io::Result<()> {
    let folder = Path::new(folder);
    fs::create_dir_all(folder)?;
    let save = |name: String, image: &[[u8; 4]], size| {
        fs::write(folder.join(name), leaf_files::write(image, size))
    };
    // At the same time, because every one takes a while.
    let maps = std::thread::scope(|scope| {
        let tasks = PLACES.map(|place| scope.spawn(move || grow(&place)));
        tasks.map(|task| task.join().expect("growing bark failed"))
    });
    let mut notes = String::from(
        "White is the highest point of each map, black the lowest. 1.6 x 1.6 m.\r\n\r\n",
    );
    // Half as large, side by side: heights, colours, and lit.
    const SMALL: usize = SIDE / 2;
    let wide = SMALL * PLACES.len();
    let mut sheet = vec![[255; 4]; wide * SMALL * 3];
    for (number, (place, spots)) in PLACES.iter().zip(&maps).enumerate() {
        let highest = highest(spots);
        let heights: Vec<_> = (spots.iter())
            .map(|spot| (spot.high / highest * 255.0) as u8)
            .map(|grey| [grey, grey, grey, 255])
            .collect();
        let colors: Vec<_> = (spots.iter())
            .map(|spot| color(place, spot, highest))
            .collect();
        let flat: Vec<_> = (colors.iter())
            .map(|[r, g, b]| [*r as u8, *g as u8, *b as u8, 255])
            .collect();
        save(format!("{}_height.tga", place.name), &heights, [SIDE; 2])?;
        save(format!("{}_color.tga", place.name), &flat, [SIDE; 2])?;
        let line = format!("{}: white is {:.1} cm\r\n", place.name, highest * 100.0);
        print!("{line}");
        notes += &line;
        for (row, image) in [heights, flat, lit(spots, &colors)].iter().enumerate() {
            for index in 0..SMALL * SMALL {
                let [x, y] = [index % SMALL, index / SMALL];
                let four = [[0, 0], [1, 0], [0, 1], [1, 1]]
                    .map(|[right, down]| image[(y * 2 + down) * SIDE + x * 2 + right]);
                sheet[(row * SMALL + y) * wide + number * SMALL + x] =
                    std::array::from_fn(|part| {
                        (four.iter().map(|pixel| u32::from(pixel[part])).sum::<u32>() / 4) as u8
                    });
            }
        }
    }
    save("all.tga".to_owned(), &sheet, [wide, SMALL * 3])?;
    fs::write(folder.join("heights.txt"), notes)
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;

    /// Growing them takes a while, so all tests share them.
    static MAPS: LazyLock<Vec<Vec<Spot>>> = LazyLock::new(|| {
        std::thread::scope(|scope| {
            let tasks = PLACES.map(|place| scope.spawn(move || grow(&place)));
            tasks.map(|task| task.join().unwrap()).into()
        })
    });

    fn share(number: usize, is_so: impl Fn(&Spot) -> bool) -> f32 {
        let spots = &MAPS[number];
        spots.iter().filter(|spot| is_so(spot)).count() as f32 / spots.len() as f32
    }

    #[test]
    fn cracks_get_deeper_and_wider_with_age() {
        // From young to old, and the last one on the sheltered side.
        let depths = [0, 1, 2, 3, 5].map(|number| highest(&MAPS[number]));
        assert!(
            depths.is_sorted_by(|young, old| *old > young * 1.3),
            "{depths:?}"
        );
        // Van Pelt: up to 35 cm.
        assert!((0.3..0.38).contains(&depths[4]), "{depths:?}");
        // How many centimetres of crack there are, for every one there is of them.
        let wide = [1, 2, 5].map(|number| {
            let half = highest(&MAPS[number]) / 2.0;
            share(number, |spot| spot.high < half) * METRES / PLACES[number].cracks() as f32
        });
        assert!(
            wide.is_sorted_by(|young, old| *old > young * 1.5),
            "{wide:?}"
        );
    }

    #[test]
    fn colours_come_with_age_from_the_foot_up_and_where_bark_wears_off() {
        let colorful = [0, 1, 2, 3, 4, 5, 6].map(|number| {
            let soft = PLACES[number].soft_from();
            share(number, |spot| spot.year > soft && spot.fresh > 0.4)
        });
        println!("{colorful:?}");
        let [smooth, small, deep, foot, high_up, sheltered, worn] = colorful;
        assert_eq!([smooth, small, deep, high_up], [0.0; 4]);
        assert!(foot > 0.02 && worn > foot * 2.0 && worn > sheltered * 5.0);
    }

    #[test]
    fn worn_bark_is_smoother_but_still_thick() {
        let [sheltered, worn] = [5, 6].map(|number| {
            let spots = &MAPS[number];
            let mean = spots.iter().map(|spot| spot.high).sum::<f32>() / spots.len() as f32;
            let off = spots.iter().map(|spot| (spot.high - mean).powi(2));
            [mean, (off.sum::<f32>() / spots.len() as f32).sqrt()]
        });
        assert!(worn[1] < sheltered[1] * 0.5, "{sheltered:?} {worn:?}");
        assert!(worn[0] > 0.05, "{worn:?}");
    }

    #[test]
    fn maps_repeat_without_a_seam_and_are_always_the_same() {
        for (place, spots) in PLACES.iter().zip(MAPS.iter()) {
            assert_eq!(spots[SIDE * 300..SIDE * 301], grow_row(place, 300));
            // The jump from one row or column to the next, averaged along it.
            let jump = |a: &dyn Fn(usize) -> usize, b: &dyn Fn(usize) -> usize| {
                let jumps = (0..SIDE).map(|at| (spots[a(at)].high - spots[b(at)].high).abs());
                jumps.sum::<f32>() / SIDE as f32
            };
            let columns = |x: usize| jump(&|y| y * SIDE + x, &|y| y * SIDE + (x + 1) % SIDE);
            let rows = |y: usize| jump(&|x| y * SIDE + x, &|x| (y + 1) % SIDE * SIDE + x);
            for line in [&columns as &dyn Fn(usize) -> f32, &rows] {
                let usual = (0..SIDE - 1).map(line).fold(0.0, f32::max);
                assert!(line(SIDE - 1) <= usual, "{place:?}");
            }
        }
    }
}
