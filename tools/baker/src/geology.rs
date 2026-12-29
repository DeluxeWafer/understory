//! A geological map, drawn as outlines, to one rock unit for every patch.
//!
//! `fetch_geology.py` makes the input. Each area starts with a line that says
//! whether its ground is `loose` or `solid`, which survey drew it, and what the
//! unit is called. Then comes one line per ring, the outer edge or a hole, with points in
//! centimetres east and south of the world's corner. An empty line ends it.
//!
//! The map is put together from several surveys. Where two of them meet, a
//! landslide or a patch of till can end in a straight line, because the
//! neighbour didn't draw it. Close to such a seam, the shape of the land decides
//! where the loose ground ends. See [`mend_seams`].
//!
//! The output starts with the names of the units, one per line, and an empty
//! line. Then, for every patch, one byte with the number of its unit, and after
//! all of those one byte each with the solid unit beneath. Both are rows from
//! north to south, each from west to east.

use std::{cmp::Reverse, collections::BinaryHeap};

/// Patches along each side of the world, and how wide one is in centimetres.
/// Must match `sim::GroundMaps`.
const SIDE: usize = 944;
const PATCH: i64 = 1600;

const NOTHING: u8 = u8::MAX;

/// How far from a seam the shape of the land has a say, in patches: 240 m.
const MEND: u32 = 15;
/// Halfway between how steep loose ground and solid rock usually are here, in
/// percent. Measured: 27 and 46 to 63.
const LOOSE_OR_SOLID: i64 = 42;

struct Area<'a> {
    loose: bool,
    survey: &'a str,
    name: &'a str,
    rings: Vec<Vec<[i64; 2]>>,
}

/// `heights` is a file made by `terrain.rs`.
pub fn bake(input: &str, heights: &[u8]) -> Result<Vec<u8>, String> {
    let steepness = steepness(heights, SIDE).ok_or("the heights have the wrong size")?;
    bake_square(input, &steepness, SIDE)
}

/// Where there is a landslide today: one bit for every patch, the first in the
/// highest bit of the first byte. `outlines` are areas as for [`bake`], and
/// `map` is what it made, for the landslides on the geological map itself.
pub fn bake_slides(outlines: &str, map: &[u8]) -> Result<Vec<u8>, String> {
    slides_in_square(outlines, map, SIDE)
}

fn slides_in_square(outlines: &str, map: &[u8], side: usize) -> Result<Vec<u8>, String> {
    let end = map.windows(2).position(|pair| pair == b"\n\n");
    let (names, patches) = map.split_at(end.ok_or("the map has no list of names")?);
    let surface = patches[2..].get(..side * side);
    let surface = surface.ok_or("the map has the wrong size")?;
    let is_slide: Vec<bool> = names
        .split(|byte| *byte == b'\n')
        .map(|name| name.starts_with(b"Landslide"))
        .collect();
    let mut slides: Vec<u8> = surface
        .iter()
        .map(|unit| u8::from(is_slide[usize::from(*unit)]))
        .collect();
    for area in read(outlines)? {
        fill(&mut slides, side, &area.rings, 1);
    }
    let byte = |bits: &[u8]| (0..8).fold(0, |byte, i| byte << 1 | bits.get(i).unwrap_or(&0));
    Ok(slides.chunks(8).map(byte).collect())
}

fn bake_square(input: &str, steepness: &[i64], side: usize) -> Result<Vec<u8>, String> {
    let areas = read(input)?;
    let mut units: Vec<(&str, bool)> = areas.iter().map(|area| (area.name, area.loose)).collect();
    units.sort_unstable();
    units.dedup();
    let mut surveys: Vec<&str> = areas.iter().map(|area| area.survey).collect();
    surveys.sort_unstable();
    surveys.dedup();
    let mut surface = vec![NOTHING; side * side];
    let mut drawn_by = vec![NOTHING; side * side];
    for area in &areas {
        let unit = units.binary_search(&(area.name, area.loose));
        let unit = unit.expect("it is in there") as u8;
        fill(&mut surface, side, &area.rings, unit);
        let survey = surveys.binary_search(&area.survey);
        let survey = survey.expect("it is in there") as u8;
        fill(&mut drawn_by, side, &area.rings, survey);
    }
    let empty = surface.iter().filter(|unit| **unit == NOTHING).count();
    if empty > 0 {
        return Err(format!("{empty} patches are not on the map"));
    }
    let is_loose: Vec<bool> = units.iter().map(|unit| unit.1).collect();
    mend_seams(&mut surface, &drawn_by, &is_loose, steepness, side)?;
    // Leave out units that only exist outside the world or between patches.
    let used: Vec<u8> = (0..units.len() as u8)
        .filter(|unit| surface.contains(unit))
        .collect();
    for unit in &mut surface {
        *unit = used.binary_search(unit).expect("it is used") as u8;
    }
    let loose: Vec<bool> = used
        .iter()
        .map(|unit| units[usize::from(*unit)].1)
        .collect();
    let beneath = nearest_solid(&surface, side, &loose)?;

    let mut output = String::new();
    for unit in used {
        output += units[usize::from(unit)].0;
        output.push('\n');
    }
    output.push('\n');
    Ok([output.into_bytes(), surface, beneath].concat())
}

