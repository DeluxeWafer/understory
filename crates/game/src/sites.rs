//! Where the vaults and their power station could stand.
//!
//! The ground maps already know the rock, the water and the shape of the land,
//! so the places that suit a vault can be looked for instead of chosen by
//! hand. Every site here has to pass the same plain requirements, and is then
//! ranked. The list is a shortlist for Ales, not a decision.
//!
//! All the maths uses whole numbers, because the sites decide where things are
//! in the world and so have to come out the same on every machine.

use ecs::WorldPosition;
use jobs::Pool;
use sim::{GroundMaps, HeightMap, OPEN_WATER, PATCH, Patch};

use crate::{fly_camera::WORLD_METRES, ground, world::Place};

/// How coarsely the land is searched, in patches: every 32 m, along every ray
/// as well. A shortlist doesn't need to know a hillside to the metre, and the
/// finer the step, the longer the search.
const STEP: i32 = 2;

/// How far a tunnel may run into a hillside, in patches: 1.2 km.
const TUNNEL: i32 = 75;
/// How far to look for the valley floor, in patches: 800 m.
const VALLEY: i32 = 50;
/// Rock overhead that a vault needs, in metres. From the story: 300 to 500 m
/// stops cosmic rays.
const COVER: i32 = 300;
/// How far a vault's floor must be above the valley floor, so that its
/// entrance tunnel drains by itself.
const DRAINAGE: i32 = 40;
/// Vaults are kept this far apart, in metres, so each is its own place.
const VAULT_APART: i32 = 1500;
const STATION_APART: i32 = 800;

/// How far from the edge of the playable world a site must stay, in metres.
/// The player is stopped at [`WORLD_METRES`], and the ground past it is only
/// there to look at.
const FROM_EDGE: i32 = 300;

/// Hard rock: lava, welded tuff and intrusions, not mudflows or rubble.
const HARD: i32 = 150;

/// Bagby Hot Springs. The heat that feeds them is what the wells would reach,
/// so a station further away than this has to drill into colder rock.
const SPRINGS: [i32; 2] = [6935, 8390];
/// From Ales: thermal wells can reach up to 10 km.
const FROM_SPRINGS: i32 = 10_000;

/// Where there is a landslide today, one bit for every patch. Made by
/// `tools/baker/fetch_geology.py` from the landslide database and the
/// geological map of the Oregon Department of Geology and Mineral Industries.
/// Nobody would have built there, whatever the ground is like by now.
const SLIDES_TODAY: &[u8] = include_bytes!("../../../assets/old_cascades.slides");

/// The eight directions to look along: four straight, four diagonal.
const AROUND: [[i32; 2]; 8] = [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
    [1, 1],
    [-1, -1],
    [1, -1],
    [-1, 1],
];

const VAULT_NAMES: [&str; 8] = [
    "Vault A", "Vault B", "Vault C", "Vault D", "Vault E", "Vault F", "Vault G", "Vault H",
];
const STATION_NAMES: [&str; 3] = ["Station A", "Station B", "Station C"];

/// A place that passed the requirements, with the numbers behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    pub place: Place,
    /// Higher is better. See [`vault_score`] and [`station_score`].
    pub score: i32,
    /// Ground level, in metres.
    pub height: i32,
    /// The most rock a level tunnel can get overhead, in metres.
    pub cover: i32,
    /// Metres above the lowest ground within 800 m.
    pub above: i32,
    pub patch: Patch,
}

impl Site {
    /// What [`Site::numbers`] lists, to head a column of them.
    pub const HEADINGS: &'static str = "     x      z  level rock   up  under";

    /// The numbers behind the site, for a panel beside its name.
    pub fn numbers(&self) -> String {
        let [x, z] = self.place.at;
        format!(
            "{x:6}{z:7}{:6}{:5}{:5}  {}",
            self.height,
            self.cover,
            self.above,
            ground::rock_name(self.patch.rock),
        )
    }

    /// One line for the log or a panel.
    pub fn describe(&self) -> String {
        let [x, z] = self.place.at;
        format!(
            "{:10} at {x:6}, {z:6}  {:4} m high, {:4} m of rock overhead, \
             {:3} m above the valley, {}, score {}",
            self.place.name,
            self.height,
            self.cover,
            self.above,
            ground::rock_name(self.patch.rock),
            self.score,
        )
    }
}

/// The shortlists, best first.
pub struct Sites {
    pub vaults: Vec<Site>,
    pub stations: Vec<Site>,
}

impl Sites {
    pub fn places(&self) -> impl Iterator<Item = &Site> {
        self.vaults.iter().chain(&self.stations)
    }
}

