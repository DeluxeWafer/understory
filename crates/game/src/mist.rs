//! Mist, and the shafts of light in it.

use debug_ui::egui;
use render::Mist;

/// The least one can see with the slider, in metres. Below 1000 m it is called fog.
const THICKEST: f32 = 200.0;

/// Mist on a cool morning, for a place at this height above the sea. Both numbers are
/// guesses: fog on clear nights is between 1 and 300 m deep.
pub fn morning(height: f32) -> Mist {
    Mist {
        visibility: 1000.0,
        at_height: height,
        thins_out: 100.0,
    }
}

/// Changed by the debug panel.
#[derive(Default)]
pub struct MistTest {
    is_shown: bool,
    /// `None` until it has been shown once.
    mist: Option<Mist>,
}

impl MistTest {
    pub fn for_renderer(&self) -> Option<Mist> {
        self.mist.filter(|_| self.is_shown)
    }
}

/// Tells the panel apart from others.
const PANEL: &str = "mist panel";

/// Turns mist on and off. `height` is the camera's, above the sea.
pub fn panel(context: &egui::Context, test: &mut MistTest, height: f32, has_shadows: bool) {
    egui::Window::new("Mist")
        .id(egui::Id::unique(PANEL))
        // Below the title bar of the shadows.
        .default_pos([760.0, 130.0])
        .default_width(230.0)
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            let mut changed = ui.checkbox(&mut test.is_shown, "Mist and light shafts");
            changed = changed.on_hover_text("Shafts need shadows, and look best against the sun.");
            if !test.is_shown {
                return;
            }
            if !has_shadows {
                ui.label("No shafts yet: shadows are off.");
            }
            let mist = test.mist.get_or_insert(morning(height));
            let sight = egui::Slider::new(&mut mist.visibility, THICKEST..=Mist::CLEAREST);
            let sight = ui.add(sight.logarithmic(true).suffix(" m").text("visibility here"));
            // The mist stays where it is when the camera moves on, up or down.
            if changed.changed() || sight.changed() {
                mist.at_height = height;
            }
            let deep = egui::Slider::new(&mut mist.thins_out, 20.0..=400.0);
            ui.add(deep.suffix(" m").text("depth"))
                .on_hover_text("Going up this far leaves 37% of the mist.");
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mist_is_off_until_it_is_chosen() {
        let mut test = MistTest::default();
        assert_eq!(test.for_renderer(), None);
        let context = egui::Context::default();
        let open = |test: &mut MistTest, height| {
            let output = context.run_ui(egui::RawInput::default(), |ui| {
                let id = egui::Id::unique(PANEL).with("collapsing");
                egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    true,
                )
                .store(ui.ctx());
                panel(ui.ctx(), test, height, true);
            });
            output.drop_without_applying_deltas();
        };
        open(&mut test, 700.0);
        assert_eq!(test.for_renderer(), None);
        test.is_shown = true;
        open(&mut test, 700.0);
        // Walking up a hill with the panel open doesn't take the mist along.
        open(&mut test, 900.0);
        assert_eq!(test.for_renderer(), Some(morning(700.0)));
    }
}
