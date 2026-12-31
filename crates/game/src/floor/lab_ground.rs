//! The five places of the ground lab, each on three slopes, in the game: pictures for the blanket
//! of litter, and single sticks as models. A prototype for Ales to walk through. docs/GROUND.md
//! says how it chooses, and layers.rs builds the forest floor from it.

use std::sync::Arc;

use render::{
    DEBRIS_PICTURE, LOOSE_COVERS, LOOSE_PICTURE, MOSAIC_PICTURES, MOSAIC_SIDE, Mosaic,
    MosaicPictures, SOIL_PICTURE, Species, TreeShape,
};
use sim::{OPEN_WATER, SOAKED};

use super::{ALL, Planter, SHED_REACH, Site, THIN_TRUNK, kind, litterfall::material, luck};
use crate::{
    damp::{BESIDE_WATER, TYPICAL},
    forest::Trunk,
    random::Random,
    trees::read_experiment,
};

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
// Bare soil and fine debris come after all of them.
const _: () = assert!(place::COUNT * SLOPES == SOIL_PICTURE);
/// Level ground below alder and vine maple. On slopes, loose leaves do it alone.
const BROADLEAVES: u8 = DEBRIS_PICTURE as u8 + 1;
const _: () = assert!(BROADLEAVES as usize + 1 == LOOSE_PICTURE);
/// Where this much of what one sees are leaves, the first cells look like that, and from the
/// second on all of them.
const LEAFY: [f32; 2] = [0.3, 0.75];
/// What the loose pictures show, in their order.
const LOOSE: [usize; LOOSE_COVERS.len()] = [material::LEAVES, material::BARK, material::CONES];

/// The sticks that the lab gives the game, each a model: how long they are in centimetres, and how
/// thick in millimetres. The baker looks for the lab's stick that is closest to each.
pub const LAB_STICKS: [[i32; 2]; 17] = [
    [60, 14],
    [75, 14],
    [105, 13],
    [80, 16],
    [150, 16],
    [135, 19],
    [105, 23],
    [84, 26],
    [165, 28],
    [189, 27],
    [189, 36],
    [189, 44],
    [189, 57],
    [189, 62],
    // With lichen.
    [75, 15],
    [110, 22],
    [165, 42],
];
/// What a stick looks like: dark bark all over, bark in pieces with pale wood between them,
/// only pale wood, bark with crusts of lichen and strands that hang from it, or bark with
/// cushions of moss on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wood {
    Bark,
    Patchy,
    Pale,
    Lichen,
    Mossy,
}
/// For each of them. There are pale ones of every thickness, for sticks that stand up.
pub const LAB_WOODS: [Wood; LAB_STICKS.len()] = {
    use Wood::{Bark, Lichen, Mossy, Pale, Patchy};
    [
        Patchy, Pale, Bark, Patchy, Pale, Mossy, Mossy, Pale, Patchy, Bark, Pale, Mossy, Bark,
        Patchy, Lichen, Lichen, Lichen,
    ]
};
/// How many of the sticks that stand up are pale, and of those that lie, in parts of `ALL`. Ales
/// wants few, and most of them where they are off the ground.
const PALE: [i32; 2] = [150, 18];
/// The same for lichen, in the lowest forests and in the highest: what is off the ground came
/// down not long ago, or never was in the litter.
const LICHEN: [[i32; 2]; 2] = [[45, 4], [120, 16]];
/// How many sticks have moss where it is as damp as at a stream, in parts of `ALL`. None have
/// any where it is no damper than half of all ground, and thin ones never do: moss needs years, and
/// thin wood is gone before that. Ales wants it on some of the damp ones only.
const MOSSY: f32 = 80.0;
const MOSSY_THICK: i32 = 14;

