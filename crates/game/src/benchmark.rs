//! `--benchmark`: measures fixed views of a fixed world, writes a log and
//! closes. Everything is the same on every machine, so logs can be compared.

use std::{
    f32::consts::{FRAC_PI_2, FRAC_PI_4},
    fmt::Write,
    panic::{self, AssertUnwindSafe},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use ecs::WorldPosition;
use platform::{App, Error, Frame, FramePhase, Power, Setup, WindowSettings};
use profiler::{Profiler, Tier};
use render::{Camera, LinearColor, Resolution, Scene, SceneRenderer};
use sim::HeightMap;

use crate::{
    fly_camera::{EYE_HEIGHT, VERTICAL_FOV, WORLD_METRES},
    report::{Machine, Outcome, Report, Section},
    world::{self, World},
};

// Changing the world, views or times makes new logs impossible to compare with
// old ones. The log has the world's hash for that reason.
/// The hash of the heights on the reference PC.
const EXPECTED_HASH: u64 = 0x4507_94EF_35FD_ABA7;
/// The hash of the ground maps on the reference PC.
const EXPECTED_PATCHES_HASH: u64 = 0x23DF_276E_303A_C56B;
const SIZES: [[u32; 2]; 2] = [[1920, 1080], [960, 600]];
const WARM_UP: Duration = Duration::from_secs(3);
const MEASURE: Duration = Duration::from_secs(10);

const VIEW_NAMES: [&str; 3] = [
    "Top down over the whole terrain",
    "Eye level across the hills",
    "Eye level from the highest point",
];
const STEPS: usize = VIEW_NAMES.len() * SIZES.len();

/// The second view's place in metres: a slope with a view over many ridges.
const HILLS_VIEW: [i32; 2] = [5250, 5250];
/// High enough for the narrower side of the picture to show all of the world.
const TOP_DOWN_HEIGHT: f32 = 16_000.0;

/// The cameras, in the order of `VIEW_NAMES`.
fn views(map: &HeightMap) -> [Camera; 3] {
    let camera = |position, yaw, pitch| Camera {
        position,
        yaw,
        pitch,
        vertical_fov: VERTICAL_FOV,
    };
    let centre = WORLD_METRES / 2;
    let at_eye_level = |place: WorldPosition| place.at_height(map.height_at(&place) + EYE_HEIGHT);

    let [x, z] = HILLS_VIEW;
    let hills = at_eye_level(WorldPosition::from_metres(x, 0.0, z));
    let top = map.highest_point();
    // Towards the middle of the world, where there is most to see.
    let [east, _, south] = WorldPosition::from_metres(centre, 0.0, centre).relative_to(&top);
    [
        camera(
            WorldPosition::from_metres(centre, TOP_DOWN_HEIGHT, centre),
            0.0,
            -FRAC_PI_2,
        ),
        camera(hills, -3.0 * FRAC_PI_4, 0.0),
        camera(at_eye_level(top), (-east).atan2(-south), 0.0),
    ]
}

/// The key that stops the benchmark.
const CANCEL_KEY: &str = if cfg!(target_os = "android") {
    "BACK"
} else {
    "ESCAPE"
};

/// Which step the benchmark is at. A step is one view at one size.
#[derive(Default)]
struct Schedule {
    step: usize,
    /// When this step's warm-up began. `None` before its first frame.
    started: Option<Instant>,
    measuring: bool,
}

#[derive(Debug, PartialEq)]
enum Event {
    Nothing,
    /// The warm-up is over.
    Measure,
    /// This step has been measured, and the next one begins.
    Measured(usize),
}

impl Schedule {
    /// Call once per frame.
    fn advance(&mut self, now: Instant) -> Event {
        let passed = now - *self.started.get_or_insert(now);
        if !self.measuring && passed >= WARM_UP {
            self.measuring = true;
            // Counted from here, so that a slow frame at the end of the warm-up
            // doesn't shorten the measurement.
            self.started = Some(now - WARM_UP);
            Event::Measure
        } else if self.measuring && passed >= WARM_UP + MEASURE {
            let step = self.step;
            *self = Self {
                step: step + 1,
                ..Self::default()
            };
            Event::Measured(step)
        } else {
            Event::Nothing
        }
    }

    /// Starts the current step again. Returns false if it hadn't begun.
    fn restart(&mut self) -> bool {
        self.measuring = false;
        self.started.take().is_some()
    }

    fn is_finished(&self) -> bool {
        self.step == STEPS
    }

    fn seconds_left(&self, now: Instant) -> u64 {
        let passed = self.started.map_or(Duration::ZERO, |started| now - started);
        let left = (WARM_UP + MEASURE) * (STEPS - self.step) as u32;
        left.saturating_sub(passed).as_secs_f32().ceil() as u64
    }
}

/// The view and size of a step.
fn view_and_size(step: usize) -> (usize, [u32; 2]) {
    // `min`, because the last frame is drawn after the last step.
    let step = step.min(STEPS - 1);
    (step / SIZES.len(), SIZES[step % SIZES.len()])
}

struct Benchmark {
    profiler: Profiler,
    scene: Option<SceneRenderer>,
    world: World,
    views: Option<[Camera; 3]>,
    schedule: Schedule,
    power_before: Power,
    report: Report,
    /// The first time that saving the log failed.
    save_error: Option<std::io::Error>,
    /// Kept from frame to frame, so that filling it needs no new memory.
    message: String,
}

impl Benchmark {
    fn new(report: Report) -> Self {
        Self {
            profiler: Profiler::new(Tier::Reference),
            scene: None,
            world: World::start(),
            views: None,
            schedule: Schedule::default(),
            power_before: Power::Unknown,
            report,
            save_error: None,
            message: String::with_capacity(256),
        }
    }

    fn save(&mut self) {
        if let Err(error) = self.report.save() {
            self.save_error.get_or_insert(error);
        }
    }

    fn write_message(&mut self, now: Instant) {
        self.message.clear();
        // The font has no colon. Writing to a String never fails.
        let _ = if self.scene.as_ref().is_some_and(SceneRenderer::is_loaded) {
            let (view, [width, height]) = view_and_size(self.schedule.step);
            write!(
                self.message,
                "BENCHMARK {}/{STEPS} - {}\n{}\n{width} X {height}\n{} S LEFT - {CANCEL_KEY} CANCELS",
                self.schedule.step.min(STEPS - 1) + 1,
                if self.schedule.measuring {
                    "MEASURING"
                } else {
                    "WARMING UP"
                },
                VIEW_NAMES[view],
                self.schedule.seconds_left(now),
            )
        } else {
            write!(
                self.message,
                "BENCHMARK - MAKING THE WORLD\n{CANCEL_KEY} CANCELS"
            )
        };
    }
}

impl App for Benchmark {
    fn prepare(&mut self, setup: &Setup) {
        self.profiler.prepare(setup);
        self.scene = Some(SceneRenderer::new(setup, world::GROUND_SIDE));
    }

    fn update(&mut self, _seconds: f32) {
        let now = Instant::now();
        if self.views.is_none()
            && let Some(land) = self.world.land()
        {
            self.report.hash = Some([land.map.hash(), EXPECTED_HASH]);
            self.report.patches_hash = Some([land.patches.hash(), EXPECTED_PATCHES_HASH]);
            self.report.world_seconds = Some(land.seconds);
            self.views = Some(views(&land.map));
            self.save();
        }
        if self.scene.as_ref().is_some_and(SceneRenderer::is_loaded) && !self.schedule.is_finished()
        {
            match self.schedule.advance(now) {
                Event::Nothing => {}
                Event::Measure => {
                    self.power_before = platform::power();
                    self.profiler.start_recording();
                }
                Event::Measured(step) => {
                    let (view, size) = view_and_size(step);
                    self.report.sections.push(Section {
                        view: VIEW_NAMES[view],
                        size,
                        power: [self.power_before, platform::power()],
                        recording: self.profiler.stop_recording(),
                    });
                    self.save();
                }
            }
        }
        self.write_message(now);
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing();
        if self.report.machine.is_none() {
            self.report.tier = self.profiler.tier();
            self.report.machine = Some(Machine {
                gpu: frame.gpu.name.clone(),
                driver: format!("{} {}", frame.gpu.driver, frame.gpu.driver_info),
                backend: frame.gpu.backend.to_string(),
                window: [frame.width, frame.height],
                vsync: frame.vsync,
            });
            self.save();
        }
        let (view, [width, height]) = view_and_size(self.schedule.step);
        let scene = Scene {
            camera: self.views.map_or(EMPTY_VIEW, |views| views[view]),
            background: LinearColor::from_srgb(crate::BACKGROUND),
            resolution: Resolution::Fixed(width, height),
            // Not the window's shape, which depends on the screen.
            aspect: Some(width as f32 / height as f32),
            ground: self.world.land().map(world::for_renderer),
            grid_lines: false,
            overlay: None,
        };
        if let Some(renderer) = &mut self.scene {
            renderer.draw(frame, &scene, &mut self.profiler);
        }
        self.profiler.draw_graph(frame, &self.message);
        self.profiler.end_drawing(frame);
    }

    fn finished(&self) -> bool {
        self.schedule.is_finished() || self.save_error.is_some()
    }

    fn phase(&mut self, phase: FramePhase) {
        self.profiler.phase(phase);
        // Nothing gets drawn while the window is hidden, so what was measured
        // so far says little.
        if phase == FramePhase::Paused && self.schedule.restart() {
            self.report.interruptions += 1;
        }
    }
}

/// For the first frames, which have no ground yet.
const EMPTY_VIEW: Camera = Camera {
    position: WorldPosition::ORIGIN,
    yaw: 0.0,
    pitch: 0.0,
    vertical_fov: VERTICAL_FOV,
};

/// Whether the program's own name asks for the benchmark. That lets it be
/// started with a double-click where Windows doesn't allow a .bat file.
pub fn is_named_for_it(program: &Path) -> bool {
    program
        .file_stem()
        .is_some_and(|name| name.to_string_lossy().to_lowercase().contains("benchmark"))
}

/// Runs the benchmark and leaves its messages up. The text window of a program
/// started with a double-click disappears as soon as the program ends.
pub fn run_and_wait() -> Result<(), Error> {
    println!("Leave the computer alone until the picture closes. Escape cancels.");
    let result = run();
    if let Err(error) = &result {
        println!("Something went wrong: {error}");
    }
    println!("\nPress Enter to close this window.");
    // If there is no keyboard to read from, just close.
    let _ = std::io::stdin().read_line(&mut String::new());
    result
}

/// Runs the whole benchmark. Whatever happens, there is a log afterwards,
/// unless the log itself can't be written.
pub fn run() -> Result<(), Error> {
    let mut report = Report::new()?;
    // Before anything that could fail, or crash without a chance to say so.
    if let Err(error) = report.save() {
        // Windows can stop unknown programs from writing to folders such as
        // Documents and the desktop.
        println!("Can't write the log beside the program ({error}).");
        report.move_to(&std::env::temp_dir());
        report
            .save()
            .map_err(|error| format!("can't write the log anywhere: {error}"))?;
    }
    println!("Benchmark running. It takes about a minute and a half.");

    // A panic is how Rust stops after a mistake in the code. The first message
    // is the interesting one.
    let panic_message = Arc::new(Mutex::new(None));
    let for_hook = panic_message.clone();
    let print_panic = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        let message = panic.payload_as_str().unwrap_or("unknown panic").to_owned();
        if let Ok(mut first) = for_hook.lock() {
            first.get_or_insert(message);
        }
        print_panic(panic);
    }));

    let mut benchmark = Benchmark::new(report);
    let settings = WindowSettings {
        title: "understory benchmark",
        width: 1280,
        height: 720,
        resizable: false,
        vsync: false,
    };
    let result = panic::catch_unwind(AssertUnwindSafe(|| platform::run(settings, &mut benchmark)));

    let error = match result {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(error.to_string()),
        Err(_) => {
            let message = panic_message.lock().ok().and_then(|mut first| first.take());
            Some(message.unwrap_or("unknown panic".to_owned()))
        }
    };
    benchmark.report.outcome = match error {
        Some(error) => Outcome::Failed(error),
        None if benchmark.schedule.is_finished() => Outcome::Complete,
        None => Outcome::Cancelled,
    };
    benchmark
        .report
        .save()
        .map_err(|error| format!("can't write the log: {error}"))?;
    // Only on screen: the folder can contain the user's name.
    println!("Log saved: {}", benchmark.report.path().display());
    match benchmark.report.outcome {
        Outcome::Failed(error) => Err(error.into()),
        Outcome::Cancelled => {
            println!("Cancelled before the end.");
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use jobs::Pool;

    use super::*;
    use crate::{ground, world::WORLD_TILES};

    #[test]
    fn same_input_gives_the_hash_in_the_log() {
        let [a, b] = [1, 4].map(|threads| world::make(&Pool::new("test", threads)).hash());
        assert_eq!(a, b, "two runs on this machine");
        assert_eq!(a, EXPECTED_HASH, "this machine and the reference PC");
    }

    #[test]
    fn same_input_gives_the_ground_maps_hash_in_the_log() {
        let map = world::make(jobs::background());
        let [a, b] = [1, 4].map(|threads| ground::make(&map, &Pool::new("test", threads)).hash());
        assert_eq!(a, b, "two runs on this machine");
        assert_eq!(
            a, EXPECTED_PATCHES_HASH,
            "this machine and the reference PC"
        );
    }

    #[test]
    fn only_a_program_named_benchmark_starts_it_by_itself() {
        for name in ["understory-benchmark.exe", "Benchmark (1).exe"] {
            assert!(is_named_for_it(Path::new(name)), "{name}");
        }
        // The folder's name doesn't count.
        for name in ["understory.exe", "game", "benchmark/understory.exe"] {
            assert!(!is_named_for_it(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn views_are_above_the_ground_and_look_the_right_way() {
        let map = world::make(jobs::background());
        let [top_down, hills, highest] = views(&map);
        for eye_level in [hills, highest] {
            let above = eye_level.position.local()[1] - map.height_at(&eye_level.position);
            assert!((above - EYE_HEIGHT).abs() < 0.001);
        }
        assert_eq!(highest.position.local()[1], map.range()[1] + EYE_HEIGHT);
        // The middle of the world is straight ahead of the highest point.
        let centre = WorldPosition::from_metres(WORLD_METRES / 2, 0.0, WORLD_METRES / 2);
        let [x, _, z] = centre.relative_to(&highest.position);
        let forward = highest.axes().forward;
        let ahead = (x * forward[0] + z * forward[2]) / x.hypot(z);
        assert!(ahead > 0.999, "{ahead}");
        // Straight down, with half the world inside half the field of view.
        assert!(top_down.axes().forward[1] < -0.999);
        let half_seen = (TOP_DOWN_HEIGHT - map.range()[1]) * (VERTICAL_FOV / 2.0).tan();
        let farthest = WORLD_TILES as f32 * ecs::TILE_SIZE - WORLD_METRES as f32 / 2.0;
        assert!(half_seen > farthest, "{half_seen} < {farthest}");
    }

    #[test]
    fn every_view_is_measured_at_every_size_for_10_seconds() {
        let mut schedule = Schedule::default();
        let start = Instant::now();
        let mut measuring_since = None;
        let mut measured = Vec::new();
        for tenth in 0.. {
            let now = start + Duration::from_millis(tenth * 100);
            match schedule.advance(now) {
                Event::Nothing => {}
                Event::Measure => measuring_since = Some(now),
                Event::Measured(step) => {
                    assert_eq!(now - measuring_since.take().unwrap(), MEASURE);
                    measured.push(view_and_size(step));
                }
            }
            if schedule.is_finished() {
                break;
            }
        }
        let expected: Vec<_> = (0..3)
            .flat_map(|view| SIZES.map(|size| (view, size)))
            .collect();
        assert_eq!(measured, expected);
    }

    #[test]
    fn hiding_the_window_starts_the_step_again() {
        let mut schedule = Schedule::default();
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        assert!(!schedule.restart(), "nothing to start again");
        schedule.advance(at(0));
        assert_eq!(schedule.advance(at(3)), Event::Measure);
        assert!(schedule.restart());
        assert_eq!(schedule.advance(at(60)), Event::Nothing);
        assert_eq!(schedule.advance(at(63)), Event::Measure);
        assert_eq!(schedule.advance(at(73)), Event::Measured(0));
        assert_eq!(schedule.seconds_left(at(73)), 13 * (STEPS as u64 - 1));
    }
}