/// Looks at every patch of the world. Always gives the same answer, whatever
/// the number of threads.
pub fn find(map: &HeightMap, maps: &GroundMaps, pool: &Pool) -> Sites {
    let land = Land::new(map, maps, pool);
    Sites {
        vaults: land.shortlist(vault_score, VAULT_APART, &VAULT_NAMES),
        stations: land.shortlist(station_score, STATION_APART, &STATION_NAMES),
    }
}

/// The world as the search sees it: whole metres, one height per patch.
struct Land<'a> {
    side: i32,
    /// Ground level in metres, row after row.
    heights: Vec<i32>,
    maps: &'a GroundMaps,
}

/// What the search works out about one patch.
struct Look {
    cover: i32,
    above: i32,
    /// Towards the thickest rock: the way a tunnel would run.
    into_hill: [i32; 2],
    slope: i32,
    /// How much of the ground within 112 m is gentle enough to build on, as a
    /// share of 16 places looked at.
    bench: i32,
    /// Whether there is no landslide debris, till or gravel within 48 m, and
    /// no landslide of today either.
    firm: bool,
    /// Whether there is a stream or river within 800 m.
    water: bool,
}

impl<'a> Land<'a> {
    fn new(map: &HeightMap, maps: &'a GroundMaps, pool: &Pool) -> Self {
        let side = maps.side() as i32;
        let mut heights = vec![0; (side * side) as usize];
        pool.for_each_chunk(&mut heights, side as usize, |z, row| {
            for (x, height) in row.iter_mut().enumerate() {
                let metres = |at: usize| (at as i32 * PATCH + PATCH / 2) as f32;
                let place =
                    WorldPosition::from_metres(0, 0.0, 0).translated([metres(x), 0.0, metres(z)]);
                // Whole metres: the search never needs more.
                *height = map.height_at(&place) as i32;
            }
        });
        Self {
            side,
            heights,
            maps,
        }
    }

    fn inside(&self, x: i32, z: i32) -> bool {
        (0..self.side).contains(&x) && (0..self.side).contains(&z)
    }

    fn height(&self, x: i32, z: i32) -> i32 {
        let at = |value: i32| value.clamp(0, self.side - 1);
        self.heights[(at(z) * self.side + at(x)) as usize]
    }

    fn patch(&self, x: i32, z: i32) -> Patch {
        self.maps.patches()[(z * self.side + x) as usize]
    }

    fn slid_today(&self, x: i32, z: i32) -> bool {
        let index = (z * self.side + x) as usize;
        SLIDES_TODAY[index / 8] >> (7 - index % 8) & 1 == 1
    }

    /// Everything the requirements need about one patch.
    fn look(&self, x: i32, z: i32) -> Look {
        let here = self.height(x, z);
        // How far the valley floor is below: the whole way is looked at,
        // because that is where water, cold air and the player come from.
        let (mut low, mut water) = (here, false);
        for [right, down] in AROUND {
            for step in (STEP..=VALLEY).step_by(STEP as usize) {
                let (there_x, there_z) = (x + right * step, z + down * step);
                if !self.inside(there_x, there_z) {
                    break;
                }
                low = low.min(self.height(there_x, there_z));
                water |= self.patch(there_x, there_z).wetness == OPEN_WATER;
            }
        }
        // The rock a level tunnel could get above it. This one stops at the
        // first ground that is no higher than the entrance, because a tunnel
        // that comes out of the hillside is no tunnel.
        let (mut cover, mut into_hill) = (0, AROUND[0]);
        for direction in AROUND {
            let [right, down] = direction;
            for step in (STEP..=TUNNEL).step_by(STEP as usize) {
                let (there_x, there_z) = (x + right * step, z + down * step);
                if !self.inside(there_x, there_z) {
                    break;
                }
                let there = self.height(there_x, there_z);
                if there <= here {
                    break;
                }
                if there - here > cover {
                    cover = there - here;
                    into_hill = direction;
                }
            }
        }
        let mut bench = 0;
        for right in (-3..=3).step_by(STEP as usize) {
            for down in (-3..=3).step_by(STEP as usize) {
                let (there_x, there_z) = (x + right, z + down);
                if (right != 0 || down != 0)
                    && self.inside(there_x, there_z)
                    && self.slope(there_x, there_z) <= 20
                {
                    bench += 1;
                }
            }
        }
        let firm = (-3..=3).all(|right| {
            (-3..=3).all(|down| {
                let (there_x, there_z) = (x + right, z + down);
                !self.inside(there_x, there_z)
                    || !ground::is_loose(self.patch(there_x, there_z).rock)
                        && !self.slid_today(there_x, there_z)
            })
        });
        Look {
            firm,
            water,
            cover,
            above: here - low,
            into_hill,
            slope: self.slope(x, z),
            bench,
        }
    }

