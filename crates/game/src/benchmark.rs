//! `--benchmark`: measures fixed views of a fixed world, writes a log and
//! closes. Everything is the same on every machine, so logs can be compared.
//!
//! `--tree-benchmark` does the same with 200,000 trees, drawn in several
//! ways, to find out which is fastest.
//!
//! `--shadow-benchmark` measures the forest with everything on its floor, and a dense stand
//! of firs, with every kind of shadows. Its files aren't part of the program yet: see
//! `trees::experiment`.
//!
//! `--branch-benchmark` compares models of the forest with shared branches to the same
//! ones as they are in the forest, close to a tree. It also needs files.
//!
//! `--quality-benchmark` measures the forest as the game draws it: every quality with its own
//! shadows. It needs the same files. All five in a row are `--laptop-test`: see suite.rs.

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
use render::{Camera, Exposure, Forest, LinearColor, Resolution, Scene, SceneRenderer, Tree};
use sim::HeightMap;

use crate::{
    floor::{self, Floor},
    fly_camera::{EYE_HEIGHT, VERTICAL_FOV, WORLD_METRES},
    ground_pictures, mist, package,
    report::{Machine, Memory, Outcome, Report, Section},
    shadows,
    stand_ins::{STAND, STYLES, StandIns, Style},
    trees::{self, Grown, Layout, Quality},
    world::{self, World},
};

// Changing the world, views or times makes new logs impossible to compare with
// old ones. The log has the world's hash for that reason.
/// The hash of the heights on the reference PC.
const EXPECTED_HASH: u64 = 0x4DB8_D785_F08A_D1F7;
/// The hash of the ground maps on the reference PC.
const EXPECTED_PATCHES_HASH: u64 = 0x7CDA_5863_5E2A_9D83;
const SIZES: [[u32; 2]; 2] = [[1920, 1080], [960, 600]];
const WARM_UP: Duration = Duration::from_secs(3);
const MEASURE: Duration = Duration::from_secs(10);

const VIEW_NAMES: [&str; 3] = [
    "Top down over the whole terrain",
    "Eye level across the hills",
    "Eye level from the highest point",
];

/// The views of the tree benchmark, both from the middle of the forest.
const TREE_VIEW_NAMES: [&str; 2] = ["Inside the forest", "Over the treetops"];
/// Metres above the ground: higher than the tallest tree next to the camera.
const TREETOPS_HEIGHT: f32 = 75.0;

/// What to measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ground,
    Trees,
    Shadows,
    Branches,
    Quality,
}

impl Kind {
    pub const OPTIONS: [(&str, Self); 5] = [
        ("--benchmark", Self::Ground),
        ("--tree-benchmark", Self::Trees),
        ("--shadow-benchmark", Self::Shadows),
        ("--branch-benchmark", Self::Branches),
        ("--quality-benchmark", Self::Quality),
    ];

    /// The benchmark that an option of the program starts.
    pub fn from_option(option: &str) -> Option<Self> {
        let mut options = Self::OPTIONS.into_iter();
        options.find_map(|(own, kind)| (own == option).then_some(kind))
    }

    /// The option that starts it.
    pub fn option(self) -> &'static str {
        let mut options = Self::OPTIONS.into_iter();
        let own = options.find(|(_, kind)| *kind == self);
        own.map_or("", |(option, _)| option)
    }

    /// What it needs that isn't part of the game yet: see `trees::read_experiment`.
    pub fn files(self) -> Vec<String> {
        match self {
            Self::Ground => Vec::new(),
            Self::Shadows | Self::Quality => (std::iter::once(floor::FILE)
                .chain(trees::twig_files()))
            .map(str::to_owned)
            .collect(),
            Self::Trees | Self::Branches => trees::twig_files().map(str::to_owned).into(),
        }
    }

    /// How long to wait before every view, and how long to measure it.
    fn times(self) -> [Duration; 2] {
        match self {
            // Slow PCs draw few frames in a moment, and take longer to get up to speed.
            Kind::Branches | Kind::Shadows | Kind::Quality if package::own().is_some() => {
                [WARM_UP, Duration::from_secs(4)]
            }
            // Many views, to run again after every change.
            Kind::Branches | Kind::Shadows | Kind::Quality => {
                [Duration::from_millis(1000), Duration::from_millis(1500)]
            }
            _ => [WARM_UP, MEASURE],
        }
    }
}

