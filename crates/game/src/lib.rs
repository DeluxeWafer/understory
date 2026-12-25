//! Everything specific to this game.

mod benchmark;
mod floor;
mod fly_camera;
mod forest;
mod ground;
mod leaf_colors;
mod report;
mod shadows;
mod sites;
mod stand_ins;
mod trees;
mod world;

/// For the baker, so that it wears down the same rock that the game shows.
pub use ground::{bedrock, units};

use debug_ui::{DebugUi, egui};
use jobs::Task;
use platform::{App, Error, Frame, FramePhase, Setup, Window, WindowEvent, WindowSettings};
use profiler::{DECK_FACTOR, Profiler, Tier};
use render::{Forest, LinearColor, Overlay, Resolution, Scene, SceneRenderer};
use sim::{Clock, GroundMaps, Patch, Simulation};

use benchmark::Kind;
use fly_camera::{FlyCamera, TOP_SPEED, WALKING_SPEED};
use ground::{LAYERS, Layers};
use leaf_colors::{Color, Leaves, Palette};
use sites::Sites;
use stand_ins::{LARGE_STAND, STAND, STYLES, StandIns, Style};
use trees::{Grown, Layout};
use world::{PLACES, Place, World};

/// This crate's name, filled in by Cargo at compile time.
const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// The sky, and what distant hills fade to: red, green and blue from 0 to 255, as
/// in a colour picker. Here a light blue.
const BACKGROUND: [u8; 3] = [220, 220, 255];

/// What the scene can be drawn at. The window can't always be made this size:
/// it may not fit on the screen.
const RESOLUTIONS: [(Resolution, &str); 3] = [
    (Resolution::Window, "Window size"),
    (Resolution::Fixed(1920, 1080), "1920 x 1080 (reference)"),
    // A Steam Deck stand-in: see "Platforms" in CLAUDE.md.
    (Resolution::Fixed(960, 600), "960 x 600 (Steam Deck)"),
];

struct Game {
    world: World,
    simulation: Simulation,
    profiler: Profiler,
    debug_ui: DebugUi,
    /// Changed by the debug panel.
    background: [u8; 3],
    camera: FlyCamera,
    /// Changed by the debug panel.
    resolution: Resolution,
    /// Changed by the debug panel.
    grid_lines: bool,
    overlay: MapOverlay,
    trees: PlantedTrees,
    floor: floor::Floor,
    shadows: shadows::ShadowTest,
    /// Created before the first frame.
    scene: Option<SceneRenderer>,
}

/// A ground map shown as colours on the ground.
#[derive(Default)]
struct MapOverlay {
    /// Changed by the debug panel.
    shown: Option<Layers>,
    /// What `colors` were made for.
    made: Option<Layers>,
    colors: Vec<[u8; 4]>,
    version: u32,
}

impl MapOverlay {
    /// Makes the colours if another map was chosen.
    fn update(&mut self, maps: &GroundMaps) {
        if let Some(shown) = self.shown
            && self.made != self.shown
        {
            self.colors.clear();
            let colors = maps
                .patches()
                .iter()
                .map(|patch| ground::color(shown, patch));
            self.colors.extend(colors);
            self.made = self.shown;
            self.version += 1;
        }
    }

    fn for_renderer(&self, side: usize) -> Option<Overlay<'_>> {
        // Nothing until the first `update`.
        (self.shown.is_some() && self.made == self.shown).then_some(Overlay {
            colors: &self.colors,
            side,
            version: self.version,
        })
    }
}

/// Trees to look at, planted from the debug panel.
struct PlantedTrees {
    planting: Option<Task<Planted>>,
    planted: Option<Planted>,
    /// Changed by the debug panel.
    style: Style,
    /// How strongly it blows, from 0 to 1. Changed by the debug panel.
    wind: f32,
    /// How long the wind has blown.
    seconds: f64,
    /// Trees closer than this keep every twig. Changed by the debug panel.
    /// Whether near trees have every twig, whatever their size in the picture.
    near: bool,
    grove: GroveTest,
    leaves: LeafTest,
    version: u32,
}

