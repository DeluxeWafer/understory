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

/// Tells the panel apart from others.
const PANEL: &str = "shadows panel";

/// Chooses how shadows are drawn.
pub fn panel(context: &egui::Context, test: &mut ShadowTest) {
    egui::Window::new("Shadows")
        .id(egui::Id::unique(PANEL))
        .default_pos([760.0, 90.0])
        .default_width(230.0)
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            ui.label("\"Quality\" in \"Trees\" chooses these. Others are for tests.");
            for (number, (name, about, _)) in WAYS.iter().enumerate() {
                let button = ui.radio_value(&mut test.chosen, number, *name);
                if button.on_hover_text(*about).changed() {
                    test.changed = None;
                }
            }
            ui.label(WAYS[test.chosen].1);
            let Some(now) = test.for_renderer() else {
                return;
            };
            let mut new = now;
            ui.separator();
            let mut every_twig = new.forest.every_twig > 0;
            if ui.checkbox(&mut every_twig, "Every twig nearby").changed() {
                for shapes in [&mut new.floor, &mut new.undergrowth, &mut new.forest] {
                    shapes.every_twig = usize::from(every_twig);
                }
            }
            ui.horizontal(|ui| {
                ui.label("Per frame");
                ui.radio_value(&mut new.turns, Turns::All, "all maps");
                ui.radio_value(&mut new.turns, Turns::NearestAndOne, "two");
                ui.radio_value(&mut new.turns, Turns::One, "one");
            });
            ui.horizontal(|ui| {
                ui.label("Pixels");
                for size in [768, 1024, 2048, 4096] {
                    ui.radio_value(&mut new.size, size, size.to_string());
                }
            });
            if matches!(new.edges, Edges::RealSun | Edges::Blended) {
                let slider = egui::Slider::new(&mut new.sun_size, 0.5..=6.0);
                ui.add(slider.text("size of the sun"));
            }
            let slider = egui::Slider::new(&mut new.strength, 0.8..=1.0);
            ui.add(slider.text("strength of sun shadows"));
            let slider = egui::Slider::new(&mut new.skylight, 0.5..=3.0);
            ui.add(slider.text("light of the sky"));
            let slider = egui::Slider::new(&mut new.reflection, 0.0..=3.0);
            ui.add(slider.text("reflections of the sky"));
            let slider = egui::Slider::new(&mut new.canopy, 0.0..=1.0);
            ui.add(slider.text("shade of crowns"));
            let slider = egui::Slider::new(&mut new.below_things, 0.0..=1.0);
            ui.add(slider.text("shade below plants"));
            let slider = egui::Slider::new(&mut new.leaf_light, 0.0..=3.0);
            ui.add(slider.text("green light from leaves"));
            let slider = egui::Slider::new(&mut new.leaf_glow, 0.0..=3.0);
            ui.add(slider.text("sun through leaves"));
            if new != now {
                test.changed = Some(new);
            }
        });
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
    fn opening_the_panel_changes_nothing() {
        for chosen in 0..WAYS.len() {
            let context = egui::Context::default();
            let mut test = ShadowTest {
                chosen,
                ..ShadowTest::default()
            };
            for _ in 0..3 {
                let output = context.run_ui(egui::RawInput::default(), |ui| {
                    let id = egui::Id::unique(PANEL).with("collapsing");
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        id,
                        true,
                    )
                    .store(ui.ctx());
                    panel(ui.ctx(), &mut test);
                });
                output.drop_without_applying_deltas();
            }
            let panel = context.memory(|memory| memory.area_rect(egui::Id::unique(PANEL)));
            // It was really open.
            assert!(
                panel.is_some_and(|panel| panel.height() > 100.0),
                "{panel:?}"
            );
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
