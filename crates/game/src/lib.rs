//! Everything specific to this game.

mod benchmark;
mod compare;
mod crowded;
mod damp;
mod exposure;
mod floor;
mod fly_camera;
mod forest;
mod ground;
mod leaf_colors;
mod litter;
mod low_plants;
mod low_trees;
mod menu;
mod mist;
mod package;
mod panels;
mod parity;
mod png;
mod random;
mod report;
mod shadows;
mod sites;
mod stand_ins;
mod suite;
mod tree_panel;
mod trees;
mod undergrowth;
mod world;

pub use floor::lab_ground::{
    FILES as LAB_GROUND_FILES, LAB_STICKS, LAB_WOODS, SHOWS as LAB_SHOWS, Wood,
};
/// For the baker, so that it wears down the same rock that the game shows.
pub use floor::{
    BUMPY, LEDGES, LOG_METRES, LOG_PIECES, LOG_TOPS, LOW_TALLEST, MOSS, MOUND_TRUNKS, WOOD_METRES,
    kind as floor_kind,
};
pub use ground::{bedrock, units};
/// For the baker too.
pub use random::Random;
pub use trees::shared_models;

use debug_ui::DebugUi;
use jobs::Task;
use platform::{App, Error, Frame, FramePhase, Setup, Window, WindowEvent, WindowSettings};
use profiler::{Profiler, Tier};
use render::{LinearColor, Overlay, Resolution, Scene, SceneRenderer};
use sim::Simulation;

use benchmark::Kind;
use fly_camera::FlyCamera;
use ground::Layers;
use tree_panel::PlantedTrees;
use trees::Layout;
use world::{PLACES, World};

/// This crate's name, filled in by Cargo at compile time.
const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// The sky, and what distant hills fade to: red, green and blue from 0 to 255, as
/// in a colour picker. Here a light blue.
const BACKGROUND: [u8; 3] = [166, 184, 208];

struct Game {
    world: World,
    simulation: Simulation,
    profiler: Profiler,
    debug_ui: DebugUi,
    /// Which part of the menu is open.
    tab: menu::Tab,
    /// Changed by the menu.
    background: [u8; 3],
    camera: FlyCamera,
    /// Changed by the menu.
    resolution: Resolution,
    /// Changed by the menu.
    grid_lines: bool,
    /// Whether edges are smoothed. Changed by the menu.
    smooth: bool,
    overlay: MapOverlay,
    trees: PlantedTrees,
    floor: floor::Floor,
    shadows: shadows::ShadowTest,
    mist: mist::MistTest,
    exposure: exposure::ExposureTest,
    /// Created before the first frame.
    scene: Option<SceneRenderer>,
}

/// A ground map shown as colours on the ground.
#[derive(Default)]
struct MapOverlay {
    /// Changed by the menu.
    shown: Option<Layers>,
    /// What `colors` were made for.
    made: Option<Layers>,
    /// Makes the next ones.
    task: Option<Task<(Layers, Vec<[u8; 4]>)>>,
    colors: Vec<[u8; 4]>,
    version: u32,
}

