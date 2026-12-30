//! Leaves like a hand, and the nets of veins in their lobes, as the plant lab grows them: `hand`
//! and `veinNet` in index.html. Chance and rounding are the same here, so a leaf in the game has
//! the very veins that Ales saw in the lab. Lengths are parts of the leaf's or the lobe's own.

use std::f64::consts::TAU;

use crate::ferns::Recipe;

/// The lab rounds a full turn like this, and veins would grow elsewhere with another number.
#[expect(clippy::approx_constant)]
const LAB_TURN: f64 = 6.283;

/// `[along, across]`.
type Place = [f64; 2];

fn hash(a: i32, b: i32) -> u32 {
    let a = (a as u32 ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
    let b = (b as u32).wrapping_add(0x7f4a_7c15);
    let mut h = a ^ b.wrapping_mul(0xc2b2_ae35);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    h ^ h >> 15
}

fn luck(id: i32, number: i32) -> f64 {
    f64::from(hash(id, number)) / 4_294_967_296.0
}

fn even(id: i32, number: i32) -> f64 {
    luck(id, number) * 2.0 - 1.0
}

fn mix(a: f64, b: f64, part: f64) -> f64 {
    a + (b - a) * part
}

/// The outline of a leaf whose lobes all start at its stalk. Lobes are numbered from one side to
/// the other, and `x` goes from -1 to 1 across each.
pub struct Hand {
    /// Half the angle of a lobe.
    pub half_angle: f64,
    /// The number of the one in front.
    pub front: usize,
    /// How long each is.
    pub longs: Vec<f64>,
    cut: f64,
    point: f64,
    /// Lobes this far from the front one or less have small side lobes.
    split: usize,
    small_at: f64,
    small_size: f64,
    /// How deep teeth are, and how many each side of a lobe has.
    teeth: [f64; 2],
}

impl Hand {
    /// `differ` is how much longer or shorter each lobe is, from -1 to 1.
    pub fn new(recipe: &Recipe, differ: impl Fn(usize) -> f64) -> Self {
        let p = |name| recipe.exact(name);
        let count = p("palm") as usize;
        let front = (count - 1) / 2;
        let long = |lobe: usize| {
            // An even number has none in the middle.
            let middle = (count - 1) as f64 / 2.0;
            let part = (lobe as f64 - middle).abs() / middle.max(1.0);
            (1.0 - p("lead") * part.powf(1.4)) * (1.0 + differ(lobe) * 0.07)
        };
        Self {
            half_angle: p("span").to_radians() / count as f64 / 2.0,
            front,
            longs: (0..count).map(long).collect(),
            cut: p("cut"),
            point: p("hpoint"),
            // The lab counts single lobes, one side after the other.
            split: p("sublobes") as usize / 2,
            small_at: p("shat"),
            // Below 1 not even the front lobe has any.
            small_size: if p("sublobes") < 1.0 {
                0.0
            } else {
                p("shsize")
            },
            teeth: [0.16 * p("hteeth"), p("htcount")],
        }
    }

    /// The sides on which a lobe has a small one: both in front, and else away from the front.
    pub fn small_sides(&self, lobe: usize) -> &'static [f64] {
        if self.small_size <= 0.0 || lobe.abs_diff(self.front) > self.split {
            return &[];
        }
        match lobe.cmp(&self.front) {
            std::cmp::Ordering::Less => &[-1.0],
            std::cmp::Ordering::Equal => &[-1.0, 1.0],
            std::cmp::Ordering::Greater => &[1.0],
        }
    }

    /// How far out the notch between a lobe and its neighbour on one side is.
    fn notch(&self, lobe: usize, side: f64) -> f64 {
        let next = lobe.checked_add_signed(if side < 0.0 { -1 } else { 1 });
        let own = self.longs[lobe];
        match next.and_then(|next| self.longs.get(next)) {
            Some(next) => own.min(*next) * (1.0 - self.cut),
            None => own * (1.0 - self.cut) * 0.85,
        }
    }

    /// How far out a lobe goes without small ones.
    fn plain(&self, lobe: usize, x: f64) -> f64 {
        let (a, h) = (x.abs(), self.half_angle);
        let (long, notch) = (self.longs[lobe], self.notch(lobe, x));
        let f = a * h;
        let line = long * notch * h.sin() / (long * f.sin() + notch * (h - f).sin());
        let line = line.max(notch);
        let round = notch + (long - notch) * (1.0 - a * a).max(0.0).sqrt();
        if self.point <= 1.0 {
            return mix(round, line, self.point);
        }
        let part = (line - notch) / (long - notch).max(1e-9);
        line - (self.point - 1.0) * 0.55 * (line - notch) * (1.0 - part)
    }

    /// Where the tip of the small lobe on one side is.
    fn small_tip(&self, lobe: usize, side: f64) -> f64 {
        let mut x = 0.25;
        let far = |x: f64| self.plain(lobe, x * side) * (x * self.half_angle).cos();
        while x < 0.8 && far(x) > self.longs[lobe] * self.small_at {
            x += 0.01;
        }
        x * side
    }

    /// How far out a lobe goes, without teeth.
    pub fn reach(&self, lobe: usize, x: f64) -> f64 {
        let plain = self.plain(lobe, x);
        let side = if x < 0.0 { -1.0 } else { 1.0 };
        if !self.small_sides(lobe).contains(&side) {
            return plain;
        }
        // A point, with a small notch on the side of the large tip.
        let tip = self.small_tip(lobe, side).abs();
        let u = (x.abs() - tip) / Self::broad(tip);
        let more = if u >= 0.0 {
            (1.0 - u).max(0.0)
        } else if u > -1.0 {
            1.0 + 1.35 * u
        } else {
            (-0.35 * (2.0 + u)).min(0.0)
        };
        plain + self.longs[lobe] * self.small_size * 0.24 * more
    }

    fn broad(tip: f64) -> f64 {
        0.26f64.min(tip * 0.48).min(1.0 - tip)
    }

    /// The same with teeth.
    pub fn edge(&self, lobe: usize, x: f64) -> f64 {
        let [deep, many] = self.teeth;
        // Highest at even places, and not cut at the notch between two lobes.
        let at = (x.abs() * many * 2.0).min(many * 2.0 - 1e-9);
        let low = 1.0 - (at.rem_euclid(2.0) - 1.0).abs();
        self.reach(lobe, x) * (1.0 - deep * low)
    }

    /// Places at which the lab cuts a lobe: even ones, and the corners of small lobes.
    fn columns(&self, lobe: usize, half: i32) -> Vec<f64> {
        let mut own = Vec::new();
        for side in self.small_sides(lobe) {
            let tip = self.small_tip(lobe, *side);
            let broad = Self::broad(tip.abs());
            own.extend([tip - broad, tip, tip + broad].map(|x| x.clamp(-1.0, 1.0)));
        }
        let half = f64::from(half);
        let mut all: Vec<_> = (0..=(2.0 * half) as i32)
            .map(|index| (f64::from(index) - half) / half)
            .filter(|x| x.abs() == 1.0 || own.iter().all(|own| (own - x).abs() > 0.3 / half))
            .collect();
        all.extend(own.iter().filter(|x| x.abs() < 0.999));
        all.sort_by(f64::total_cmp);
        all
    }
}

