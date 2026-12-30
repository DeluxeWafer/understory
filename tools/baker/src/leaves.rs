//! Paints leaves of any kind that the plant lab has into small pictures: broad ones, hands with
//! lobes, and those made of three leaflets, each maybe divided once more. As `hang`, `hand` and
//! `palmLeaf` in the lab. Leaves here are a few dozen pixels wide, so side veins are plain lines,
//! where veins.rs grows nets of them for large leaves.

use game::Random;

use crate::{
    ferns::{Recipe, even},
    floor_images::{Color, step},
    shrubs::{Canvas, LeafLook, Spot},
    sprays::Painter,
    tree_images::{blend, mix},
    veins::Hand,
};

/// The lightest colour of a plant's leaves. Pictures have it, and models make it darker.
pub fn fresh(recipe: &Recipe) -> Color {
    let [new, old] = ["new", "old"].map(|name| recipe.color(name));
    [0, 1, 2].map(|part| new[part].max(old[part]))
}

/// The colour of veins in such a picture: as in the lab on a leaf of middle age.
fn vein(recipe: &Recipe) -> Color {
    let [new, old, vein] = ["new", "old", "vein"].map(|name| recipe.color(name));
    let most = fresh(recipe);
    [0, 1, 2].map(|part| (vein[part] * most[part] / mix(new[part], old[part], 0.5)).min(1.0))
}

/// A leaf whose lobes all start at its stalk.
struct HandLook {
    hand: Hand,
    /// Side veins of each half of a lobe, and how far they are moved.
    veins: f32,
    offset: f32,
    rib: f32,
    bulge: f32,
    groove: f32,
}

impl HandLook {
    fn new(recipe: &Recipe, random: &mut Random) -> Self {
        let p = |name| recipe.number(name);
        let own: [f32; 16] = std::array::from_fn(|_| even(random));
        Self {
            hand: Hand::new(recipe, |lobe| f64::from(own[lobe])),
            veins: (p("veins") + random.between(0.0, 1.0)).floor(),
            offset: random.between(0.0, 0.5),
            rib: p("vein"),
            bulge: p("bulge"),
            groove: p("groove"),
        }
    }

    /// Which lobe is here and where across it, from -1 to 1, or nothing beside the leaf.
    fn lobe(&self, along: f32, beside: f32) -> Option<(usize, f32)> {
        let turn = self.hand.half_angle as f32 * 2.0;
        let count = self.hand.longs.len();
        let at = beside.atan2(along) / turn + (count - 1) as f32 / 2.0;
        let lobe = at.round();
        (lobe >= 0.0 && lobe < count as f32).then_some((lobe as usize, (at - lobe) * 2.0))
    }

    /// The number of the side vein at a place on a lobe, in lengths of that. Whole ones are on it.
    fn side_vein(&self, along: f32, across: f32) -> f32 {
        (along - across.abs() * 0.9) * (self.veins + 0.7) + self.offset
    }

    fn height(&self, along: f32, beside: f32) -> f32 {
        let Some((lobe, x)) = self.lobe(along, beside) else {
            return 0.0;
        };
        let long = self.hand.longs[lobe] as f32;
        let angle = x * self.hand.half_angle as f32;
        let far = along.hypot(beside) / long;
        let across = far * angle.sin();
        let between = if self.veins > 0.0 {
            (self.side_vein(far * angle.cos(), across) * std::f32::consts::PI)
                .sin()
                .abs()
        } else {
            0.0
        };
        let bulge = 0.02 * between * step(0.0, 0.12, across.abs());
        long * (self.bulge * bulge + 0.6 * self.groove * across.abs().min(0.12))
    }