impl Default for PlantedTrees {
    fn default() -> Self {
        Self {
            planting: None,
            planted: None,
            style: STYLES[2].0,
            wind: trees::BREEZE,
            seconds: 0.0,
            near: true,
            grove: GroveTest::default(),
            leaves: LeafTest::default(),
            version: 0,
        }
    }
}

/// What the debug panel shows of the colours of leaves.
struct LeafTest {
    palette: Palette,
    /// The one that is being changed.
    species: usize,
    /// What happened when they were saved.
    message: String,
}

impl Default for LeafTest {
    fn default() -> Self {
        Self {
            palette: Palette::saved(),
            species: 0,
            message: String::new(),
        }
    }
}

/// What the debug panel shows of the grove of test trees.
#[derive(Default)]
struct GroveTest {
    shaded: bool,
    /// Where the camera was when it was planted, if it is there now. The other
    /// kind of trees is then shown in the same place.
    place: Option<(ecs::WorldPosition, f32)>,
    file_is_missing: bool,
    twigs_are_missing: bool,
    /// One of the `LAB_TREES`.
    lab_tree: usize,
    missing_branches: Option<String>,
}

enum Planted {
    Grown(Box<Grown>),
    Crude(Box<StandIns>),
}

/// What to plant.
#[derive(Clone, Copy)]
enum Choice {
    Grown(Layout),
    Crude,
}

impl App for Game {
    fn prepare(&mut self, setup: &Setup) {
        self.profiler.prepare(setup);
        self.debug_ui.prepare(setup);
        self.scene = Some(SceneRenderer::new(setup, world::GROUND_SIDE));
    }