/// One view at one size, drawn in one way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    name: &'static str,
    /// Its number in `Benchmark::views`.
    view: usize,
    /// `None` for the size that this machine's budgets are for.
    size: Option<[u32; 2]>,
    /// How trees are drawn, with its name. `None` for no trees.
    trees: Option<(Way, &'static str)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Crude(Style),
    Firs {
        depth_first: bool,
    },
    /// All species in the whole world.
    World,
    /// The same with shadows: which number in `shadows::WAYS`.
    Shaded(usize),
    /// The same, together with the forest floor.
    WithFloor(usize),
    /// A dense stand of 18 m firs, with shadows.
    Dense(usize),
    /// The same as one of the last two, with mist and shafts of light.
    WithMist {
        shadows: usize,
        is_dense: bool,
    },
    /// The real forest as in the game: a quality with its own shadows, and whether the floor
    /// is there too.
    Game {
        quality: Quality,
        has_floor: bool,
    },
    /// One of the `STANDS` with soft shadows, and which of the `WAYS`.
    Model(usize, usize),
}

const GROWN_WAYS: [(Way, &str); 8] = [
    (Way::Firs { depth_first: false }, "Douglas-firs"),
    (
        Way::Firs { depth_first: true },
        "Douglas-firs - depth first",
    ),
    (Way::World, "the whole forest"),
    (Way::Shaded(1), "the whole forest - fast shadows"),
    (Way::Shaded(2), "the whole forest - sharp shadows"),
    (Way::Shaded(3), "the whole forest - soft shadows"),
    (Way::Shaded(4), "the whole forest - real sun shadows"),
    (Way::Shaded(5), "the whole forest - slow shadows"),
];

fn steps(kind: Kind) -> Vec<Step> {
    let ground = VIEW_NAMES.iter().enumerate().flat_map(|(view, name)| {
        SIZES.map(|size| Step {
            name,
            view,
            size: Some(size),
            trees: None,
        })
    });
    let trees = TREE_VIEW_NAMES.iter().enumerate().flat_map(|(view, name)| {
        let crude = STYLES.map(|(style, name)| (Way::Crude(style), name));
        crude.into_iter().chain(GROWN_WAYS).map(move |way| Step {
            name,
            view,
            size: None,
            trees: Some(way),
        })
    });
    match kind {
        Kind::Ground => ground.collect(),
        Kind::Trees => trees.collect(),
        Kind::Shadows => shadow_steps(),
        Kind::Branches => branch_steps(),
        Kind::Quality => quality_steps(),
    }
}

/// How far the nearest trunk is in the branch benchmark, in metres. The last view is
/// from outside.
const TRUNK_VIEWS: [(f32, &str); 3] = [
    (6.0, "6 m from a trunk"),
    (1.3, "1.3 m from a trunk"),
    (0.6, "0.6 m from a trunk"),
];
/// Instead of the first of those in the stand of all sizes, where the hill hides the crowns.
const CROWNS_VIEW: &str = "looking up into the crowns";
const CROWNS_PITCH: f32 = 0.9;
const OUTSIDE_VIEW: &str = "outside - 20 m from a trunk";
/// Which of `trees::MODELS` get measured, and last all of them together.
const STANDS: [Option<usize>; 3] = [Some(0), Some(1), None];
/// Ways to draw each of the `STANDS`, and which of the `PLANTED` each needs.
const WAYS: [([&str; STANDS.len()], usize, Option<Quality>); 4] = [
    (["5 m fir now", "18 m fir now", "all sizes now"], 0, None),
    (
        ["5 m fir - best", "18 m fir - best", "all sizes - best"],
        1,
        Some(Quality::Best),
    ),
    (
        [
            "5 m fir - better",
            "18 m fir - better",
            "all sizes - better",
        ],
        1,
        Some(Quality::Better),
    ),
    (
        [
            "5 m fir - potato",
            "18 m fir - potato",
            "all sizes - potato",
        ],
        1,
        Some(Quality::Potato),
    ),
];
const PLANTED: [fn(Option<usize>) -> Layout; 2] = [Layout::Unshared, Layout::LabTwigs];
const SOFT_SHADOWS: usize = 3;

/// One forest after the other, because planting takes a moment.
fn branch_steps() -> Vec<Step> {
    let ways = (0..STANDS.len()).flat_map(|stand| {
        (0..WAYS.len()).map(move |way| (stand, (Way::Model(stand, way), WAYS[way].0[stand])))
    });
    let steps = ways.flat_map(|(stand, way)| {
        let names = TRUNK_VIEWS.iter().map(|(_, name)| *name);
        let views = names.chain([OUTSIDE_VIEW]).enumerate();
        // Trees of all sizes stand in other places than those of one size.
        let first = if STANDS[stand].is_some() {
            0
        } else {
            TRUNK_VIEWS.len() + 1
        };
        views.map(move |(view, name)| Step {
            name: if first + view == TRUNK_VIEWS.len() + 1 {
                CROWNS_VIEW
            } else {
                name
            },
            view: first + view,
            size: None,
            trees: Some(way),
        })
    });
    steps.collect()
}