impl MapOverlay {
    /// Makes the colours if another map was chosen.
    fn update(&mut self, land: &world::Land) {
        if let Some((made, colors)) = self.task.as_mut().and_then(Task::take) {
            self.task = None;
            (self.made, self.colors) = (Some(made), colors);
            self.version += 1;
        }
        if let Some(shown) = self.shown
            && self.made != self.shown
            && self.task.is_none()
        {
            let (map, patches) = (land.map.clone(), land.patches.clone());
            let undergrowth = land.undergrowth.clone();
            let pool = jobs::background();
            self.task = Some(pool.start(move || {
                let colors = ground::colors(shown, &map, &patches, &undergrowth, pool);
                (shown, colors)
            }));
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

impl App for Game {
    fn prepare(&mut self, setup: &Setup) {
        self.profiler.prepare(setup);
        self.debug_ui.prepare(setup);
        self.scene = Some(SceneRenderer::new(setup, world::GROUND_SIDE));
    }

    fn update(&mut self, seconds: f32) {
        self.simulation.advance(seconds);
        self.camera.update(seconds);
        self.trees.update(seconds);
        if let Some(land) = self.world.land() {
            self.camera.stay_in_world(|place| land.map.height_at(place));
            self.overlay.update(land);
            let camera = self.camera.position();
            let pool = jobs::background();
            (self.floor).update(land, &camera, pool);
            self.trees.follow(land, &camera);
        }
        self.shadows.follow(self.trees.quality);
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing();
        let land = self.world.land();
        let forest = self.trees.for_renderer();
        let scene = Scene {
            camera: self.camera.view(),
            background: LinearColor::from_srgb(self.background),
            resolution: self.resolution,
            aspect: None,
            ground: land.map(world::for_renderer),
            grid_lines: self.grid_lines,
            smooth: self.smooth,
            overlay: land.and_then(|land| self.overlay.for_renderer(land.patches.side())),
            undergrowth: (forest.as_ref()).and_then(|forest| self.trees.undergrowth(forest)),
            forest,
            floor: (self.floor).for_renderer(self.trees.wind()),
            // It would hide the colours.
            blanket: (self.floor.blanket()).filter(|_| self.overlay.shown.is_none()),
            mosaic: self.floor.mosaic(),
            shadows: self.shadows.for_renderer(),
            mist: self.mist.for_renderer(),
            exposure: self.exposure.for_renderer(),
            skip_hidden: true,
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
        let mut wanted = menu::Wanted::default();
        let mut estimate_deck = self.profiler.estimate_deck;
        let mut settings = menu::Settings {
            trees: &mut self.trees,
            floor: &mut self.floor,
            shadows: &mut self.shadows,
            mist: &mut self.mist,
            exposure: &mut self.exposure,
            background: &mut self.background,
            resolution: &mut self.resolution,
            smooth: &mut self.smooth,
            estimate_deck: &mut estimate_deck,
            camera: &mut self.camera,
            overlay: &mut self.overlay.shown,
            grid_lines: &mut self.grid_lines,
            clock: self.simulation.clock(),
            below: patch,
            sites: land.map(|land| &land.sites),
        };
        self.debug_ui.draw(frame, &mut self.profiler, |context| {
            menu::show(context, &mut self.tab, &mut settings, &mut wanted);
        });
        self.profiler.estimate_deck = estimate_deck;
        if land.is_some() && self.trees.is_new() {
            // The world begins with its forest.
            wanted.plant = Some(Layout::World);
        }
        if let (Some(layout), Some(land)) = (wanted.plant, land) {
            let here = (self.camera.position(), self.camera.view().yaw);
            self.trees.plant(layout, land, here);
        }
        if let Some(place) = wanted.jump_to {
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

/// Where Android starts the app. It only has the benchmark so far.
// SAFETY: `android-activity`, which is part of winit, calls this once, by this
// name and with this argument. Nothing else in the app has the name.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: platform::AndroidApp) {
    platform::start_android(app);
    // The log has the reason too, if there is a log.
    if let Err(error) = benchmark::run(Kind::Ground) {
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

/// For `--pack`: the game itself instead of a benchmark.
const GAME_OPTION: &str = "--game";

/// What a program needs that starts with this option: see `Kind::files`.
fn files_for(option: &str) -> Option<Vec<String>> {
    match option {
        // The benchmark that shows what the game shows.
        GAME_OPTION => Some(Kind::Quality.files()),
        suite::OPTION => Some(suite::files()),
        _ => Kind::from_option(option).map(Kind::files),
    }
}

/// Makes one program of the game or a benchmark and its files, which starts it when it is
/// opened: `--pack <option> <new program>`.
fn pack() -> Result<(), Error> {
    let mut arguments = std::env::args().skip(2);
    let (Some(option), Some(to)) = (arguments.next(), arguments.next()) else {
        return Err(
            "--pack needs --game or the option of a benchmark, and a name for the new program"
                .into(),
        );
    };
    let files = files_for(&option).ok_or("there is no such benchmark")?;
    let files: Vec<_> = (files.into_iter())
        .map(|name| {
            let path = trees::experiment(&name);
            (name, path)
        })
        .collect();
    package::write(&std::env::current_exe()?, to.as_ref(), &option, &files)?;
    Ok(())
}

/// Whether an option only says what the ground looks like, so that the game itself starts.
fn is_for_ground(option: &str) -> bool {
    option == floor::lab_ground::OPTION
}

/// Runs the game, or the benchmark if that was asked for.
pub fn run() -> Result<(), Error> {
    // Our own messages at `info`, everyone else's at `warn`. Set the RUST_LOG
    // environment variable to see more.
    let filter = env_logger::Env::default().default_filter_or("warn,platform=info,game=info");
    env_logger::Builder::from_env(filter).init();

    let first = std::env::args().nth(1);
    if let Some(argument) = first.filter(|option| !is_for_ground(option)) {
        if let Some(kind) = Kind::from_option(&argument) {
            return benchmark::run(kind);
        }
        match argument.as_str() {
            "--sites" => return print_sites(),
            "--pack" => return pack(),
            "--parity-test" => return parity::run(),
            suite::OPTION => return suite::run(),
            _ => {
                return Err("the options are --benchmark, --tree-benchmark, \
                            --shadow-benchmark, --branch-benchmark, --quality-benchmark, \
                            --laptop-test, --parity-test, \
                            --sites and --pack, and --lab-ground alone or after a test"
                    .into());
            }
        }
    }
    let package = package::own().filter(|package| package.option != GAME_OPTION);
    if let Some(package) = package {
        if package.option == suite::OPTION {
            return benchmark::run_and_wait(suite::run);
        }
        let kind = Kind::from_option(&package.option).ok_or("the program was packed wrongly")?;
        return benchmark::run_and_wait(|| benchmark::run(kind));
    }
    let program = std::env::current_exe().ok();
    if let Some(kind) = program.and_then(|program| benchmark::is_named_for_it(&program)) {
        return benchmark::run_and_wait(|| benchmark::run(kind));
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
            tab: menu::Tab::default(),
            background: BACKGROUND,
            camera: FlyCamera::new(&PLACES[0]),
            resolution: panels::USUAL_RESOLUTION,
            grid_lines: false,
            smooth: true,
            overlay: MapOverlay::default(),
            trees: PlantedTrees::default(),
            floor: floor::Floor::from_options(),
            shadows: shadows::ShadowTest::default(),
            mist: mist::MistTest::default(),
            exposure: exposure::ExposureTest::default(),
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
    fn a_packed_game_carries_all_the_files_it_reads() {
        let files = files_for(GAME_OPTION).unwrap();
        for file in std::iter::once(floor::FILE).chain(trees::twig_files()) {
            assert!(files.iter().any(|own| own == file), "{file}");
        }
        // It must not start a benchmark.
        assert_eq!(Kind::from_option(GAME_OPTION), None);
        assert_eq!(files_for("--something"), None);
    }

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "game");
    }

    #[test]
    fn the_background_can_be_any_colour() {
        let LinearColor { r, g, b } = LinearColor::from_srgb(BACKGROUND);
        assert!([r, g, b].iter().all(|part| (0.0..=1.0).contains(part)));
    }
}
