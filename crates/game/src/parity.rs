//! `--parity-test`: draws fixed views in every setting and compares them with the best one.
//! Lower settings may look simpler, but must not change what a player can see or hide
//! behind. See `docs/PARITY.md`.
//!
//! Like the benchmarks, it writes a log beside the program. It ends with an error if a
//! setting fails.

use std::{
    fmt::Write,
    path::{Path, PathBuf},
};

use ecs::WorldPosition;
use platform::{App, Error, Frame, Setup, WindowSettings};
use profiler::{Profiler, Tier};
use render::{Camera, Exposure, Forest, LinearColor, ReadBack, Resolution, Scene, SceneRenderer};
use sim::HeightMap;

use crate::{
    benchmark::{HILLS_VIEW, SHADED, trunk_view},
    compare::{self, BLOCK, DISTANCES, Difference, Figure, HIDDEN, Look},
    floor::{self, Floor},
    fly_camera::{EYE_HEIGHT, VERTICAL_FOV},
    ground_pictures, png, report, shadows,
    trees::{self, Grown, Layout, Quality},
    world::{self, World},
};

/// Of the pictures that get compared. Smaller resolutions are stretched to this, as they
/// are in the game.
const SIZE: [u32; 2] = [1920, 1080];
const DECK_SIZE: [u32; 2] = [960, 600];

/// The moment at which the wind stands still. Any would do.
const WIND_SECONDS: f64 = 10.0;

/// Frames before the first setting of a view: new trees and the light below their crowns
/// take about 60 to arrive.
const FIRST_WARM_UP: u32 = 200;
/// And before every other one. Smooth edges blend a tenth of each frame, so that after 80
/// frames, 0.02% is left of what was there before.
const WARM_UP: u32 = 80;
/// Pictures of every setting. In so many frames, smooth edges see every pixel from all sides
/// (`PLACES` in smooth.rs).
const PICTURES: usize = 16;

/// Figures side by side at every distance.
const FIGURES: usize = 24;

/// Which trees a view shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Woods {
    /// The forest of the world with everything on its floor. Every `Quality` only changes its
    /// living Douglas-firs, because the others don't share branches yet.
    World,
    /// Shared branches with twigs from the lab: one of `trees::MODELS`, or all. Without
    /// things on the ground, which follow the trunks of the other forest.
    LabTwigs(Option<usize>),
}

struct Viewpoint {
    name: &'static str,
    woods: Woods,
    /// Where it is, and its yaw and pitch.
    place: Place,
}

enum Place {
    /// Metres to the east and south.
    At([f32; 2], [f32; 2]),
    /// So many metres from a trunk, with this yaw.
    Trunk(f32, f32),
}

/// Nearly level, because who hides or watches does so near the horizon. On slopes along them:
/// up or down, there is only ground or sky.
const VIEWS: [Viewpoint; 9] = [
    Viewpoint {
        name: "Low forest",
        woods: Woods::World,
        place: Place::At([7208.0, 8312.0], [1.898, -0.1]),
    },
    Viewpoint {
        name: "Beside a stream",
        woods: Woods::World,
        place: Place::At([6968.0, 8360.0], [-0.061, -0.108]),
    },
    Viewpoint {
        name: "Beside a big trunk",
        woods: Woods::World,
        place: Place::At([6968.0, 8354.0], [-0.3, -0.05]),
    },
    Viewpoint {
        name: "Fallen branches",
        woods: Woods::World,
        place: Place::At([7120.0, 8264.0], [0.0, -0.1]),
    },
    Viewpoint {
        name: "On a slope",
        woods: Woods::World,
        place: Place::At(
            [HILLS_VIEW[0] as f32, HILLS_VIEW[1] as f32],
            [NORTHEAST, 0.0],
        ),
    },
    Viewpoint {
        name: "Lab firs, 5 m tall",
        woods: Woods::LabTwigs(Some(0)),
        place: Place::Trunk(6.0, NORTHEAST),
    },
    Viewpoint {
        name: "Lab firs, 18 m tall",
        woods: Woods::LabTwigs(Some(1)),
        place: Place::Trunk(6.0, NORTHEAST),
    },
    Viewpoint {
        name: "Lab firs, 18 m tall, beside a trunk",
        woods: Woods::LabTwigs(Some(1)),
        place: Place::Trunk(1.3, SOUTHWEST),
    },
    Viewpoint {
        name: "Lab firs of all sizes",
        woods: Woods::LabTwigs(None),
        place: Place::Trunk(6.0, SOUTHWEST),
    },
];
/// Yaws along the slope at `HILLS_VIEW`, where the stands of lab firs are too.
const NORTHEAST: f32 = 5.24;
const SOUTHWEST: f32 = 2.09;