    /// How steeply the ground falls here, in percent.
    fn slope(&self, x: i32, z: i32) -> i32 {
        let drop = |right: i32, down: i32| {
            (self.height(x + right, z + down) - self.height(x - right, z - down)).abs()
        };
        let (across, along) = (drop(1, 0), drop(0, 1));
        (across.max(along) * 100) / (2 * PATCH)
    }

    /// Scores every patch, then takes the best ones that are `apart` metres or
    /// more from each one already taken.
    fn shortlist(
        &self,
        score: impl Fn(&Patch, &Look, [i32; 2]) -> Option<i32>,
        apart: i32,
        names: &[&'static str],
    ) -> Vec<Site> {
        let mut found: Vec<Site> = Vec::new();
        for z in (1..self.side - 1).step_by(STEP as usize) {
            for x in (1..self.side - 1).step_by(STEP as usize) {
                let patch = self.patch(x, z);
                if !worth_looking_at(&patch) || self.slid_today(x, z) {
                    continue;
                }
                let at = [x * PATCH + PATCH / 2, z * PATCH + PATCH / 2];
                if at.iter().any(|metres| !inside_the_world(*metres)) {
                    continue;
                }
                let look = self.look(x, z);
                let Some(score) = score(&patch, &look, at) else {
                    continue;
                };
                let [right, down] = look.into_hill;
                found.push(Site {
                    place: Place {
                        name: "",
                        at,
                        towards: [at[0] + right * 500, at[1] + down * 500],
                    },
                    score,
                    height: self.height(x, z),
                    cover: look.cover,
                    above: look.above,
                    patch,
                });
            }
        }
        // Best first. Places with the same score keep the order they were
        // found in, which is fixed, so this doesn't depend on the machine.
        found.sort_by_key(|site| -site.score);

        let mut chosen: Vec<Site> = Vec::new();
        for mut site in found {
            if chosen.len() == names.len() {
                break;
            }
            let far_enough = chosen.iter().all(|taken| {
                let gap = |axis: usize| (taken.place.at[axis] - site.place.at[axis]).abs();
                gap(0).max(gap(1)) >= apart
            });
            if far_enough {
                site.place.name = names[chosen.len()];
                chosen.push(site);
            }
        }
        chosen
    }
}

/// In whole metres.
fn distance(from: [i32; 2], to: [i32; 2]) -> i32 {
    let square = |axis: usize| (from[axis] - to[axis]).pow(2);
    (square(0) + square(1)).isqrt()
}

/// Whether a site this far along an axis is somewhere the player can reach.
fn inside_the_world(metres: i32) -> bool {
    (FROM_EDGE..=WORLD_METRES - FROM_EDGE).contains(&metres)
}

/// A cheap test, so that the slow look only runs where it could pay off.
fn worth_looking_at(patch: &Patch) -> bool {
    patch.wetness != OPEN_WATER
        && i32::from(ground::hardness(patch.rock)) >= HARD
        && i32::from(patch.wetness) < 160
}

/// What a vault needs: hard rock, a hillside to tunnel into with enough rock
/// overhead, dry ground, a way for water to drain out, and no frost pocket at
/// the entrance. Returns how good it is, or `None` if it fails any of them.
fn vault_score(patch: &Patch, look: &Look, _at: [i32; 2]) -> Option<i32> {
    let wetness = i32::from(patch.wetness);
    let cold = i32::from(patch.cold);
    let meets = look.firm
        && look.cover >= COVER
        && look.above >= DRAINAGE
        && wetness < 140
        && cold <= 110
        && (10..=90).contains(&look.slope);
    if !meets {
        return None;
    }
    let hardness = i32::from(ground::hardness(patch.rock));
    // Each part counts from 0 to 100. Rock overhead counts twice: it is the
    // reason to dig here at all.
    let cover = (look.cover - COVER).clamp(0, 300) / 3;
    Some(
        2 * cover
            + (hardness - HARD) * 100 / 105
            + (140 - wetness) * 100 / 140
            + (look.above - DRAINAGE).clamp(0, 160) * 100 / 160
            + (110 - cold) * 100 / 110,
    )
}

/// What the power station needs: flat ground big enough to build on, hard rock
/// to drill through that no landslide can carry off, a river to cool with but no
/// flooding, and the hot rock of the springs below.
/// Deep wells mean it doesn't have to stand on the springs themselves.
fn station_score(patch: &Patch, look: &Look, at: [i32; 2]) -> Option<i32> {
    let from_springs = distance(at, SPRINGS);
    let wetness = i32::from(patch.wetness);
    let meets = look.firm
        && look.water
        && from_springs <= FROM_SPRINGS
        && look.slope <= 15
        && look.bench >= 8
        && (15..=150).contains(&look.above)
        && wetness < 150;
    if !meets {
        return None;
    }
    let hardness = i32::from(ground::hardness(patch.rock));
    // Room to build counts twice. There is no point in hot rock under a cliff.
    Some(
        2 * (look.bench * 100 / 16)
            + (15 - look.slope) * 100 / 15
            + (hardness - HARD) * 100 / 105
            + (FROM_SPRINGS - from_springs) * 100 / FROM_SPRINGS
            + (150 - wetness) * 100 / 150,
    )
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::{fly_camera::WORLD_METRES, ground, world};

    /// The world, made once: every test here uses the same one, because
    /// making it again for each would take most of the time.
    fn world() -> &'static (HeightMap, GroundMaps) {
        static WORLD: OnceLock<(HeightMap, GroundMaps)> = OnceLock::new();
        WORLD.get_or_init(|| {
            let pool = jobs::background();
            let map = world::make(pool);
            let maps = ground::make(&map, pool);
            (map, maps)
        })
    }