/// How many of the sticks have moss, of `ALL`, at a place with this `Planter::moisture`.
pub(super) fn mossy_at(moisture: u8) -> i32 {
    let damp = f32::from(moisture) / SOAKED as f32;
    let part = (damp - TYPICAL) / (BESIDE_WATER - TYPICAL);
    (part.clamp(0.0, 1.0) * MOSSY) as i32
}
/// The sticks get the numbers of models that this ground replaces, and then numbers after the
/// last one.
pub(super) const NUMBERS: [u8; LAB_STICKS.len()] = {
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
        // With this one, there is no room for another model in the forest.
        after + 7,
        // Mounds around trunks are part of the blanket here.
        kind::MOUND,
        kind::MOUND + 1,
    ]
};
/// How many of them lie on 256 square metres of each place where the usual amount is shed. The lab
/// has more, but thin ones are in the picture as well.
const STICKS: [i32; place::COUNT] = [330, 180, 230, 90, 900];
const BROADLEAF_STICKS: i32 = 220;
/// The same on flat, medium and steep ground, in parts of `ALL`. Ales's recipe for slopes has
/// more thick ones, and most of that comes from its thicker litter. Storm piles have enough.
const STAYING: [i32; SLOPES] = [256, 256, 270];
const STORM_STAYING: [i32; SLOPES] = [256, 215, 165];

/// How much of each picture that isn't loose shows soil, litter, and wood from 5 mm with flakes of bark. The baker
/// counts it, and says if these numbers are old.
pub const SHOWS: [[f32; 3]; LOOSE_PICTURE] = [
    [0.0, 0.929, 0.071],
    [0.0, 0.884, 0.116],
    [0.0, 0.813, 0.187],
    [0.025, 0.935, 0.040],
    [0.002, 0.903, 0.095],
    [0.0, 0.818, 0.182],
    [0.130, 0.808, 0.062],
    [0.0, 0.886, 0.114],
    [0.0, 0.818, 0.182],
    [0.075, 0.823, 0.102],
    [0.0, 0.874, 0.126],
    [0.0, 0.819, 0.181],
    [0.0, 0.887, 0.113],
    [0.0, 0.837, 0.163],
    [0.0, 0.780, 0.220],
    // Bare soil.
    [1.0, 0.0, 0.0],
    // Fine debris.
    [0.0, 0.965, 0.035],
    // Below alder and vine maple.
    [0.0, 0.967, 0.033],
];

/// From these slopes on, in parts of `ALL` for 45 degrees, the lab's medium and steep ground
/// begin: 17 and 33 degrees. The lab makes them for 26 and 42.
const STEEPER: [i32; 2] = [76, 166];
/// How much earlier or later that can be.
const VARIED: i32 = 24;
/// How far from the bark of a trunk its own ground reaches, in sixteenths of a metre.
const FOOT: i32 = 9;
/// This much has to come down for a storm pile, in parts of `ALL`.
const STORM: i32 = 860;
/// How much of the ground is a wet hollow and a dry ridge, of `ALL`. The rest lies under old
/// firs. `moisture` is that of `Planter::moisture`.
fn shares(site: &Site, moisture: u8) -> [i32; 2] {
    let patch = site.patch;
    if moisture == OPEN_WATER {
        return [ALL, 0];
    }
    let part = |value: u8, from: i32, to: i32| {
        ((i32::from(value) - from) * ALL / (to - from)).clamp(0, ALL)
    };
    let wet = part(moisture, 150, 215);
    // Either is enough: a ridge, or rock close below.
    let dry = part(moisture, 75, 30).max(part(patch.rockiness, 40, 130));
    [wet, dry.min(ALL - wet)]
}

/// The number of the picture for a slope.
fn on_slope(place: u8, steep: i32) -> u8 {
    place * SLOPES as u8 + STEEPER.iter().filter(|least| steep >= **least).count() as u8
}

/// How many sticks lie on 256 square metres of ground with this picture.
pub(super) fn sticks_for(picture: u16) -> i32 {
    if picture == u16::from(BROADLEAVES) {
        return BROADLEAF_STICKS;
    }
    let [place, slope] = [usize::from(picture) / SLOPES, usize::from(picture) % SLOPES];
    let staying = if place == usize::from(place::STORM_PILE) {
        STORM_STAYING
    } else {
        STAYING
    };
    STICKS[place] * staying[slope] / ALL
}