fn read(input: &str) -> Result<Vec<Area<'_>>, String> {
    let areas = input.split("\n\n").map(str::trim);
    areas
        .filter(|area| !area.is_empty())
        .map(|area| {
            let mut lines = area.lines();
            let first = lines.next().unwrap_or_default();
            let mut words = first.splitn(3, ' ');
            let (kind, survey, name) = (words.next(), words.next(), words.next());
            let (loose, Some(survey), Some(name)) = (kind == Some("loose"), survey, name) else {
                return Err(format!("can't read {first:?}"));
            };
            if !loose && kind != Some("solid") {
                return Err(format!("{first:?} is not loose or solid"));
            }
            let point = |text: &str| {
                let (x, z) = text.split_once(',')?;
                Some([x.parse().ok()?, z.parse().ok()?])
            };
            let ring = |line: &str| line.split(' ').map(point).collect::<Option<Vec<_>>>();
            let rings = lines.map(ring).collect::<Option<_>>();
            Ok(Area {
                loose,
                survey,
                name,
                rings: rings.ok_or_else(|| format!("bad point in {name}"))?,
            })
        })
        .collect()
}

/// Gives `unit` to every patch whose middle is inside. A row through the
/// middles crosses the edges of an area some times. After the first crossing it
/// is inside, after the second outside, and so on. Holes work by themselves.
fn fill(surface: &mut [u8], side: usize, rings: &[Vec<[i64; 2]>], unit: u8) {
    for (row, patches) in surface.chunks_exact_mut(side).enumerate() {
        let z = row as i64 * PATCH + PATCH / 2;
        let mut crossings: Vec<i64> = Vec::new();
        for ring in rings {
            for (from, to) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if (from[1] <= z) != (to[1] <= z) {
                    // Always from north to south, so that two neighbours round
                    // the edge they share the same way and leave no gap.
                    let (top, bottom) = if from[1] < to[1] {
                        (from, to)
                    } else {
                        (to, from)
                    };
                    let part = (bottom[0] - top[0]) * (z - top[1]);
                    crossings.push(top[0] + part.div_euclid(bottom[1] - top[1]));
                }
            }
        }
        crossings.sort_unstable();
        // The first patch with its middle to the right of a crossing.
        let column = |x: i64| {
            let column = (x - PATCH / 2).div_euclid(PATCH) + 1;
            column.clamp(0, side as i64) as usize
        };
        for pair in crossings.as_chunks::<2>().0 {
            patches[column(pair[0])..column(pair[1])].fill(unit);
        }
    }
}

/// How steep the hillside around every patch is, in percent: the average over 5
/// x 5 patches. `heights` are 8 m apart in steps of 1/16 m, see `terrain.rs`.
fn steepness(heights: &[u8], side: usize) -> Option<Vec<i64>> {
    let points = side * 2 + 1;
    let (pairs, rest) = heights.as_chunks();
    if pairs.len() != points * points || !rest.is_empty() {
        return None;
    }
    let height = |x: usize, z: usize| i64::from(u16::from_le_bytes(pairs[z * points + x]));
    let patch = |x: usize, z: usize| {
        let (x, z) = (x * 2, z * 2);
        // Twice the rise over 16 m, along both sides of the patch.
        let east = height(x + 2, z) + height(x + 2, z + 2) - height(x, z) - height(x, z + 2);
        let south = height(x, z + 2) + height(x + 2, z + 2) - height(x, z) - height(x + 2, z);
        (east * east + south * south).isqrt() * 100 / (2 * 16 * 16)
    };
    let own: Vec<i64> = (0..side * side)
        .map(|at| patch(at % side, at / side))
        .collect();
    let near = |along: usize| along.saturating_sub(2)..(along + 3).min(side);
    let average = |at: usize| {
        let (columns, rows) = (near(at % side), near(at / side));
        let count = (columns.len() * rows.len()) as i64;
        let row = |z: usize| own[z * side..][columns.clone()].iter().sum::<i64>();
        rows.map(row).sum::<i64>() / count
    };
    Some((0..side * side).map(average).collect())
}

