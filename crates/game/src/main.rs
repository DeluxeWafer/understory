//! Everything specific to this game.

mod fly_camera;

use std::{thread::JoinHandle, time::Instant};

use debug_ui::{DebugUi, egui};
use platform::{App, Error, Frame, FramePhase, Window, WindowEvent, WindowSettings};
use profiler::{Profiler, Tier};
use render::{Ground, LinearColor, Resolution, Scene, SceneRenderer};
use sim::{HeightMap, Hills};

use fly_camera::{FlyCamera, TOP_SPEED, WALKING_SPEED, WORLD_METRES};

/// This crate's name, filled in by Cargo at compile time.
const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Dark forest green: red, green and blue as in a colour picker.
const BACKGROUND: [u8; 3] = [0x10, 0x38, 0x19];

/// What the scene can be drawn at. The window can't always be made this size:
/// it may not fit on the screen.
const RESOLUTIONS: [(Resolution, &str); 3] = [
    (Resolution::Window, "Window size"),
    (Resolution::Fixed(1920, 1080), "1920 x 1080 (reference)"),
    // A Steam Deck stand-in: see "Platforms" in CLAUDE.md.
    (Resolution::Fixed(960, 600), "960 x 600 (Steam Deck)"),
];

/// Another number gives another world.
const SEED: u64 = 1;

/// The shape of the land. Change these and run again to try something else.
const HILLS: Hills = Hills {
    // The largest hills are 4096 m wide.
    widest_log2: 12,
    strength: 520,
    roughness: 47,
    // Down to 32 m wide.
    octaves: 8,
};

/// Enough tiles to cover the world. The last ones stick out by 104 m, so there
/// is still ground past the place where the player is stopped.
const WORLD_TILES: u32 = (WORLD_METRES as u32).div_ceil(ecs::TILE_SIZE as u32);

/// The most CPU cores that background work may use.
const BACKGROUND_THREADS: usize = 2;

/// The ground is made on other threads, while the window already responds.
enum World {
    Growing(JoinHandle<HeightMap>),
    Ready(HeightMap),
    /// Only while going from one to the other.
    Changing,
}

impl World {
    fn start() -> Self {
        Self::Growing(std::thread::spawn(|| {
            let start = Instant::now();
            let map = HeightMap::generate(SEED, &HILLS, WORLD_TILES, BACKGROUND_THREADS);
            let [lowest, highest] = map.range();
            log::info!(
                "ground ready after {:.2} s: seed {SEED}, {lowest:.0} to {highest:.0} m high",
                start.elapsed().as_secs_f32()
            );
            map
        }))
    }

    /// The ground, once it is ready.
    fn ground(&mut self) -> Option<&HeightMap> {
        if matches!(self, Self::Growing(thread) if thread.is_finished())
            && let Self::Growing(thread) = std::mem::replace(self, Self::Changing)
        {
            *self = Self::Ready(thread.join().expect("making the ground failed"));
        }
        match self {
            Self::Ready(map) => Some(map),
            _ => None,
        }
    }
}

struct Game {
    world: World,
    profiler: Profiler,
    debug_ui: DebugUi,
    /// Changed by the debug panel.
    background: [u8; 3],
    camera: FlyCamera,
    /// Changed by the debug panel.
    resolution: Resolution,
    /// Changed by the debug panel.
    grid_lines: bool,
    /// Created on the first frame.
    scene: Option<SceneRenderer>,
}

impl App for Game {
    fn update(&mut self, seconds: f32) {
        self.camera.update(seconds);
        if let Some(map) = self.world.ground() {
            self.camera.stay_in_world(|place| map.height_at(place));
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing(frame);
        let scene = Scene {
            camera: self.camera.view(),
            background: LinearColor::from_srgb(self.background),
            resolution: self.resolution,
            ground: self.world.ground().map(|map| Ground {
                heights: map.heights(),
                side: map.side(),
                spacing: sim::SPACING,
                range: map.range(),
            }),
            grid_lines: self.grid_lines,
        };
        self.scene
            .get_or_insert_with(|| SceneRenderer::new(frame))
            .draw(frame, &scene, &mut self.profiler);
        self.profiler.draw_graph(frame);
        self.debug_ui.draw(frame, &mut self.profiler, |context| {
            background_panel(context, &mut self.background);
            camera_panel(
                context,
                &mut self.camera,
                &mut self.resolution,
                &mut self.grid_lines,
            );
        });
        self.profiler.end_drawing(frame);
    }

    fn event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        // The camera and the panels never use the mouse at the same time.
        let captured = self.camera.is_captured();
        if captured && self.camera.event(window, event) {
            return true;
        }
        let was_open = self.debug_ui.is_open();
        if self.debug_ui.event(window, event, !captured) {
            if self.debug_ui.is_open() && !was_open {
                self.camera.release(window);
            }
            return true;
        }
        !captured && self.camera.event(window, event)
    }

    fn mouse_moved(&mut self, right: f32, down: f32) {
        self.camera.mouse_moved(right, down);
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
fn camera_panel(
    context: &egui::Context,
    camera: &mut FlyCamera,
    resolution: &mut Resolution,
    grid_lines: &mut bool,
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
                if ui.button("Jump to far corner").clicked() {
                    camera.jump_to_far_corner();
                }
                if ui.button("Back to start").clicked() {
                    camera.jump_to_start();
                }
            });
            ui.separator();
            ui.label("Draw the scene at");
            for (choice, name) in RESOLUTIONS {
                ui.radio_value(resolution, choice, name);
            }
            ui.checkbox(grid_lines, "Grid lines every 1 m and 100 m");
            ui.separator();
            ui.label("Click the scene to fly, Escape to stop.");
            ui.label("WASD: move. Mouse or arrow keys: look.");
            ui.label("Mouse wheel or - and =: speed.");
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
            world: World::start(),
            profiler: Profiler::new(Tier::Reference),
            debug_ui: DebugUi::default(),
            background: BACKGROUND,
            camera: FlyCamera::new(),
            resolution: Resolution::Window,
            grid_lines: false,
            scene: None,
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
    fn tiles_reach_past_where_the_player_stops() {
        assert_eq!(WORLD_TILES, 59);
        assert_eq!(
            WORLD_TILES * ecs::TILE_SIZE as u32 - WORLD_METRES as u32,
            104
        );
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
