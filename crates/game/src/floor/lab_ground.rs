//! The five places of the ground lab, each on three slopes, in the game: pictures on the ground
//! and the sticks that lie on it. A prototype for Ales to walk through, instead of today's
//! ground and dead wood. docs/GROUND.md says how it chooses.

use std::sync::Arc;

use jobs::Pool;
use render::{MOSAIC_ENDS, MOSAIC_SIDE, Mosaic, MosaicPictures, Species, TreeShape, tilt};
use sim::{GroundMaps, HeightMap, OPEN_WATER};

use super::{ALL, MOVED, Obstacle, Planter, SHED_REACH, Site, THIN_TRUNK, kind, luck};
use crate::{forest::Trunk, trees::read_experiment};

/// Made by the baker from what the lab exports, and not in the repository: pictures, and models.
pub const FILES: [&str; 2] = ["ground_lab.mosaic", "ground_lab.trees"];
pub const COMMANDS: [&str; 2] = [
    "powershell -ExecutionPolicy Bypass -File tools/ground_lab/export.ps1",
    "cargo run --release -p baker ground assets/experiments/ground_lab assets/experiments",
];
/// Starts the game, a benchmark or the parity test with this ground, if it comes after their
/// own option.
pub const OPTION: &str = "--lab-ground";

/// Each is three numbers in the files: on flat, medium and steep ground.
mod place {
    pub const OLD_FIRS: u8 = 0;
    pub const DRY_RIDGE: u8 = 1;
    pub const WET_HOLLOW: u8 = 2;
    pub const TRUNK_FOOT: u8 = 3;
    pub const STORM_PILE: u8 = 4;
    pub const COUNT: usize = 5;
}
const SLOPES: usize = 3;

/// The pictures that have a pile of sticks. There are too few of them right at a trunk.
pub const PILES: [usize; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 12, 13, 14];
/// Those with a heap of litter below: storm piles, but not where it is steep.
pub const HEAPS: [usize; 2] = [12, 13];
/// Models that this ground replaces, and numbers after the last one: piles and then heaps get
/// these.
const NUMBERS: [u8; PILES.len() + HEAPS.len()] = {
    let after = kind::COUNT as u8;
    [
        kind::TWIGS,
        kind::CARPETS,
        kind::CARPETS + 1,
        kind::LITTER,
        kind::LITTER + 1,
        kind::PILES,
        kind::PILES + 1,
        after,
        after + 1,
        after + 2,
        after + 3,
        after + 4,
        after + 5,
        after + 6,
    ]
};

/// From these slopes on, in parts of `ALL` for 45 degrees, the lab's medium and steep ground
/// begin: 15 and 30 degrees. A guess.
const STEEPER: [i32; 2] = [69, 148];
/// How much earlier or later that can be.
const VARIED: i32 = 24;
/// How far from the bark of a trunk its own ground reaches, in sixteenths of a metre.
const FOOT: i32 = 9;
/// This much has to come down for a storm pile, in parts of `ALL`.
const STORM: i32 = 860;
/// Of 256 places for a pile, 2 m apart, how many have one. It would look like carpet tiles
/// otherwise.
const HAVE_PILE: i32 = 200;

/// How much of the ground is a wet hollow and a dry ridge, of `ALL`. The rest lies under old
/// firs.
fn shares(site: &Site) -> [i32; 2] {
    let patch = site.patch;
    if patch.wetness == OPEN_WATER {
        return [ALL, 0];
    }
    let part = |value: u8, from: i32, to: i32| {
        ((i32::from(value) - from) * ALL / (to - from)).clamp(0, ALL)
    };
    let wet = part(patch.wetness, 150, 215);
    // Either is enough: a ridge, or rock close below.
    let dry = part(patch.wetness, 75, 30).max(part(patch.rockiness, 40, 130));
    [wet, dry.min(ALL - wet)]
}

/// The number of the picture for a slope.
fn on_slope(place: u8, steep: i32) -> u8 {
    place * SLOPES as u8 + STEEPER.iter().filter(|least| steep >= **least).count() as u8
}

/// What the files hold, ready to be shown.
pub(super) struct Lab {
    pictures: MosaicPictures,
    far: Vec<[u8; 4]>,
    far_side: usize,
}

impl Lab {
    pub fn load(map: &HeightMap, ground: &GroundMaps, pool: &Pool) -> Result<Arc<Self>, String> {
        let named = |error: String| format!("{}: {error}", FILES[0]);
        let file = read_experiment(FILES[0]).map_err(|error| named(error.to_string()))?;
        let pictures = MosaicPictures::read(&file).map_err(|error| named(error.into()))?;
        if pictures.count() != place::COUNT * SLOPES {
            return Err(named("other pictures than the game knows".into()));
        }
        Ok(Arc::new(Self {
            far: from_afar(map, ground, &pictures.averages(), pool),
            far_side: ground.side(),
            pictures,
        }))
    }