/// What to call the numbers in `shadows::WAYS` in the log.
pub const SHADED: [&str; shadows::WAYS.len()] = [
    "no shadows",
    "fast shadows",
    "sharp shadows",
    "soft shadows",
    "real sun shadows",
    "slow shadows",
];

/// Which of those are also measured with mist.
const MISTY: [(usize, &str); 2] = [(3, "soft shadows and mist"), (5, "slow shadows and mist")];

/// Views of the shadow benchmark. The last one has other trees.
const SHADOW_VIEW_NAMES: [&str; 4] = ["Young firs", "Low forest", "Beside a stream", "Dense firs"];
/// Their places in metres, and where they look: yaw and pitch.
const SHADOW_VIEWS: [([f32; 2], [f32; 2]); 3] = [
    // The densest young stand on the map: 45 living Douglas-firs within 12 m.
    ([7483.0, 6653.0], [-3.116, 0.0]),
    ([7208.0, 8312.0], [1.898, -0.32]),
    ([6968.0, 8360.0], [-0.061, -0.108]),
];

/// Which of `trees::MODELS` stands there.
const DENSE: Option<usize> = Some(1);

fn shadow_steps() -> Vec<Step> {
    let last = SHADOW_VIEW_NAMES.len() - 1;
    let views = SHADOW_VIEW_NAMES.iter().enumerate();
    let steps = views.flat_map(|(view, name)| {
        let bare = (view < last).then_some((Way::World, "nothing on the floor, no shadows"));
        let shaded = SHADED.iter().enumerate().map(move |(number, name)| {
            let way = if view < last {
                Way::WithFloor(number)
            } else {
                Way::Dense(number)
            };
            (way, *name)
        });
        let is_dense = view == last;
        let misty = MISTY.map(|(shadows, name)| (Way::WithMist { shadows, is_dense }, name));
        let ways = bare.into_iter().chain(shaded).chain(misty);
        ways.map(move |way| Step {
            name,
            view,
            size: None,
            trees: Some(way),
        })
    });
    steps.collect()
}

/// Views of the quality benchmark: those of the shadow benchmark in the real forest, and a
/// young western hemlock 3.5 m ahead. After each name comes its number in `Benchmark::views`.
const QUALITY_VIEWS: [(&str, usize); 4] = [
    (SHADOW_VIEW_NAMES[0], 0),
    (SHADOW_VIEW_NAMES[1], 1),
    (SHADOW_VIEW_NAMES[2], 2),
    ("Young hemlock", SHADOW_VIEW_NAMES.len()),
];
/// Like one of the `SHADOW_VIEWS`.
const HEMLOCK_VIEW: ([f32; 2], [f32; 2]) = ([6937.625, 6632.6875], [0.0, 0.05]);

fn quality_steps() -> Vec<Step> {
    let game = |quality, has_floor| Way::Game { quality, has_floor };
    // The last one is as many pixels as a Steam Deck has without upscaling.
    let ways = [
        (game(Quality::Potato, true), "potato", None),
        (
            game(Quality::Potato, false),
            "potato, nothing on the floor",
            None,
        ),
        (game(Quality::Better, true), "better", None),
        (game(Quality::Best, true), "best", None),
        (game(Quality::Potato, true), "potato", Some([1280, 800])),
    ];
    let steps = QUALITY_VIEWS.iter().flat_map(|(name, view)| {
        ways.map(|(way, way_name, size)| Step {
            name,
            view: *view,
            size,
            trees: Some((way, way_name)),
        })
    });
    steps.collect()
}

/// The cameras of the shadow benchmark, and where the dense stand is.
fn shadow_views(map: &HeightMap) -> (Vec<Camera>, WorldPosition) {
    let mut cameras: Vec<Camera> = (SHADOW_VIEWS.iter())
        .map(|view| forest_view(map, *view))
        .collect();
    let (camera, stand) = trunk_view(map, DENSE, 6.0);
    cameras.push(camera);
    (cameras, stand)
}

/// At eye level, where one of the `SHADOW_VIEWS` says.
fn forest_view(map: &HeightMap, ([x, z], [yaw, pitch]): ([f32; 2], [f32; 2])) -> Camera {
    let place = WorldPosition::from_metres(0, 0.0, 0).translated([x, 0.0, z]);
    Camera {
        position: place.at_height(map.height_at(&place) + EYE_HEIGHT),
        yaw,
        pitch,
        vertical_fov: VERTICAL_FOV,
    }
}

