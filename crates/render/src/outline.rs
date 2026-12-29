//! Polygons around what is in a picture. Pixels of a card where nothing is take almost as
//! long as the others, and those of leaves are mostly empty. But every corner takes time
//! too, so an outline has as few as pay for themselves.

use crate::pixels::Image;

/// Every group has room for so many corners. Must match branches.wgsl.
pub(crate) const GROUP_CORNERS: u32 = 8;
/// Less solid pixels may be cut off, from 0 to 255.
const LEAST_SOLID: u8 = 24;
/// How much of the picture another corner has to cut off.
const CORNER_COST: f32 = 0.03;

type Corner = [f32; 2];

/// The corners of a polygon without dents around everything in a square picture. They are
/// from 0 to 1, in order.
pub fn around(picture: &Image, side: usize) -> Vec<Corner> {
    let mut hull = hull(&edges(picture, side));
    if hull.len() < 3 {
        return vec![[0.0; 2]; 3];
    }
    let cost = |corners: &[Corner]| area(corners) + corners.len() as f32 * CORNER_COST;
    let mut best = bounds(&hull);
    loop {
        if hull.len() <= GROUP_CORNERS as usize && cost(&hull) < cost(&best) {
            best.clone_from(&hull);
        }
        if hull.len() == 3 || !drop_edge(&mut hull) {
            return best;
        }
    }
}

/// Triangles that fill a polygon with so many corners. They zigzag, because a fan has
/// thinner ones, and thin triangles share more pixels with their neighbours.
pub fn triangles(corners: u32) -> impl Iterator<Item = u32> {
    (0..corners - 2).flat_map(move |number| {
        let low = number / 2;
        let high = corners - 1 - number.div_ceil(2);
        if number % 2 == 0 {
            [low, low + 1, high]
        } else {
            [low + 1, high, high + 1]
        }
    })
}

/// The corners of the first and last solid pixel in every row.
fn edges(picture: &Image, side: usize) -> Vec<Corner> {
    let is_solid = |pixel: &[u8; 4]| pixel[3] >= LEAST_SOLID;
    let rows = picture.chunks(side).enumerate().filter_map(|(y, row)| {
        let first = row.iter().position(is_solid)?;
        let last = row.iter().rposition(is_solid)? + 1;
        let place = |x: usize, y: usize| [x, y].map(|at| at as f32 / side as f32);
        Some([(first, y), (last, y), (first, y + 1), (last, y + 1)].map(|(x, y)| place(x, y)))
    });
    rows.flatten().collect()
}

fn minus(a: Corner, b: Corner) -> Corner {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: Corner, b: Corner) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn area(corners: &[Corner]) -> f32 {
    let first = corners[0];
    let parts = corners.windows(2);
    let parts = parts.map(|pair| cross(minus(pair[0], first), minus(pair[1], first)) / 2.0);
    parts.sum::<f32>().abs()
}

/// The smallest polygon without dents around all of them.
fn hull(corners: &[Corner]) -> Vec<Corner> {
    let mut sorted = corners.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    let half = |sorted: &mut dyn Iterator<Item = Corner>| {
        let mut line: Vec<Corner> = Vec::new();
        for corner in sorted {
            while let [.., a, b] = line[..]
                && cross(minus(b, a), minus(corner, a)) <= 0.0
            {
                line.pop();
            }
            line.push(corner);
        }
        // The other half begins with it.
        line.pop();
        line
    };
    let mut all = half(&mut sorted.iter().copied());
    all.extend(half(&mut sorted.iter().rev().copied()));
    all
}

/// The upright rectangle around a polygon.
fn bounds(corners: &[Corner]) -> Vec<Corner> {
    let end = |axis: usize, best: fn(f32, f32) -> f32| {
        let all = corners.iter().map(|corner| corner[axis]);
        all.reduce(best).unwrap_or(0.0)
    };
    let [left, right] = [end(0, f32::min), end(0, f32::max)];
    let [low, high] = [end(1, f32::min), end(1, f32::max)];
    vec![[left, low], [right, low], [right, high], [left, high]]
}

