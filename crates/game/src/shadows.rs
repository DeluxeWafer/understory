//! The ways to draw shadows that can be compared in the game.

use debug_ui::egui;
use render::{Edges, Shadows, Turns};

/// All ways, with their names.
pub const WAYS: [(&str, &str, Option<Shadows>); 6] = [
    ("Off", "The sun shines through everything.", None),
    (
        "Fast",
        "Simpler shapes, and maps further away are drawn in turns.",
        Some(Shadows {
            reach: [14.0, 70.0, 300.0, 0.0],
            size: SIZE,
            edges: Edges::Sharp,
            sun_size: 1.0,
            strength: STRENGTH,
            skylight: 1.0,
            reflection: REFLECTION,
            every_twig: 0,
            meshes: 2,
            turns: Turns::NearestAndOne,
            canopy: 1.0,
            below_things: BELOW_THINGS,
            looks_above: 4,
            leaf_light: 1.0,
            leaf_glow: 1.0,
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
        "For weak PCs. One small map per frame, only near the camera. Further away, crowns \
         shade as a whole. Needs smooth edges.",
        Some(Shadows {
            reach: [12.0, 50.0, 0.0, 0.0],
            size: SIZE,
            edges: Edges::Blended,
            sun_size: 1.0,
            strength: STRENGTH,
            skylight: 1.0,
            reflection: REFLECTION,
            every_twig: 0,
            meshes: 1,
            turns: Turns::One,
            canopy: 1.0,
            below_things: BELOW_THINGS,
            looks_above: 3,
            leaf_light: 1.0,
            leaf_glow: 1.0,
        }),
    ),
];

/// How many pixels each map has along each side. Ales chose it.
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
    every_twig: 1,
    meshes: 2,
    turns: Turns::NearestAndOne,
    canopy: 1.0,
    below_things: BELOW_THINGS,
    looks_above: 8,
    leaf_light: 1.0,
    leaf_glow: 1.0,
};

/// The number of "Soft" in `WAYS`, which the game starts with.
const SOFT: usize = 3;

/// Changed by the debug panel.
pub struct ShadowTest {
    /// Its number in `WAYS`.
    chosen: usize,
    /// What it looks like now. `None` until something is changed.
    changed: Option<Shadows>,
}

impl Default for ShadowTest {
    fn default() -> Self {
        Self {
            chosen: SOFT,
            changed: None,
        }
    }
}

impl ShadowTest {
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
            let mut every_twig = new.every_twig > 0;
            ui.checkbox(&mut every_twig, "Every twig nearby");
            new.every_twig = usize::from(every_twig);
            ui.horizontal(|ui| {
                ui.label("Per frame");
                ui.radio_value(&mut new.turns, Turns::All, "all maps");
                ui.radio_value(&mut new.turns, Turns::NearestAndOne, "two");
                ui.radio_value(&mut new.turns, Turns::One, "one");
            });
            ui.horizontal(|ui| {
                ui.label("Pixels");
                for size in [1024, 2048, 4096] {
                    ui.radio_value(&mut new.size, size, size.to_string());
                }
            });
            if new.edges == Edges::RealSun {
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
                changed: None,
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
        let test = ShadowTest::default();
        assert_eq!(WAYS[test.chosen].0, "Soft");
        assert!(test.for_renderer().is_some());
        assert_eq!(test.for_renderer(), WAYS[SOFT].2);
        let test = ShadowTest {
            chosen: 4,
            changed: None,
        };
        assert_eq!(test.for_renderer(), WAYS[4].2);
    }
}