    fn sites(threads: usize) -> Sites {
        let (map, maps) = world();
        find(map, maps, &Pool::new("test", threads))
    }

    #[test]
    fn the_same_sites_come_out_whatever_the_threads() {
        let one = sites(1);
        let four = sites(4);
        let places = |sites: &Sites| -> Vec<(String, i32)> {
            sites
                .places()
                .map(|site| (site.describe(), site.score))
                .collect()
        };
        assert_eq!(places(&one), places(&four));
    }

    #[test]
    fn every_site_meets_its_requirements() {
        let sites = sites(2);
        assert_eq!(sites.vaults.len(), VAULT_NAMES.len(), "not enough vaults");
        assert!(sites.stations.len() >= 2, "{}", sites.stations.len());
        for site in &sites.vaults {
            let what = site.describe();
            assert!(site.cover >= COVER, "{what}");
            assert!(site.above >= DRAINAGE, "{what}");
            assert!(ground::hardness(site.patch.rock) >= HARD as u8, "{what}");
            assert!(site.patch.wetness < 140, "{what}");
            assert!(site.patch.cold <= 110, "{what}");
        }
        for site in &sites.stations {
            let what = site.describe();
            let [x, z] = site.place.at;
            let from_springs = distance([x, z], SPRINGS);
            assert!(from_springs <= FROM_SPRINGS, "{what}");
            assert!((15..=150).contains(&site.above), "{what}");
            assert!(ground::hardness(site.patch.rock) >= HARD as u8, "{what}");
        }
        for site in sites.places() {
            let [x, z] = site.place.at;
            for (right, down) in [(0, 0), (48, 0), (-48, 0), (0, 48), (0, -48)] {
                let place = WorldPosition::from_metres(x + right, 0.0, z + down);
                let rock = world().1.at(&place).rock;
                assert!(!ground::is_loose(rock), "{}", site.describe());
                let patch = |metres: i32| (metres / PATCH) as usize;
                let index = patch(z + down) * world().1.side() + patch(x + right);
                let slides = SLIDES_TODAY[index / 8] >> (7 - index % 8) & 1;
                assert_eq!(slides, 0, "{}", site.describe());
            }
        }
    }

    #[test]
    fn slides_of_today_fit_the_world() {
        let patches = world().1.side().pow(2);
        assert_eq!(SLIDES_TODAY.len(), patches.div_ceil(8));
        // The database and the geological map together mark 42% of it.
        let share = SLIDES_TODAY
            .iter()
            .map(|byte| byte.count_ones())
            .sum::<u32>() as usize
            * 100
            / patches;
        assert!((40..45).contains(&share), "{share}");
    }

    #[test]
    fn sites_are_ranked_and_kept_apart() {
        let sites = sites(2);
        for list in [&sites.vaults, &sites.stations] {
            for pair in list.windows(2) {
                assert!(pair[0].score >= pair[1].score, "out of order");
            }
        }
        for (first, apart) in [
            (&sites.vaults, VAULT_APART),
            (&sites.stations, STATION_APART),
        ] {
            for (index, site) in first.iter().enumerate() {
                for other in &first[index + 1..] {
                    let gap = |axis: usize| (site.place.at[axis] - other.place.at[axis]).abs();
                    assert!(gap(0).max(gap(1)) >= apart, "{}", site.describe());
                }
            }
        }
    }

    #[test]
    fn sites_are_inside_the_world_and_above_the_rivers() {
        let sites = sites(2);
        assert!(!sites.vaults.is_empty());
        for site in sites.places() {
            let [x, z] = site.place.at;
            assert!((0..WORLD_METRES).contains(&x), "{x}");
            assert!((0..WORLD_METRES).contains(&z), "{z}");
            assert_ne!(site.patch.wetness, OPEN_WATER, "{}", site.describe());
        }
    }
}