/// One of the three models that are closest to a thickness in millimetres, with the right wood
/// if there is one of about that size. `high` is how high the place is for lichen, and `mossy`
/// how many sticks have moss there, both of `ALL`.
pub(super) fn stick_as_thick_as(
    thick: i32,
    stands: bool,
    [high, mossy]: [i32; 2],
    random: &mut Random,
) -> usize {
    let lies = usize::from(!stands);
    let lichen = LICHEN[0][lies] + (LICHEN[1][lies] - LICHEN[0][lies]) * high / ALL;
    let luck = random.below(ALL);
    let special = if luck < lichen {
        Some(Wood::Lichen)
    } else if luck < lichen + PALE[lies] {
        Some(Wood::Pale)
    } else if !stands && thick >= MOSSY_THICK && luck >= ALL - mossy {
        Some(Wood::Mossy)
    } else {
        None
    };
    let mut all: [usize; LAB_STICKS.len()] = std::array::from_fn(|number| number);
    let is_wrong = |number: usize| {
        let model = LAB_STICKS[number][1];
        let is_near = (model * 6..model * 15).contains(&(thick * 10));
        !is_near || {
            let wood = LAB_WOODS[number];
            Some(wood).filter(|wood| !matches!(wood, Wood::Bark | Wood::Patchy)) != special
        }
    };
    all.sort_by_key(|number| {
        let off = (LAB_STICKS[*number][1] - thick).abs();
        (is_wrong(*number), off, *number)
    });
    let right = all.iter().filter(|number| !is_wrong(**number)).count();
    all[random.below(right.clamp(1, 3) as i32) as usize]
}

/// Which loose pieces lie on a cell, and how many, for [`render::cell`]: one kind, chosen by how much
/// of the ground should show each. `luck` is from 0 to 1.
fn strewn(shows: [f32; material::COUNT], luck: f32) -> [u8; 2] {
    let parts = LOOSE.map(|material| shows[material]);
    let all: f32 = parts.iter().sum();
    let mut left = luck * all;
    let mut kind = 0;
    while kind + 1 < parts.len() && left >= parts[kind] {
        left -= parts[kind];
        kind += 1;
    }
    // Pieces lie over each other, so twice as many cover less than twice as much. This is close to
    // the logarithm that would be right, and the same on every computer.
    let many = |covers: f32| (6.0 - 3.0 * covers) * covers / (6.0 - 6.0 * covers + covers * covers);
    let part = many(all.min(0.95)) / many(LOOSE_COVERS[kind]);
    [kind as u8, (part.min(1.0) * 255.0) as u8]
}

/// What the file with the pictures holds.
pub(super) struct Lab {
    pictures: MosaicPictures,
}

impl Lab {
    pub fn load() -> Result<Arc<Self>, String> {
        let named = |error: String| format!("{}: {error}", FILES[0]);
        let file = read_experiment(FILES[0]).map_err(|error| named(error.to_string()))?;
        let pictures = MosaicPictures::read(&file).map_err(|error| named(error.into()))?;
        if pictures.count() != MOSAIC_PICTURES {
            return Err(named("other pictures than the game knows".into()));
        }
        Ok(Arc::new(Self { pictures }))
    }

    pub fn mosaic<'a>(&'a self, cells: &'a [[u16; 4]], version: u32) -> Mosaic<'a> {
        Mosaic {
            pictures: &self.pictures,
            cells,
            version,
        }
    }
}

