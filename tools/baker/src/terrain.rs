//! Real elevation data to the heights the world starts from.
//!
//! `fetch_terrain.ps1` downloads the input: heights as f32, 4 m apart, with
//! 32 m extra on every side. The output is for `sim::Survey`: heights 8 m apart
//! as u16, in steps of 1/16 m. Both are rows from north to south, each from
//! west to east.

/// Heights in the input for each one in the output, along one side.
const STEP: usize = 2;
/// Extra heights around the input.
const MARGIN: usize = 8;
/// How far smoothing reaches, in heights of the input. Just enough that ground
/// too fine for the output doesn't show up in it as false bumps: about 4 m.
const SPREAD: f64 = 1.0;
/// Must match `sim::Survey`.
const STEPS_PER_METRE: f64 = 16.0;

/// `metres` is how long one unit of the input's heights is.
pub fn bake(input: &[u8], metres: f64) -> Result<Vec<u8>, String> {
    let side = side_of(input.len()).ok_or("the input has the wrong size")?;
    // One bit for every height, after the last of them.
    let has_data = &input[side * side * 4..];
    let missing = (0..side * side).filter(|at| has_data[at / 8] >> (7 - at % 8) & 1 == 0);
    let missing = missing.count();
    if missing > 0 {
        return Err(format!("{missing} heights are missing"));
    }
    let heights: Vec<f64> = input
        .as_chunks()
        .0
        .iter()
        .take(side * side)
        .map(|bytes| f64::from(f32::from_le_bytes(*bytes)) * metres)
        .collect();
    let most = f64::from(u16::MAX) / STEPS_PER_METRE;
    if let Some(bad) = heights
        .iter()
        .find(|height| !(0.0..=most).contains(*height))
    {
        return Err(format!("{bad} m can't be stored. Is a part missing?"));
    }

    // The bell curve, with a total of 1.
    let bell = |away: usize| (-0.5 * (away as f64 / SPREAD).powi(2)).exp();
    let total: f64 = (0..=2 * MARGIN).map(|at| bell(at.abs_diff(MARGIN))).sum();
    let weights: Vec<f64> = (0..=2 * MARGIN)
        .map(|at| bell(at.abs_diff(MARGIN)) / total)
        .collect();

    let out = (side - 2 * MARGIN).div_ceil(STEP);
    let average = |values: &[f64], first: usize, step: usize| -> f64 {
        let near = values[first..].iter().step_by(step);
        near.zip(&weights)
            .map(|(value, weight)| value * weight)
            .sum()
    };
    // First along every row, then down the columns that are left.
    let narrow: Vec<f64> = heights
        .chunks_exact(side)
        .flat_map(|row| (0..out).map(move |x| average(row, x * STEP, 1)))
        .collect();
    Ok((0..out * out)
        .flat_map(|index| {
            let (x, z) = (index % out, index / out);
            let height = average(&narrow, z * STEP * out + x, out);
            ((height * STEPS_PER_METRE).round() as u16).to_le_bytes()
        })
        .collect())
}

/// Heights along each side of the input. The server adds one bit per height at
/// the end, which says whether there is data.
fn side_of(bytes: usize) -> Option<usize> {
    let side = (bytes as f64 * 8.0 / 33.0).sqrt() as usize;
    let count = side * side;
    let fits = bytes == count * 4 + count.div_ceil(8);
    (fits && side > 2 * MARGIN && (side - 1).is_multiple_of(STEP)).then_some(side)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(side: usize, height: impl Fn(usize, usize) -> f32) -> Vec<u8> {
        let heights = (0..side * side).flat_map(|i| height(i % side, i / side).to_le_bytes());
        let extra = vec![0xFF; (side * side).div_ceil(8)];
        heights.chain(extra).collect()
    }

    fn baked(side: usize, height: impl Fn(usize, usize) -> f32) -> Vec<f32> {
        let bytes = bake(&input(side, height), 1.0).unwrap();
        let steps = bytes.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b));
        steps.map(|steps| f32::from(steps) / 16.0).collect()
    }

    #[test]
    fn slopes_stay_the_same_and_the_margin_goes() {
        let heights = baked(25, |x, z| 100.0 + 3.0 * x as f32 + z as f32);
        assert_eq!(heights.len(), 25);
        for (index, height) in heights.iter().enumerate() {
            let (x, z) = (index % 5 * 2 + 8, index / 5 * 2 + 8);
            assert_eq!(*height, 100.0 + 3.0 * x as f32 + z as f32);
        }
    }

    #[test]
    fn steps_become_slopes() {
        // 12 m high and 32 m apart, like contour lines on a hillside.
        let heights = baked(57, |x, _| 100.0 + (x / 4) as f32 * 12.0);
        for pair in heights[..20].windows(2) {
            // An even slope would rise 6 m. The raw data rises 0 or 12.
            let rise = pair[1] - pair[0];
            assert!((4.0..8.0).contains(&rise), "{rise}");
        }
    }

    #[test]
    fn incomplete_data_is_refused() {
        let mut short = input(25, |_, _| 1.0);
        short.pop();
        assert!(bake(&short, 1.0).is_err());
        let hole = input(25, |x, _| if x == 3 { -9999.0 } else { 1.0 });
        assert!(bake(&hole, 1.0).is_err());
        let mut gap = input(25, |_, _| 1.0);
        gap[25 * 25 * 4 + 7] = 0b1111_0111;
        assert!(bake(&gap, 1.0).is_err());
    }

    #[test]
    fn feet_become_metres() {
        let bytes = bake(&input(25, |_, _| 1000.0), 0.3048).unwrap();
        let first = u16::from_le_bytes([bytes[0], bytes[1]]);
        assert_eq!(f64::from(first) / STEPS_PER_METRE, 304.8125);
    }

    #[test]
    fn the_game_reads_the_same_heights() {
        let file = bake(&input(25, |_, _| 100.0), 1.0).unwrap();
        let survey = sim::Survey::read(&file).unwrap();
        assert_eq!(survey.height(0, 0), 100 * sim::STEPS_PER_METRE);
    }
}