/// The trees to look at in the branch benchmark. Of trees of all sizes, saplings: only
/// those have branches at eye level.
fn small_trees(map: &HeightMap, stand: &WorldPosition, one_of: Option<usize>) -> Vec<Tree> {
    let mut trees = trees::stand_of(map, stand, one_of, |model| model as u8);
    if one_of.is_none() {
        trees.retain(|tree| tree.model == 0);
    }
    trees
}

/// So many metres from the nearest trunk of a stand, on the open side, and looking at it.
/// Also where to plant the stand: see `trees::stand_of`.
pub fn trunk_view(map: &HeightMap, one_of: Option<usize>, away: f32) -> (Camera, WorldPosition) {
    let [x, z] = HILLS_VIEW;
    let stand = WorldPosition::from_metres(x, 0.0, z);
    let nearest = (small_trees(map, &stand, one_of).iter())
        .map(|tree| [tree.at[0] - x as f32, tree.at[1] - z as f32])
        .min_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])))
        .unwrap_or([0.0, -10.0]);
    let part = 1.0 - away / nearest[0].hypot(nearest[1]);
    let place = stand.translated([nearest[0] * part, 0.0, nearest[1] * part]);
    let camera = Camera {
        position: place.at_height(map.height_at(&place) + EYE_HEIGHT),
        yaw: (-nearest[0]).atan2(-nearest[1]),
        pitch: 0.0,
        vertical_fov: VERTICAL_FOV,
    };
    (camera, stand)
}

/// 20 m from the edge of a grove, with it in the free part of the picture.
fn outside_view(map: &HeightMap, stand: &WorldPosition) -> Camera {
    let place = stand.translated([0.0, 0.0, 80.0]);
    Camera {
        position: place.at_height(map.height_at(&place) + EYE_HEIGHT),
        yaw: -0.45,
        pitch: 0.15,
        vertical_fov: VERTICAL_FOV,
    }
}

/// The second view's place in metres: a slope with a view over many ridges.
pub const HILLS_VIEW: [i32; 2] = [5250, 5250];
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

/// The cameras of the tree benchmark, in the order of `TREE_VIEW_NAMES`.
fn tree_views(map: &HeightMap) -> [Camera; 2] {
    let [_, hills, _] = views(map);
    let above = map.height_at(&hills.position) + TREETOPS_HEIGHT;
    let treetops = Camera {
        position: hills.position.at_height(above),
        pitch: -0.15,
        ..hills
    };
    [hills, treetops]
}

/// The key that stops the benchmark.
const CANCEL_KEY: &str = if cfg!(target_os = "android") {
    "BACK"
} else {
    "ESCAPE"
};

/// Which step the benchmark is at.
struct Schedule {
    /// How many there are.
    steps: usize,
    step: usize,
    /// When this step's warm-up began. `None` before its first frame.
    started: Option<Instant>,
    measuring: bool,
    /// See `Kind::times`.
    times: [Duration; 2],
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
    fn new(steps: usize, times: [Duration; 2]) -> Self {
        Self {
            times,
            steps,
            step: 0,
            started: None,
            measuring: false,
        }
    }