/// Lets loose ground that stops at the edge of a survey end where the land gets
/// steep instead. Loose ground lies on gentle slopes, so that much can be seen
/// from its shape. Which solid rock it is can't, so that stays as it was drawn.
///
/// Right at the seam only the slope counts. Further away, it takes more and more
/// to overrule the survey, and after [`MEND`] patches nothing does.
fn mend_seams(
    surface: &mut [u8],
    drawn_by: &[u8],
    is_loose: &[bool],
    steepness: &[i64],
    side: usize,
) -> Result<(), String> {
    let loose = |unit: u8| is_loose[usize::from(unit)];
    // For every patch near a seam, the closest place where its own unit meets
    // another survey, and what that one drew there.
    let mut across = vec![None; surface.len()];
    let mut next = BinaryHeap::new();
    for at in 0..surface.len() {
        for (there, _) in neighbours(at, side) {
            if drawn_by[there] != drawn_by[at] {
                next.push(Reverse((0_u32, at, surface[there])));
            }
        }
    }
    while let Some(Reverse((distance, at, other))) = next.pop() {
        if across[at].is_some() || distance >= MEND * STRAIGHT {
            continue;
        }
        across[at] = Some((distance, other));
        for (there, step) in neighbours(at, side) {
            if drawn_by[there] == drawn_by[at] && surface[there] == surface[at] {
                next.push(Reverse((distance + step, there, other)));
            }
        }
    }
    let solid = nearest_solid(surface, side, is_loose)?;
    for (at, across) in across.into_iter().enumerate() {
        let Some((distance, other)) = across else {
            continue;
        };
        let say = LOOSE_OR_SOLID * i64::from(distance) / i64::from(MEND * STRAIGHT);
        match (loose(surface[at]), loose(other)) {
            (true, false) if steepness[at] > LOOSE_OR_SOLID + say => surface[at] = solid[at],
            (false, true) if steepness[at] < LOOSE_OR_SOLID - say => surface[at] = other,
            _ => {}
        }
    }
    Ok(())
}

/// The length of a step to the next patch. Diagonal steps are longer: 7/5 is
/// close enough.
const STRAIGHT: u32 = 5;
const DIAGONAL: u32 = 7;

/// The patches around one, and how far away they are.
fn neighbours(at: usize, side: usize) -> impl Iterator<Item = (usize, u32)> {
    let (x, z) = ((at % side) as isize, (at / side) as isize);
    let around = (-1..=1).flat_map(|right| (-1..=1).map(move |down| (right, down)));
    around.filter_map(move |(right, down)| {
        let (x, z) = (x + right, z + down);
        let inside = |along: isize| (0..side as isize).contains(&along);
        let step = match (right, down) {
            (0, 0) => return None,
            (0, _) | (_, 0) => STRAIGHT,
            _ => DIAGONAL,
        };
        (inside(x) && inside(z)).then(|| (z as usize * side + x as usize, step))
    })
}