    fn update(&mut self, seconds: f32) {
        self.simulation.advance(seconds);
        self.camera.update(seconds);
        self.trees.seconds += f64::from(seconds);
        if let Some(land) = self.world.land() {
            self.camera.stay_in_world(|place| land.map.height_at(place));
            self.overlay.update(&land.patches);
            let camera = self.camera.position();
            let pool = jobs::background();
            (self.floor).update(&land.map, &land.patches, &camera, pool);
        }
        if let Some(planted) = self.trees.planting.as_mut().and_then(Task::take) {
            let mut planted = planted;
            if let Planted::Grown(trees) = &mut planted {
                trees.color_leaves(&self.trees.leaves.palette);
            }
            self.trees.planted = Some(planted);
            self.trees.planting = None;
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing();
        let land = self.world.land();
        let scene = Scene {
            camera: self.camera.view(),
            background: LinearColor::from_srgb(self.background),
            resolution: self.resolution,
            aspect: None,
            ground: land.map(world::for_renderer),
            grid_lines: self.grid_lines,
            overlay: land.and_then(|land| self.overlay.for_renderer(land.patches.side())),
            forest: (self.trees.planted.as_ref())
                .map(|planted| match planted {
                    Planted::Grown(trees) => trees.for_renderer(self.trees.style.depth_first),
                    Planted::Crude(trees) => trees.for_renderer(self.trees.style),
                })
                .map(|forest| Forest {
                    // Cards of two sizes only change at the right distance with this.
                    near_metres: if self.trees.near || forest.data.has_card_sizes() {
                        forest.near_metres
                    } else {
                        [0.0; 2]
                    },
                    wind: trees::wind(self.trees.wind, self.trees.seconds),
                    ..forest
                }),
            floor: (self.floor).for_renderer(trees::wind(self.trees.wind, self.trees.seconds)),
            shadows: self.shadows.for_renderer(),
        };
        if let Some(renderer) = &mut self.scene {
            renderer.draw(frame, &scene, &mut self.profiler);
        }
        self.profiler.draw_graph(frame, "");
        let patch = land.map(|land| {
            let position = self.camera.position();
            let unit = ground::unit_name(&land.patches, &position);
            (land.patches.at(&position), unit)
        });
        let mut jump_to = None;
        let mut plant = None;
        let mut estimate_deck = self.profiler.estimate_deck;
        self.debug_ui.draw(frame, &mut self.profiler, |context| {
            background_panel(context, &mut self.background);
            camera_panel(
                context,
                self.simulation.clock(),
                &mut self.camera,
                &mut self.resolution,
                &mut self.grid_lines,
            );
            ground_panel(context, patch, &mut self.overlay.shown);
            if let Some(land) = land {
                sites_panel(context, &land.sites, &mut jump_to);
                plant = trees_panel(context, &mut self.trees);
                floor_panel(context, &mut self.floor);
                shadows::panel(context, &mut self.shadows);
                if let Some(Planted::Grown(trees)) = &mut self.trees.planted {
                    leaves_panel(context, &mut self.trees.leaves, trees);
                }
            }
            budget_panel(context, &mut estimate_deck, &mut self.resolution);
        });
        self.profiler.estimate_deck = estimate_deck;
        if land.is_some() && self.trees.version == 0 {
            // The world begins with its forest.
            plant = Some(Choice::Grown(Layout::World));
        }
        if let (Some(choice), Some(land)) = (plant, land) {
            self.trees.version += 1;
            let (map, ground) = (land.map.clone(), land.patches.clone());
            let version = self.trees.version;
            let here = (self.camera.position(), self.camera.view().yaw);
            let grove = &mut self.trees.grove;
            let (around, yaw) = match choice {
                Choice::Grown(Layout::Grove { .. } | Layout::Twigs | Layout::Branches(_)) => {
                    *grove.place.get_or_insert(here)
                }
                _ => {
                    grove.place = None;
                    here
                }
            };
            let pool = jobs::background();
            self.trees.planting = Some(pool.start(move || match choice {
                Choice::Grown(layout) => {
                    let trees = Grown::plant(&map, &ground, &around, yaw, layout, version, pool);
                    Planted::Grown(Box::new(trees))
                }
                Choice::Crude => {
                    Planted::Crude(Box::new(StandIns::plant(&map, &around, version, pool)))
                }
            }));
        }
        if let Some(place) = jump_to {
            self.camera.jump_to(&place);
        }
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
    clock: Clock,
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
            ui.label("Click the scene to fly, Escape to stop.");
            ui.label("WASD: move. Mouse or arrow keys: look.");
            ui.label("Mouse wheel or - and =: speed.");
        });
}

/// Shows the ground maps, and what the ground below the camera is like.
fn ground_panel(context: &egui::Context, below: Option<(Patch, &str)>, shown: &mut Option<Layers>) {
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
fn sites_panel(context: &egui::Context, sites: &Sites, jump_to: &mut Option<Place>) {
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

/// Shows stones, logs and plants on the ground, or not.
fn floor_panel(context: &egui::Context, floor: &mut floor::Floor) {
    egui::Window::new("Forest floor")
        .default_pos([760.0, 30.0])
        .default_width(200.0)
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            let changed = (ui.checkbox(&mut floor.is_shown, "Stones, logs and plants")).changed();
            if changed {
                // Perhaps the file is there now.
                floor.error = None;
            }
            if let Some(error) = &floor.error {
                ui.label(format!("Can't read their file: {error}. Run this once:"));
                ui.monospace(floor::COMMAND);
            }
        });
}

/// Tells the panel for trees apart from others.
const TREES_PANEL: &str = "trees panel";

