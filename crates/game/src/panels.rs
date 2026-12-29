//! Debug panels that have no file of their own.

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

/// A small window with sliders for the background colour.
pub fn background(context: &egui::Context, color: &mut [u8; 3]) {
    egui::Window::new("Background")
        // To the right of the frame graph.
        .default_pos([450.0, 10.0])
        // Without this, egui first assumes a much wider window and moves it
        // left to make that fit.
        .default_width(200.0)
        // Just the title bar, to leave room for the camera panel.
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            color_sliders(ui, color);
            if ui.button("Reset").clicked() {
                *color = BACKGROUND;
            }
        });
}

/// Where the camera is and how fast it goes, and what the scene is drawn at.
pub fn camera(
    context: &egui::Context,
    clock: Clock,
    camera: &mut FlyCamera,
    resolution: &mut Resolution,
    grid_lines: &mut bool,
    smooth: &mut bool,
) {
    egui::Window::new("Camera")
        // Below the title bar of the background colours.
        .default_pos([450.0, 60.0])
        .default_width(300.0)
        .resizable(false)
        .show(context, |ui| {
            let [x, y, z] = camera.position().metres();
            let [tile_x, tile_z] = camera.position().tile();
            let [local_x, _, local_z] = camera.position().local();
            let (day, hour, minute) = clock.time();
            ui.monospace(format!("Day {day}, {hour:02}:{minute:02}"));
            // Fixed widths, so that the text doesn't jump around.
            ui.monospace(format!("x {x:9.2} m = tile {tile_x:2} + {local_x:6.2} m"));
            ui.monospace(format!("z {z:9.2} m = tile {tile_z:2} + {local_z:6.2} m"));
            ui.monospace(format!("y {y:9.2} m (height)"));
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
            ui.horizontal(|ui| {
                if ui.button("Jump to far corner").clicked() {
                    camera.jump_to_far_corner();
                }
                if ui.button("Back to start").clicked() {
                    camera.jump_to(&PLACES[0]);
                }
            });
            ui.separator();
            ui.label("Draw the scene at");
            for (choice, name) in RESOLUTIONS {
                ui.radio_value(resolution, choice, name);
            }
            ui.checkbox(grid_lines, "Grid lines every 1 m and 100 m");
            ui.checkbox(smooth, "Smooth edges (antialiasing)");
            ui.separator();
            ui.label("Go to");
            ui.horizontal_wrapped(|ui| {
                for place in &PLACES {
                    if ui.button(place.name).clicked() {
                        camera.jump_to(place);
                    }
                }
            });
            ui.separator();
            ui.label("Click the scene to move, Escape to stop.");
            ui.label("WASD: move. Mouse or arrow keys: look.");
            ui.label("Mouse wheel or - and =: speed.");
            ui.label("F: walk or fly. C: crouch, lie down, stand up.");
        });
}

/// Shows the ground maps, and what the ground below the camera is like.
pub fn ground(context: &egui::Context, below: Option<(Patch, &str)>, shown: &mut Option<Layers>) {
    egui::Window::new("Ground")
        // Below the frame graph.
        .default_pos([10.0, 200.0])
        .default_size([330.0, 30.0])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            let Some((below, unit)) = below else {
                ui.label("The world is still being made.");
                return;
            };
            ui.label("Below the camera");
            ui.label(unit);
            for line in ground::describe(&below) {
                ui.monospace(line);
            }
            ui.separator();
            ui.label("Colour the ground by");
            ui.radio_value(shown, None, "Nothing");
            for (layer, name) in LAYERS {
                ui.radio_value(shown, Some(layer), name);
            }
        });
}

/// The places a vault or its power station could stand, with a button to fly
/// to each one.
pub fn sites(context: &egui::Context, sites: &Sites, jump_to: &mut Option<Place>) {
    egui::Window::new("Vault sites")
        // Lower down, so that it and the ground maps can both be open.
        .default_pos([10.0, 492.0])
        .default_size([470.0, 30.0])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            ui.label("Found in the ground maps, best first. Not decided yet.");
            ui.monospace(format!("          {}", sites::Site::HEADINGS));
            for site in sites.places() {
                ui.horizontal(|ui| {
                    if ui.button(site.place.name).clicked() {
                        *jump_to = Some(site.place);
                    }
                    ui.monospace(site.numbers());
                });
            }
        });
}

/// Switches the table of timings between this PC and an estimate.
pub fn budget(context: &egui::Context, estimate: &mut bool, resolution: &mut Resolution) {
    egui::Window::new("Budgets")
        // To the right of the background colours.
        .default_pos([660.0, 10.0])
        .default_size([180.0, 30.0])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            let changed = ui.checkbox(estimate, "Estimate a Steam Deck").changed();
            if changed && *estimate {
                *resolution = Resolution::Fixed(960, 600);
            }
            ui.label(format!(
                "Shows this PC's GPU times x {DECK_FACTOR}, against the Deck's budgets. \
                 A rough guess that no real Deck has confirmed. Only meant for the \
                 reference PC at 960 x 600."
            ));
        });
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