/// The solid unit beneath every patch. Below loose ground nobody has seen it,
/// so the best guess is the nearest solid rock on the map.
fn nearest_solid(surface: &[u8], side: usize, loose: &[bool]) -> Result<Vec<u8>, String> {
    let mut beneath = vec![NOTHING; surface.len()];
    // Spreads out from all solid patches at once, always the nearest first.
    let mut next: BinaryHeap<_> = (0..surface.len())
        .filter(|at| !loose[usize::from(surface[*at])])
        .map(|at| Reverse((0_u32, at, surface[at])))
        .collect();
    while let Some(Reverse((distance, at, unit))) = next.pop() {
        if beneath[at] != NOTHING {
            continue;
        }
        beneath[at] = unit;
        for (there, step) in neighbours(at, side) {
            if beneath[there] == NOTHING {
                next.push(Reverse((distance + step, there, unit)));
            }
        }
    }
    if beneath.contains(&NOTHING) {
        return Err("there is no solid rock".into());
    }
    Ok(beneath)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_come_from_the_outlines_and_from_the_map() {
        // Four patches wide. The map has a slide in the first patch, and the
        // outline covers the last two of the third row.
        let mut map = b"Landslide deposits\nLava\n\n".to_vec();
        let first = map.len();
        map.extend([1; 32]);
        map[first] = 0;
        let outline = "loose A Slide\n3200,3200 6400,3200 6400,4800 3200,4800\n";
        let bits = slides_in_square(outline, &map, 4).unwrap();
        assert_eq!(bits, [0b1000_0000, 0b0011_0000]);
        assert!(slides_in_square(outline, &map[..30], 4).is_err());
    }

    fn square(from: i64, to: i64) -> String {
        format!("{from},{from} {to},{from} {to},{to} {from},{to} {from},{from}")
    }

    #[test]
    fn areas_holes_and_the_rock_beneath() {
        // Six patches wide: lava with a slide in the middle, and a plug of
        // other rock inside the slide.
        let (outer, slide, plug) = (square(0, 9600), square(1600, 8000), square(3200, 4800));
        let input = format!(
            "solid A Lava\n{outer}\n{slide}\n\nloose A Slide\n{slide}\n{plug}\n\nsolid A Plug\n{plug}\n\n\
             solid A Elsewhere\n90000,0 99000,0 99000,9000\n\n"
        );
        let baked = bake_square(&input, &[0; 36], 6).unwrap();
        let rest = baked.strip_prefix(b"Lava\nPlug\nSlide\n\n").unwrap();
        let (surface, beneath) = rest.split_at(36);
        #[rustfmt::skip]
        assert_eq!(surface, [
            0, 0, 0, 0, 0, 0,
            0, 2, 2, 2, 2, 0,
            0, 2, 1, 2, 2, 0,
            0, 2, 2, 2, 2, 0,
            0, 2, 2, 2, 2, 0,
            0, 0, 0, 0, 0, 0,
        ]);
        assert_eq!(beneath[2 * 6 + 2], 1);
        assert_eq!(beneath[4 * 6 + 4], 0);
        assert!(!beneath.contains(&2));
    }

    #[test]
    fn neighbours_leave_no_gap_along_a_slanted_edge() {
        // The edge passes less than a centimetre west of the middle of a patch
        // in every row, and the two areas list its ends in opposite order.
        let input = "solid A West\n0,0 799,0 800,9600 0,9600\n\n\
                     solid A East\n799,0 9600,0 9600,9600 800,9600\n";
        assert!(bake_square(input, &[0; 36], 6).is_ok());
    }

    #[test]
    fn a_map_with_a_gap_is_refused() {
        let input = format!("solid A Lava\n{}\n", square(0, 8000));
        let problem = bake_square(&input, &[0; 36], 6).unwrap_err();
        assert!(problem.starts_with("11 patches"), "{problem}");
        assert!(bake_square("solid A Lava\n1,2 3;4\n", &[0; 36], 6).is_err());
        assert!(bake_square("wet A Lava\n", &[0; 36], 6).is_err());
    }

    /// A slide in the west that its survey drew up to a straight edge. The other
    /// survey, in the east, has only lava.
    const CUT_OFF: &str = "loose A Slide\n0,0 32000,0 32000,64000 0,64000\n\n\
                           solid B Lava\n32000,0 64000,0 64000,64000 32000,64000\n";

    #[test]
    fn a_slide_cut_off_by_a_seam_ends_where_the_land_gets_steep() {
        let surface = |steepness: &dyn Fn(usize) -> i64| {
            let steepness: Vec<i64> = (0..1600).map(|at| steepness(at % 40)).collect();
            let baked = bake_square(CUT_OFF, &steepness, 40).unwrap();
            let rest = baked.strip_prefix(b"Lava\nSlide\n\n").unwrap();
            rest[..40].iter().filter(|unit| **unit == 1).count()
        };
        // It goes on over flat ground, but not more than 15 patches.
        assert!((21..=35).contains(&surface(&|_| 5)));
        assert_eq!(surface(&|x| if x < 24 { 5 } else { 70 }), 24);
        assert_eq!(surface(&|x| if x < 17 { 5 } else { 70 }), 17);
        // Halfway between the two, it stays as it was drawn.
        assert_eq!(surface(&|_| LOOSE_OR_SOLID), 20);
    }

    #[test]
    fn edges_inside_one_survey_stay_as_they_were_drawn() {
        let input = CUT_OFF.replace("solid B", "solid A");
        let baked = bake_square(&input, &[5; 1600], 40).unwrap();
        let rest = baked.strip_prefix(b"Lava\nSlide\n\n").unwrap();
        assert!(
            rest[..40]
                .iter()
                .enumerate()
                .all(|(x, unit)| (*unit == 1) == (x < 20))
        );
    }

    #[test]
    fn steepness_is_in_percent() {
        // Two patches wide, rising 3 m every 8 m to the east and 4 m to the south.
        let rise = |at: usize| ((at % 5 * 3 + at / 5 * 4) * 16) as u16;
        let heights: Vec<u8> = (0..25).flat_map(|at| rise(at).to_le_bytes()).collect();
        assert_eq!(steepness(&heights, 2).unwrap(), [62; 4]);
        assert!(steepness(&heights[2..], 2).is_none());
    }

    #[test]
    fn patches_are_those_of_the_game() {
        assert_eq!(PATCH, i64::from(sim::PATCH) * 100);
        let heights = include_bytes!("../../../assets/old_cascades.heights");
        let survey = sim::Survey::read(heights).unwrap();
        assert_eq!(SIDE as i32 * sim::PATCH, survey.metres());
    }
}