/// Everything that a player can choose.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Setting {
    quality: Quality,
    /// Its number in `shadows::WAYS`.
    shadows: usize,
    smooth: bool,
    /// See `Scene::skip_hidden`.
    skip_hidden: bool,
    size: [u32; 2],
}

const FAST: usize = 1;
const REAL_SUN: usize = 4;
const SLOW: usize = 5;

/// The best of everything. "Real sun", because only that has edges as soft as in nature.
const REFERENCE: Setting = Setting {
    quality: Quality::Best,
    shadows: REAL_SUN,
    smooth: true,
    skip_hidden: true,
    size: SIZE,
};
/// What the game does on the reference PC.
const USUAL: Setting = Setting {
    quality: Quality::Better,
    shadows: FAST,
    smooth: true,
    skip_hidden: true,
    size: SIZE,
};
const DECK: Setting = Setting {
    quality: Quality::Potato,
    shadows: SLOW,
    smooth: true,
    skip_hidden: true,
    size: DECK_SIZE,
};

/// Every setting on its own, and some combinations. All 72 aren't needed: shadows never move
/// a leaf, and the other settings don't change the light. The first is the reference, and so
/// is the last: what differs between those two is only noise.
fn settings() -> Vec<(String, Setting)> {
    let mut all = vec![("reference".to_owned(), REFERENCE)];
    for (quality, name) in Quality::ALL {
        if quality != REFERENCE.quality {
            let setting = Setting {
                quality,
                ..REFERENCE
            };
            all.push((name.to_owned(), setting));
        }
    }
    for (shadows, name) in SHADED.iter().enumerate() {
        if shadows != REFERENCE.shadows {
            let setting = Setting {
                shadows,
                ..REFERENCE
            };
            all.push(((*name).to_owned(), setting));
        }
    }
    let rough = Setting {
        smooth: false,
        ..REFERENCE
    };
    let rough_slow = Setting {
        shadows: SLOW,
        ..rough
    };
    let small = Setting {
        size: DECK_SIZE,
        ..REFERENCE
    };
    let all_drawn = Setting {
        skip_hidden: false,
        ..REFERENCE
    };
    let others = [
        ("hidden things drawn too", all_drawn),
        ("rough edges", rough),
        ("slow shadows, rough", rough_slow),
        ("960 x 600", small),
        ("usual PC", USUAL),
        ("weak PC", DECK),
        (NOISE, REFERENCE),
    ];
    all.extend(others.map(|(name, setting)| (name.to_owned(), setting)));
    all
}

const NOISE: &str = "reference again";
/// The largest part of a limit that noise may take up. With more, a failure could be luck.
const MOST_NOISE: f32 = 0.5;

fn camera(map: &HeightMap, view: &Viewpoint) -> Camera {
    match view.place {
        Place::At([x, z], [yaw, pitch]) => {
            let place = WorldPosition::ORIGIN.translated([x, 0.0, z]);
            Camera {
                position: place.at_height(map.height_at(&place) + EYE_HEIGHT),
                yaw,
                pitch,
                vertical_fov: VERTICAL_FOV,
            }
        }
        Place::Trunk(away, yaw) => {
            let one_of = match view.woods {
                Woods::LabTwigs(one_of) => one_of,
                Woods::World => None,
            };
            let (camera, _) = trunk_view(map, one_of, away);
            Camera { yaw, ..camera }
        }
    }
}

