//! Sword ferns, lady ferns and deer ferns for the game, from the recipes of the plant lab in `tools/plant_lab/recipes`.
//! The lab draws every leaflet. Here a frond is one bent strip with a picture of its
//! leaflets, which is drawn from the same numbers. What is random has the same strength as in
//! the lab, but not the same luck.

use game::Random;
use std::f32::consts::{PI, TAU};

use render::{GROWN_BARK, TreeMesh, TreeShape, TreeVertex, slope_pixel};

use crate::{
    floor::{both, scaled},
    floor_images::{Color, Picture, step},
    tree_images::{Image, SIDE, mix},
    trees::{Vector, add, cross, unit},
};

/// The text of a recipe, as the lab copies it.
pub struct Recipe(pub(crate) &'static str);

macro_rules! recipe {
    ($name:literal) => {
        Recipe(include_str!(concat!(
            "../../plant_lab/recipes/sword_fern",
            $name,
            ".json"
        )))
    };
}

pub const AVERAGE: Recipe = recipe!("");
pub const SMALL: Recipe = recipe!("_small");
/// The two that aren't sword ferns.
pub const LADY: Recipe = Recipe(include_str!("../../plant_lab/recipes/lady_fern.json"));
pub const DEER: Recipe = Recipe(include_str!("../../plant_lab/recipes/deer_fern.json"));
/// In the order of `kind::YOUNG_FERN` and the others in the game's floor.rs.
pub const FORMS: [Recipe; 7] = [
    recipe!("_young"),
    recipe!("_old"),
    recipe!("_sun"),
    recipe!("_double"),
    recipe!("_giant"),
    recipe!("_half"),
    recipe!("_uneven"),
];

impl Recipe {
    /// What comes after a name, up to the next comma or bracket. The lab's own test makes
    /// sure that its files have every number.
    /// `part` is "p" for numbers and "c" for colours, because some names are in both.
    fn text(&self, part: &str, name: &str) -> &str {
        let part = self.0.find(&format!("\"{part}\":{{")).unwrap_or(0);
        let start = self.0[part..].find(&format!("\"{name}\":"));
        let start = start.unwrap_or_else(|| panic!("a recipe has no {name:?}"));
        let start = part + start + name.len() + 3;
        let rest = &self.0[start..];
        rest[..rest.find([',', '}']).unwrap_or(rest.len())].trim()
    }

    pub(crate) fn number(&self, name: &str) -> f32 {
        let text = self.text("p", name);
        (text.parse()).unwrap_or_else(|_| panic!("{name:?} is {text:?} in a recipe"))
    }

    /// With all digits, for what has to be exactly as in the lab.
    pub(crate) fn exact(&self, name: &str) -> f64 {
        let text = self.text("p", name);
        (text.parse()).unwrap_or_else(|_| panic!("{name:?} is {text:?} in a recipe"))
    }

    /// The same, or 0 where a recipe is older than the slider.
    pub(crate) fn number_or_none(&self, name: &str) -> f32 {
        if self.0.contains(&format!("\"{name}\":")) {
            self.number(name)
        } else {
            0.0
        }
    }

    /// As light, and not as a screen shows it.
    pub(crate) fn color(&self, name: &str) -> Color {
        let text = self
            .text("c", name)
            .trim_matches('"')
            .trim_start_matches('#');
        let all = u32::from_str_radix(text, 16).unwrap_or_else(|_| panic!("{name:?}: {text:?}"));
        [16, 8, 0].map(|shift| ((all >> shift & 255) as f32 / 255.0).powf(2.2))
    }

    /// Living leaves, from 0 for the freshest to 1 for the oldest.
    fn green(&self, age: f32) -> Color {
        let [new, old] = [self.color("new"), self.color("old")];
        [0, 1, 2].map(|part| mix(new[part], old[part], 0.35 + 0.65 * age))
    }
}

/// From -1 to 1.
pub(crate) fn even(random: &mut Random) -> f32 {
    random.between(-1.0, 1.0)
}

/// Pictures keep the square root of light.
pub(crate) fn root(color: Color) -> Color {
    color.map(|part| part.max(0.0).sqrt() * 255.0)
}

/// How many pixels wide and tall the pictures for close ferns are: 0.3 mm of a frond each.
/// Those of shrubs.rs are as large.
pub const LARGE: [usize; 2] = [512, 2048];
/// Which of the large pictures it is: they come after those of huckleberry.
const LADY_FROND: u8 = GROWN_BARK + 14;
/// Fronds without spores in its left half, and those with spores in its right half.
const DEER_FRONDS: u8 = GROWN_BARK + 16;

/// A frond as [`paint`] makes it, for ferns that are not close.
pub fn picture(recipe: &Recipe, seed: u64) -> Image {
    let [picture, _] = paint(recipe, seed, [SIDE; 2], 1.0, false);
    picture
}

/// Both kinds of fronds of a deer fern beside each other.
fn deer(size: [usize; 2], shaded: f32) -> [Image; 2] {
    let half = [size[0] / 2, size[1]];
    let [leafy, spores] =
        [false, true].map(|spores| paint(&DEER, 703 + u64::from(spores), half, shaded, spores));
    [0, 1].map(|which| {
        let rows = leafy[which]
            .chunks(half[0])
            .zip(spores[which].chunks(half[0]));
        rows.flat_map(|(left, right)| [left, right].concat())
            .collect()
    })
}

/// Its leaflets are only a few pixels wide, so this is painted taller and then made smaller:
/// it has to cover as much as the large one.
pub fn deer_picture() -> Image {
    const TIMES: usize = 4;
    let [tall, _] = deer([SIDE, SIDE * TIMES], 1.0);
    let small = (0..SIDE * SIDE).map(|index| {
        let first = index / SIDE * TIMES * SIDE + index % SIDE;
        let all = [0, 1, 2, 3].map(|row| tall[first + row * SIDE]);
        let solid = || all.iter().filter(|pixel| pixel[3] > 127);
        let count = solid().count();
        if count == 0 {
            return all[0];
        }
        let [red, green, blue] = [0, 1, 2].map(|part| {
            let sum: usize = solid().map(|pixel| usize::from(pixel[part])).sum();
            (sum / count) as u8
        });
        // Half and half goes to every other pixel.
        let is_solid = count * 2 > TIMES || (count * 2 == TIMES && index % 2 == 0);
        [red, green, blue, if is_solid { 255 } else { 0 }]
    });
    small.collect()
}

pub fn deer_pictures() -> Vec<Image> {
    deer(LARGE, 0.4).into()
}

/// For close ferns: the same two fronds, each with its normal map.
pub fn large_pictures() -> Vec<Image> {
    let kinds = [(&AVERAGE, 700), (&FORMS[6], 701)];
    // The normal map does most of the light and shade.
    let pictures = kinds.map(|(recipe, seed)| paint(recipe, seed, LARGE, 0.4, false));
    pictures.into_iter().flatten().collect()
}

/// Where the leaflets of a frond sit. They shrink towards the tip, so an even distance looks
/// sparse there. Above 0, `pack` keeps the distance at the base and adds leaflets towards the
/// tip. At 2/3 the distance shrinks as they do, which looks even, and at 1 it shrinks faster.
/// Below 0 none are added, and the distance grows towards the tip, 6 times in all at -1.
/// The lab's `spacing` is the same.
struct Spacing {
    pack: f32,
    /// For [`leaflet_size`].
    shrinks: [f32; 2],
    /// How many leaflets are below each of the places, which are evenly apart.
    below: Vec<f32>,
}

impl Spacing {
    const PLACES: usize = 200;

    fn new(pack: f32, shrinks: [f32; 2]) -> Self {
        let mut spacing = Self {
            pack,
            shrinks,
            below: vec![0.0],
        };
        let mut sum = 0.0;
        for place in 0..Self::PLACES {
            sum += spacing.density((place as f32 + 0.5) / Self::PLACES as f32);
            spacing.below.push(sum / Self::PLACES as f32);
        }
        spacing
    }

    fn density(&self, along: f32) -> f32 {
        if self.pack > 0.0 {
            leaflet_size(along, self.shrinks)
                .max(0.2)
                .powf(-1.5 * self.pack)
        } else {
            (self.pack * 6.0f32.ln() * along).exp()
        }
    }

    /// How many times as many leaflets there are as without `pack`.
    fn more(&self) -> f32 {
        self.below[Self::PLACES].max(1.0)
    }

    /// Where a leaflet sits when the part `even` of all is below it, and how far apart they
    /// are there: 1 is the average distance.
    fn at(&self, even: f32) -> [f32; 2] {
        if self.pack.abs() < 1e-4 {
            return [even, 1.0];
        }
        let all = self.below[Self::PLACES];
        let wanted = even * all;
        let next = self.below.partition_point(|&below| below <= wanted);
        let next = next.clamp(1, Self::PLACES);
        let [low, high] = [self.below[next - 1], self.below[next]];
        let along = ((next - 1) as f32 + (wanted - low) / (high - low)) / Self::PLACES as f32;
        [along, all / self.density(along)]
    }
}

/// How leaflets shrink towards the tip of a frond, from 1 to 0. The first power says how late
/// they begin to, and the second how blunt the tip is.
fn leaflet_size(along: f32, [late, blunt]: [f32; 2]) -> f32 {
    (1.0 - along.powf(late)).max(0.0).powf(blunt)
}

/// One leaflet in a picture. Everything is in lengths of the frond.
struct Leaf {
    from: [f32; 2],
    /// Where what it grows on points, and which side of that it grows towards.
    axes: [[f32; 2]; 2],
    /// Between both.
    angle: f32,
    long: f32,
    /// Of its width.
    half: f32,
    /// How steeply it hangs, and how far it is turned about its own length.
    hang: f32,
    cant: f32,
    light: f32,
    /// How far up the frond it is, from 0 to 1.
    along: f32,
}

impl Leaf {
    /// Where it points, and what is across it: that side faces the tip of what it grows on.
    fn directions(&self, angle: f32) -> [[f32; 2]; 2] {
        let [tip, out] = self.axes;
        let (sin, cos) = angle.sin_cos();
        [
            [0, 1].map(|axis| tip[axis] * cos + out[axis] * sin),
            [0, 1].map(|axis| tip[axis] * sin - out[axis] * cos),
        ]
    }
}

/// Paints one pixel: where, its colour and how the surface lies there.
type Dot<'a> = dyn FnMut([f32; 2], Color, [f32; 2]) + 'a;

/// What all leaflets of a frond have in common.
struct LeafletLook {
    fresh: Color,
    vein: Color,
    shaded: f32,
    /// Of the picture, and how wide it is in lengths of the frond.
    pixels: [f32; 2],
    wide: f32,
    /// The slider for the base and for the tip.
    outline: [f32; 2],
    /// How deep and how many.
    teeth: [f32; 2],
    ear: f32,
    groove: f32,
    /// How far both halves stand up, or hang below 0, and how far the tip hangs.
    fold: f32,
    curl: f32,
    scurve: f32,
    sickle: f32,
    rib: f32,
}

impl LeafletLook {
    /// How many steps are needed along this length, so that no gaps are left.
    fn steps(&self, long: f32) -> usize {
        let fine = (self.pixels[0] / self.wide).max(self.pixels[1]);
        (long * fine * 1.6).ceil().max(4.0) as usize
    }

    fn paint(&self, leaf: &Leaf, dot: &mut Dot) {
        let [base, tip] = self.outline;
        let outline = |t: f32| t.powf(base) * (1.0 - t).powf(tip);
        let widest = outline(base / (base + tip));
        let &Leaf {
            long,
            half,
            hang,
            cant,
            light,
            along,
            ..
        } = leaf;
        let mut place = leaf.from;
        let mut angle = leaf.angle;
        let steps = self.steps(long);
        let across = (half * self.pixels[1] * 2.2).ceil().max(2.0) as i32;
        for index in 0..steps {
            let t = (index as f32 + 0.5) / steps as f32;
            let [ahead, beside] = leaf.directions(angle);
            let tooth = 1.0 - self.teeth[0] * (t * self.teeth[1]).fract();
            let half_here = half * outline(t.clamp(0.015, 0.99)) / widest * tooth;
            let ear = self.ear * half * 0.84 * (1.0 - step(0.08, 0.26, t));
            for v in -across..=across {
                let v = v as f32 / across as f32;
                let far = v * (half_here + if v > 0.0 { ear } else { 0.0 });
                let groove = v.signum() * (1.0 - 0.5 * v.abs());
                let groove = 1.0 + 0.34 * self.shaded * self.groove * groove;
                let wave = 1.0 + 0.16 * self.shaded * self.scurve * (TAU * t).cos();
                let inner = mix(0.62, 1.0, step(0.0, 0.22, t));
                let rib = self.rib * 0.7 * (1.0 - step(0.03, 0.2, v.abs())) * (1.0 - t);
                // In the shade of the next one, which also keeps them apart to the eye.
                let groove = groove * mix(1.0, 0.45, step(0.35, 1.0, -v));
                let color = [0, 1, 2].map(|part| {
                    let green = self.fresh[part] * light * groove * wave * mix(0.94, 1.12, along);
                    mix(green, self.vein[part], rib) * inner
                });
                // The upper side faces the tip of the frond, both halves face the rib,
                // and the edges roll down.
                let leans = cant.tan().clamp(-0.9, 0.9)
                    - 1.1 * self.groove * (v * 6.0).clamp(-1.0, 1.0)
                    - 0.9 * self.fold * v.signum() * mix(0.4, 1.8, v.abs())
                    + 0.5 * v.signum() * step(0.7, 1.0, v.abs());
                // The S-curve, and thin veins that run forwards from the rib.
                let veins = ((t * self.teeth[1] - v.abs() * 0.8) * TAU).sin();
                let rises = hang.clamp(-0.6, 0.6)
                    + (self.curl * 0.9 * t).tan()
                    + 0.45 * self.scurve * (TAU * t).cos()
                    - 0.3 * self.rib * veins;
                dot(
                    [place[0] + beside[0] * far, place[1] + beside[1] * far],
                    color,
                    [0, 1].map(|axis| beside[axis] * leans + ahead[axis] * rises),
                );
            }
            for (place, ahead) in place.iter_mut().zip(ahead) {
                *place += ahead * long / steps as f32;
            }
            angle -= self.sickle * 0.9 / steps as f32;
        }
    }
}

/// Leaflets that are small fronds themselves, as in lady fern: `twice` in the lab's page.
struct SmallLeaves {
    pairs: usize,
    spacing: Spacing,
    /// Of a leaflet's length, and of their own.
    long: f32,
    wide: f32,
    /// In radians.
    angle: f32,
    /// The length of a frond in metres.
    metres: f32,
    /// How wide one pixel is.
    pixel: f32,
}

impl SmallLeaves {
    const SHRINKS: [f32; 2] = [1.0, 0.7];

    fn new(recipe: &Recipe, pixels: [f32; 2]) -> Option<Self> {
        let twice = recipe.number_or_none("twice");
        (twice > 0.0).then(|| {
            let p = |name| recipe.number(name);
            let spacing = Spacing::new(p("tpack"), Self::SHRINKS);
            Self {
                pairs: (twice * spacing.more()).round().max(3.0) as usize,
                spacing,
                long: p("twide") * 0.5,
                wide: p("lwid").max(0.35),
                angle: p("tang").to_radians(),
                metres: p("long") / 100.0,
                pixel: p("wide") / 100.0 / pixels[0],
            }
        })
    }

    fn paint(&self, leaflet: &Leaf, look: &LeafletLook, random: &mut Random, dot: &mut Dot) {
        let [ahead, beside] = leaflet.directions(leaflet.angle);
        let at = |t: f32| [0, 1].map(|axis| leaflet.from[axis] + ahead[axis] * leaflet.long * t);
        // The thin stalk of the leaflet.
        let thick = (0.0007 / self.metres).min(leaflet.long * 0.008);
        let color = [0, 1, 2]
            .map(|part| mix(look.fresh[part], look.vein[part], 0.35) * leaflet.light * 0.95);
        let steps = look.steps(leaflet.long);
        for index in 0..steps {
            let t = index as f32 / steps as f32;
            let half = (thick * mix(1.0, 0.4, t)).max(0.6 * self.pixel);
            for part in [-1.0, -0.5, 0.0, 0.5, 1.0f32] {
                let place = [0, 1].map(|axis| at(t)[axis] + beside[axis] * half * part);
                dot(place, color, beside.map(|axis| axis * part));
            }
        }
        for number in 0..self.pairs {
            for side in [-1.0f32, 1.0] {
                let even_place = (number as f32 + 0.5 + side * 0.12) / (self.pairs as f32 + 0.3);
                let [t, gap] = self.spacing.at(even_place);
                let size = leaflet_size(t, Self::SHRINKS) * random.between(0.9, 1.1);
                let long = leaflet.long * self.long * size;
                // As in the lab, those below 0.8 mm are left out.
                if long * self.metres < 0.0008 {
                    continue;
                }
                let room = leaflet.long / self.pairs as f32 * 1.05 * gap;
                look.paint(
                    &Leaf {
                        from: at(t),
                        axes: [ahead, beside.map(|part| part * side)],
                        angle: self.angle - (22.0 * t).to_radians(),
                        long,
                        half: (long * self.wide).min(room) / 2.0,
                        hang: leaflet.hang * 0.5 + 0.08 * even(random),
                        cant: leaflet.cant,
                        light: leaflet.light * random.between(0.94, 1.06),
                        along: leaflet.along,
                    },
                    dot,
                );
            }
        }
    }
}

/// The same for lady fern, whose picture comes after those of all other plants.
pub fn lady_pictures() -> Vec<Image> {
    paint(&LADY, 702, LARGE, 0.4, false).into()
}

/// A frond from its stalk at the top of the picture to its tip, and how its surface lies: see
/// [`slope_pixel`]. The picture is as wide as the frond. It has the colour of the youngest
/// leaves, and models make that darker. `shaded` is how much light and shade it shows, and
/// `spores` whether it is one of the thin, upright fronds of a deer fern.
fn paint(recipe: &Recipe, seed: u64, size: [usize; 2], shaded: f32, spores: bool) -> [Image; 2] {
    let p = |name| {
        let change = match name {
            "wide" if spores => SPORES_WIDE,
            "lwid" if spores => 0.35,
            "pairs" if spores => recipe.number("fpairs"),
            "long" if spores => SPORES_LONG,
            _ => 1.0,
        };
        recipe.number(name) * change
    };
    let fresh = recipe.green(0.0);
    let [red, green, blue] = root(fresh).map(|part| part as u8);
    let mut picture = vec![[red, green, blue, 0]; size[0] * size[1]];
    let shine = recipe.number("gloss");
    let mut slopes = vec![slope_pixel([0.0; 2], shine); size[0] * size[1]];
    let pixels = size.map(|side| side as f32);
    let mut random = Random(seed);
    // Everything is in lengths of the frond.
    let wide = p("wide") / 100.0;
    let mut dot = |[x, y]: [f32; 2], color: Color, slope: [f32; 2]| {
        let at = [(0.5 + x / wide) * pixels[0], y * pixels[1]].map(f32::floor);
        if (0..2).all(|axis| (0.0..pixels[axis]).contains(&at[axis])) {
            let [red, green, blue] = root(color).map(|part| part.min(255.0) as u8);
            let index = at[1] as usize * size[0] + at[0] as usize;
            picture[index] = [red, green, blue, 255];
            slopes[index] = slope_pixel(slope, shine);
        }
    };
    let stalk = p("stalk") / 100.0;
    let leafy = 1.0 - stalk;
    let shrinks = [p("high"), 0.85];
    let spacing = Spacing::new(recipe.number_or_none("pack"), shrinks);
    let pairs = (p("pairs") * spacing.more()).round() as usize;
    let rough = p("uneven");
    let [vein, wood, dry] = ["vein", "wood", "dead"].map(|name| recipe.color(name));
    let small = SmallLeaves::new(recipe, pixels);
    let is_sword = Fern::of(recipe) == Fern::Sword;
    let look = LeafletLook {
        fresh,
        vein,
        shaded,
        pixels,
        wide,
        outline: [p("base"), p("tip")],
        teeth: [p("teeth"), p("tcount")],
        ear: p("ear"),
        groove: p("groove"),
        // The pictures of sword ferns leave both out.
        fold: if is_sword { 0.0 } else { p("fold") },
        curl: if is_sword { 0.0 } else { p("curl") },
        scurve: p("scurve"),
        sickle: p("sickle"),
        rib: p("vein"),
    };
    let lean = p("lang").to_radians();
    for number in 0..pairs {
        for side in [-1.0f32, 1.0] {
            if random.between(0.0, 1.0) < p("lost") {
                continue;
            }
            let even_place = (number as f32 + 0.5 + side * 0.14) / (pairs as f32 + 0.2);
            let [along, gap] = spacing.at(even_place);
            let low = mix(1.0 - p("low"), 1.0, step(0.0, 0.3, along));
            let size = low * leaflet_size(along, shrinks);
            let size = size * random.between(0.93, 1.05) * (1.0 - rough * random.between(0.0, 0.4));
            // Those that hang or stand up look shorter, and turned ones narrower.
            let hang = p("ldrop") * 0.6 + 0.75 * rough * even(&mut random);
            let cant = p("cant") + even(&mut random) * 70.0 * rough;
            let cant = cant.to_radians();
            let long = wide * 0.485 / lean.sin().max(0.35) * size;
            let half = (long * p("lwid")).min(leafy / pairs as f32 * 1.4 * gap) / 2.0;
            let half = half * cant.cos().abs().max(0.35);
            let long = (long * hang.atan().cos()).max(0.003);
            let spread = (4.0 + 30.0 * rough) * even(&mut random);
            // Which way it faces decides how much light it catches.
            let light =
                random.between(0.86, 1.1) * mix(1.0, 0.72 + 0.28 * cant.cos(), 0.8 * shaded);
            let leaf = Leaf {
                from: [side * 0.001, stalk + leafy * along],
                axes: [[0.0, 1.0], [side, 0.0]],
                angle: lean - (34.0 * along.powi(3) - spread).to_radians(),
                long,
                half,
                hang,
                cant,
                light,
                along,
            };
            match &small {
                Some(small) => small.paint(&leaf, &look, &mut random, &mut dot),
                None => look.paint(&leaf, &mut dot),
            }
        }
    }
    // The stalk: brown and scaly below, greener and thinner further up. Below spores all of it
    // is brown.
    let young = if is_sword { vein } else { recipe.color("twig") };
    let thick = p("rthick") / 1000.0 / (p("long") / 100.0);
    for row in 0..size[1] * 2 {
        let y = row as f32 / (size[1] * 2) as f32;
        let half = thick / 2.0 * mix(1.5, 0.35, y);
        let half = half.max(0.7 * wide / pixels[0]);
        for column in -12..=12 {
            let part = column as f32 / 12.0;
            let light = 1.15 - 0.5 * part.abs();
            let color = [0, 1, 2]
                .map(|index| {
                    let green = if spores { 0.0 } else { step(0.0, 0.4, y) };
                    mix(wood[index], mix(young[index], fresh[index], 0.5), green)
                })
                .map(|part| part * light);
            dot([part * half, y], color, [part * 1.2, 0.0]);
        }
    }
    for _ in 0..(p("scales") * 170.0) as i32 {
        let from = [
            even(&mut random) * thick,
            random.between(0.0, 1.0).powf(1.4) * stalk * 1.2,
        ];
        let [out, light] = [even(&mut random), random.between(0.6, 1.3)];
        let steps = size[1] / 20;
        for index in 0..steps {
            let far = index as f32 / steps as f32 * 0.011;
            // About 1 mm wide.
            for shift in 0..size[1] / 512 * 2 {
                let y = from[1] + far * 0.8 + shift as f32 * 0.6 / pixels[1];
                dot(
                    [from[0] + out * far, y],
                    dry.map(|part| part * light),
                    [out * 0.4, 0.0],
                );
            }
        }
    }
    [picture, slopes]
}

/// How much longer fronds with spores are than others, and how wide for their length.
const SPORES_LONG: f32 = 1.25;
const SPORES_WIDE: f32 = 0.8;

#[derive(Clone, Copy, PartialEq)]
enum Fern {
    Sword,
    Lady,
    Deer,
}

impl Fern {
    /// Each has something in its recipe that the others don't.
    fn of(recipe: &Recipe) -> Self {
        if recipe.number_or_none("twice") > 0.0 {
            Self::Lady
        } else if recipe.number_or_none("fertile") > 0.0 {
            Self::Deer
        } else {
            Self::Sword
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Alive,
    /// Brown, and lying down.
    Dead,
    /// Still rolled up.
    New,
    /// Alive too, but thin and upright.
    Spores,
}

struct Frond {
    from: Vector,
    heading: f32,
    /// Of a circle.
    rise: f32,
    long: f32,
    state: State,
}

/// The curve of the lab's page: `frond` in index.html.
fn frond(mesh: &mut TreeMesh, recipe: &Recipe, frond: &Frond, random: &mut Random, near: bool) {
    let p = |name| recipe.number(name);
    let hangs = p("half") > 0.5;
    let state = frond.state;
    let swing = even(random) * p("swing");
    let age = random.between(0.0, 1.0);
    let own = 2.4 * random.between(0.0, 1.0).powf(1.6);
    let rough = p("uneven") * mix(1.0, own, p("uvary")) * (1.0 + p("uage") * (age * 2.0 - 1.0));
    let arch = p("arch").to_radians();
    let angle = |t: f32| match state {
        State::Spores => frond.rise - 0.22 * arch * t.powf(1.35),
        State::Alive => {
            let curl = p("tipcurl") * 2.2 * step(0.45, 1.0, t).powf(1.5);
            frond.rise - arch * t.powf(1.35) - curl
        }
        State::Dead if hangs => mix(0.2, -1.35, step(0.0, 0.35, t)),
        State::Dead => mix(0.5, -0.12, step(0.0, 0.35, t)),
        State::New => frond.rise + step(0.35, 1.0, t) * 9.0 * t,
    };
    let ahead = |t: f32| {
        let (up, out) = angle(t).sin_cos();
        let (sin, cos) = (frond.heading + swing * t * 1.1).sin_cos();
        [out * cos, up, out * sin]
    };
    let fern = Fern::of(recipe);
    let pieces = match (state, near) {
        // One of many low plants, whose fronds hardly bend.
        (State::Alive | State::Dead | State::Spores, true) if fern == Fern::Deer => 6,
        (State::New, _) | (_, true) => 12,
        (_, false) => 2,
    };
    const STEPS: usize = 36;
    let fresh = root(recipe.green(0.0));
    let shade = random.between(0.92, 1.0);
    let color = match state {
        State::Alive | State::Spores => root(recipe.green(age)),
        State::Dead => root(recipe.color("dead")),
        State::New => root(recipe.color("vein")),
    };
    // The picture has the lightest colour, so this only makes it darker.
    let color = [0, 1, 2].map(|part| (color[part] / fresh[part] * 255.0 * shade).min(255.0) as u8);
    let wide = match (state, near) {
        (State::New, _) => frond.long * 0.045,
        (State::Spores, _) => frond.long * p("wide") / 100.0 * SPORES_WIDE,
        (_, true) => frond.long * p("wide") / 100.0,
        // Half of them are missing.
        (_, false) => frond.long * p("wide") / 100.0 * 1.5,
    };
    let is_uneven = rough > 0.32 || state == State::Dead;
    let material = match (near, is_uneven) {
        (true, _) if fern == Fern::Lady => LADY_FROND,
        (false, _) if fern == Fern::Lady => Picture::LadyFern as u8,
        (true, _) if fern == Fern::Deer => DEER_FRONDS,
        (false, _) if fern == Fern::Deer => Picture::DeerFern as u8,
        // After each large picture comes its normal map.
        (true, _) => GROWN_BARK + if is_uneven { 2 } else { 0 },
        (false, true) => Picture::UnevenFern as u8,
        (false, false) => Picture::SwordFern as u8,
    };
    // Perked up like an open book, or hanging on both sides.
    let lift = wide * (0.1 - 0.32 * p("ldrop") + 0.25 * rough * even(random));
    let roll = even(random) * (0.12 + 0.6 * rough) + even(random) * p("twist") * 0.5;
    // Which part of the picture it shows, a little inside, so that no neighbour shows.
    let [middle, reach] = match (fern, state) {
        (Fern::Deer, State::Spores) => [0.75, 0.247],
        (Fern::Deer, _) => [0.25, 0.247],
        _ => [0.5, 0.5],
    };
    let first = mesh.vertices.len() as u32;
    let mut place = frond.from;
    for index in 0..=STEPS {
        let t = index as f32 / STEPS as f32;
        if index > 0 {
            let shorter = match state {
                State::New => 1.0 - 0.72 * step(0.3, 0.9, t),
                _ => 1.0,
            };
            let middle = ahead(t - 0.5 / STEPS as f32);
            place = add(place, middle, frond.long * shorter / STEPS as f32);
            if !hangs {
                place[1] = place[1].max(0.012);
            }
        }
        if index % (STEPS / pieces) != 0 {
            continue;
        }
        let forwards = ahead(t);
        let (sin, cos) = (frond.heading + swing * t * 1.1).sin_cos();
        let level = [-sin, 0.0, cos];
        // The upper side of the frond.
        let above = cross(level, forwards);
        let across = unit(add(scaled(level, roll.cos()), above, roll.sin()));
        let up = cross(across, forwards);
        for side in [-1.0f32, 0.0, 1.0] {
            let corner = add(place, across, side * wide * 0.5);
            mesh.vertices.push(TreeVertex {
                position: add(corner, up, side.abs() * lift),
                // How it really lies: the shader makes the light softer.
                normal: unit(add(up, across, -side * 0.3)),
                open_sky: mix(0.4, if state == State::Dead { 0.5 } else { 1.0 }, t.sqrt()),
                color,
                material,
                uv: [middle + side * reach, t * 0.998],
                along_branch: t * frond.long * 2.0,
                moment: (frond.heading / TAU).rem_euclid(1.0),
            });
        }
    }
    for piece in 0..pieces as u32 {
        for half in 0..2 {
            let here = first + piece * 3 + half;
            let next = here + 3;
            (mesh.indices).extend([here, here + 1, next + 1, here, next + 1, next]);
        }
    }
}

/// One plant. A half fern grows towards +x, and its middle is where it holds on.
pub fn fern(recipe: &Recipe, seed: u64) -> TreeShape {
    let p = |name| recipe.number(name);
    both(|mesh, near| {
        let mut random = Random(seed);
        let crowns = p("crowns") as u32;
        let turn = random.between(0.0, PI);
        for crown in 0..crowns {
            let away = turn + crown as f32 / crowns as f32 * TAU;
            let far = if crowns > 1 { p("apart") / 200.0 } else { 0.0 };
            let middle = [away.cos() * far, 0.0, away.sin() * far];
            let smaller = if crown > 0 { 0.8 } else { 1.0 };
            let alive = (p("count") * smaller).round() as u32;
            let groups = [
                (State::Alive, alive),
                (State::Dead, p("dead") as u32),
                (State::New, if near { p("fiddle") as u32 } else { 0 }),
                (State::Spores, recipe.number_or_none("fertile") as u32),
            ];
            for (state, count) in groups {
                for number in 0..count {
                    let part = (number as f32 + 0.5) / count as f32;
                    let mut heading = number as f32 * 2.399_963 + even(&mut random) * 0.35;
                    heading += [0.0, 1.0, 2.0, 0.0][state as usize];
                    if p("half") > 0.0 {
                        heading -= (heading / TAU).round() * TAU;
                        heading *= 1.0 - 0.52 * p("half");
                    }
                    let long = p("long") / 100.0 * (1.0 + even(&mut random) * p("lvar") * 0.6);
                    // The inner ones are steeper.
                    let rise = mix(p("rin"), p("rout"), part) + even(&mut random) * 7.0;
                    let mut rise = rise.to_radians();
                    if crowns > 1 {
                        // There is no room for them to lie down towards the other plant.
                        let towards = (-(heading - away).cos()).max(0.0);
                        rise = mix(rise, rise.max(80f32.to_radians()), 0.75 * towards);
                    }
                    let [mut foot, mut long] = [p("foot") / 200.0 * part.sqrt(), long];
                    match state {
                        State::New => [rise, long] = [1.4, long * 0.85],
                        // In the middle, and nearly upright.
                        State::Spores => {
                            rise = (80.0 + even(&mut random) * 7.0).to_radians();
                            foot = p("foot") / 900.0;
                            long *= SPORES_LONG;
                        }
                        State::Alive | State::Dead => {}
                    }
                    let new = Frond {
                        from: add(
                            middle,
                            [heading.cos() * foot, 0.0, heading.sin() * foot],
                            1.0,
                        ),
                        heading,
                        rise,
                        long,
                        state,
                    };
                    // The same luck for both meshes.
                    let mut own = Random(random.bits());
                    // Far away there are half as many, and wider ones.
                    if near || number % 2 == 0 {
                        frond(mesh, recipe, &new, &mut own, near);
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All forms share the pictures, so all have to shine as much.
    #[test]
    fn pictures_know_how_much_fronds_shine() {
        let shine = AVERAGE.number("gloss");
        assert!(FORMS.iter().all(|form| form.number("gloss") == shine));
        for slopes in large_pictures().iter().skip(1).step_by(2) {
            let is_right = |pixel: &[u8; 4]| (f32::from(pixel[2]) / 255.0 - shine).abs() < 0.01;
            assert!(slopes.iter().all(is_right));
        }
    }

    fn all() -> impl Iterator<Item = &'static Recipe> {
        [&AVERAGE, &SMALL]
            .into_iter()
            .chain(&FORMS)
            .chain([&LADY, &DEER])
    }

    #[test]
    fn recipes_are_read_as_the_lab_writes_them() {
        let recipe = Recipe(
            r##"{"plant":"x","seed":7,"p":{"count":24,"ldrop":-0.25,"dead":5},"c":{"dead":"#6b4a32","new":"#ff0080"}}"##,
        );
        assert_eq!(recipe.number("count"), 24.0);
        assert_eq!(recipe.number("ldrop"), -0.25);
        assert_eq!(recipe.number("dead"), 5.0);
        assert!(recipe.color("dead")[0] < 0.2);
        let [red, green, blue] = recipe.color("new");
        assert!(red == 1.0 && green == 0.0 && (blue - 0.22).abs() < 0.01);
        // Ales's average fern.
        assert_eq!(AVERAGE.number("count"), 24.0);
        assert_eq!(AVERAGE.number("long"), 70.0);
    }

    #[test]
    fn leaflets_can_be_denser_at_either_end() {
        // Recipes without the slider stay exactly as they were.
        assert_eq!(Spacing::new(0.0, [2.6, 0.85]).at(0.3), [0.3, 1.0]);
        for pack in [-1.0, -0.4, 0.4, 1.0] {
            let spacing = Spacing::new(pack, [2.6, 0.85]);
            let places: Vec<_> = (0..=100).map(|n| spacing.at(n as f32 / 100.0)).collect();
            assert!(places[0][0].abs() < 1e-4 && (places[100][0] - 1.0).abs() < 1e-4);
            assert!(places.windows(2).all(|two| two[1][0] > two[0][0]));
            // The distance that it reports is the real one.
            let real = (places[51][0] - places[49][0]) / 0.02;
            assert!((real / places[50][1] - 1.0).abs() < 0.02, "{real}");
        }
        // Gaps compared with the size of leaflets, near the tip and near the base.
        let [even, same, dense, base] = [0.0, 2.0 / 3.0, 1.0, -1.0].map(|pack| {
            let spacing = Spacing::new(pack, [2.6, 0.85]);
            let [tip, base] = [0.85, 0.1].map(|place| {
                // The leaflet closest to this place.
                let all = (0..=1000).map(|n| spacing.at(n as f32 / 1000.0));
                let far = |at: &[f32; 2]| (at[0] - place).abs();
                let [along, gap] = all.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
                gap / leaflet_size(along, [2.6, 0.85])
            });
            tip / base
        });
        println!("{even:.2} {same:.2} {dense:.2} {base:.2}");
        assert!(even > 1.5 && (same - 1.0).abs() < 0.01 && dense < 0.8 && base > even);
        // The base keeps its distance when leaflets are added, and none are added there.
        let spacing = Spacing::new(1.0, [2.6, 0.85]);
        assert!(spacing.more() > 1.5);
        assert!((spacing.at(0.0)[1] / spacing.more() - 1.0).abs() < 0.01);
        assert_eq!(Spacing::new(-1.0, [2.6, 0.85]).more(), 1.0);
    }

    /// As high as the same plants in the lab, in centimetres, or nearly.
    #[test]
    fn ferns_are_as_high_as_in_the_lab() {
        let expected = [
            51.0, 43.0, 25.0, 62.0, 69.0, 52.0, 165.0, 22.0, 43.0, 58.0, 55.0,
        ];
        for (recipe, expected) in all().zip(expected) {
            let shape = fern(recipe, 60);
            let [near, far] = [0, 1].map(|mesh| shape.meshes[mesh].indices.len() / 3);
            let [high, wide] = [shape.height, shape.radius * 2.0].map(|size| size * 100.0);
            println!("{high:.0} cm high, {wide:.0} wide, {near} and {far} triangles");
            assert!(
                (high / expected - 1.0).abs() < 0.25,
                "{high} and not {expected}"
            );
        }
    }

    /// The large pictures are only for the meshes close to the camera.
    #[test]
    fn only_near_ferns_have_large_pictures() {
        let shape = fern(&AVERAGE, 60);
        let [near, far] = shape.meshes.map(|mesh| {
            let mut large = mesh.vertices.iter().map(|v| v.material >= GROWN_BARK);
            [large.clone().all(|is| is), large.any(|is| is)]
        });
        assert_eq!([near[0], far[1]], [true, false]);
    }

    /// Both pictures of a frond have to cover as much, or ferns would get thinner where one
    /// takes over from the other.
    #[test]
    fn large_pictures_show_the_same_frond() {
        let covered = |image: &Image| {
            let solid = image.iter().filter(|pixel| pixel[3] > 127).count();
            solid as f32 / image.len() as f32
        };
        let large = [large_pictures(), lady_pictures(), deer_pictures()].concat();
        assert_eq!(large.len(), 8);
        for (large, small) in [
            (&large[0], picture(&AVERAGE, 700)),
            (&large[2], picture(&FORMS[6], 701)),
            (&large[4], picture(&LADY, 702)),
            (&large[6], deer_picture()),
        ] {
            let [large, small] = [covered(large), covered(&small)];
            println!("{large:.3} of the large picture, {small:.3} of the small one");
            assert!((large / small - 1.0).abs() < 0.12);
        }
        // Leaflets lean both ways, and not too steeply for the picture.
        let leans = large[1].iter().filter(|pixel| pixel[1] != 128);
        let cut_off = leans.clone().filter(|pixel| matches!(pixel[1], 1 | 255));
        assert!(leans.clone().any(|pixel| pixel[1] < 100));
        assert!(leans.clone().any(|pixel| pixel[1] > 156));
        assert!(cut_off.count() * 50 < leans.count());
    }

    /// Only sub-leaflets have their own pairs, and more of them where the slider asks for it.
    #[test]
    fn leaflets_of_lady_fern_are_small_fronds() {
        assert!(SmallLeaves::new(&AVERAGE, [512.0, 2048.0]).is_none());
        let small = SmallLeaves::new(&LADY, [512.0, 2048.0]).expect("it is divided twice");
        assert!(small.pairs > LADY.number("twice") as usize);
        // Cut into many small leaves, a row of pixels goes in and out of leaves often.
        let edges = |image: &Image, side: usize| {
            let rows = image.chunks(side);
            let changes = |row: &[[u8; 4]]| {
                let pairs = row.windows(2);
                pairs
                    .filter(|two| (two[0][3] > 127) != (two[1][3] > 127))
                    .count()
            };
            rows.map(changes).sum::<usize>() / (image.len() / side)
        };
        let [lady, sword] = [(&LADY, 702), (&AVERAGE, 700)]
            .map(|(recipe, seed)| edges(&picture(recipe, seed), SIDE));
        println!("{lady} edges in a row, and {sword} of sword fern");
        assert!(lady > sword * 3 / 2);
    }

    /// Ales wants very dark stalks below spores, green ones on the other fronds, and leaflets
    /// that roll down towards their edges.
    #[test]
    fn deer_ferns_have_two_kinds_of_fronds() {
        let [picture, slopes] = deer(LARGE, 0.4);
        let row = LARGE[1] * 7 / 10 * LARGE[0];
        let [leafy, spores] = [1, 3].map(|quarter| picture[row + LARGE[0] * quarter / 4]);
        println!("stalks: {leafy:?} and {spores:?}");
        assert!(leafy[1] > leafy[0] && leafy[1] > 130);
        assert!(spores[..3].iter().all(|part| *part < 135) && spores[0] > spores[1]);
        // Of the right side of leafy fronds, whose leaflets lie across the picture: each one
        // faces the stalk's foot at its lower edge and the tip at its upper one.
        let (mut turns, mut all) = (0, 0);
        for column in (150..210).step_by(5) {
            let pixel = |y: usize| y * LARGE[0] + column;
            let mut from = None;
            for y in LARGE[1] / 4..LARGE[1] * 3 / 4 {
                let is_leaf = picture[pixel(y)][3] > 127;
                match (is_leaf, from) {
                    (true, None) => from = Some(y),
                    (false, Some(start)) if y - start > 12 => {
                        let [low, high] = [start + 2, y - 3].map(|y| slopes[pixel(y)][1]);
                        turns += usize::from(low.abs_diff(high) > 40);
                        all += 1;
                        from = None;
                    }
                    (false, _) => from = None,
                    _ => {}
                }
            }
        }
        println!("{turns} of {all} leaflets are rounded");
        assert!(all > 50 && turns * 10 > all * 8);
        let mesh = &fern(&DEER, 109).meshes[0];
        let right = mesh.vertices.iter().filter(|vertex| vertex.uv[0] > 0.5);
        assert_eq!(right.count(), DEER.number("fertile") as usize * 7 * 3);
    }

    #[test]
    fn half_ferns_grow_away_from_what_they_hold_on_to() {
        let shape = fern(&FORMS[5], 65);
        let corners = &shape.meshes[0].vertices;
        let behind = corners.iter().filter(|corner| corner.position[0] < -0.06);
        assert!(behind.count() * 50 < corners.len());
        // Some hang below their foot.
        assert!(corners.iter().any(|corner| corner.position[1] < -0.2));
    }
}