/// Chooses trees and how they are drawn. Returns what to plant, if anything.
fn trees_panel(context: &egui::Context, planted: &mut PlantedTrees) -> Option<Choice> {
    let mut plant = None;
    // The rest of the screen is for its title, and for what is above it.
    let tallest = (context.content_rect().height() - 110.0).max(100.0);
    egui::Window::new("Trees")
        .id(egui::Id::unique(TREES_PANEL))
        // To the right of the camera, where small screens have room too.
        .default_pos([760.0, 60.0])
        .default_size([165.0, tallest])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            // A bar that is there all the time, not only below the mouse.
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical()
                .max_height(tallest)
                .show(ui, |ui| {
                    if planted.planting.is_some() {
                        ui.label("Planting...");
                    } else {
                        if ui.button("The forest of the whole world").clicked() {
                            plant = Some(Choice::Grown(Layout::World));
                        }
                        ui.separator();
                        ui.label("All shapes of one species, in front of the camera");
                        for (number, (name, _)) in trees::SPECIES.iter().enumerate() {
                            if ui.button(*name).clicked() {
                                plant = Some(Choice::Grown(Layout::Row(number)));
                            }
                        }
                        ui.separator();
                        ui.label("Douglas-firs");
                        let choices = [
                            (
                                "Plant 200,000 around the camera",
                                Choice::Grown(Layout::Firs(STAND)),
                            ),
                            (
                                "Plant 2,000,000, a little sparser",
                                Choice::Grown(Layout::Firs(LARGE_STAND)),
                            ),
                            ("Plant 200,000 crude ones, to test the speed", Choice::Crude),
                        ];
                        for (name, choice) in choices {
                            if ui.button(name).clicked() {
                                plant = Some(choice);
                            }
                        }
                        if planted.planted.is_some() && ui.button("Remove them").clicked() {
                            planted.planted = None;
                        }
                    }
                    ui.separator();
                    if let Some(layout) = grove_controls(ui, planted) {
                        plant = Some(Choice::Grown(layout));
                    }
                    ui.separator();
                    ui.label("Wind");
                    ui.add(egui::Slider::new(&mut planted.wind, 0.0..=1.0));
                    ui.separator();
                    ui.label("How to draw leaves. Only crude trees have solid ones.");
                    for (style, name) in STYLES {
                        ui.radio_value(&mut planted.style, style, name);
                    }
                });
        });
    plant
}

/// Chooses the colours of leaves. Trees that are there change at once.
fn leaves_panel(context: &egui::Context, test: &mut LeafTest, trees: &mut Grown) {
    egui::Window::new("Leaf colours")
        // Below the ground maps, and above the vault sites.
        .default_pos([10.0, 246.0])
        .default_size([240.0, 30.0])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            let is_here = |species: usize| trees.leaf_averages[species].is_some();
            if !is_here(test.species) {
                test.species = (0..trees::SPECIES.len())
                    .find(|species| is_here(*species))
                    .unwrap_or(0);
            }
            egui::ComboBox::from_id_salt("species")
                .selected_text(trees::SPECIES[test.species].0)
                .show_ui(ui, |ui| {
                    for (number, (name, _)) in trees::SPECIES.iter().enumerate() {
                        if is_here(number) {
                            ui.selectable_value(&mut test.species, number, *name);
                        }
                    }
                });
            let Some(average) = trees.leaf_averages[test.species] else {
                ui.label("No leaves here.");
                return;
            };
            if leaf_controls(ui, &mut test.palette.0[test.species], average) {
                trees.color_leaves(&test.palette);
                test.message.clear();
            }
            ui.separator();
            if ui.button("Save all species").clicked() {
                test.message = match test.palette.save() {
                    Ok(()) => "Saved in assets/leaf_colors.txt".to_owned(),
                    Err(error) => format!("Not saved: {error}"),
                };
            }
            ui.label(&test.message);
        });
}