/// Imaginary people that stand on the ground at each of the `DISTANCES`, from the left to
/// the right edge of the picture.
fn figures(map: &HeightMap, camera: &Camera) -> Vec<Figure> {
    let size = SIZE.map(|side| side as usize);
    let to_right = (camera.vertical_fov * 0.5).tan() * SIZE[0] as f32 / SIZE[1] as f32;
    let (sin, cos) = camera.yaw.sin_cos();
    let mut all = Vec::new();
    for (distance, far) in DISTANCES.into_iter().enumerate() {
        for number in 0..FIGURES {
            let aside = ((number as f32 + 0.5) / FIGURES as f32 * 2.0 - 1.0) * to_right * far;
            let place = camera.position.translated([
                cos * aside - sin * far,
                0.0,
                -sin * aside - cos * far,
            ]);
            let feet = place.at_height(map.height_at(&place));
            let feet = feet.relative_to(&camera.position);
            all.extend(Figure::new(camera, size, distance, feet));
        }
    }
    all
}

/// One setting of one view, compared.
struct Compared {
    view: usize,
    name: String,
    difference: Difference,
}

impl Compared {
    fn is_noise(&self) -> bool {
        self.name == NOISE
    }

    fn fails(&self) -> bool {
        self.difference.worst() > if self.is_noise() { MOST_NOISE } else { 1.0 }
    }
}

/// What a view looks like, for the pictures in the end. A quarter as wide and high.
type Small = Vec<[u8; 3]>;
const SMALLER: usize = 4;

struct Test {
    profiler: Profiler,
    scene: Option<SceneRenderer>,
    read_back: Option<ReadBack>,
    world: World,
    /// The forest of the current view, and whose it is.
    woods: Option<(Woods, Grown)>,
    floor: Floor,
    ground_pictures: ground_pictures::Making,
    view: usize,
    /// For the current view.
    camera: Option<Camera>,
    figures: Vec<Figure>,
    settings: Vec<(String, Setting)>,
    setting: usize,
    /// Drawn in this setting so far.
    frames: u32,
    /// Pictures on their way or here.
    sent: usize,
    look: Option<Look>,
    small: Small,
    reference: Option<(Look, Small)>,
    /// The amount of light of every byte.
    lights: [f32; 256],
    results: Vec<Compared>,
    /// How many figures every view has at each distance, and how many of them the reference
    /// hides.
    counts: Vec<[[usize; 2]; DISTANCES.len()]>,
    /// The reference of every view, as a file.
    views: Vec<Vec<u8>>,
    /// The worst picture of every setting that failed: how bad, its name and its file.
    worst: Vec<(f32, String, Vec<u8>)>,
    error: Option<String>,
    machine: String,
    message: String,
}

impl Test {
    fn new() -> Self {
        Self {
            profiler: Profiler::new(Tier::Reference),
            scene: None,
            read_back: None,
            world: World::start(),
            woods: None,
            floor: Floor::from_options(),
            ground_pictures: ground_pictures::Making::start(),
            view: 0,
            camera: None,
            figures: Vec::new(),
            settings: Vec::new(),
            setting: 0,
            frames: 0,
            sent: 0,
            look: None,
            small: Small::new(),
            reference: None,
            lights: std::array::from_fn(|byte| compare::light(byte as u8)),
            results: Vec::new(),
            counts: Vec::new(),
            views: Vec::new(),
            worst: Vec::new(),
            error: None,
            machine: String::new(),
            message: String::new(),
        }
    }