/// Leaves out the edge that adds the least: its neighbours get longer until they meet.
/// They have to meet inside of the picture, because the next one begins there.
fn drop_edge(corners: &mut Vec<Corner>) -> bool {
    let count = corners.len();
    let mut best: Option<(f32, usize, Corner)> = None;
    for edge in 0..count {
        let [before, from, to, after] = [count - 1, 0, 1, 2].map(|at| corners[(edge + at) % count]);
        let [one, other] = [minus(from, before), minus(to, after)];
        let turn = cross(one, other);
        let far = cross(minus(to, from), other) / turn;
        let meet = [from[0] + one[0] * far, from[1] + one[1] * far];
        let is_inside = meet.iter().all(|at| (-1e-4..=1.0001).contains(at));
        if far.is_finite() && far >= 0.0 && is_inside {
            let more = cross(minus(meet, from), minus(to, from)).abs() / 2.0;
            // On the outside, not where the lines come from.
            let is_outside = cross(minus(to, from), minus(meet, from)) <= 1e-9;
            if is_outside && best.is_none_or(|(least, _, _)| more < least) {
                best = Some((more, edge, meet.map(|at| at.clamp(0.0, 1.0))));
            }
        }
    }
    let Some((_, edge, meet)) = best else {
        return false;
    };
    corners[edge] = meet;
    corners.remove((edge + 1) % count);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 64;

    fn picture(is_solid: impl Fn(f32, f32) -> bool) -> Image {
        let pixel = |index: usize| {
            let [x, y] = [index % SIDE, index / SIDE].map(|at| (at as f32 + 0.5) / SIDE as f32);
            [0, 0, 0, if is_solid(x, y) { 255 } else { 0 }]
        };
        (0..SIDE * SIDE).map(pixel).collect()
    }

    fn is_within(corners: &[Corner], place: Corner) -> bool {
        (0..corners.len()).all(|at| {
            let [from, to] = [corners[at], corners[(at + 1) % corners.len()]];
            cross(minus(to, from), minus(place, from)) >= -1e-4
        })
    }

    #[test]
    fn nothing_solid_is_outside() {
        let shapes: [&dyn Fn(f32, f32) -> bool; 5] = [
            &|x, y| (x - 0.5).hypot(y - 0.5) < 0.3,
            &|x, y| (x - y).abs() < 0.1,
            &|x, y| (x - 0.5).abs() < y * 0.4,
            &|x, _| x < 0.2,
            &|_, _| true,
        ];
        for shape in shapes {
            let corners = around(&picture(shape), SIDE);
            assert!((3..=GROUP_CORNERS as usize).contains(&corners.len()));
            assert!(corners.iter().flatten().all(|at| (0.0..=1.0).contains(at)));
            for index in 0..SIDE * SIDE {
                let [x, y] = [index % SIDE, index / SIDE].map(|at| (at as f32 + 0.5) / SIDE as f32);
                assert!(
                    !shape(x, y) || is_within(&corners, [x, y]),
                    "{x} {y} {corners:?}"
                );
            }
        }
    }

    #[test]
    fn corners_have_to_be_worth_it() {
        // A thin line from corner to corner leaves most of the picture empty.
        let slanted = around(&picture(|x, y| (x - y).abs() < 0.1), SIDE);
        assert!(slanted.len() > 4 && area(&slanted) < 0.45, "{slanted:?}");
        // More corners wouldn't help a strip.
        let strip = around(&picture(|x, _| x < 0.25), SIDE);
        assert_eq!((strip.len(), area(&strip)), (4, 0.25));
        // An empty picture has no pixels to draw.
        assert_eq!(area(&around(&picture(|_, _| false), SIDE)), 0.0);
    }

    #[test]
    fn triangles_fill_the_outline() {
        for count in 3..=GROUP_CORNERS {
            let turn = |at: u32| (at as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
            let corners: Vec<Corner> = (0..count).map(turn).map(|(y, x)| [x, y]).collect();
            let numbers: Vec<_> = triangles(count).map(|at| corners[at as usize]).collect();
            assert_eq!(numbers.len() as u32, (count - 2) * 3);
            let sum: f32 = numbers.chunks(3).map(area).sum();
            assert!((sum - area(&corners)).abs() < 1e-4, "{count}: {sum}");
        }
    }
}