/// One vein, from its foot to its tip.
pub struct Vein {
    /// 0 is the main one.
    pub octave: usize,
    /// The one it leaves, and on which side.
    from: usize,
    side: f64,
    /// Whether it ends in a small side lobe.
    pub is_large: bool,
    pub at: Vec<Place>,
    /// Half as thick, at each place.
    pub thick: Vec<f64>,
}

const CELL: f64 = 0.025;
const WIDE: usize = 96;

/// Pieces of veins, by where they are.
struct Pieces(Vec<Vec<(Place, Place, usize)>>);

impl Pieces {
    fn cell(at: f64) -> usize {
        ((at / CELL).floor() + WIDE as f64) as usize
    }

    fn put(&mut self, a: Place, b: Place, vein: usize) {
        let [x, y] = [0, 1].map(|axis| Self::cell((a[axis] + b[axis]) / 2.0));
        self.0[x * 2 * WIDE + y].push((a, b, vein));
    }

    /// How far the nearest vein is that `skip` doesn't leave out, and the way from there.
    fn nearest(&self, at: Place, far: f64, skip: impl Fn(usize) -> bool) -> [f64; 3] {
        let mut best = [far, 0.0, 0.0];
        let wide = ((far + 0.01) / CELL).ceil() as usize;
        let [x, y] = at.map(Self::cell);
        for x in x - wide..=x + wide {
            for y in y - wide..=y + wide {
                for (a, b, vein) in &self.0[x * 2 * WIDE + y] {
                    let away = from_line(at, *a, *b);
                    if away[0] < best[0] && !skip(*vein) {
                        best = away;
                    }
                }
            }
        }
        best
    }
}