    /// Plants the forest of the current view and puts the camera there.
    fn start_view(&mut self) {
        let (Some(view), Some(land)) = (VIEWS.get(self.view), self.world.land()) else {
            return;
        };
        if self
            .woods
            .as_ref()
            .is_none_or(|(woods, _)| *woods != view.woods)
        {
            let layout = match view.woods {
                Woods::World => Layout::World,
                Woods::LabTwigs(model) => Layout::LabTwigs(model),
            };
            let [x, z] = HILLS_VIEW;
            // Where `trunk_view` expects it.
            let around = WorldPosition::from_metres(x, 0.0, z);
            let (map, ground, pool) = (&land.map, &land.patches, jobs::background());
            let version = self.view as u32 + 1;
            let grown = Grown::plant(map, ground, &around, 0.0, layout, version, pool);
            self.woods = Some((view.woods, grown));
        }
        self.floor.is_shown = view.woods == Woods::World;
        let camera = camera(&land.map, view);
        self.figures = figures(&land.map, &camera);
        self.camera = Some(camera);
        self.settings = settings();
        self.setting = 0;
        self.start_setting();
    }

    fn start_setting(&mut self) {
        self.frames = 0;
        self.sent = 0;
        let size = SIZE.map(|side| side as usize);
        self.look = Some(Look::new(size, self.figures.len()));
        self.small.clear();
    }

    /// Takes the pictures that have arrived, and goes on once there are enough.
    fn receive(&mut self) {
        let (Some(read_back), Some(look)) = (&mut self.read_back, &mut self.look) else {
            return;
        };
        while let Some(shot) = read_back.collect() {
            match shot {
                Ok(shot) => {
                    look.add(&shot, &self.figures, &self.lights);
                    if self.small.is_empty() {
                        self.small = smaller(shot.colors);
                    }
                }
                Err(error) => {
                    self.error = Some(error.to_owned());
                    return;
                }
            }
        }
        if look.pictures() < PICTURES {
            return;
        }
        let Some(look) = self.look.take() else { return };
        let small = std::mem::take(&mut self.small);
        if let Some((reference, reference_small)) = &self.reference {
            let (name, setting) = &self.settings[self.setting];
            let result = Compared {
                view: self.view,
                name: name.clone(),
                difference: Difference {
                    has_other_shadows: setting.shadows != REFERENCE.shadows,
                    ..Difference::new(reference, &look, &self.figures)
                },
            };
            let how_bad = result.difference.worst();
            let known = self
                .worst
                .iter()
                .position(|(_, name, _)| *name == result.name);
            if result.fails() && known.is_none_or(|at| self.worst[at].0 < how_bad) {
                let maps = compare::maps(reference, &look, result.difference.block_light_limit());
                let marked: Vec<_> = (result.difference.revealed.iter())
                    .chain(&result.difference.newly_hidden)
                    .map(|number| self.figures[*number].frame)
                    .collect();
                let file = sheet([reference_small, &small], &maps, &marked);
                if let Some(at) = known {
                    self.worst.swap_remove(at);
                }
                self.worst.push((how_bad, result.name.clone(), file));
            }
            self.results.push(result);
        } else {
            let mut counts = [[0; 2]; DISTANCES.len()];
            for (number, figure) in self.figures.iter().enumerate() {
                let [all, hidden] = &mut counts[figure.distance];
                *all += 1;
                *hidden += usize::from(look.hidden(number) >= HIDDEN);
            }
            self.counts.push(counts);
            let side = SIZE.map(|side| side as usize / SMALLER);
            self.views.push(png::encode(side, &small));
            self.reference = Some((look, small));
        }
        self.setting += 1;
        if self.setting < self.settings.len() {
            self.start_setting();
        } else {
            self.reference = None;
            self.camera = None;
            self.view += 1;
        }
    }
}

impl App for Test {
    fn prepare(&mut self, setup: &Setup) {
        self.profiler.prepare(setup);
        self.scene = Some(SceneRenderer::new(setup, world::GROUND_SIDE));
        self.read_back = Some(ReadBack::new(setup, SIZE));
        let gpu = setup.gpu;
        self.machine = format!("{}, {} {}", gpu.name, gpu.driver, gpu.driver_info);
    }