/// Returns whether anything changed. `average` is the colour in the pictures.
fn leaf_controls(ui: &mut egui::Ui, chosen: &mut Option<Leaves>, average: Color) -> bool {
    let before = *chosen;
    let mut leaves = before.unwrap_or(Leaves::plain(average));
    let old = leaves;
    let parts = [
        (&mut leaves.near_branch, "Near the branch"),
        (&mut leaves.tips, "At the tips"),
        (&mut leaves.top, "Treetop"),
    ];
    for (color, name) in parts {
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(color);
            ui.label(name);
            let [red, green, blue] = color;
            ui.monospace(format!("{red} {green} {blue}"));
        });
    }
    ui.add(
        egui::Slider::new(&mut leaves.top_percent, 0..=100)
            .suffix(" %")
            .text("treetop"),
    );
    if leaves != old {
        *chosen = Some(leaves);
    }
    if chosen.is_some() && ui.button("Back to the pictures' colour").clicked() {
        *chosen = None;
    }
    *chosen != before
}

/// Test trees around the camera. Returns what to plant, if anything.
fn grove_controls(ui: &mut egui::Ui, planted: &mut PlantedTrees) -> Option<Layout> {
    ui.checkbox(&mut planted.near, "Every twig up to 30 m away");
    let grove = &mut planted.grove;
    let mut layout = None;
    ui.add_enabled_ui(planted.planting.is_none(), |ui| {
        let now = ui.button("Douglas-firs around the camera").clicked();
        if now {
            grove.place = None;
        }
        let shade = ui.checkbox(&mut grove.shaded, "with C + D: rounder light, dark core");
        if now || (shade.changed() && grove.place.is_some()) {
            layout = Some(Layout::Grove {
                shaded: grove.shaded,
            });
        }
        if ui.button("Douglas-firs from twig cards").clicked() {
            grove.place = None;
            grove.twigs_are_missing = !std::path::Path::new(trees::TWIGS_FILE).is_file();
            if !grove.twigs_are_missing {
                layout = Some(Layout::Twigs);
            }
        }
        ui.horizontal(|ui| {
            let was = grove.lab_tree;
            egui::ComboBox::from_id_salt("lab tree")
                .selected_text(trees::LAB_TREES[was].0)
                .show_ui(ui, |ui| {
                    for (number, (name, _)) in trees::LAB_TREES.iter().enumerate() {
                        ui.selectable_value(&mut grove.lab_tree, number, *name);
                    }
                });
            if ui.button("from the tree lab").clicked() || grove.lab_tree != was {
                grove.place = None;
                let file = trees::lab_file(grove.lab_tree);
                grove.missing_branches = None;
                if std::path::Path::new(&file).is_file() {
                    layout = Some(Layout::Branches(grove.lab_tree));
                } else {
                    grove.missing_branches = Some(file);
                }
            }
        });
    });
    if let Some(file) = &grove.missing_branches {
        ui.label("Save this tree in the twig lab first, and put it here:");
        ui.monospace(file);
    }
    if grove.twigs_are_missing {
        ui.label("Save them in the twig lab, and then run this once:");
        ui.monospace(trees::TWIGS_COMMAND);
    }
    if let Some(Planted::Grown(trees)) = &mut planted.planted
        && let Some(change) = &mut trees.branch_change
    {
        ui.add(
            egui::Slider::new(&mut change.pixels, 50.0..=2000.0)
                .logarithmic(true)
                .text("pixels may appear"),
        );
        ui.label("Less is clearer, and takes longer.");
    }
    if layout.is_some() {
        grove.file_is_missing = grove.shaded && !std::path::Path::new(trees::SHADED_FILE).is_file();
    }
    if grove.file_is_missing {
        ui.label("Trees with C + D have to be made first. Run this once:");
        ui.monospace(trees::SHADED_COMMAND);
        return None;
    }
    layout
}

