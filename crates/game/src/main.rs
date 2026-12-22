//! Everything specific to this game.

use debug_ui::{DebugUi, egui};
use platform::{App, Error, Frame, FramePhase, Window, WindowEvent, WindowSettings};
use profiler::{Profiler, Tier};
use render::LinearColor;

/// This crate's name, filled in by Cargo at compile time.
const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Dark forest green: red, green and blue as in a colour picker.
const BACKGROUND: [u8; 3] = [0x10, 0x38, 0x19];

struct Game {
    profiler: Profiler,
    debug_ui: DebugUi,
    /// Changed by the debug panel.
    background: [u8; 3],
}

impl App for Game {
    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing(frame);
        let background = LinearColor::from_srgb(self.background);
        render::clear_screen(frame, background, &mut self.profiler);
        self.profiler.draw_graph(frame);
        self.debug_ui.draw(frame, &mut self.profiler, |context| {
            background_panel(context, &mut self.background);
        });
        self.profiler.end_drawing(frame);
    }

    fn event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        self.debug_ui.event(window, event)
    }

    fn phase(&mut self, phase: FramePhase) {
        self.profiler.phase(phase);
    }
}

/// A small window with sliders for the background colour.
fn background_panel(context: &egui::Context, color: &mut [u8; 3]) {
    egui::Window::new("Background")
        // To the right of the frame graph.
        .default_pos([450.0, 10.0])
        // Without this, egui first assumes a much wider window and moves it
        // left to make that fit.
        .default_width(200.0)
        .resizable(false)
        .show(context, |ui| {
            color_sliders(ui, color);
            if ui.button("Reset").clicked() {
                *color = BACKGROUND;
            }
        });
}

/// One slider per channel. Returns where each one is, for the tests.
fn color_sliders(ui: &mut egui::Ui, color: &mut [u8; 3]) -> [egui::Rect; 3] {
    let [red, green, blue] = color;
    [(red, "Red"), (green, "Green"), (blue, "Blue")]
        .map(|(channel, name)| ui.add(egui::Slider::new(channel, 0..=255).text(name)).rect)
}

fn main() -> Result<(), Error> {
    // Our own messages at `info`, everyone else's at `warn`. Set the RUST_LOG
    // environment variable to see more.
    let filter = env_logger::Env::default().default_filter_or("warn,platform=info,game=info");
    env_logger::Builder::from_env(filter).init();

    platform::run(
        WindowSettings {
            title: "understory",
            width: 1280,
            height: 720,
        },
        Game {
            profiler: Profiler::new(Tier::Reference),
            debug_ui: DebugUi::default(),
            background: BACKGROUND,
        },
    )?;
    log::info!("{CRATE_NAME} exited cleanly");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "game");
    }

    #[test]
    fn background_is_a_dark_green() {
        let LinearColor { r, g, b } = LinearColor::from_srgb(BACKGROUND);
        assert!(g > r && g > b, "green is the strongest channel");
        assert!(g < 0.1, "dark");
    }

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