    pub fn mosaic<'a>(&'a self, cells: &'a [[u8; 4]], version: u32) -> Mosaic<'a> {
        Mosaic {
            pictures: &self.pictures,
            cells,
            far: &self.far,
            far_side: self.far_side,
            version,
        }
    }
}

/// The models of floor.trees with the lab's piles between them.
pub(super) fn with_piles(mut shapes: Vec<TreeShape>) -> Result<Vec<TreeShape>, String> {
    let named = |error: String| format!("{}: {error}", FILES[1]);
    let file = read_experiment(FILES[1]).map_err(|error| named(error.to_string()))?;
    let piles = Species::read(&file).map_err(|error| named(error.into()))?;
    if piles.shapes.len() != NUMBERS.len() {
        return Err(named("other piles than the game knows".into()));
    }
    for (number, shape) in NUMBERS.into_iter().zip(piles.shapes) {
        let number = usize::from(number);
        if number < shapes.len() {
            shapes[number] = shape;
        } else {
            shapes.push(shape);
        }
    }
    Ok(shapes)
}

/// The average colour in every patch of the world.
fn from_afar(
    map: &HeightMap,
    ground: &GroundMaps,
    averages: &[[u8; 3]],
    pool: &Pool,
) -> Vec<[u8; 4]> {
    let side = ground.side();
    let mut all = vec![[0; 4]; side * side];
    pool.for_each_chunk(&mut all, side, |z, row| {
        for (x, color) in row.iter_mut().enumerate() {
            let height = |east: usize, south: usize| {
                let [x, z] = [(x, east), (z, south)]
                    .map(|(at, more)| (at * sim::PATCH as usize + more) as i32);
                map.height_at(&ecs::WorldPosition::from_metres(x, 0.0, z))
            };
            let site = Site::new(
                &ground.patches()[z * side + x],
                height(8, 8) as i32,
                [height(14, 8) - height(2, 8), height(8, 14) - height(8, 2)],
                12,
            );
            let [wet, dry] = shares(&site);
            let shares = [
                (place::OLD_FIRS, ALL - wet - dry),
                (place::DRY_RIDGE, dry),
                (place::WET_HOLLOW, wet),
            ];
            let part = |part: usize| {
                let light: i32 = (shares.iter())
                    .map(|(place, share)| {
                        let root = averages[usize::from(on_slope(*place, site.steep))][part];
                        i32::from(root).pow(2) * share
                    })
                    .sum();
                (light / ALL).isqrt() as u8
            };
            *color = [part(0), part(1), part(2), 255];
        }
    });
    all
}

/// Whether this ground has something else instead.
fn is_replaced(model: u8) -> bool {
    NUMBERS.contains(&model)
}

