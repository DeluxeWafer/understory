//! Parts of the menu that have no file of their own.

use debug_ui::egui;
use profiler::DECK_FACTOR;
use render::Resolution;
use sim::{Clock, Patch};

use crate::{
    BACKGROUND,
    fly_camera::{FlyCamera, Posture, TOP_SPEED, WALKING_SPEED},
    ground::{self, LAYERS, Layers},
    sites::{self, Sites},
    world::{PLACES, Place},
};

/// What the scene is drawn at when the game starts: every pixel of the window. Ales chose it
/// once hidden trees were left out, which made room for it.
pub const USUAL_RESOLUTION: Resolution = Resolution::Window;

/// What the scene can be drawn at. The window can't always be made this size:
/// it may not fit on the screen.
const RESOLUTIONS: [(Resolution, &str); 4] = [
    (USUAL_RESOLUTION, "Window size"),
    (Resolution::Part(82), "82% of the window (faster)"),
    (Resolution::Fixed(1920, 1080), "1920 x 1080 (reference)"),
    // A Steam Deck stand-in: see "Platforms" in CLAUDE.md.
    (Resolution::Fixed(960, 600), "960 x 600 (Steam Deck)"),
];

/// The colour of the horizon, that distant hills fade to.
pub fn background(ui: &mut egui::Ui, color: &mut [u8; 3]) {
    color_sliders(ui, color);
    if ui.button("Reset").clicked() {
        *color = BACKGROUND;
    }
}

/// How many pixels are drawn, and whether edges are smooth.
pub fn picture(ui: &mut egui::Ui, resolution: &mut Resolution, smooth: &mut bool) {
    ui.label("Draw the scene at");
    for (choice, name) in RESOLUTIONS {
        ui.radio_value(resolution, choice, name);
    }
    ui.checkbox(smooth, "Smooth edges (antialiasing)");
}

/// Where the camera is and how fast it goes. Returns where to jump, if anywhere.
pub fn camera(ui: &mut egui::Ui, clock: Clock, camera: &mut FlyCamera) -> Option<Place> {
    let [x, y, z] = camera.position().metres();
    let (day, hour, minute) = clock.time();
    // Fixed widths, so that the text doesn't jump around.
    ui.monospace(format!("Day {day}, {hour:02}:{minute:02}"));
    ui.monospace(format!("x {x:8.1}  z {z:8.1}  height {y:7.1} m"));
    ui.add(
        egui::Slider::new(&mut camera.speed, WALKING_SPEED..=TOP_SPEED)
            .logarithmic(true)
            .suffix(" m/s")
            .text("Speed"),
    );
    ui.horizontal(|ui| {
        let mut walks = camera.walks();
        ui.checkbox(&mut walks, "Walk");
        camera.set_walking(walks);
        ui.add_enabled_ui(walks, |ui| {
            for (posture, name) in Posture::ALL {
                ui.radio_value(&mut camera.posture, posture, name);
            }
        });
    });
    ui.label("Go to");
    let mut jump_to = None;
    ui.horizontal_wrapped(|ui| {
        for place in &PLACES {
            if ui.button(place.name).clicked() {
                jump_to = Some(*place);
            }
        }
    });
    jump_to
}

pub fn keys(ui: &mut egui::Ui) {
    ui.label("Click the scene to move, Escape to stop.");
    ui.label("WASD: move. Mouse or arrow keys: look.");
    ui.label("Mouse wheel or - and =: speed.");
    ui.label("F: walk or fly. C: crouch, lie down, stand up.");
}

