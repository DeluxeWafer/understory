//! The ways to draw shadows that can be compared in the game.

use debug_ui::egui;
use render::{Edges, Shadows, Shapes, Turns};

use crate::trees::Quality;

/// All ways, with their names.
pub const WAYS: [(&str, &str, Option<Shadows>); 6] = [
    ("Off", "The sun shines through everything.", None),
    (
        "Fast",
        "For the reference PC, with \"Better\". Every twig, with one look per pixel. Needs smooth \
         edges.",
        Some(Shadows {
            reach: [8.0, 30.0, 300.0, 0.0],
            edges: Edges::Blended,
            looks_above: 4,
            ..DETAILED
        }),
    ),
    (
        "Sharp",
        "Every twig. Edges are equally sharp everywhere.",
        Some(DETAILED),
    ),
    (
        "Soft",
        "The same maps, with edges blurred over a few pixels of the map.",
        Some(Shadows {
            edges: Edges::Soft,
            ..DETAILED
        }),
    ),
    (
        "Real sun",
        "Sharp where a thing touches the ground, and more blurred the higher it is.",
        Some(Shadows {
            edges: Edges::RealSun,
            ..DETAILED
        }),
    ),
    (
        "Slow",
        "For weak PCs, with \"Potato\". One small map per frame, only near the camera. Further \
         away, crowns shade as a whole. Needs smooth edges.",
        Some(Shadows {
            reach: [8.0, 30.0, 0.0, 0.0],
            // One of these pixels is still smaller than when maps had 1024 and reached 12 and
            // 50 m.
            size: 768,
            edges: Edges::Blended,
            // This blurs as for something 16 m above. Most shade in a forest is from high up.
            sun_size: 2.0,
            // Sun patches are where twigs of trees leave gaps. What lies on the ground hardly
            // matters for them.
            floor: Shapes {
                every_twig: 0,
                meshes: 1,
            },
            undergrowth: Shapes {
                every_twig: 1,
                meshes: 1,
            },
            // Pictures in the second map save a fifth of the time or more, and the parity test
            // finds nothing new with them.
            forest: Shapes {
                every_twig: 1,
                meshes: 1,
            },
            turns: Turns::One,
            looks_above: 3,
            ..DETAILED
        }),
    ),
];

/// How many pixels each map has along each side. Ales chose it. "Slow" has fewer.
const SIZE: u32 = 1024;

/// How much of the sun a full shadow takes away: all of it. Ales set this and the two below
/// back to 1 when the picture began to get used to the light.
const STRENGTH: f32 = 1.0;

/// How strongly things reflect the sky, where 1 is what the formula says.
const REFLECTION: f32 = 1.0;

/// How much of the sky's light dense plants take away from what is below them.
const BELOW_THINGS: f32 = 1.0;

const DETAILED: Shadows = Shadows {
    reach: [8.0, 30.0, 110.0, 420.0],
    size: SIZE,
    edges: Edges::Sharp,
    sun_size: 1.0,
    strength: STRENGTH,
    skylight: 1.0,
    reflection: REFLECTION,
    floor: DETAILED_SHAPES,
    undergrowth: DETAILED_SHAPES,
    forest: DETAILED_SHAPES,
    turns: Turns::NearestAndOne,
    canopy: 1.0,
    below_things: BELOW_THINGS,
    looks_above: 8,
    leaf_light: 1.0,
    leaf_glow: 1.0,
};

const DETAILED_SHAPES: Shapes = Shapes {
    every_twig: 1,
    meshes: 2,
};

/// Which of the `WAYS` belongs to a quality. Ales chose them.
pub fn of_quality(quality: Quality) -> usize {
    match quality {
        Quality::Best => 4,
        Quality::Better => 1,
        Quality::Potato => 5,
    }
}

/// Follows the quality. The debug panel can try others until that changes.
pub struct ShadowTest {
    quality: Quality,
    /// Its number in `WAYS`.
    chosen: usize,
    /// What it looks like now. `None` until something is changed.
    changed: Option<Shadows>,
}

impl Default for ShadowTest {
    fn default() -> Self {
        Self::new(Quality::default())
    }
}

impl ShadowTest {
    fn new(quality: Quality) -> Self {
        Self {
            quality,
            chosen: of_quality(quality),
            changed: None,
        }
    }

    /// Call every frame. Another quality brings its own shadows.
    pub fn follow(&mut self, quality: Quality) {
        if quality != self.quality {
            *self = Self::new(quality);
        }
    }

    pub fn for_renderer(&self) -> Option<Shadows> {
        self.changed.or(WAYS[self.chosen].2)
    }
}