impl Planter<'_> {
    /// The turn at which the x axis of a model points downhill.
    fn downhill(&self, site: &Site) -> i32 {
        let [east, south] = site.rise.map(|rise| rise as f32);
        let down = |turn: &i32| {
            let [x, z] = self.turns[*turn as usize];
            (-(x * east + z * south) * 16.0) as i32
        };
        (0..64).max_by_key(down).unwrap_or(0)
    }

    /// The cell of the mosaic at a whole metre: see [`Mosaic::cells`]. `near` are the trunks
    /// that can shed something there.
    fn cell(&self, near: &[Trunk], whole: [i32; 2]) -> [u8; 4] {
        let last = self.ground.side() as i32 * sim::PATCH - 3;
        if !whole.iter().all(|at| (2..last).contains(at)) {
            return [0, 0, 128, 128];
        }
        let mut random = luck(10, whole);
        let middle = [0; 2].map(|_: i32| 26 + random.below(204));
        let at = [0, 1].map(|axis| whole[axis] as f32 + middle[axis] as f32 / 256.0);
        let site = self.site(at);
        let sixteenths = [0, 1].map(|axis| whole[axis] * 16 + middle[axis] / 16);
        let is_foot = near.iter().any(|trunk| {
            let away = [0, 1].map(|axis| trunk.at[axis] - sixteenths[axis]);
            trunk.radius >= THIN_TRUNK
                && away[0] * away[0] + away[1] * away[1] < (trunk.radius * 16 / 100 + FOOT).pow(2)
        });
        let [wet, dry] = shares(&site);
        let chance = random.below(ALL);
        let place = if is_foot {
            place::TRUNK_FOOT
        } else if self.fallen(near, whole, sixteenths) > STORM && site.patch.wetness != OPEN_WATER {
            place::STORM_PILE
        } else if chance < wet {
            place::WET_HOLLOW
        } else if chance < wet + dry {
            place::DRY_RIDGE
        } else {
            place::OLD_FIRS
        };
        let any = random.below(64);
        let picture = on_slope(place, site.steep + random.below(2 * VARIED) - VARIED);
        // On nearly level ground, sticks can lie any way.
        let turn = if site.steep < 18 {
            any
        } else {
            self.downhill(&site)
        };
        [picture, turn as u8 * 4, middle[0] as u8, middle[1] as u8]
    }

    fn trunks_near(&self, corner: [i32; 2]) -> Vec<Trunk> {
        let middle = corner.map(|at| (at + 8) * 16);
        (self.trunks.near(middle, (9 + SHED_REACH) * 16).copied()).collect()
    }

    /// All cells around a place.
    fn cells(&self, around: [i32; 2]) -> Vec<[u8; 4]> {
        const HALF: i32 = MOSAIC_SIDE as i32 / 2;
        const { assert!(MOSAIC_ENDS + MOVED < HALF as f32) };
        let mut cells = vec![[0; 4]; MOSAIC_SIDE * MOSAIC_SIDE];
        let [from_x, from_z] = around.map(|at| at - HALF);
        let squares = |from: i32| from.div_euclid(16)..=(from + 2 * HALF - 1).div_euclid(16);
        for (z, x) in squares(from_z).flat_map(|z| squares(from_x).map(move |x| (z, x))) {
            let near = self.trunks_near([x * 16, z * 16]);
            for index in 0..256 {
                let whole = [x * 16 + index % 16, z * 16 + index / 16];
                let is_inside = [whole[0] - from_x, whole[1] - from_z]
                    .iter()
                    .all(|at| (0..2 * HALF).contains(at));
                if is_inside {
                    let [x, z] = whole.map(|at| (at & (2 * HALF - 1)) as usize);
                    cells[z * MOSAIC_SIDE + x] = self.cell(&near, whole);
                }
            }
        }
        cells
    }

    /// Whether the middle of a pile would be too close to a trunk or a log.
    fn is_blocked(&self, at: [f32; 2], logs: &[Obstacle]) -> bool {
        const ROOM: f32 = 0.75;
        let sixteenths = at.map(|at| (at * 16.0) as i32);
        let at_trunk = self.trunks.near(sixteenths, 48).any(|trunk| {
            let [x, z] = [0, 1].map(|axis| trunk.at[axis] as f32 / 16.0 - at[axis]);
            x * x + z * z < (trunk.radius as f32 / 100.0 + ROOM).powi(2)
        });
        at_trunk
            || logs.iter().any(|log| {
                let [a, b] = log.ends;
                let along = [b[0] - a[0], b[1] - a[1]];
                let to = [at[0] - a[0], at[1] - a[1]];
                let square = along[0] * along[0] + along[1] * along[1];
                let part = ((to[0] * along[0] + to[1] * along[1]) / square).clamp(0.0, 1.0);
                let [x, z] = [0, 1].map(|axis| to[axis] - along[axis] * part);
                x * x + z * z < (log.radius + ROOM * 0.8).powi(2)
            })
    }

    /// The piles in a square of 16 m, each as the ground below it.
    fn piles_of_lab(&mut self, corner: [i32; 2], logs: &[Obstacle]) {
        let near = self.trunks_near(corner);
        for index in 0..64 {
            let corner = [corner[0] + index % 8 * 2, corner[1] + index / 8 * 2];
            let mut random = luck(9, corner);
            let at = corner.map(|at| at as f32 + 0.5 + random.below(16) as f32 / 16.0);
            let has_one = random.below(ALL) < HAVE_PILE;
            let site = self.site(at);
            if !has_one || site.patch.wetness == OPEN_WATER || self.is_blocked(at, logs) {
                continue;
            }
            let [picture, turn, ..] = self.cell(&near, at.map(|at| at as i32));
            let picture = usize::from(picture);
            let turn = i32::from(turn / 4);
            // Without steps between the four sides, or it would hang in the air over a dip.
            let [x, z] = self.turns[turn as usize].map(|part| part * 0.8);
            let height = |x: f32, z: f32| self.height([at[0] + x, at[1] + z]);
            let [ahead, back] = [height(x, z), height(-x, -z)];
            let ground = (ahead + back + height(-z, x) + height(z, -x)) / 4.0;
            let pull = tilt((ahead - back) / 1.6);
            let [size, tint] = [110 + random.below(36), 118 + random.below(20)];
            let pile = PILES.iter().position(|own| *own == picture);
            let heap = HEAPS.iter().position(|own| *own == picture);
            let models = pile.into_iter().chain(heap.map(|heap| PILES.len() + heap));
            for model in models {
                self.add(NUMBERS[model], at, ground, turn, size, tint);
                if let Some(thing) = self.things.last_mut() {
                    thing.pull = pull;
                }
            }
        }
    }

    /// Takes away what the lab's ground replaces, adds its piles, and says what the ground shows.
    pub(super) fn show_lab(
        &mut self,
        squares: impl Iterator<Item = [i32; 2]>,
        around: [i32; 2],
    ) -> Vec<[u8; 4]> {
        self.things.retain(|thing| !is_replaced(thing.model));
        let logs: Vec<_> = (self.things.iter())
            .filter(|thing| (kind::LOGS..kind::TWIGS).contains(&thing.model))
            .filter_map(|thing| self.obstacle(thing))
            .collect();
        for corner in squares {
            let middle = corner.map(|at| at as f32 + 8.0);
            let near: Vec<_> = (logs.iter())
                .filter(|log| {
                    let half = (log.ends[1][0] - log.ends[0][0])
                        .hypot(log.ends[1][1] - log.ends[0][1])
                        / 2.0;
                    let away = [0, 1]
                        .map(|axis| (log.ends[0][axis] + log.ends[1][axis]) / 2.0 - middle[axis]);
                    away[0].hypot(away[1]) < half + 14.0
                })
                .copied()
                .collect();
            self.piles_of_lab(corner, &near);
        }
        self.cells(around)
    }
}