/// How far a place is from a line, and the way from there.
fn from_line([x, y]: Place, a: Place, b: Place) -> [f64; 3] {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let part = ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-12);
    let part = part.clamp(0.0, 1.0);
    let [qx, qy] = [x - a[0] - dx * part, y - a[1] - dy * part];
    [qx.hypot(qy), qx, qy]
}

/// How far the edge is, and the way from there. Outside there is no room at all.
fn wall(room: &[Place], at: Place) -> [f64; 3] {
    let mut best = [9.0, 0.0, 0.0];
    let mut is_in = false;
    for (index, a) in room.iter().enumerate() {
        let b = room[(index + 1) % room.len()];
        let away = from_line(at, *a, b);
        if away[0] < best[0] {
            best = away;
        }
        if (a[1] > at[1]) != (b[1] > at[1])
            && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            is_in = !is_in;
        }
    }
    if is_in { best } else { [0.0; 3] }
}

/// How far along a vein each of its places is.
fn lengths(at: &[Place]) -> Vec<f64> {
    let mut sum = 0.0;
    let mut all = vec![0.0];
    for pair in at.windows(2) {
        sum += (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        all.push(sum);
    }
    all
}

/// The tip of a vein that still grows.
struct Growing {
    vein: usize,
    /// Its direction at its foot, and that of the vein it leaves.
    angle: f64,
    ahead: f64,
    towards: Place,
    gone: f64,
    /// How far away the vein it left was.
    home: f64,
    /// The edge, and how far the vein had gone when it was looked up.
    wall: Option<([f64; 3], f64)>,
}

/// A net of veins for one lobe, which is 1 long. All veins of an octave grow at the same time,
/// step by step. They turn away from other veins and from the edge, and end where there is no
/// room. With `is_straight`, the main vein doesn't sway, so that two halves of a lobe fit.
pub fn net(recipe: &Recipe, lobe: usize, number: usize, is_straight: bool) -> Vec<Vein> {
    let p = |name| recipe.exact(name);
    let [crowd, swap, reach] = ["crowd", "swap", "reach"].map(p);
    let [wander, sweep, finer, wide] = ["wander", "sweep", "vfine", "vroom"].map(p);
    let [angle, thin] = [p("vang"), p("thin")];
    let id = hash((lobe * 37 + number) as i32, 977) as i32;
    let hand = Hand::new(recipe, |_| 0.0);
    let teeth = 1.0 - 0.1 * p("hteeth");
    let on_edge = |x: f64, part: f64| {
        let f = x * hand.half_angle;
        let far = hand.reach(lobe, x) / hand.longs[lobe] * teeth * reach * part;
        [far * f.cos(), far * f.sin()]
    };
    let mut room = vec![[0.0, 0.0]];
    room.extend(hand.columns(lobe, 16).iter().map(|x| on_edge(*x, 1.0)));

    let many = (p("veins") + luck(id, 1)).floor().max(1.0);
    let first = 1.0 / (many + 0.7);
    let mut pieces = Pieces(vec![Vec::new(); 4 * WIDE * WIDE]);
    let turn = luck(id, 2) * LAB_TURN;
    let sway = if is_straight { 0.0 } else { wander * 0.007 };
    let main: Vec<_> = (0..=50)
        .map(|index| f64::from(index) / 50.0 * 0.97)
        .map(|x| [x, sway * (x * 9.0 + turn).sin() * (x * TAU / 2.0).sin()])
        .collect();
    for pair in main.windows(2) {
        pieces.put(pair[0], pair[1], 0);
    }
    let mut veins = vec![Vein {
        octave: 0,
        from: usize::MAX,
        side: 0.0,
        is_large: false,
        at: main,
        thick: Vec::new(),
    }];
    for octave in 1..=p("octaves") as usize {
        let space = first / finer.powi(octave as i32 - 1);
        let clear = space * (0.1 + 0.28 * wide);
        let step = (clear * 0.6).min(0.012);
        let older = veins.len();
        if octave == 1 {
            // The larger ones are there first, so all others keep away from them.
            for side in hand.small_sides(lobe) {
                let at = large(&room, &veins[0].at, |part| {
                    let [x, y] = on_edge(hand.small_tip(lobe, *side), part);
                    let steep = (angle * (1.0 - sweep * 0.35)).to_radians().tan();
                    let own = even(id, *side as i32 + 30) * 0.03 * wander;
                    ([x, y], *side, (x - y.abs() / steep + own).max(0.06))
                });
                let Some(at) = at else { continue };
                for pair in at.windows(2) {
                    pieces.put(pair[0], pair[1], veins.len());
                }
                veins.push(Vein {
                    octave: 1,
                    from: 0,
                    side: *side,
                    is_large: true,
                    at,
                    thick: Vec::new(),
                });
            }
        }
        let mut growing = Vec::new();
        let mut begin = |veins: &mut Vec<Vein>, from: usize, long: &[f64], far: f64, side: f64| {
            let at = &veins[from].at;
            let mut index = 1;
            while index < at.len() - 1 && long[index] < far {
                index += 1;
            }
            let part = (far - long[index - 1]) / (long[index] - long[index - 1]).max(1e-9);
            let (a, b, part) = (at[index - 1], at[index], part.clamp(0.0, 1.0));
            let foot = [0, 1].map(|axis| mix(a[axis], b[axis], part));
            let other =
                |vein: usize| vein == from || veins[vein].from == from && veins[vein].side != side;
            if wall(&room, foot)[0] < clear || pieces.nearest(foot, clear, other)[0] < clear {
                return;
            }
            let vein = veins.len();
            let ahead = (b[1] - a[1]).atan2(b[0] - a[0]);
            let own = even(id, vein as i32 * 3 + 50) * 9.0 * wander;
            let more = if octave > 1 { 8.0 } else { 0.0 };
            let angle = ahead + side * (angle + more + own) * (std::f64::consts::PI / 180.0);
            veins.push(Vein {
                octave,
                from,
                side,
                is_large: false,
                at: vec![foot],
                thick: Vec::new(),
            });
            growing.push(Growing {
                vein,
                angle,
                ahead,
                towards: [angle.cos(), angle.sin()],
                gone: 0.0,
                home: f64::NAN,
                wall: None,
            });
        };
        if octave == 1 {
            let long = lengths(&veins[0].at);
            let early = if luck(id, 3) < 0.5 { -1.0 } else { 1.0 };
            for index in 1..=many as i32 {
                for side in [-1.0, 1.0] {
                    let own = even(id, index * 2 + side as i32 + 20) * 0.22 * wander;
                    let more = if side == early { swap * 0.5 } else { 0.0 };
                    let q = f64::from(index) + more + own;
                    let left = (1.0 - (q - 0.7) / (many + 0.7)).clamp(0.0, 1.0);
                    let far = (1.0 - left.powf(1.0 + crowd)) * long[long.len() - 1];
                    begin(&mut veins, 0, &long, far, side);
                }
            }
        } else {
            for from in 0..older {
                let long = lengths(&veins[from].at);
                let early = if luck(id, from as i32 + 300) < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                let mut index = 0;
                while (f64::from(index) + 0.55) * space < long[long.len() - 1] {
                    for side in [-1.0, 1.0] {
                        let own = from as i32 * 50 + index * 2 + side as i32 + 900;
                        let own = even(id, own) * 0.25 * wander;
                        let more = if side == early { swap * 0.5 } else { 0.0 };
                        let far = (f64::from(index) + 0.55 + more + own) * space;
                        begin(&mut veins, from, &long, far, side);
                    }
                    index += 1;
                }
            }
        }
        let is_first = octave == 1;
        let far = (space * (0.35 + 0.6 * wide)).min(0.12);
        let mut grow = |tip: &mut Growing| {
            let me = tip.vein;
            let (from, side) = (veins[me].from, veins[me].side);
            let at = veins[me].at[veins[me].at.len() - 1];
            let is_young = tip.gone < clear * 3.0;
            let other = |vein: usize| {
                vein == me
                    || vein == from
                    || is_young && veins[vein].from == from && veins[vein].side != side
            };
            let bend = if is_first {
                sweep * 1.2 * (tip.gone / 0.4).min(1.0)
            } else {
                sweep * 0.6 * (tip.gone / (space * 2.0)).min(1.0)
            };
            let waves = (tip.gone / space * 4.0 + luck(id, me as i32 + 7000) * LAB_TURN).sin();
            let bend = tip.angle + (tip.ahead - tip.angle) * bend + wander * 0.25 * waves;
            // The edge is looked up again only when it may be near.
            let is_near = |wall: Option<([f64; 3], f64)>, gone: f64| {
                wall.is_none_or(|(wall, asked)| wall[0] - (gone - asked) <= far + step)
            };
            if is_near(tip.wall, tip.gone) {
                tip.wall = Some((wall(&room, at), tip.gone));
            }
            let is_near = is_near(tip.wall, tip.gone);
            let mut towards = [
                tip.towards[0] * 1.6 + bend.cos() * 0.6,
                tip.towards[1] * 1.6 + bend.sin() * 0.6,
            ];
            let edge = tip.wall.filter(|_| is_near).map(|(wall, _)| wall);
            let nearest = pieces.nearest(at, far, other);
            for [away, x, y] in [Some(nearest), edge].into_iter().flatten() {
                if away < far && away > 1e-9 {
                    let push = (1.0 - away / far).powi(2) * 2.2;
                    towards[0] += x / away * push;
                    towards[1] += y / away * push;
                }
            }
            // Never back towards the base, and never into the vein it comes from.
            let ([dx, dy], (sin, cos)) = (towards, tip.ahead.sin_cos());
            let off = side * (dy * cos - dx * sin).atan2(dx * cos + dy * sin);
            let least = if is_first { 0.06 } else { 0.2 };
            let most = (angle + 16.0) * (std::f64::consts::PI / 180.0);
            let way = tip.ahead + side * off.clamp(least, most);
            tip.towards = [way.cos(), way.sin()];
            let to = [0, 1].map(|axis| at[axis] + tip.towards[axis] * step);
            let home = pieces.nearest(to, clear, |vein| vein != from)[0];
            let is_back = home < clear && (!is_young || tip.gone > 0.0 && home <= tip.home);
            if is_near && wall(&room, to)[0] < clear * 0.6
                || pieces.nearest(to, clear, other)[0] < clear
                || is_back
            {
                return false;
            }
            tip.home = home;
            tip.gone += step;
            veins[me].at.push(to);
            pieces.put(at, to, me);
            true
        };
        let mut rounds = 0;
        while !growing.is_empty() && rounds < 400 {
            growing.retain_mut(&mut grow);
            rounds += 1;
        }
    }
    thicken(&mut veins, thin * 0.018, 0.75 * 2.2 / finer, p("shvein"));
    veins.retain(|vein| vein.at.len() > 1);
    veins
}

/// A larger vein to the tip of a small side lobe. `aim` says where that is for a part of the way
/// out, on which side, and where on the main vein it should begin.
fn large(
    room: &[Place],
    main: &[Place],
    aim: impl Fn(f64) -> (Place, f64, f64),
) -> Option<Vec<Place>> {
    let (tip, side, mut x) = aim(0.985);
    // Straight across, it could leave the leaf at the notch. Then it begins further back.
    while x > 0.03 {
        let q = x / 0.97 * 50.0;
        let index = (q.floor() as usize).min(49);
        let from = [x, mix(main[index][1], main[index + 1][1], q - index as f64)];
        let [dx, dy] = [tip[0] - from[0], tip[1] - from[1]];
        let bow = 0.1 * side;
        let middle = [
            (from[0] + tip[0]) / 2.0 - dy * bow,
            (from[1] + tip[1]) / 2.0 + dx * bow,
        ];
        let at: Vec<Place> = (0..25)
            .map(|index| {
                let t = f64::from(index) / 24.0;
                let u = 1.0 - t;
                [0, 1]
                    .map(|axis| u * u * from[axis] + 2.0 * u * t * middle[axis] + t * t * tip[axis])
            })
            .collect();
        let is_outside = at.iter().enumerate().any(|(index, at)| {
            let least = if index < 22 { 0.004 } else { 1e-6 };
            wall(room, *at)[0] < least
        });
        if !is_outside {
            return Some(at);
        }
        x -= 0.02;
    }
    None
}

/// Every vein gets thinner towards its tip, and none is thicker than the one it leaves.
fn thicken(veins: &mut [Vein], main: f64, finer: f64, larger: f64) {
    for index in 0..veins.len() {
        let vein = &veins[index];
        let long = lengths(&vein.at);
        let mut thick = main * finer.powi(vein.octave as i32);
        if vein.octave > 0 {
            let foot = vein.at[0];
            let parent = &veins[vein.from];
            let away = |at: &Place| (at[0] - foot[0]).hypot(at[1] - foot[1]);
            let (_, there) = (parent.at.iter().zip(&parent.thick))
                .map(|(at, thick)| (away(at), *thick))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            let (more, part) = if vein.is_large {
                (larger, 0.95)
            } else {
                (1.0, 0.8)
            };
            thick = (thick * more).min(there * part);
        }
        let less = if vein.octave > 0 { 0.55 } else { 0.8 };
        let all = long[long.len() - 1].max(1e-9);
        veins[index].thick = (long.iter())
            .map(|far| thick * (1.0 - less * far / all))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devils_club::USUAL;

    /// How many veins and places the lab's nets have, for the first three lobes and both nets of
    /// each: `lab.veinNet` in the page.
    const LAB: [[usize; 2]; 6] = [
        [1011, 7611],
        [1160, 9333],
        [1108, 8656],
        [1118, 8626],
        [991, 7508],
        [1190, 9156],
    ];

    #[test]
    fn nets_are_those_of_the_lab() {
        for (index, [veins, places]) in LAB.into_iter().enumerate() {
            let net = net(&USUAL, index / 2, index % 2, false);
            let mine = [net.len(), net.iter().map(|vein| vein.at.len()).sum()];
            println!("{mine:?} and {:?}", [veins, places]);
            // The last digit of a sine can differ between computers, and move a few of them.
            assert!(mine[0].abs_diff(veins) < 20 && mine[1].abs_diff(places) < 200);
        }
    }

    /// Ales asked for veins that never run into each other.
    #[test]
    fn veins_never_cross() {
        let net = net(&USUAL, 3, 0, true);
        let mut lines = Vec::new();
        for (index, vein) in net.iter().enumerate() {
            // The first piece touches the vein that it leaves.
            let first = usize::from(vein.octave > 0);
            lines.extend((vein.at.windows(2).skip(first)).map(|pair| (index, pair[0], pair[1])));
        }
        let side = |a: Place, b: Place, c: Place| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        for (index, (vein, a, b)) in lines.iter().enumerate() {
            for (other, c, d) in &lines[index + 1..] {
                let is_near = (a[0] - c[0]).abs() < 0.05 && (a[1] - c[1]).abs() < 0.05;
                if vein == other || !is_near {
                    continue;
                }
                let crosses = side(*a, *b, *c) * side(*a, *b, *d) < 0.0
                    && side(*c, *d, *a) * side(*c, *d, *b) < 0.0;
                assert!(!crosses, "{vein} and {other} at {a:?}");
            }
        }
    }

    /// Two on the front lobe, one on each of the next four, away from the front, and none on the
    /// last two: so Ales described it.
    #[test]
    fn small_lobes_are_where_ales_wants_them() {
        let hand = Hand::new(&USUAL, |_| 0.0);
        let sides: Vec<_> = (0..7).map(|lobe| hand.small_sides(lobe)).collect();
        let expected: [&[f64]; 7] = [&[], &[-1.0], &[-1.0], &[-1.0, 1.0], &[1.0], &[1.0], &[]];
        assert_eq!(sides, expected);
        for (lobe, sides) in expected.iter().enumerate() {
            let net = net(&USUAL, lobe, 0, false);
            let large = net.iter().filter(|vein| vein.is_large).count();
            assert_eq!(large, sides.len(), "lobe {lobe}");
            for side in *sides {
                let tip = hand.small_tip(lobe, *side);
                assert!(hand.reach(lobe, tip) > hand.plain(lobe, tip) * 1.02);
            }
        }
    }
}