/// Switches the table of timings between this PC and an estimate.
fn budget_panel(context: &egui::Context, estimate: &mut bool, resolution: &mut Resolution) {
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

/// Where Android starts the app. It only has the benchmark so far.
// SAFETY: `android-activity`, which is part of winit, calls this once, by this
// name and with this argument. Nothing else in the app has the name.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: platform::AndroidApp) {
    platform::start_android(app);
    // The log has the reason too, if there is a log.
    if let Err(error) = benchmark::run() {
        println!("Something went wrong: {error}");
    }
}

/// Prints where a vault or its power station could stand, and stops. Needs no
/// window and no graphics card.
fn print_sites() -> Result<(), Error> {
    let pool = jobs::background();
    let map = world::make(pool);
    let maps = ground::make(&map, pool);
    println!("Best places for a vault and for its power station, best first.");
    println!("Only a shortlist: every one of these meets the requirements.");
    for site in sites::find(&map, &maps, pool).places() {
        println!("{}", site.describe());
    }
    Ok(())
}

/// Runs the game, or the benchmark if that was asked for.
pub fn run() -> Result<(), Error> {
    // Our own messages at `info`, everyone else's at `warn`. Set the RUST_LOG
    // environment variable to see more.
    let filter = env_logger::Env::default().default_filter_or("warn,platform=info,game=info");
    env_logger::Builder::from_env(filter).init();

    if let Some(argument) = std::env::args().nth(1) {
        match argument.as_str() {
            "--benchmark" => return benchmark::run(Kind::Ground),
            "--tree-benchmark" => return benchmark::run(Kind::Trees),
            "--shadow-benchmark" => return benchmark::run(Kind::Shadows),
            "--sites" => return print_sites(),
            _ => {
                return Err("the options are --benchmark, --tree-benchmark, \
                            --shadow-benchmark and --sites"
                    .into());
            }
        }
    }
    let program = std::env::current_exe().ok();
    if let Some(kind) = program.and_then(|program| benchmark::is_named_for_it(&program)) {
        return benchmark::run_and_wait(kind);
    }
    platform::run(
        WindowSettings {
            title: "understory",
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
        },
        &mut Game {
            world: World::start(),
            simulation: Simulation::default(),
            profiler: Profiler::new(Tier::Reference),
            debug_ui: DebugUi::default(),
            background: BACKGROUND,
            camera: FlyCamera::new(&PLACES[0]),
            resolution: Resolution::Window,
            grid_lines: false,
            overlay: MapOverlay::default(),
            trees: PlantedTrees::default(),
            floor: floor::Floor::default(),
            shadows: shadows::ShadowTest::default(),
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
    fn trees_keep_every_twig_up_to_30_metres_away() {
        assert!(PlantedTrees::default().near);
        assert_eq!(trees::NEAR_METRES, [30.0; 2]);
    }

    #[test]
    fn the_background_can_be_any_colour() {
        let LinearColor { r, g, b } = LinearColor::from_srgb(BACKGROUND);
        assert!([r, g, b].iter().all(|part| (0.0..=1.0).contains(part)));
    }

    #[test]
    fn the_trees_panel_fits_on_a_small_screen() {
        let context = egui::Context::default();
        let mut planted = PlantedTrees::default();
        let id = egui::Id::unique(TREES_PANEL);
        let size = egui::vec2(1280.0, 600.0);
        // It takes some frames to open and find its size.
        for frame in 0..30 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(f64::from(frame) * 0.1),
                ..Default::default()
            };
            let output = context.run_ui(input, |ui| {
                let context = ui.ctx();
                let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                    context,
                    id.with("collapsing"),
                    false,
                );
                if !state.is_open() {
                    let mut state = state;
                    state.set_open(true);
                    state.store(context);
                }
                trees_panel(context, &mut planted);
            });
            output.drop_without_applying_deltas();
        }
        let panel = context.memory(|memory| memory.area_rect(id)).unwrap();
        // Open, and all of it on the screen.
        assert!(panel.height() > 400.0, "{panel:?}");
        assert!(panel.top() >= 0.0 && panel.bottom() <= size.y, "{panel:?}");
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