    fn update(&mut self, _: f32) {
        self.receive();
        if self.camera.is_none() {
            self.start_view();
        }
        if let (Some(land), Some(camera)) = (self.world.land(), &self.camera) {
            let pool = jobs::background();
            (self.floor).update(land, &camera.position, pool);
            if let Some((_, grown)) = &mut self.woods {
                grown.update(&land.map, &land.patches, &camera.position, pool);
            }
            if let Some(error) = &self.floor.error {
                self.error = Some(format!("can't use the forest floor: {error}"));
            }
        }
        self.message.clear();
        // Writing to a String never fails. The font has no colon.
        let _ = match self.settings.get(self.setting) {
            Some((name, _)) => write!(
                self.message,
                "PARITY TEST - VIEW {}/{}\n{}\nESCAPE CANCELS",
                (self.view + 1).min(VIEWS.len()),
                VIEWS.len(),
                name.to_uppercase(),
            ),
            None => write!(self.message, "PARITY TEST - MAKING THE WORLD"),
        };
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing();
        let land = self.world.land();
        if let (Some(renderer), Some(read_back)) = (&mut self.scene, &mut self.read_back)
            && let (Some(camera), Some((_, grown))) = (self.camera, &self.woods)
            && let Some((_, setting)) = self.settings.get(self.setting)
        {
            let wind = trees::wind(trees::BREEZE, WIND_SECONDS);
            let mut forest = Forest {
                wind,
                ..grown.for_renderer(false)
            };
            let quality = setting.quality;
            forest.branch_change = forest.branch_change.map(|own| quality.change(own));
            let scene = Scene {
                camera,
                background: LinearColor::from_srgb(crate::BACKGROUND),
                resolution: Resolution::Fixed(setting.size[0], setting.size[1]),
                // Every resolution shows the same part of the world.
                aspect: Some(SIZE[0] as f32 / SIZE[1] as f32),
                ground: land.map(world::for_renderer),
                grid_lines: false,
                overlay: None,
                undergrowth: grown.undergrowth(&forest),
                forest: Some(forest),
                ground_pictures: self.ground_pictures.get(),
                floor: self.floor.for_renderer(wind),
                blanket: self.floor.blanket(),
                mosaic: self.floor.mosaic(),
                shadows: shadows::WAYS[setting.shadows].2,
                // Only changes the light, and is off by default.
                mist: None,
                smooth: setting.smooth,
                exposure: Some(Exposure::default()),
                skip_hidden: setting.skip_hidden,
            };
            read_back.draw(frame, renderer, &scene, &mut self.profiler);
            // Counted in frames instead of seconds, so that every computer does the same.
            let is_ready =
                self.floor.is_ready() && grown.is_ready() && self.ground_pictures.get().is_some();
            if renderer.is_loaded() && is_ready {
                self.frames += 1;
            }
            let warm_up = if self.setting == 0 {
                FIRST_WARM_UP
            } else {
                WARM_UP
            };
            if self.frames > warm_up && self.sent < PICTURES && read_back.copy(frame, renderer) {
                self.sent += 1;
            }
        }
        self.profiler.draw_graph(frame, &self.message);
        self.profiler.end_drawing(frame);
    }

    fn finished(&self) -> bool {
        self.view == VIEWS.len() || self.error.is_some()
    }
}

/// Every fourth pixel along both sides, as the average of those around it.
fn smaller(colors: &[[u8; 4]]) -> Small {
    let [width, height] = SIZE.map(|side| side as usize);
    let places = (0..height / SMALLER).flat_map(|y| (0..width / SMALLER).map(move |x| [x, y]));
    let average = |[x, y]: [usize; 2]| {
        let mut sum = [0; 3];
        for at in 0..SMALLER * SMALLER {
            let row = y * SMALLER + at / SMALLER;
            let color = colors[row * width + x * SMALLER + at % SMALLER];
            for (sum, byte) in sum.iter_mut().zip(color) {
                *sum += usize::from(byte);
            }
        }
        sum.map(|sum| (sum / (SMALLER * SMALLER)) as u8)
    };
    places.map(average).collect()
}