/// The models of floor.trees with the lab's sticks between them.
pub(super) fn with_sticks(
    mut shapes: Vec<TreeShape>,
    pictures: usize,
) -> Result<Vec<TreeShape>, String> {
    let named = |error: String| format!("{}: {error}", FILES[1]);
    let file = read_experiment(FILES[1]).map_err(|error| named(error.to_string()))?;
    let sticks = Species::read(&file).map_err(|error| named(error.into()))?;
    let are_right = sticks.shapes.len() == NUMBERS.len()
        && (sticks.shapes.iter().zip(LAB_STICKS))
            .all(|(shape, [long, _])| (shape.radius * 200.0 - long as f32).abs() < 25.0);
    let mut meshes = sticks.shapes.iter().flat_map(|shape| &shape.meshes);
    let has_pictures = meshes.all(|mesh| {
        let mut corners = mesh.vertices.iter();
        corners.all(|corner| usize::from(corner.material) < pictures)
    });
    if !has_pictures {
        return Err(named("floor.trees is older and lacks a picture".into()));
    }
    if !are_right {
        return Err(named("other sticks than the game knows".into()));
    }
    for (number, shape) in NUMBERS.into_iter().zip(sticks.shapes) {
        let number = usize::from(number);
        if number < shapes.len() {
            shapes[number] = shape;
        } else {
            shapes.push(shape);
        }
    }
    Ok(shapes)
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
    fn cell(&self, near: &[Trunk], whole: [i32; 2]) -> [u16; 4] {
        let last = self.ground.side() as i32 * sim::PATCH - 3;
        if !whole.iter().all(|at| (2..last).contains(at)) {
            return render::cell(0, 0, [128; 2], [0; 2]);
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
        let [wet, dry] = shares(&site, self.moisture(at, site.patch));
        let fallen = self.fallen(near, whole, sixteenths);
        let chance = random.below(ALL);
        let place = if is_foot {
            place::TRUNK_FOOT
        } else if fallen > STORM && site.patch.wetness != OPEN_WATER {
            place::STORM_PILE
        } else if chance < wet {
            place::WET_HOLLOW
        } else if chance < wet + dry {
            place::DRY_RIDGE
        } else {
            place::OLD_FIRS
        };
        let any = random.below(64);
        let mut picture = on_slope(place, site.steep + random.below(2 * VARIED) - VARIED);
        // On nearly level ground, sticks can lie any way.
        let turn = if site.steep < 18 {
            any
        } else {
            self.downhill(&site)
        };
        let shows = self.lies(near, sixteenths, fallen).shows();
        let is_level = usize::from(picture).is_multiple_of(SLOPES);
        let [first, all] = LEAFY;
        let leafy = (shows[material::LEAVES] - first) / (all - first);
        let is_leafy = (random.below(ALL) as f32) < leafy * ALL as f32;
        if is_leafy && is_level && place != place::TRUNK_FOOT && place != place::STORM_PILE {
            picture = BROADLEAVES;
        }
        let loose = strewn(shows, random.below(ALL) as f32 / ALL as f32);
        let middle = middle.map(|at| at as u8);
        render::cell(picture, turn as u8 * 4, middle, loose)
    }

    pub(super) fn trunks_near(&self, corner: [i32; 2]) -> Vec<Trunk> {
        let middle = corner.map(|at| (at + 8) * 16);
        (self.trunks.near(middle, (9 + SHED_REACH) * 16).copied()).collect()
    }

    /// All cells around a place.
    pub(super) fn cells(&self, around: [i32; 2]) -> Vec<[u16; 4]> {
        const HALF: i32 = MOSAIC_SIDE as i32 / 2;
        const { assert!(render::BLANKET_METRES < 2 * HALF) };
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::land;
    use super::*;

    const HERE: [i32; 2] = [7000, 8400];

    #[test]
    fn a_cell_is_the_same_from_everywhere() {
        let (map, ground, undergrowth) = land();
        let [here, there] = [0, 30].map(|east| {
            let around = [HERE[0] + east, HERE[1]];
            let corners = [-80, 80].map(|far| around.map(|at| at + far));
            Planter::in_layers(map, ground, undergrowth, corners[0], corners[1]).cells(around)
        });
        for index in 0..60 * 90 {
            let [x, z] = [HERE[0] - 20 + index % 60, HERE[1] - 45 + index / 60];
            let at = [x, z].map(|at| (at & 127) as usize);
            assert_eq!(here[at[1] * 128 + at[0]], there[at[1] * 128 + at[0]]);
        }
    }

    #[test]
    fn every_stick_has_its_own_number() {
        for (at, number) in NUMBERS.iter().enumerate() {
            assert!(!NUMBERS[..at].contains(number));
        }
        // And there is one for every thickness.
        for thick in [12, 20, 40, 85] {
            for (stands, luck) in [(false, 3), (false, 4), (true, 5), (true, 6)] {
                let model = stick_as_thick_as(thick, stands, [128, 64], &mut Random(luck));
                let larger = thick as f32 / LAB_STICKS[model][1] as f32;
                assert!((0.6..1.5).contains(&larger), "{thick} {larger}");
            }
        }
    }

    #[test]
    fn leaves_lie_below_broadleaf_trees_only() {
        let (map, ground, undergrowth) = land();
        // Cells with leaves and all cells, below conifers alone and mostly broadleaf trees.
        let mut counts = [[0; 2]; 2];
        for place in [[6860, 7050], [5842, 6944], [9900, 6100], [3630, 3060]] {
            let [from, to] = [-64, 64].map(|far| place.map(|at| at + far));
            let planter = Planter::in_layers(map, ground, undergrowth, from, to);
            let conditions = planter.conditions.as_ref().expect("it has layers");
            let cells = planter.cells(place);
            for index in 0..60 * 60 {
                let whole = [index % 60, index / 60];
                let whole = [0, 1].map(|axis| place[axis] - 30 + whole[axis]);
                let [x, z] = whole.map(|at| (at & 127) as usize);
                let [picture, _, _, loose] = cells[z * MOSAIC_SIDE + x];
                let [kind, many] = loose.to_le_bytes();
                let has_leaves = picture == u16::from(BROADLEAVES) || kind == 0 && many > 25;
                let trees = conditions.at(whole.map(|at| at as f32)).trees;
                let which = match trees.share(6) + trees.share(7) {
                    0.0 => 0,
                    0.4.. => 1,
                    _ => continue,
                };
                counts[which][0] += i32::from(has_leaves);
                counts[which][1] += 1;
            }
        }
        println!("cells with leaves, below conifers and broadleaf trees: {counts:?}");
        assert!(counts[0][1] > 1000 && counts[0][0] == 0, "{counts:?}");
        assert!(counts[1][1] > 300 && counts[1][0] * 10 > counts[1][1] * 8);
    }

    #[test]
    fn as_much_is_strewn_as_should_show() {
        for shows in [[0.7, 0.1, 0.12, 0.03, 0.05], [0.8, 0.0, 0.0, 0.05, 0.15]] {
            let mut found = [0.0; LOOSE.len()];
            for luck in 0..1000 {
                let [kind, many] = strewn(shows, luck as f32 / 1000.0);
                let kind = usize::from(kind);
                let gaps = (1.0 - LOOSE_COVERS[kind]).powf(f32::from(many) / 255.0);
                found[kind] += (1.0 - gaps) / 1000.0;
            }
            let all: f32 = LOOSE.iter().map(|material| shows[*material]).sum();
            for (kind, (found, material)) in found.iter().zip(LOOSE).enumerate() {
                // A picture has only so many pieces, so there can be fewer than wanted.
                let wanted = shows[material] * (LOOSE_COVERS[kind] / all).min(1.0);
                assert!((found - wanted).abs() < 0.015, "{found} {material}");
            }
        }
    }

    /// Ales wants to walk through all fifteen, so none may be missing.
    #[test]
    fn all_places_and_slopes_are_in_the_world() {
        let (map, ground, undergrowth) = land();
        let mut found = [0; LOOSE_PICTURE];
        let mut all = 0;
        for index in 0..60 {
            let around = [1500 + index % 8 * 1700, 1500 + index / 8 * 1700];
            let to = around.map(|at| at + 64);
            let from = around.map(|at| at - 64);
            let planter = Planter::in_layers(map, ground, undergrowth, from, to);
            for cell in planter.cells(around) {
                found[usize::from(cell[0])] += 1;
                all += 1;
            }
        }
        let shares = found.map(|count| count as f32 * 100.0 / all as f32);
        println!("percent of the ground: {shares:.1?}");
        let own = shares.iter().take(SOIL_PICTURE);
        assert!(
            own.chain([&shares[usize::from(BROADLEAVES)]])
                .all(|share| *share > 0.05),
            "{shares:?}"
        );
        assert!(shares.iter().all(|share| *share < 40.0), "{shares:?}");
    }
}
