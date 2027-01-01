//! What the colours of the plants on the ground get multiplied with, for all of them at once.
//! Their own colours come from the plant lab.
//!
//! Ales walked through the forest on 2026-12-31: all but Oregon grape and rhododendron should be
//! about 40% darker, and bluer.

use render::LeafColors;

use super::{PLANTS, kind, lab_ground::NUMBERS};

/// For linear light. Leaves reflect 60% as much with it, and yellowish green becomes a cooler green.
const BLUER: [f32; 3] = [0.48, 0.61, 1.0];
/// The same for leaves that are bluish from the start, or they would turn blue.
const STILL_GREEN: [f32; 3] = [0.51, 0.61, 0.72];

/// What to multiply the leaves of a model with. Everything but plants stays as it is.
const fn tint(model: u8) -> [f32; 3] {
    match model {
        kind::OREGON_GRAPE | kind::RHODODENDRON | kind::RHODODENDRON_THICKET => [1.0; 3],
        kind::HUCKLEBERRY | kind::SHADE_HUCKLEBERRY | kind::OVAL_HUCKLEBERRY => STILL_GREEN,
        kind::LARGE_FERN..=kind::OXALIS
        | kind::CARPETS..kind::LITTER
        | kind::FERNS..kind::PIECES => BLUER,
        _ => [1.0; 3],
    }
}

const fn all(has_lab: bool) -> [LeafColors; kind::COUNT] {
    let none = LeafColors {
        near_branch: [1.0; 3],
        tips: [1.0; 3],
        top: [1.0; 3],
        top_share: 0.0,
    };
    let mut colors = [none; kind::COUNT];
    let mut model = 0;
    while model < kind::COUNT {
        let tint = tint(model as u8);
        colors[model].near_branch = tint;
        colors[model].tips = tint;
        model += 1;
    }
    // The lab's sticks have the numbers of some plants, and moss on them is green too.
    let mut stick = 0;
    while has_lab && stick < NUMBERS.len() {
        if (NUMBERS[stick] as usize) < kind::COUNT {
            colors[NUMBERS[stick] as usize] = none;
        }
        stick += 1;
    }
    colors
}

/// For every model of the usual floor, and of the floor in layers.
pub(super) static LEAF_COLORS: [[LeafColors; kind::COUNT]; 2] = [all(false), all(true)];

/// A colour as pictures store it, close to the square root of the light, after that.
fn tinted(color: [u8; 3], tint: [f32; 3]) -> [u8; 3] {
    std::array::from_fn(|part| (f32::from(color[part]) * tint[part].sqrt() + 0.5) as u8)
}

/// What the ground shows far away in place of each of [`PLANTS`], and of all low plants. `leaves`
/// and `low` are their own colours.
pub(super) fn from_afar(
    leaves: &[[u8; 3]; PLANTS.len()],
    low: [u8; 3],
) -> ([[u8; 3]; PLANTS.len()], [u8; 3]) {
    let large = std::array::from_fn(|plant| tinted(leaves[plant], tint(PLANTS[plant].kind)));
    (large, tinted(low, BLUER))
}

#[cfg(test)]
mod tests {
    use super::super::{COLORS, LOW_COLOR};
    use super::*;

    fn linear(color: [u8; 3]) -> [f32; 3] {
        color.map(|part| (f32::from(part) / 255.0).powi(2))
    }

    /// 0 is red, 120 green and 240 blue.
    fn hue([red, green, blue]: [u8; 3]) -> f32 {
        let [red, green, blue] = [red, green, blue].map(f32::from);
        assert!(green > red && green > blue, "it has to stay green");
        120.0 + 60.0 * (blue - red) / (green - red.min(blue))
    }

    #[test]
    fn plants_are_40_percent_darker_and_bluer_but_two_are_not() {
        let (large, low) = from_afar(&COLORS, LOW_COLOR);
        let light = |color| {
            let [red, green, blue] = linear(color);
            0.2126 * red + 0.7152 * green + 0.0722 * blue
        };
        let pairs = (PLANTS.iter().map(|plant| plant.kind))
            .zip(COLORS.into_iter().zip(large))
            .chain([(kind::OXALIS, (LOW_COLOR, low))]);
        for (model, (before, after)) in pairs {
            let darker = light(after) / light(before);
            if matches!(model, kind::OREGON_GRAPE | kind::RHODODENDRON) {
                assert_eq!(before, after);
                continue;
            }
            println!("{model}: {before:?} to {after:?}, {darker:.2} of the light");
            assert!((0.56..0.64).contains(&darker), "{model}: {darker}");
            let shift = hue(after) - hue(before);
            assert!((8.0..50.0).contains(&shift), "{model}: {shift}");
        }
    }

    #[test]
    fn neither_stones_nor_the_labs_sticks_change() {
        for (colors, has_lab) in LEAF_COLORS.iter().zip([false, true]) {
            let changes = |model: u8| colors[usize::from(model)] != LeafColors::default();
            assert!(changes(kind::LARGE_FERN) && changes(kind::FOAMFLOWER));
            assert!(
                !(0..kind::LARGE_FERN)
                    .chain(kind::PIECES..kind::COUNT as u8)
                    .any(changes)
            );
            assert_eq!(changes(kind::CARPETS), !has_lab);
        }
    }
}