/// Four pictures in one, as a file: above the reference and the setting, with frames around
/// `marked` figures. Below, where something else is covered and where the light is
/// different: red for less, blue for more, full colour at the limit for blocks.
fn sheet(looks: [&Small; 2], maps: &[[f32; 2]], marked: &[[usize; 4]]) -> Vec<u8> {
    let [width, height] = SIZE.map(|side| side as usize / SMALLER);
    let mut looks = looks.map(Clone::clone);
    for look in &mut looks {
        for [left, top, right, bottom] in marked.iter().map(|frame| frame.map(|at| at / SMALLER)) {
            for y in top..=bottom {
                for x in left..=right {
                    if x == left || x == right || y == top || y == bottom {
                        look[y * width + x] = [255, 230, 0];
                    }
                }
            }
        }
    }
    let wide = compare::blocks(SIZE.map(|side| side as usize))[0];
    let mut pixels = Vec::with_capacity(4 * width * height);
    for y in 0..2 * height {
        for x in 0..2 * width {
            let (side, row) = (x / width, y % height);
            let column = x % width;
            pixels.push(if y < height {
                looks[side][row * width + column]
            } else {
                let block = row * SMALLER / BLOCK * wide + column * SMALLER / BLOCK;
                let change = maps[block][side].clamp(-1.0, 1.0);
                let rest = (255.0 * (1.0 - change.abs())) as u8;
                if change < 0.0 {
                    [255, rest, rest]
                } else {
                    [rest, rest, 255]
                }
            });
        }
    }
    png::encode([2 * width, 2 * height], &pixels)
}

const ABOUT: &str = "\
Every setting against the reference: Best, real sun shadows, smooth edges, 1920 x 1080.
\"reference again\" is the same setting once more: what differs is noise, and may only take
up half of a limit. How to read this is in docs/PARITY.md. An * marks what is over its limit.

light    lightness of the whole picture (0 to 100), blocks: 95 of 100 blocks differ by less
         (up to 15 with other shadows than the reference)
colour   the same for red to green and yellow to blue
contr.   contrast between light and dark blocks, in %
cover    % of the picture covered by things closer than 10, 25, 50 and 100 m, blocks: as above
figures  % of imaginary people that is hidden, on average, at the same distances
out/in   how many of them come out of hiding, and how many get hidden
moved    % of pixels at another distance. Only for information
";

/// The limits, in the order of the columns.
fn write_limits(text: &mut String) -> std::fmt::Result {
    use compare::limits::*;
    writeln!(
        text,
        "{:<24}{:>7.1} {:>7.1} {:>7.1} {:>7.0} {:>24.0}      {:>7.0} {:>24.0}      {:>7}",
        "  limits",
        LIGHT,
        BLOCK_LIGHT,
        COLOR,
        CONTRAST * 100.0,
        COVER * 100.0,
        BLOCK_COVER * 100.0,
        FIGURES * 100.0,
        "0/0",
    )
}

fn write_row(text: &mut String, result: &Compared) -> std::fmt::Result {
    use compare::limits::*;
    let difference = &result.difference;
    let most = if result.is_noise() { MOST_NOISE } else { 1.0 };
    // A value, and a star if it is over its limit.
    let cell = |value: f32, limit: f32, unit: f32| {
        let star = if value.abs() > limit * most { '*' } else { ' ' };
        format!("{:>7.1}{star}", value * unit)
    };
    write!(text, "  {:<22}", result.name)?;
    text.push_str(&cell(difference.light, LIGHT, 1.0));
    text.push_str(&cell(
        difference.block_light,
        difference.block_light_limit(),
        1.0,
    ));
    text.push_str(&cell(difference.color, COLOR, 1.0));
    text.push_str(&cell(difference.contrast, CONTRAST, 100.0));
    for value in difference.cover {
        text.push_str(&cell(value, COVER, 100.0));
    }
    text.push_str(&cell(difference.block_cover, BLOCK_COVER, 100.0));
    for value in difference.figures {
        text.push_str(&cell(value, FIGURES, 100.0));
    }
    let [out, hidden] = [&difference.revealed, &difference.newly_hidden].map(Vec::len);
    let star = if out + hidden > 0 { '*' } else { ' ' };
    write!(text, "{:>7}{star}", format!("{out}/{hidden}"))?;
    write!(text, "{:>6.1}  ", difference.moved * 100.0)?;
    writeln!(
        text,
        "{}",
        match (difference.failures(most).join(", "), result.is_noise()) {
            (over, _) if over.is_empty() => "pass".to_owned(),
            (over, false) => format!("FAIL: {over}"),
            (over, true) => format!("TOO MUCH NOISE: {over}"),
        }
    )?;
    for ([before, after], distance) in &difference.changed {
        let [before, after] = [before, after].map(|share| share * 100.0);
        let far = DISTANCES[*distance];
        writeln!(
            text,
            "      somebody at {far} m: {before:.0}% hidden in the reference, {after:.0}% here"
        )?;
    }
    Ok(())
}

