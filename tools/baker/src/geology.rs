//! A geological map, drawn as outlines, to one rock unit for every patch.
//!
//! `fetch_geology.py` makes the input. Each area starts with a line that says
//! whether its ground is `loose` or `solid` and what the unit is called. Then
//! comes one line per ring, the outer edge or a hole, with points in
//! centimetres east and south of the world's corner. An empty line ends it.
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

struct Area<'a> {
    loose: bool,
    name: &'a str,
    rings: Vec<Vec<[i64; 2]>>,
}

pub fn bake(input: &str) -> Result<Vec<u8>, String> {
    bake_square(input, SIDE)
}

fn bake_square(input: &str, side: usize) -> Result<Vec<u8>, String> {
    let areas = read(input)?;
    let mut units: Vec<(&str, bool)> = areas.iter().map(|area| (area.name, area.loose)).collect();
    units.sort_unstable();
    units.dedup();
    let mut surface = vec![NOTHING; side * side];
    for area in &areas {
        let unit = units.binary_search(&(area.name, area.loose));
        fill(
            &mut surface,
            side,
            &area.rings,
            unit.expect("it is in there") as u8,
        );
    }
    let empty = surface.iter().filter(|unit| **unit == NOTHING).count();
    if empty > 0 {
        return Err(format!("{empty} patches are not on the map"));
    }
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
            let (loose, name) = match first.split_once(' ') {
                Some(("loose", name)) => (true, name),
                Some(("solid", name)) => (false, name),
                _ => return Err(format!("can't read {first:?}")),
            };
            let point = |text: &str| {
                let (x, z) = text.split_once(',')?;
                Some([x.parse().ok()?, z.parse().ok()?])
            };
            let ring = |line: &str| line.split(' ').map(point).collect::<Option<Vec<_>>>();
            let rings = lines.map(ring).collect::<Option<_>>();
            Ok(Area {
                loose,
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
        let (x, z) = ((at % side) as isize, (at / side) as isize);
        for (right, down) in (-1..=1).flat_map(|right| (-1..=1).map(move |down| (right, down))) {
            let (x, z) = (x + right, z + down);
            let inside = |along: isize| (0..side as isize).contains(&along);
            if inside(x) && inside(z) {
                let there = z as usize * side + x as usize;
                if beneath[there] == NOTHING {
                    // Diagonal steps are longer: 7/5 is close enough.
                    let step = if right != 0 && down != 0 { 7 } else { 5 };
                    next.push(Reverse((distance + step, there, unit)));
                }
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

    fn square(from: i64, to: i64) -> String {
        format!("{from},{from} {to},{from} {to},{to} {from},{to} {from},{from}")
    }

    #[test]
    fn areas_holes_and_the_rock_beneath() {
        // Six patches wide: lava with a slide in the middle, and a plug of
        // other rock inside the slide.
        let (outer, slide, plug) = (square(0, 9600), square(1600, 8000), square(3200, 4800));
        let input = format!(
            "solid Lava\n{outer}\n{slide}\n\nloose Slide\n{slide}\n{plug}\n\nsolid Plug\n{plug}\n\n\
             solid Elsewhere\n90000,0 99000,0 99000,9000\n\n"
        );
        let baked = bake_square(&input, 6).unwrap();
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
        let input = "solid West\n0,0 799,0 800,9600 0,9600\n\n\
                     solid East\n799,0 9600,0 9600,9600 800,9600\n";
        assert!(bake_square(input, 6).is_ok());
    }

    #[test]
    fn a_map_with_a_gap_is_refused() {
        let input = format!("solid Lava\n{}\n", square(0, 8000));
        let problem = bake_square(&input, 6).unwrap_err();
        assert!(problem.starts_with("11 patches"), "{problem}");
        assert!(bake_square("solid Lava\n1,2 3;4\n", 6).is_err());
        assert!(bake_square("wet Lava\n", 6).is_err());
    }
}
