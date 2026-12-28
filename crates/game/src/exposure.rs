//! How bright the picture is, to compare in the game.

use debug_ui::egui;
use render::Exposure;

/// Changed by the debug panel.
pub struct ExposureTest {
    is_on: bool,
    exposure: Exposure,
}

impl Default for ExposureTest {
    fn default() -> Self {
        Self {
            is_on: true,
            exposure: Exposure::default(),
        }
    }
}

impl ExposureTest {
    pub fn for_renderer(&self) -> Option<Exposure> {
        self.is_on.then_some(self.exposure)
    }
}

/// Changes how light becomes a picture.
pub fn panel(context: &egui::Context, test: &mut ExposureTest) {
    egui::Window::new("Exposure")
        // Below the title bar of the mist.
        .default_pos([760.0, 170.0])
        .default_width(230.0)
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            ui.checkbox(&mut test.is_on, "Used to the light")
                .on_hover_text("Off shows light as it is, as before there was any exposure.");
            if !test.is_on {
                return;
            }
            let new = &mut test.exposure;
            let slider = egui::Slider::new(&mut new.brightness, -3.0..=3.0);
            ui.add(slider.text("brightness (steps)"));
            let slider = egui::Slider::new(&mut new.adaptation, 0.0..=1.0);
            ui.add(slider.text("getting used to shade"));
            let slider = egui::Slider::new(&mut new.contrast, 1.0..=1.8);
            ui.add(slider.text("contrast"));
            if ui.button("As it was").clicked() {
                *new = Exposure::default();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_starts_with_the_usual_exposure() {
        let test = ExposureTest::default();
        assert_eq!(test.for_renderer(), Some(Exposure::default()));
    }
}