fn write_log(test: &Test, date: &str, outcome: &str) -> Result<String, std::fmt::Error> {
    let mut text = String::new();
    writeln!(text, "understory settings parity test\n")?;
    writeln!(text, "Result:      {outcome}")?;
    writeln!(text, "Date:        {date} UTC")?;
    writeln!(text, "Git commit:  {}", env!("GIT_COMMIT"))?;
    writeln!(text, "GPU:         {}\n\n{ABOUT}", test.machine)?;
    writeln!(
        text,
        "{:<24}{:>7} {:>7} {:>7} {:>7} {:>31} {:>7} {:>31} {:>7} {:>6}",
        "", "light", "blocks", "colour", "contr.", "cover", "blocks", "figures", "out/in", "moved"
    )?;
    write_limits(&mut text)?;
    for (number, (view, counts)) in VIEWS.iter().zip(&test.counts).enumerate() {
        writeln!(text, "\n{}", view.name)?;
        let all = DISTANCES.iter().zip(counts);
        let all: Vec<_> = all
            .map(|(far, [all, hidden])| format!("{hidden} of {all} at {far} m"))
            .collect();
        writeln!(text, "  hidden in the reference: {}", all.join(", "))?;
        for result in test.results.iter().filter(|result| result.view == number) {
            write_row(&mut text, result)?;
        }
    }
    Ok(text)
}

/// Saves the log, and the pictures in a folder with the same name.
fn save(test: &Test, name: &Path, date: &str, outcome: &str) -> Result<PathBuf, Error> {
    let path = name.with_extension("txt");
    let text = write_log(test, date, outcome)?;
    // As the benchmarks' log: for older versions of Notepad.
    std::fs::write(&path, text.replace('\n', "\r\n"))?;
    if test.views.is_empty() {
        return Ok(path);
    }
    std::fs::create_dir_all(name)?;
    let views = test.views.iter().enumerate();
    let views = views.map(|(number, picture)| (format!("view-{}", number + 1), picture));
    let worst = test.worst.iter();
    let worst = worst.map(|(_, setting, picture)| (format!("worst-{setting}"), picture));
    for (file, picture) in views.chain(worst) {
        let file = file.replace(", ", "-").replace(' ', "-");
        std::fs::write(name.join(file).with_extension("png"), picture)?;
    }
    Ok(path)
}