/// Chooses how shadows are drawn.
pub fn controls(ui: &mut egui::Ui, test: &mut ShadowTest) {
    egui::ComboBox::from_label("Shadows")
        .selected_text(WAYS[test.chosen].0)
        .show_ui(ui, |ui| {
            for (number, (name, about, _)) in WAYS.iter().enumerate() {
                let button = ui.selectable_value(&mut test.chosen, number, *name);
                if button.on_hover_text(*about).changed() {
                    test.changed = None;
                }
            }
        });
    ui.label(WAYS[test.chosen].1);
    ui.label("\"Quality\" in the video settings brings its own.");
}

/// Changes how much light comes from where.
pub fn fine_tuning(ui: &mut egui::Ui, test: &mut ShadowTest) {
    let Some(now) = test.for_renderer() else {
        ui.label("Only with shadows.");
        return;
    };
    let mut new = now;
    for (part, range, name) in [
        (&mut new.strength, 0.8..=1.0, "strength of sun shadows"),
        (&mut new.skylight, 0.5..=3.0, "light of the sky"),
        (&mut new.reflection, 0.0..=3.0, "reflections of the sky"),
        (&mut new.canopy, 0.0..=1.0, "shade of crowns"),
        (&mut new.below_things, 0.0..=1.0, "shade below plants"),
        (&mut new.leaf_light, 0.0..=3.0, "green light from leaves"),
        (&mut new.leaf_glow, 0.0..=3.0, "sun through leaves"),
    ] {
        ui.add(egui::Slider::new(part, range).text(name));
    }
    if new != now {
        test.changed = Some(new);
    }
    if test.changed.is_some() && ui.button("As it was").clicked() {
        test.changed = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_reach_further_and_further_and_fit_into_memory() {
        for (name, _, shadows) in WAYS {
            let Some(Shadows { reach, size, .. }) = shadows else {
                continue;
            };
            let used: Vec<f32> = reach.into_iter().take_while(|reach| *reach > 0.0).collect();
            assert!(used.is_sorted() && !used.is_empty(), "{name}");
            // Four bytes for every pixel, of the 512 MB on the reference PC. Fast ones
            // have to fit into the 128 MB of a Steam Deck.
            let bytes = used.len() * (size * size * 4) as usize;
            assert!(bytes <= 128 << 20, "{name}: {bytes}");
        }
    }

    #[test]
    fn slow_shadows_only_have_meshes_in_the_nearest_map() {
        let find = |name| WAYS.iter().find(|way| way.0 == name).and_then(|way| way.2);
        let slow = find("Slow").unwrap();
        for shapes in [slow.floor, slow.undergrowth, slow.forest] {
            assert_eq!(shapes.meshes, 1);
        }
        // Without twigs, young trees let the sun through in other places than with "Best".
        for shapes in [slow.undergrowth, slow.forest] {
            assert_eq!(shapes.every_twig, 1);
        }
        // Better PCs keep theirs.
        assert_eq!(find("Fast").unwrap().forest.meshes, 2);
        assert_eq!(find("Real sun").unwrap().forest.meshes, 2);
    }

    #[test]
    fn opening_the_panel_changes_nothing() {
        for chosen in 0..WAYS.len() {
            let context = egui::Context::default();
            let mut test = ShadowTest {
                chosen,
                ..ShadowTest::default()
            };
            for _ in 0..3 {
                let output = context.run_ui(egui::RawInput::default(), |ui| {
                    controls(ui, &mut test);
                    let before = ui.min_rect().height();
                    fine_tuning(ui, &mut test);
                    // There was really something to see.
                    assert!(ui.min_rect().height() > before);
                });
                output.drop_without_applying_deltas();
            }
            assert_eq!((test.chosen, test.changed), (chosen, None));
        }
    }

    #[test]
    fn choosing_a_way_shows_that_one() {
        for (chosen, (_, _, shadows)) in WAYS.into_iter().enumerate() {
            let test = ShadowTest {
                chosen,
                ..ShadowTest::default()
            };
            assert_eq!(test.for_renderer(), shadows);
        }
    }

    #[test]
    fn every_quality_brings_its_own_shadows() {
        let mut test = ShadowTest::default();
        assert_eq!(WAYS[test.chosen].0, "Fast");
        for (quality, name) in [
            (Quality::Potato, "Slow"),
            (Quality::Better, "Fast"),
            (Quality::Best, "Real sun"),
        ] {
            // Whatever was tried before is gone.
            test.changed = WAYS[2].2;
            test.follow(quality);
            assert_eq!(WAYS[test.chosen].0, name);
            assert!(test.for_renderer().is_some());
            assert_eq!(test.for_renderer(), WAYS[test.chosen].2);
            // The same quality doesn't undo what is being tried.
            test.chosen = 0;
            test.follow(quality);
            assert_eq!(test.chosen, 0);
        }
    }
}
