//! Pictures of how everything on a card lies: which way it leans, and how much of the sky it
//! sees between the twigs around it. Colours come from another picture. Both the baker and
//! trees from the lab get theirs here, for every level of detail.
//!
//! Three numbers are enough, so the smallest compressed format will do: needles lie with
//! their upper side up, so how far they lean along the twig and to its side says it all.

use crate::{
    branch_file::Image,
    impostor::{Seen, average, fill_holes},
};

/// How far something can lean, in metres aside for each metre up. Must match branches.wgsl.
const MOST_LEAN: f32 = 2.0;
/// Nothing counts as steeper than this much of its direction pointing up.
const LEAST_UP: f32 = 0.35;

/// Leans to no side, and sees as much of the sky as everything does on average.
pub const EVEN: [u8; 4] = [128, 128, 128, 255];

/// A pixel, from a direction along the twig, up from it and to its side, and how much more of
/// the sky it sees than the average.
fn pixel([along, up, side]: [f32; 3], sky: f32) -> [u8; 4] {
    let long = (along * along + up * up + side * side).sqrt();
    let up = up.max(LEAST_UP * long).max(1e-6);
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let lean = |part: f32| byte(0.5 + part / up / (2.0 * MOST_LEAN));
    [lean(along), byte(sky / 2.0), lean(side), 255]
}

/// A direction whose part that points up is 1, and how much of the sky it sees.
pub fn direction([along, sky, side, _]: [u8; 4]) -> ([f32; 3], f32) {
    let lean = |part: u8| (f32::from(part) / 255.0 - 0.5) * 2.0 * MOST_LEAN;
    ([lean(along), 1.0, lean(side)], f32::from(sky) / 127.5)
}

/// From older files, which have whole directions, and nothing about the sky.
pub(crate) fn from_direction([along, up, side, _]: [u8; 4]) -> [u8; 4] {
    pixel(
        [along, up, side].map(|part| f32::from(part) / 255.0 - 0.5),
        1.0,
    )
}

/// The picture for these pixels, `wide` in each row, of a card this many metres wide and
/// long. For each pixel there is its direction, then how high it is in metres and how much
/// of the sky it sees among what is close to it, and at last how much of it is covered.
pub fn picture(seen: &[(Seen, f32)], wide: usize, metres: [f32; 2]) -> Image {
    let open = open_sky(seen, wide, metres);
    let all = seen.iter().zip(&open);
    let sums = all.fold([0.0f32; 2], |[sky, covered], ((_, cover), open)| {
        [sky + open * cover, covered + cover]
    });
    // Compared to the average. So a picture makes nothing darker or brighter than it was, and
    // smaller versions of it get ever more even, until they change nothing at all.
    let average = (sums[0] / sums[1].max(1e-6)).max(1e-6);
    let relative: Vec<(Seen, f32)> = (seen.iter().zip(&open))
        .map(|(([direction, _], cover), open)| ([*direction, [open / average, 0.0, 0.0]], *cover))
        .collect();
    (fill_holes(&relative, wide).iter())
        .map(|[direction, [sky, ..]]| pixel(*direction, *sky))
        .collect()
}

/// How much of the sky every pixel sees past what is higher on the same card, from 0 to 1.
/// Rays go out to all sides, some flat and some steep, and lose light in everything they get
/// below. That is less where a pixel is only partly covered.
fn open_sky(seen: &[(Seen, f32)], wide: usize, metres: [f32; 2]) -> Vec<f32> {
    /// How many metres up for each one aside, and how much of the light comes from there.
    const STEEP: [(f32, f32); 2] = [(0.45, 0.4), (1.5, 0.6)];
    const AROUND: usize = 8;
    /// Along a ray, in pixels. None ends at the edge of one, or both sides would differ.
    const STEPS: [f32; 7] = [1.4, 3.1, 5.2, 8.3, 13.3, 21.4, 34.2];
    /// Which part of the light a covered pixel takes.
    const DENSE: f32 = 0.6;
    /// Never less than this: needles let light through, and pass on what falls on them.
    const LEAST: f32 = 0.35;
    let tall = seen.len() / wide;
    let step = [metres[0] / wide as f32, metres[1] / tall as f32];
    // Things at about the same height don't shade each other.
    let bias = step[0].max(step[1]);
    let one = |index: usize| {
        let ([_, [height, close, _]], cover) = seen[index];
        if cover == 0.0 {
            return 0.0;
        }
        let from = [index % wide, index / wide].map(|at| at as f32 + 0.5);
        let mut light = 0.0;
        for number in 0..AROUND {
            let turn = number as f32 / AROUND as f32 * std::f32::consts::TAU;
            let (sin, cos) = turn.sin_cos();
            for (steep, share) in STEEP {
                let mut left = 1.0;
                for far in STEPS {
                    let [x, y] = [from[0] + cos * far, from[1] + sin * far];
                    if x < 0.0 || y < 0.0 || x >= wide as f32 || y >= tall as f32 {
                        break;
                    }
                    let ([_, [other, ..]], cover) = seen[y as usize * wide + x as usize];
                    let away = far * (cos * step[0]).hypot(sin * step[1]);
                    let above = (other - height - away * steep) / bias;
                    left *= 1.0 - DENSE * cover * above.clamp(0.0, 1.0);
                }
                light += left * share / AROUND as f32;
            }
        }
        (LEAST + (1.0 - LEAST) * light) * close
    };
    (0..seen.len()).map(one).collect()
}