/// Runs the whole test. An error if a setting fails, or if it couldn't be finished.
pub fn run() -> Result<(), Error> {
    for file in std::iter::once(floor::FILE).chain(trees::twig_files()) {
        if !trees::has_experiment(file) {
            return Err(format!("the file {file} is missing").into());
        }
    }
    let (date, name) = report::date_and_name("parity");
    let name = platform::folder()?.join(name);
    let mut test = Test::new();
    // Before anything that could crash without a chance to say so.
    save(&test, &name, &date, "NOT FINISHED")?;
    println!("Parity test running. It takes about four minutes.");
    let settings = WindowSettings {
        title: "understory parity test",
        width: 1280,
        height: 720,
        resizable: false,
        vsync: false,
    };
    let ended = platform::run(settings, &mut test);
    if let Err(error) = ended {
        test.error.get_or_insert(error.to_string());
    }
    let failed = test.results.iter().filter(|result| result.fails()).count();
    let outcome = if let Some(error) = &test.error {
        format!("BROKE OFF: {error}")
    } else if test.view < VIEWS.len() {
        "CANCELLED before the end".to_owned()
    } else if failed > 0 {
        format!("FAILED: {failed} of {} comparisons", test.results.len())
    } else {
        format!("passed: all {} comparisons", test.results.len())
    };
    let path = save(&test, &name, &date, &outcome)?;
    println!("{}", write_log(&test, &date, &outcome)?);
    println!("Log saved: {}", path.display());
    if outcome.starts_with("passed") {
        Ok(())
    } else {
        Err(format!("the parity test {outcome}").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_compared_and_the_reference_comes_first_and_last() {
        let all = settings();
        let [qualities, ways] = [Quality::ALL.len(), shadows::WAYS.len()];
        assert_eq!(all.len(), 1 + (qualities - 1) + (ways - 1) + 7);
        // The combinations are those that players get.
        for setting in [REFERENCE, USUAL, DECK] {
            assert_eq!(setting.shadows, shadows::of_quality(setting.quality));
        }
        assert!(all.iter().any(|(_, setting)| !setting.skip_hidden));
        assert_eq!(all[0].1, REFERENCE);
        assert_eq!(all.last().unwrap().1, REFERENCE);
        for way in 0..ways {
            assert!(all.iter().any(|(_, setting)| setting.shadows == way));
        }
        for (quality, _) in Quality::ALL {
            assert!(all.iter().any(|(_, setting)| setting.quality == quality));
        }
        for (index, (name, _)) in all.iter().enumerate() {
            assert!(all[..index].iter().all(|(other, _)| other != name));
        }
        assert_eq!(shadows::WAYS[FAST].0, "Fast");
        assert_eq!(shadows::WAYS[REAL_SUN].0, "Real sun");
        assert_eq!(shadows::WAYS[SLOW].0, "Slow");
    }

    #[test]
    fn every_view_has_people_on_the_ground_at_every_distance() {
        let map = world::make(jobs::background());
        for view in &VIEWS {
            let camera = camera(&map, view);
            let above = camera.position.local()[1] - map.height_at(&camera.position);
            assert!((above - EYE_HEIGHT).abs() < 0.01, "{}: {above}", view.name);
            let figures = figures(&map, &camera);
            for distance in 0..DISTANCES.len() {
                let here = figures.iter().filter(|figure| figure.distance == distance);
                // Steep ground can take some of them out of the picture.
                assert!(here.count() >= FIGURES / 3, "{} {distance}", view.name);
            }
        }
    }

    #[test]
    fn the_log_marks_what_is_over_its_limit() {
        let mut test = Test::new();
        test.counts.push([[24, 3]; DISTANCES.len()]);
        for (name, light) in [("no shadows", 2.5), ("fast shadows", 2.0), (NOISE, 1.5)] {
            test.results.push(Compared {
                view: 0,
                name: name.to_owned(),
                difference: Difference {
                    light,
                    ..Difference::default()
                },
            });
        }
        let log = write_log(&test, "today", "FAILED").unwrap();
        let line = |name: &str| {
            let mut lines = log.lines();
            lines
                .find(|line| line.starts_with(&format!("  {name}")))
                .unwrap()
        };
        assert!(line("no shadows").contains("2.5*") && line("no shadows").ends_with("FAIL: light"));
        assert!(!line("fast shadows").contains('*') && line("fast shadows").ends_with("pass"));
        // Noise may only take up half.
        assert!(line(NOISE).contains("1.5*") && line(NOISE).ends_with("TOO MUCH NOISE: light"));
        assert!(log.contains("3 of 24 at 10 m"));
    }
}