    /// Call once per frame.
    fn advance(&mut self, now: Instant) -> Event {
        let passed = now - *self.started.get_or_insert(now);
        let [warm_up, measure] = self.times;
        if !self.measuring && passed >= warm_up {
            self.measuring = true;
            // Counted from here, so that a slow frame at the end of the warm-up
            // doesn't shorten the measurement.
            self.started = Some(now - warm_up);
            Event::Measure
        } else if self.measuring && passed >= warm_up + measure {
            let step = self.step;
            *self = Self {
                step: step + 1,
                ..Self::new(self.steps, self.times)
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

    /// Whether the second half of a warm-up has begun. All that a step needs is there by then.
    fn is_half_warm(&self, now: Instant) -> bool {
        let half = self.times[0] / 2;
        !self.measuring && (self.started).is_some_and(|started| now - started >= half)
    }

    fn is_finished(&self) -> bool {
        self.step == self.steps
    }

    fn seconds_left(&self, now: Instant) -> u64 {
        let passed = self.started.map_or(Duration::ZERO, |started| now - started);
        let left = (self.times[0] + self.times[1]) * (self.steps - self.step) as u32;
        left.saturating_sub(passed).as_secs_f32().ceil() as u64
    }
}

struct Benchmark {
    profiler: Profiler,
    scene: Option<SceneRenderer>,
    world: World,
    steps: Vec<Step>,
    /// Empty until the world has been made.
    views: Vec<Camera>,
    /// Planted once the world has been made, for the tree benchmark.
    trees: Option<(StandIns, Grown, Grown)>,
    /// The forest and the dense stand, for the shadow and quality benchmarks.
    forests: Option<[Grown; 2]>,
    /// For the branch benchmark, every one of the `PLANTED` for every model.
    models: Vec<[Grown; PLANTED.len()]>,
    /// Only for the shadow and quality benchmarks.
    floor: Floor,
    ground_pictures: ground_pictures::Making,
    schedule: Schedule,
    power_before: Power,
    /// Of the current step, once everything is on the GPU.
    memory: Option<Memory>,
    report: Report,
    /// How long the wind has blown.
    seconds: f64,
    /// The first time that saving the log failed.
    save_error: Option<std::io::Error>,
    /// Kept from frame to frame, so that filling it needs no new memory.
    message: String,
}

/// Whether everything on the forest floor is shown.
fn has_floor(way: &Way) -> bool {
    matches!(
        way,
        Way::WithFloor(_)
            | Way::WithMist {
                is_dense: false,
                ..
            }
            | Way::Game {
                has_floor: true,
                ..
            }
    )
}

impl Benchmark {
    fn new(kind: Kind, report: Report) -> Self {
        let steps = steps(kind);
        let mut floor = Floor::from_options();
        floor.is_shown = matches!(kind, Kind::Shadows | Kind::Quality);
        Self {
            profiler: Profiler::new(Tier::Reference),
            scene: None,
            world: World::start(),
            views: Vec::new(),
            trees: None,
            forests: None,
            models: Vec::new(),
            floor,
            ground_pictures: ground_pictures::Making::start(),
            schedule: Schedule::new(steps.len(), kind.times()),
            steps,
            power_before: Power::Unknown,
            memory: None,
            report,
            save_error: None,
            seconds: 0.0,
            message: String::with_capacity(256),
        }
    }

    fn save(&mut self) {
        if let Err(error) = self.report.save() {
            self.save_error.get_or_insert(error);
        }
    }

    /// The current step, or the last one if it is over.
    fn step(&self) -> &Step {
        &self.steps[self.schedule.step.min(self.steps.len() - 1)]
    }

    fn size(&self, step: &Step) -> [u32; 2] {
        step.size.unwrap_or(self.profiler.tier().picture_size())
    }

    fn write_message(&mut self, now: Instant) {
        self.message.clear();
        // The font has no colon. Writing to a String never fails.
        let _ = if self.scene.as_ref().is_some_and(SceneRenderer::is_loaded) {
            let (step, steps) = (*self.step(), self.steps.len());
            let [width, height] = self.size(&step);
            let style = step.trees.map_or("NO TREES", |(_, name)| name);
            write!(
                self.message,
                "BENCHMARK {}/{steps} - {}\n{}\n{style}\n{width} X {height}\n{} S LEFT - {CANCEL_KEY} CANCELS",
                self.schedule.step.min(steps - 1) + 1,
                if self.schedule.measuring {
                    "MEASURING"
                } else {
                    "WARMING UP"
                },
                step.name,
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

    fn update(&mut self, seconds: f32) {
        self.seconds += f64::from(seconds);
        let now = Instant::now();
        if self.views.is_empty()
            && let Some(land) = self.world.land()
        {
            self.report.hash = Some([land.map.hash(), EXPECTED_HASH]);
            self.report.patches_hash = Some([land.patches.hash(), EXPECTED_PATCHES_HASH]);
            self.report.world_seconds = Some(land.seconds);
            if self.floor.is_shown {
                let (views, stand) = shadow_views(&land.map);
                let grown = |layout, version| {
                    let (map, ground) = (&land.map, &land.patches);
                    let pool = jobs::background();
                    Grown::plant(map, ground, &stand, 0.0, layout, version, pool)
                };
                self.forests = Some([grown(Layout::World, 1), grown(Layout::LabTwigs(DENSE), 2)]);
                self.views = views;
                self.views.push(forest_view(&land.map, HEMLOCK_VIEW));
            } else if matches!(self.steps[0].trees, Some((Way::Model(..), _))) {
                let (_, stand) = trunk_view(&land.map, Some(0), 1.0);
                for one_of in [Some(0), None] {
                    let view = |(away, _): &(f32, &str)| trunk_view(&land.map, one_of, *away).0;
                    self.views.extend(TRUNK_VIEWS.iter().map(view));
                    self.views.push(outside_view(&land.map, &stand));
                }
                self.views[TRUNK_VIEWS.len() + 1].pitch = CROWNS_PITCH;
                self.models = (0..STANDS.len())
                    .map(|model| {
                        std::array::from_fn(|way| {
                            let (layout, version) =
                                (PLANTED[way](STANDS[model]), model * PLANTED.len() + way + 1);
                            let (map, ground) = (&land.map, &land.patches);
                            let pool = jobs::background();
                            Grown::plant(map, ground, &stand, 0.0, layout, version as u32, pool)
                        })
                    })
                    .collect();
            } else if self.steps.iter().any(|step| step.trees.is_some()) {
                self.views = tree_views(&land.map).to_vec();
                // Nothing is measured yet, so the window may wait for this.
                let around = self.views[0].position;
                let pool = jobs::background();
                let grown = |layout, version| {
                    let ground = &land.patches;
                    Grown::plant(&land.map, ground, &around, 0.0, layout, version, pool)
                };
                self.trees = Some((
                    StandIns::plant(&land.map, &around, 1, pool),
                    grown(Layout::Firs(STAND), 4),
                    grown(Layout::World, 5),
                ));
            } else {
                self.views = views(&land.map).to_vec();
            }
            self.save();
        }
        let step = *self.step();
        if let (Some(land), Some(view)) = (self.world.land(), self.views.get(step.view)) {
            let pool = jobs::background();
            (self.floor).update(land, &view.position, pool);
            // Only the whole world has small trees that follow the camera.
            let worlds = (self.forests.iter_mut().flatten())
                .chain(self.trees.iter_mut().map(|(_, _, world)| world));
            for world in worlds {
                world.update(&land.map, &land.patches, &view.position, pool);
            }
            if let Some(error) = &self.floor.error {
                // Caught in `run`, which writes it into the log.
                panic!("can't use the forest floor: {error}");
            }
        }
        let is_grown = (self.forests.iter().flatten())
            .chain(self.trees.iter().map(|(_, _, world)| world))
            .all(Grown::is_ready);
        if !self.floor.is_ready() || !is_grown || self.ground_pictures.get().is_none() {
            // A slow PC may need longer for them than the warm-up.
            self.schedule.restart();
        } else if self.scene.as_ref().is_some_and(SceneRenderer::is_loaded)
            && !self.schedule.is_finished()
        {
            match self.schedule.advance(now) {
                Event::Nothing => {}
                Event::Measure => {
                    self.power_before = platform::power();
                    self.profiler.start_recording();
                }
                Event::Measured(step) => {
                    let step = self.steps[step];
                    let view = match step.trees {
                        Some((_, style)) => format!("{}, {style}", step.name),
                        None => step.name.to_owned(),
                    };
                    self.report.sections.push(Section {
                        view,
                        size: self.size(&step),
                        power: [self.power_before, platform::power()],
                        recording: self.profiler.stop_recording(),
                        memory: self.memory.take(),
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
        let step = *self.step();
        let [width, height] = self.size(&step);
        // The trees, and how to draw them.
        let grown = (step.trees).and_then(|(way, _)| match way {
            Way::Model(model, number) => {
                let (_, planted, quality) = WAYS[number];
                let trees = &self.models.get(model)?[planted];
                let mut forest = trees.for_renderer(false);
                if let Some(quality) = quality {
                    forest.branch_change = forest.branch_change.map(|own| quality.change(own));
                }
                Some((Some(trees), forest))
            }
            _ => {
                if let Some([world, dense]) = &self.forests {
                    let is_dense =
                        matches!(way, Way::Dense(_) | Way::WithMist { is_dense: true, .. });
                    let trees = if is_dense { dense } else { world };
                    let mut forest = trees.for_renderer(false);
                    if let Way::Game { quality, .. } = way {
                        forest.branch_change = forest.branch_change.map(|own| quality.change(own));
                    }
                    return Some((Some(trees), forest));
                }
                let (crude, firs, world) = self.trees.as_ref()?;
                Some(match way {
                    Way::Crude(style) => (None, crude.for_renderer(style)),
                    Way::Firs { depth_first } => (Some(firs), firs.for_renderer(depth_first)),
                    _ => (Some(world), world.for_renderer(false)),
                })
            }
        });
        let grown = grown.map(|(trees, forest)| {
            let forest = Forest {
                wind: trees::wind(trees::BREEZE, self.seconds),
                ..forest
            };
            (trees, forest)
        });
        let scene = Scene {
            camera: self.views.get(step.view).copied().unwrap_or(EMPTY_VIEW),
            background: LinearColor::from_srgb(crate::BACKGROUND),
            resolution: Resolution::Fixed(width, height),
            // Not the window's shape, which depends on the screen.
            aspect: Some(width as f32 / height as f32),
            ground: self.world.land().map(world::for_renderer),
            grid_lines: false,
            // As in the game.
            smooth: true,
            exposure: Some(Exposure::default()),
            skip_hidden: true,
            overlay: None,
            ground_pictures: self.ground_pictures.get(),
            floor: (step.trees)
                .filter(|(way, _)| has_floor(way))
                .and_then(|_| (self.floor).for_renderer(trees::wind(trees::BREEZE, self.seconds))),
            blanket: (step.trees)
                .filter(|(way, _)| has_floor(way))
                .and_then(|_| self.floor.blanket()),
            mosaic: (step.trees)
                .filter(|(way, _)| has_floor(way))
                .and_then(|_| self.floor.mosaic()),
            mist: step.trees.and_then(|(way, _)| {
                let height = self.views.get(step.view)?.position.metres()[1] as f32;
                matches!(way, Way::WithMist { .. }).then(|| mist::morning(height))
            }),
            shadows: step.trees.and_then(|(way, _)| match way {
                Way::Shaded(number)
                | Way::WithFloor(number)
                | Way::Dense(number)
                | Way::WithMist {
                    shadows: number, ..
                } => shadows::WAYS[number].2,
                Way::Model(..) => shadows::WAYS[SOFT_SHADOWS].2,
                Way::Game { quality, .. } => shadows::WAYS[shadows::of_quality(quality)].2,
                _ => None,
            }),
            forest: grown.as_ref().map(|(_, forest)| *forest),
            undergrowth: (grown.as_ref())
                .and_then(|(trees, forest)| trees.as_ref()?.undergrowth(forest)),
        };
        if let Some(renderer) = &mut self.scene {
            renderer.draw(frame, &scene, &mut self.profiler);
            // It takes a moment, so not while measuring.
            if self.memory.is_none() && self.schedule.is_half_warm(Instant::now()) {
                self.memory = frame.device.generate_allocator_report().map(|report| {
                    let things = report.allocations.into_iter();
                    let things = things.map(|thing| (thing.name, thing.size));
                    Memory::new(things, report.total_reserved_bytes)
                });
            }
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

/// Whether the program's own name asks for a benchmark. That lets it be
/// started with a double-click where Windows doesn't allow a .bat file.
pub fn is_named_for_it(program: &Path) -> Option<Kind> {
    let name = program.file_stem()?.to_string_lossy().to_lowercase();
    name.contains("benchmark").then(|| {
        if name.contains("tree") {
            Kind::Trees
        } else {
            Kind::Ground
        }
    })
}

/// What `run` prints before the name of the log, and if someone has cancelled it.
/// suite.rs reads both.
pub const LOG_SAVED: &str = "Log saved: ";
pub const CANCELLED: &str = "Cancelled before the end.";

/// Runs the benchmark and leaves its messages up. The text window of a program
/// started with a double-click disappears as soon as the program ends.
pub fn run_and_wait(run: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
    println!("Close other programs. A laptop may run on battery, with more than half left.");
    println!("Leave the computer alone until the picture closes. Escape cancels.");
    let result = run();
    match &result {
        Ok(()) => println!("Please send that file back. It has no names of people in it."),
        Err(error) => {
            println!("Something went wrong: {error}\nPlease send the log if there is one.")
        }
    }
    println!("\nPress Enter to close this window.");
    // If there is no keyboard to read from, just close.
    let _ = std::io::stdin().read_line(&mut String::new());
    result
}

/// Runs the whole benchmark. Whatever happens, there is a log afterwards,
/// unless the log itself can't be written.
pub fn run(kind: Kind) -> Result<(), Error> {
    let mut report = match kind {
        Kind::Ground => Report::new("benchmark", "understory benchmark"),
        Kind::Trees => Report::new("tree-benchmark", "understory tree benchmark"),
        Kind::Shadows => Report::new("shadow-benchmark", "understory shadow benchmark"),
        Kind::Branches => Report::new("branch-benchmark", "understory branch benchmark"),
        Kind::Quality => Report::new("quality-benchmark", "understory quality benchmark"),
    }?;
    if let Some(name) = (kind.files().iter()).find(|name| !trees::has_experiment(name)) {
        return Err(format!("the file {name} is missing").into());
    }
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
    let minutes = match kind {
        Kind::Ground => "two",
        Kind::Trees => "five",
        Kind::Shadows => "five",
        Kind::Quality => "three",
        Kind::Branches if package::own().is_some() => "six",
        Kind::Branches => "two",
    };
    println!("Benchmark running. It takes about {minutes} minutes.");
    // Already now, so that suite.rs finds it after a crash too.
    println!("{LOG_SAVED}{}", report.path().display());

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

    let mut benchmark = Benchmark::new(kind, report);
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
    println!("{LOG_SAVED}{}", benchmark.report.path().display());
    match benchmark.report.outcome {
        Outcome::Failed(error) => Err(error.into()),
        Outcome::Cancelled => {
            println!("{CANCELLED}");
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
            assert_eq!(
                is_named_for_it(Path::new(name)),
                Some(Kind::Ground),
                "{name}"
            );
        }
        // The folder's name doesn't count.
        for name in ["understory.exe", "game", "benchmark/understory.exe"] {
            assert_eq!(is_named_for_it(Path::new(name)), None, "{name}");
        }
        let trees = is_named_for_it(Path::new("understory-tree-benchmark.exe"));
        assert_eq!(trees, Some(Kind::Trees));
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
        let mut schedule = Schedule::new(steps(Kind::Ground).len(), Kind::Ground.times());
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
                    let step = steps(Kind::Ground)[step];
                    measured.push((step.view, step.size.unwrap()));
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
    fn trees_are_measured_in_every_view_and_style() {
        let steps = steps(Kind::Trees);
        assert_eq!(steps.len(), 14 + 2 * (shadows::WAYS.len() - 1));
        for (index, step) in steps.iter().enumerate() {
            assert!(step.view < 2 && step.trees.is_some());
            assert!(!steps[..index].contains(step));
        }
    }

    #[test]
    fn shadows_are_measured_in_every_view() {
        let steps = steps(Kind::Shadows);
        let ways = shadows::WAYS.len();
        let misty = SHADOW_VIEW_NAMES.len() * MISTY.len();
        // Those of the real forest are also measured with nothing on the floor.
        assert_eq!(SHADOW_VIEWS.len(), 3);
        assert_eq!(steps.len(), SHADOW_VIEWS.len() * (ways + 1) + ways + misty);
        for (number, name) in MISTY {
            assert_eq!(name, format!("{} and mist", SHADED[number]));
        }
        for (name, way) in SHADED.iter().zip(shadows::WAYS).skip(1) {
            assert!(name.starts_with(&way.0.to_lowercase()), "{name}");
        }
        let map = world::make(jobs::background());
        let (views, _) = shadow_views(&map);
        assert_eq!(views.len(), SHADOW_VIEW_NAMES.len());
        for view in views {
            let above = view.position.local()[1] - map.height_at(&view.position);
            assert!((above - EYE_HEIGHT).abs() < 0.01, "{above}");
        }
    }

    #[test]
    fn every_quality_is_measured_in_every_view_with_its_shadows() {
        let steps = steps(Kind::Quality);
        assert_eq!(steps.len(), QUALITY_VIEWS.len() * 5);
        for quality in [Quality::Best, Quality::Better, Quality::Potato] {
            let way = Way::Game {
                quality,
                has_floor: true,
            };
            assert!(has_floor(&way));
            for (_, view) in QUALITY_VIEWS {
                let is_it = |step: &&Step| {
                    step.view == view && step.trees.is_some_and(|(own, _)| own == way)
                };
                assert!(steps.iter().any(|step| is_it(&step)));
            }
        }
        // The hemlock's view comes after those of the shadow benchmark.
        let map = world::make(jobs::background());
        assert_eq!(QUALITY_VIEWS[3].1, shadow_views(&map).0.len());
    }

    #[test]
    fn every_model_is_measured_both_ways_from_every_distance() {
        let steps = steps(Kind::Branches);
        assert_eq!(
            steps.len(),
            WAYS.len() * STANDS.len() * (TRUNK_VIEWS.len() + 1)
        );
        let map = world::make(jobs::background());
        let stands = [Some(0), None].into_iter();
        for (one_of, (away, _)) in stands.flat_map(|stand| TRUNK_VIEWS.map(|view| (stand, view))) {
            let (view, stand) = trunk_view(&map, one_of, away);
            let trees = trees::stand_of(&map, &stand, one_of, |_| 0);
            // The one in the middle of the picture. Others may be a little closer than the
            // farthest view, but none is in the way.
            let [x, _, z] = view.position.metres();
            let forward = view.axes().forward;
            let ahead = trees.iter().filter_map(|tree| {
                let [a, b] = [f64::from(tree.at[0]) - x, f64::from(tree.at[1]) - z];
                let far = a.hypot(b) as f32;
                let along = a as f32 * forward[0] + b as f32 * forward[2];
                (along > far * 0.999).then_some(far)
            });
            let ahead = ahead.fold(f32::MAX, f32::min);
            assert!((ahead - away).abs() < 0.02, "{ahead} {away}");
        }
    }

    #[test]
    fn hiding_the_window_starts_the_step_again() {
        let mut schedule = Schedule::new(steps(Kind::Ground).len(), Kind::Ground.times());
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        assert!(!schedule.restart(), "nothing to start again");
        schedule.advance(at(0));
        assert_eq!(schedule.advance(at(3)), Event::Measure);
        assert!(schedule.restart());
        assert_eq!(schedule.advance(at(60)), Event::Nothing);
        assert_eq!(schedule.advance(at(63)), Event::Measure);
        assert_eq!(schedule.advance(at(73)), Event::Measured(0));
        assert_eq!(
            schedule.seconds_left(at(73)),
            13 * (schedule.steps as u64 - 1)
        );
    }
}