/// The same for a picture from the lab, half as large. It has how far things lean to the side
/// and along, how high they are from -1 to 1 times `reach`, and how much is covered.
pub(crate) fn from_lab(raw: &[[u8; 4]], wide: usize, metres: [f32; 2]) -> Image {
    let reach = metres[0].max(metres[1]) / 2.0;
    let own = |[side, along, high, cover]: [u8; 4]| {
        // Every number is less where less is covered.
        let part = |part: u8| f32::from(part) / f32::from(cover.max(1)) - 0.5;
        let direction = [part(along), 0.0, part(side)].map(|part| part * 2.0 * MOST_LEAN);
        let seen = [
            [direction[0], 1.0, direction[2]],
            [part(high) * 2.0 * reach, 1.0, 0.0],
        ];
        (seen, f32::from(cover) / 255.0)
    };
    let half = wide / 2;
    let halved: Vec<(Seen, f32)> = (0..raw.len() / 4)
        .map(|index| {
            let corner = index / half * 2 * wide + index % half * 2;
            let four = [corner, corner + 1, corner + wide, corner + wide + 1];
            let (seen, cover) = average(four.iter().map(|at| own(raw[*at])));
            (seen, cover / 4.0)
        })
        .collect();
    picture(&halved, half, metres)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: usize = 32;

    /// 32 cm of needles everywhere, with a twig 5 cm above the middle of them.
    fn below_a_twig() -> Vec<(Seen, f32)> {
        (0..WIDE * WIDE)
            .map(|index| {
                let is_twig = (14..18).contains(&(index % WIDE));
                let height = if is_twig { 0.05 } else { 0.0 };
                ([[0.0, 1.0, 0.0], [height, 1.0, 0.0]], 1.0)
            })
            .collect()
    }

    fn sky(image: &Image, x: usize) -> f32 {
        direction(image[WIDE * WIDE / 2 + x]).1
    }

    #[test]
    fn needles_beside_a_higher_twig_are_darker() {
        let image = picture(&below_a_twig(), WIDE, [0.32; 2]);
        let [beside, twig, far] = [12, 16, 1].map(|x| sky(&image, x));
        println!("{beside} beside it, {twig} on it, {far} far away");
        assert!(beside < 0.9 * far && far <= twig * 1.01);
        // The same on both sides.
        assert!((sky(&image, 12) - sky(&image, 19)).abs() < 0.02);
    }

    #[test]
    fn a_picture_is_as_bright_as_without_it() {
        let image = picture(&below_a_twig(), WIDE, [0.32; 2]);
        let sum: f32 = image.iter().map(|pixel| direction(*pixel).1).sum();
        assert!((sum / image.len() as f32 - 1.0).abs() < 0.01);
        // Something flat stays as it was.
        let flat = vec![([[0.0, 1.0, 0.0], [0.0, 1.0, 0.0]], 1.0); WIDE * WIDE];
        assert!((picture(&flat, WIDE, [0.32; 2]).iter()).all(|pixel| pixel[1].abs_diff(128) <= 1));
    }

    #[test]
    fn directions_survive_being_stored() {
        for wanted in [[0.0, 1.0, 0.0], [0.5, 1.0, -1.2], [-1.9, 1.0, 1.9]] {
            let long = [0.3, 1.0, 4.0].map(|long| wanted.map(|part: f32| part * long));
            for one in long {
                let (found, _) = direction(pixel(one, 1.0));
                let away = (0..3).map(|axis| (found[axis] - wanted[axis]).abs());
                assert!(away.fold(0.0, f32::max) < 0.02, "{found:?} for {wanted:?}");
            }
        }
        // What points down still gets a direction that points up.
        let (found, _) = direction(pixel([0.1, -1.0, 0.0], 1.0));
        assert!(found[0] > 0.0 && found[0] < 1.0);
        assert_eq!(direction(EVEN).1.round(), 1.0);
    }

    #[test]
    fn the_shader_reads_leans_as_they_are_stored() {
        let line = format!("(facing.rb - 0.5) * {:?} * CARD_FACING;", 2.0 * MOST_LEAN);
        assert!(include_str!("branches.wgsl").contains(&line), "{line}");
    }
}
