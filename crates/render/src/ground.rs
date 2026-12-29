//! Where low plants grow. The ground itself is only soil and needles: whoever plants
//! something asks here.

/// Must match `REPEAT` in ground.wgsl.
const REPEAT: f32 = 1024.0;

/// Between these, bare ground turns into plants. Chosen so that 27% of
/// the ground is below plants, together with the larger ones: a test in the game counts that.
const LEAST_GREEN: f32 = 0.62;
const ALL_GREEN: f32 = 0.72;

/// How much more of it has plants where they grow well.
const LUSH: f32 = 0.3;
/// How far a map of the world can move the edge between both.
const GROWTH: f32 = 0.5;

/// The `growth` of a place where as much grows as usual, from 0 to 1.
const USUAL_GROWTH: f32 = 128.0 / 255.0;

/// A number from 0 to 1 for every square. Must match `luck` in ground.wgsl.
fn luck([x, z]: [i32; 2]) -> f32 {
    let mixed = (x as u32).wrapping_mul(1_664_525).wrapping_add(z as u32);
    let mixed = mixed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((mixed >> ((mixed >> 28) + 4)) ^ mixed).wrapping_mul(277_803_737);
    ((word >> 22) ^ word) as f32 / 4_294_967_300.0
}

/// The height of `bumps` in ground.wgsl.
fn bumps(place: [f32; 2], squares: f32) -> f32 {
    let at = place.map(|at| at * squares);
    let last = (REPEAT * squares) as i32 - 1;
    let first = at.map(|at| at.floor() as i32 & last);
    let next = first.map(|at| (at + 1) & last);
    let [right, down] = at.map(|at| {
        let part = at - at.floor();
        part * part * (3.0 - 2.0 * part)
    });
    let [a, b] = [luck(first), luck([next[0], first[1]])];
    let [c, d] = [luck([first[0], next[1]]), luck(next)];
    a + (b - a) * right + (c - a) * down + (a - b - c + d) * right * down
}

/// How well plants grow in this part of the forest, from 0 to 1: patches of 64 m.
pub fn lushness(place: [f32; 2]) -> f32 {
    bumps(place.map(|at| at + 77.0), 1.0 / 64.0)
}

/// How much the ground is covered with low plants at a place in the world, in metres: from
/// 0 to 1. It leaves out patches smaller than a metre. Uses only maths that gives the same
/// result on every computer. `growth` is how well they grow there, from 0 to 1.
pub fn low_plants(place: [f32; 2], growth: f32) -> f32 {
    let wide = bumps(place, 0.25);
    let middle = bumps(place.map(|at| at + 31.0), 1.0);
    // The smaller patches are 0.5 on average.
    let patches = wide * 0.45 + middle * 0.3 + 0.125 + (lushness(place) - 0.5) * LUSH;
    let patches = patches + (growth - USUAL_GROWTH) * GROWTH;
    ((patches + 0.03 - LEAST_GREEN) / (ALL_GREEN - LEAST_GREEN)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_of_the_ground_has_plants_in_patches() {
        let at = |index: i32| [index % 200, index / 200].map(|at| 7000.0 + at as f32 * 0.5);
        let all: Vec<_> = (0..40_000)
            .map(|index| low_plants(at(index), USUAL_GROWTH))
            .collect();
        let share = all.iter().sum::<f32>() / all.len() as f32;
        assert!((0.1..0.4).contains(&share), "{share}");
        // Half a metre further it is mostly the same.
        let change = all
            .windows(2)
            .map(|two| (two[0] - two[1]).abs())
            .sum::<f32>();
        assert!(change / (all.len() as f32) < 0.2, "{change}");
    }

    #[test]
    fn it_repeats_without_a_seam() {
        for z in 0..50 {
            let z = z as f32 * 3.7;
            let [here, there] = [0.4, 0.4 + REPEAT].map(|x| low_plants([x, z], USUAL_GROWTH));
            assert!((here - there).abs() < 0.01, "{here} {there}");
        }
    }

    /// The game plants larger things by the one, and the other colours the ground.
    #[test]
    fn low_plants_are_in_the_same_patches_in_the_shaders() {
        let repeat = crate::tests::constant(include_str!("ground.wgsl"), "REPEAT");
        assert_eq!(repeat, REPEAT);
        for line in [
            format!("(lush - 0.5) * {LUSH:?} + (growth - {USUAL_GROWTH:.3}) * {GROWTH:?};"),
            format!(
                "(patches + 0.03 - {LEAST_GREEN:?}) / {:.1}",
                ALL_GREEN - LEAST_GREEN
            ),
        ] {
            assert!(include_str!("terrain.wgsl").contains(&line), "{line}");
        }
    }
}