/// Shows the ground maps, and what the ground below the camera is like.
/// `conditions` are those that the floor in layers follows there, if there is one.
pub fn ground(
    ui: &mut egui::Ui,
    below: Option<(Patch, &str)>,
    conditions: Option<[String; 3]>,
    shown: &mut Option<Layers>,
) {
    let Some((below, unit)) = below else {
        ui.label("The world is still being made.");
        return;
    };
    ui.label("Below the camera");
    ui.label(unit);
    for line in ground::describe(&below) {
        ui.monospace(line);
    }
    if let Some(conditions) = conditions {
        ui.label("What the forest floor follows there");
        for line in conditions {
            ui.monospace(line);
        }
    }
    ui.label("Colour the ground by");
    ui.radio_value(shown, None, "Nothing");
    for (layer, name) in LAYERS {
        ui.radio_value(shown, Some(layer), name);
    }
}

/// The places a vault or its power station could stand, with a button to fly
/// to each one.
pub fn sites(ui: &mut egui::Ui, sites: &Sites, jump_to: &mut Option<Place>) {
    ui.label("Found in the ground maps, best first. Not decided yet.");
    ui.horizontal_wrapped(|ui| {
        for site in sites.places() {
            let button = ui.button(site.place.name).on_hover_ui(|ui| {
                ui.monospace(sites::Site::HEADINGS);
                ui.monospace(site.numbers());
            });
            if button.clicked() {
                *jump_to = Some(site.place);
            }
        }
    });
}

/// Switches the table of timings between this PC and an estimate.
pub fn deck(ui: &mut egui::Ui, estimate: &mut bool, resolution: &mut Resolution) {
    let changed = ui.checkbox(estimate, "Estimate a Steam Deck in the table of timings");
    if changed.changed() && *estimate {
        *resolution = Resolution::Fixed(960, 600);
    }
    if *estimate {
        ui.label(format!(
            "Shows this PC's GPU times x {DECK_FACTOR}, against the Deck's budgets. \
             A rough guess that no real Deck has confirmed. Only meant for the \
             reference PC at 960 x 600."
        ));
    }
}

/// One slider per channel. Returns where each one is, for the tests.
fn color_sliders(ui: &mut egui::Ui, color: &mut [u8; 3]) -> [egui::Rect; 3] {
    let [red, green, blue] = color;
    [(red, "Red"), (green, "Green"), (blue, "Blue")]
        .map(|(channel, name)| ui.add(egui::Slider::new(channel, 0..=255).text(name)).rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one frame of the sliders without a window or GPU.
    fn run_sliders(
        context: &egui::Context,
        color: &mut [u8; 3],
        events: Vec<egui::Event>,
    ) -> [egui::Rect; 3] {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut sliders = [egui::Rect::NOTHING; 3];
        context
            .run_ui(input, |ui| sliders = color_sliders(ui, color))
            .drop_without_applying_deltas();
        sliders
    }

    #[test]
    fn up_and_down_keys_step_the_number_by_one() {
        let context = egui::Context::default();
        let mut color = BACKGROUND;
        let mut press = |key| {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            run_sliders(&context, &mut color, vec![event]);
            run_sliders(&context, &mut color, vec![]);
            color[0]
        };
        // The first Tab reaches the red slider, the second its number.
        press(egui::Key::Tab);
        press(egui::Key::Tab);
        assert_eq!(press(egui::Key::ArrowUp), BACKGROUND[0] + 1);
        assert_eq!(press(egui::Key::ArrowUp), BACKGROUND[0] + 2);
        assert_eq!(press(egui::Key::ArrowDown), BACKGROUND[0] + 1);
    }

    #[test]
    fn each_slider_changes_only_its_own_channel() {
        for channel in 0..3 {
            let context = egui::Context::default();
            let mut color = BACKGROUND;
            let slider = run_sliders(&context, &mut color, vec![])[channel];
            assert_eq!(color, BACKGROUND, "showing the sliders changes nothing");

            // Press the mouse at the far left of the slider, which means 0.
            let pos = slider.left_center() + egui::vec2(1.0, 0.0);
            let press = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            };
            run_sliders(&context, &mut color, vec![egui::Event::PointerMoved(pos)]);
            run_sliders(&context, &mut color, vec![press]);
            let mut expected = BACKGROUND;
            expected[channel] = 0;
            assert_eq!(color, expected);
        }
    }
}