#[cfg(test)]
mod tests {
    use render::Tree;

    use super::super::{grow, grow_lab, tests::land};
    use super::*;

    const HERE: [i32; 2] = [7000, 8400];

    #[test]
    fn a_cell_is_the_same_from_everywhere() {
        let (map, ground, undergrowth) = land();
        let (things, here) = grow_lab(map, ground, undergrowth, HERE);
        let (_, there) = grow_lab(map, ground, undergrowth, [HERE[0] + 30, HERE[1]]);
        let mut different = 0;
        for index in 0..60 * 90 {
            let [x, z] = [HERE[0] - 20 + index % 60, HERE[1] - 45 + index / 60];
            let at = [x, z].map(|at| (at & 127) as usize);
            different += usize::from(here[at[1] * 128 + at[0]] != there[at[1] * 128 + at[0]]);
        }
        assert_eq!(different, 0);
        assert!(things == grow_lab(map, ground, undergrowth, HERE).0);
    }

    #[test]
    fn it_replaces_dead_wood_and_nothing_else() {
        let (map, ground, undergrowth) = land();
        let usual = grow(map, ground, undergrowth, HERE);
        let (things, _) = grow_lab(map, ground, undergrowth, HERE);
        let stays = |thing: &&Tree| !is_replaced(thing.model);
        assert!(usual.iter().filter(stays).eq(things.iter().filter(stays)));
        let piles = things.len() - things.iter().filter(stays).count();
        assert!(piles > 1000, "{piles}");
        // Every model has its own number, and nobody else uses it.
        for (at, number) in NUMBERS.iter().enumerate() {
            assert!(!NUMBERS[..at].contains(number));
        }
    }

    /// Ales wants to walk through all fifteen, so none may be missing.
    #[test]
    fn all_places_and_slopes_are_in_the_world() {
        let (map, ground, undergrowth) = land();
        let averages = [[100, 90, 80]; 15];
        let far = from_afar(map, ground, &averages, jobs::background());
        assert!(far.iter().all(|color| (99..=100).contains(&color[0])));
        let mut found = [0; 15];
        let mut all = 0;
        for index in 0..60 {
            let around = [1500 + index % 8 * 1700, 1500 + index / 8 * 1700];
            let to = around.map(|at| at + 64);
            let planter = Planter::new(map, ground, undergrowth, around.map(|at| at - 64), to);
            for cell in planter.cells(around) {
                found[usize::from(cell[0])] += 1;
                all += 1;
            }
        }
        let shares = found.map(|count| count as f32 * 100.0 / all as f32);
        println!("percent of the ground: {shares:.1?}");
        assert!(shares.iter().all(|share| *share > 0.05), "{shares:?}");
        assert!(shares.iter().all(|share| *share < 40.0), "{shares:?}");
    }
}
