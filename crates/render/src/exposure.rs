//! Makes the finished picture as bright as it looks to eyes that are used to the light around
//! them, and fits it into what a screen can show.
//!
//! How much light there is follows from the crowns around the camera: the same map as in
//! canopy.rs, but looked at on the CPU. It only depends on the place, and changes slowly from
//! one to the next. So nothing has to be read back from the GPU, no picture depends on the ones
//! before it, and all settings for shadows get the same brightness.

use crate::{
    camera::Camera,
    canopy::Canopy,
    shadows::TO_SUN,
    sky::{LEAVES, SUNLIGHT},
    terrain::Ground,
};

/// What the shader calls `Tone`.
pub(crate) const TONE_BYTES: usize = 16;

/// How bright and how contrasty the picture gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// In steps, as on a camera: 1 more is twice as bright.
    pub brightness: f32,
    /// How far eyes get used to the dark below crowns: 0 for not at all, and 1 until it looks
    /// as bright as the open.
    pub adaptation: f32,
    /// How much steeper than light itself the picture gets around medium brightness.
    pub contrast: f32,
}

impl Default for Exposure {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            adaptation: 0.7,
            contrast: 1.35,
        }
    }
}

/// Medium grey on the picture, as light. Screens show it as about half of white.
const GREY: f32 = 0.18;
/// How bright something has to be in the open to become `GREY`, without any `brightness`.
/// Forests are dark: their leaves throw back about a tenth of the light.
const MEDIUM: f32 = 0.14;
/// How many times brighter than medium white is.
const WHITE: f32 = 40.0;
/// Eyes don't get used to more darkness than this many times less light.
const MOST: f32 = 16.0;

/// What to multiply colours with, and three numbers for the curve: see `toned` in upscale.wgsl.
pub(crate) fn numbers(exposure: Option<Exposure>, light: f32) -> [f32; 4] {
    let Some(exposure) = exposure else {
        // As it is, with everything too bright cut off.
        return [1.0, 0.0, 0.0, 0.0];
    };
    let used_to = (1.0 / light).clamp(1.0, MOST).powf(exposure.adaptation);
    let scale = exposure.brightness.exp2() * used_to / MEDIUM;
    // x^a / (x^a * b + c), so that 1 becomes `GREY` and `WHITE` becomes 1. (Timothy Lottes,
    // "Advanced Techniques and Optimization of HDR Color Pipelines", 2016)
    let a = exposure.contrast;
    let white = WHITE.powf(a);
    let b = (white * GREY - 1.0) / ((white - 1.0) * GREY);
    [scale, a, b, 1.0 / GREY - b]
}

/// How much light there is around the camera, where 1 is a meadow.
pub(crate) fn light_around(
    camera: &Camera,
    ground: &Ground,
    canopy: Option<&Canopy>,
    sky: [f32; 3],
) -> f32 {
    let Some(canopy) = canopy else { return 1.0 };
    let [x, y, z] = camera.position.metres();
    let last = ground.side - 1;
    let index =
        |place: f64| ((place / f64::from(ground.spacing)).round().max(0.0) as usize).min(last);
    let height = y as f32 - ground.heights[index(z) * ground.side + index(x)];
    let [sun, open] = canopy.light_around([x as f32, z as f32], height.max(1.0));
    // Green light counts most for the eye.
    let from_sun = SUNLIGHT[1] * TO_SUN[1];
    let all = from_sun + sky[1];
    (from_sun * sun + sky[1] * open + LEAVES[1] * (1.0 - open)) / all
}

/// How many times brighter light looks on the picture than it is, for smooth.wgsl.
pub(crate) fn brightness([scale, curve, ..]: [f32; 4]) -> f32 {
    if curve == 0.0 { 1.0 } else { scale * GREY }
}

pub(crate) fn bytes(numbers: [f32; 4]) -> [u8; TONE_BYTES] {
    let mut bytes = [0; TONE_BYTES];
    bytes.copy_from_slice(numbers.map(f32::to_le_bytes).as_flattened());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `toned` in upscale.wgsl.
    fn toned(light: f32, [scale, a, b, c]: [f32; 4]) -> f32 {
        let part = (light * scale).powf(a);
        (part / (part * b + c)).min(1.0)
    }

    #[test]
    fn medium_becomes_grey_and_nothing_gets_too_bright() {
        for contrast in [1.0, 1.2, 1.6] {
            let exposure = Exposure {
                contrast,
                ..Exposure::default()
            };
            let numbers = numbers(Some(exposure), 1.0);
            assert!((toned(MEDIUM, numbers) - GREY).abs() < 1e-3);
            assert!((toned(MEDIUM * WHITE, numbers) - 1.0).abs() < 1e-3);
            let steps = (0..200).map(|step| toned(step as f32 * 0.02, numbers));
            assert!(steps.collect::<Vec<_>>().is_sorted());
        }
    }

    #[test]
    fn shade_gets_brighter_but_stays_darker_than_the_open() {
        let grey = |light: f32| toned(MEDIUM * light, numbers(Some(Exposure::default()), light));
        let without = toned(MEDIUM * 0.1, numbers(Some(Exposure::default()), 1.0));
        assert!(grey(0.1) > without * 2.0);
        assert!(grey(0.1) < grey(0.5) && grey(0.5) < grey(1.0));
    }

    #[test]
    fn off_changes_nothing() {
        assert_eq!(numbers(None, 0.1)[0], 1.0);
        assert_eq!(numbers(None, 0.1)[1], 0.0);
    }
}