    fn paint(&self, canvas: &mut Canvas, spot: &Spot, colors: [Color; 2], thin: f32) {
        let (sin, cos) = spot.angle.sin_cos();
        let pixel = 1.0 / spot.scale[0].min(spot.scale[1]);
        let range = |axis: usize, low: usize, high: usize| {
            let reach = spot.scale[axis] * 1.15 + 2.0;
            let first = (spot.from[axis] - reach).max(low as f32) as usize;
            first..((spot.from[axis] + reach).max(0.0) as usize).min(high)
        };
        for y in range(1, spot.rows[0], spot.rows[1]) {
            for x in range(0, 0, canvas.size[0]) {
                let right = (x as f32 + 0.5 - spot.from[0]) / spot.scale[0];
                let down = (y as f32 + 0.5 - spot.from[1]) / spot.scale[1];
                let [t, beside] = [right * sin + down * cos, right * cos - down * sin];
                let Some((lobe, part)) = self.lobe(t, beside) else {
                    continue;
                };
                let far = t.hypot(beside);
                let edge = self.hand.edge(lobe, f64::from(part)) as f32;
                if far > edge {
                    continue;
                }
                let long = self.hand.longs[lobe] as f32;
                let angle = part * self.hand.half_angle as f32;
                let [along, across] = [angle.cos(), angle.sin()].map(|part| far * part / long);
                // A line has some width, and less of a pixel that is wider than that.
                let line = |away: f32, wide: f32| {
                    let soft = pixel / long * 0.8;
                    let share = (wide * 1.3 / (wide + soft)).min(1.0);
                    (1.0 - step(wide * 0.6, wide + soft, away)) * share
                };
                let main = line(across.abs(), 0.016 * (1.1 - along).max(0.1));
                let side = if self.veins > 0.0 {
                    let k = self.side_vein(along, across);
                    let away = (k - k.round().max(1.0)).abs() / (self.veins + 0.7);
                    line(away * 0.74, thin * 0.02) * 0.7
                } else {
                    0.0
                };
                let s = pixel.max(0.01);
                let ahead = self.height(t + s, beside) - self.height(t - s, beside);
                let aside = self.height(t, beside + s) - self.height(t, beside - s);
                let [ahead, aside] = [ahead, aside].map(|rise| rise / (2.0 * s));
                let slope = [
                    spot.tilt[0] - (ahead * sin + aside * cos),
                    spot.tilt[1] - (ahead * cos - aside * sin),
                ];
                let color = blend(colors[0], colors[1], main.max(side).min(1.0) * self.rib);
                let light = spot.light * mix(1.0, 0.88, step(0.85, 1.0, far / edge));
                canvas.dot(
                    y * canvas.size[0] + x,
                    color.map(|part| part * light),
                    slope,
                );
            }
        }
    }
}

/// Paints one leaf or leaflet. Its length is in metres, and `angle` is 0 for down.
pub fn single(painter: &mut Painter, from: [f32; 2], angle: f32, long: f32) {
    let recipe = painter.recipe;
    let p = |name| recipe.number(name);
    let random = &mut painter.random;
    let light = random.between(0.86, 1.0);
    let tilt = [0; 2].map(|_| even(random) * 0.22);
    let spot = Spot {
        from: [
            painter.middle + from[0] * painter.scale[0],
            painter.rows[0] as f32 + from[1] * painter.scale[1],
        ],
        angle,
        scale: painter.scale.map(|scale| scale * long),
        light,
        tilt,
        rows: painter.rows,
    };
    if p("palm") > 1.0 {
        let look = HandLook::new(recipe, random);
        let colors = [fresh(recipe), vein(recipe)];
        look.paint(painter.canvas, &spot, colors, p("thin") / 0.3);
    } else {
        let mut look = LeafLook::new(recipe, random, true);
        look.teeth = [p("teeth"), p("tcount")];
        painter.canvas.leaf(&look, &spot);
    }
}

/// Paints a leaf with all of its leaflets, whose stalk ends at `from`.
pub fn whole(painter: &mut Painter, from: [f32; 2], angle: f32, long: f32) {
    let is_divided = painter.recipe.number("again") > 0.0;
    fingers(painter, from, angle, long, is_divided);
}

fn fingers(painter: &mut Painter, from: [f32; 2], angle: f32, long: f32, is_divided: bool) {
    let recipe = painter.recipe;
    let p = |name| recipe.number(name);
    let count = p("fingers") as i32;
    if count <= 1 {
        single(painter, from, angle, long);
        return;
    }
    for finger in 0..count {
        let away = finger as f32 - (count - 1) as f32 / 2.0;
        let turn = (away * p("fspread") + even(&mut painter.random) * 5.0).to_radians();
        let size = long * if away == 0.0 { 1.0 + p("fmid") } else { 1.0 };
        let size = size * (1.0 + even(&mut painter.random) * 0.08);
        let stalk = if is_divided {
            size * p("fstalk") * 3.2 + long * 0.7
        } else {
            size * p("fstalk")
        };
        let angle = angle + turn;
        let end = [from[0] + angle.sin() * stalk, from[1] + angle.cos() * stalk];
        if stalk > 0.001 {
            let thick = 0.0004 + long * 0.005;
            painter.wood([(from, thick), (end, thick * 0.8)]);
        }
        if is_divided {
            fingers(painter, end, angle, size, false);
        } else {
            single(painter, end, angle, size);
        }
    }
}
