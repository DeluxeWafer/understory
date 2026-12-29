//! Compares pictures of the same view in different settings, by what matters to a player:
//! what is hidden and what isn't, how full the forest looks, and how bright it is. See
//! `docs/PARITY.md` for where the limits come from.

use render::{Camera, Shot};

/// Pixels along the side of a block. Leaves move by a few pixels from one setting to the
/// next, which doesn't matter. Within a block, that evens out.
pub const BLOCK: usize = 16;
/// Metres at which things get hidden: the figures stand there, and cover counts up to there.
pub const DISTANCES: [f32; 4] = [10.0, 25.0, 50.0, 100.0];
/// Height and width in metres of a figure: a person who stands.
pub const FIGURE: [f32; 2] = [1.8, 0.5];
/// Points of a figure to look at, along its height and width: one every 5 cm.
const POINTS: [usize; 2] = [36, 10];
/// Something has to be so many metres in front of a figure to hide it.
const IN_FRONT: f32 = 0.05;

/// Figures of which more is hidden count as hidden. Of people on photos, "over 80%
/// occlusion typically indicates full occlusion" (Dollár and others, 2009).
pub const HIDDEN: f32 = 0.8;

/// The largest differences to the reference that pass. A test never gets easier because
/// something fails: see `docs/PARITY.md`.
pub mod limits {
    /// Steps of lightness (CIE L*, 0 for black to 100 for white). About the smallest
    /// difference that people notice.
    pub const LIGHT: f32 = 2.3;
    /// The same for 95 of 100 blocks. A guess: edges of shade may move a little.
    pub const BLOCK_LIGHT: f32 = 10.0;
    /// The same where the shadows are drawn another way than in the reference. Ales chose it
    /// after seeing them: patches of sun that move a little don't change the game.
    pub const BLOCK_LIGHT_OF_SHADOWS: f32 = 15.0;
    /// The same unit, for red to green and yellow to blue (CIE a* and b*).
    pub const COLOR: f32 = 2.3;
    /// How much stronger or weaker the contrast between blocks may be, as a share. A guess.
    pub const CONTRAST: f32 = 0.2;
    /// Share of the picture that things up to a distance cover. A guess.
    pub const COVER: f32 = 0.05;
    /// The same for 95 of 100 blocks. A guess.
    pub const BLOCK_COVER: f32 = 0.25;
    /// How much of all figures at a distance is hidden, on average. A guess.
    pub const FIGURES: f32 = 0.05;
    /// A figure only counts as revealed or newly hidden if this much of it changes. A guess.
    pub const FIGURE_CHANGE: f32 = 0.1;
}

/// The place of an imaginary person on the picture.
#[derive(Clone, Debug)]
pub struct Figure {
    /// Which of the `DISTANCES`.
    pub distance: usize,
    /// For every point that is on the picture: its pixel, and what is closer in metres
    /// hides it.
    points: Vec<(usize, f32)>,
    /// Left, top, right and bottom pixel.
    pub frame: [usize; 4],
}

impl Figure {
    /// `feet` is where it stands, in metres to the east, up and to the south of the camera.
    /// `None` if less than half of it is on the picture.
    pub fn new(camera: &Camera, size: [usize; 2], distance: usize, feet: [f32; 3]) -> Option<Self> {
        let axes = camera.axes();
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let [width, height] = size.map(|side| side as f32);
        let to_top = (camera.vertical_fov * 0.5).tan();
        let to_right = to_top * width / height;
        let mut points = Vec::new();
        let mut frame = [usize::MAX, usize::MAX, 0, 0];
        for point in 0..POINTS[0] * POINTS[1] {
            let part = |at: usize, count: usize| (at as f32 + 0.5) / count as f32;
            let up = part(point / POINTS[1], POINTS[0]) * FIGURE[0];
            let aside = (part(point % POINTS[1], POINTS[1]) - 0.5) * FIGURE[1];
            // It faces the camera.
            let place = [
                feet[0] + axes.right[0] * aside,
                feet[1] + up,
                feet[2] + axes.right[2] * aside,
            ];
            let ahead = dot(place, axes.forward);
            if ahead <= IN_FRONT {
                continue;
            }
            let x = (dot(place, axes.right) / (ahead * to_right) + 1.0) * 0.5 * width;
            let y = (1.0 - dot(place, axes.up) / (ahead * to_top)) * 0.5 * height;
            if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
                continue;
            }
            let [x, y] = [x as usize, y as usize];
            points.push((y * size[0] + x, ahead - IN_FRONT));
            frame = [
                frame[0].min(x),
                frame[1].min(y),
                frame[2].max(x),
                frame[3].max(y),
            ];
        }
        (points.len() * 2 >= POINTS[0] * POINTS[1]).then_some(Self {
            distance,
            points,
            frame,
        })
    }

    /// How much of it is hidden, from 0 to 1.
    fn hidden(&self, metres: &[f32]) -> f32 {
        let hidden = self
            .points
            .iter()
            .filter(|(pixel, far)| metres[*pixel] < *far);
        hidden.count() as f32 / self.points.len() as f32
    }
}

/// From a byte of a picture to an amount of light, from 0 to 1 (sRGB).
pub fn light(byte: u8) -> f32 {
    let value = f32::from(byte) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// How much light there is for the eye.
fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Lightness, red to green and yellow to blue, in steps that look about equally large
/// (CIE L*a*b*, for white as on a screen).
fn lab(color: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = color;
    let f = |value: f32| {
        if value > 0.008_856 {
            value.cbrt()
        } else {
            7.787 * value + 16.0 / 116.0
        }
    };
    let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505);
    let y = f(luminance(color));
    let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// What a view looks like in one setting, as the average of several pictures. Trees and
/// smooth edges use noise that differs from picture to picture, so one alone says little.
#[derive(Clone)]
pub struct Look {
    size: [usize; 2],
    pictures: f32,
    /// For every block and each of the `DISTANCES`: how much of it is covered by something
    /// closer.
    cover: Vec<[f32; DISTANCES.len()]>,
    /// The light of every block.
    colors: Vec<[f32; 3]>,
    /// For every figure, how much is hidden.
    hidden: Vec<f32>,
    /// 1 / metres for every pixel.
    nearness: Vec<f32>,
}

impl Look {
    pub fn new(size: [usize; 2], figures: usize) -> Self {
        let blocks = blocks(size);
        let count = blocks[0] * blocks[1];
        Self {
            size,
            pictures: 0.0,
            cover: vec![[0.0; DISTANCES.len()]; count],
            colors: vec![[0.0; 3]; count],
            hidden: vec![0.0; figures],
            nearness: vec![0.0; size[0] * size[1]],
        }
    }

    pub fn pictures(&self) -> usize {
        self.pictures as usize
    }

    /// Adds one more picture of the same view.
    pub fn add(&mut self, shot: &Shot, figures: &[Figure], lights: &[f32; 256]) {
        let [width, height] = self.size;
        let wide = blocks(self.size)[0];
        for y in 0..height {
            let row = y * width..(y + 1) * width;
            let pixels = shot.colors[row.clone()]
                .iter()
                .zip(&shot.metres[row.clone()]);
            let nearness = &mut self.nearness[row];
            for (x, ((color, metres), nearness)) in pixels.zip(nearness).enumerate() {
                let block = y / BLOCK * wide + x / BLOCK;
                *nearness += 1.0 / metres;
                for (sum, distance) in self.cover[block].iter_mut().zip(DISTANCES) {
                    *sum += f32::from(*metres < distance);
                }
                for (sum, byte) in self.colors[block].iter_mut().zip(color) {
                    *sum += lights[usize::from(*byte)];
                }
            }
        }
        for (sum, figure) in self.hidden.iter_mut().zip(figures) {
            *sum += figure.hidden(shot.metres);
        }
        self.pictures += 1.0;
    }

    /// How many pixels a block has in all pictures. Those at the lower edge can have fewer.
    fn pixels(&self, block: usize) -> f32 {
        let wide = blocks(self.size)[0];
        let place = [block % wide, block / wide];
        let sides = [0, 1].map(|axis| (self.size[axis] - place[axis] * BLOCK).min(BLOCK));
        (sides[0] * sides[1]) as f32 * self.pictures
    }

    fn cover(&self, block: usize) -> [f32; DISTANCES.len()] {
        self.cover[block].map(|sum| sum / self.pixels(block))
    }

    fn color(&self, block: usize) -> [f32; 3] {
        self.colors[block].map(|sum| sum / self.pixels(block))
    }

    pub fn hidden(&self, figure: usize) -> f32 {
        self.hidden[figure] / self.pictures
    }

    /// Differences between bright and dark blocks, relative to how bright all are.
    fn contrast(&self) -> f32 {
        let all = (0..self.colors.len()).map(|block| luminance(self.color(block)));
        let count = self.colors.len() as f32;
        let mean = all.clone().sum::<f32>() / count;
        let squares = all.map(|light| (light - mean).powi(2)).sum::<f32>();
        (squares / count).sqrt() / mean.max(1e-6)
    }
}

/// How many blocks a picture has along its width and height.
pub fn blocks(size: [usize; 2]) -> [usize; 2] {
    size.map(|side| side.div_ceil(BLOCK))
}

/// What 95 of 100 values stay under.
fn percentile_95(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    let last = values.len().saturating_sub(1);
    values.get(last * 95 / 100).copied().unwrap_or(0.0)
}

/// How a setting differs from the reference. Positive is lighter, or more hidden.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Difference {
    /// See `limits` for all of these.
    pub light: f32,
    pub block_light: f32,
    /// Whether shadows are drawn another way than in the reference: see `block_light_limit`.
    pub has_other_shadows: bool,
    pub color: f32,
    pub contrast: f32,
    pub cover: [f32; DISTANCES.len()],
    pub block_cover: f32,
    /// Average over the figures at each distance.
    pub figures: [f32; DISTANCES.len()],
    /// Which figures are hidden in the reference and not in this setting.
    pub revealed: Vec<usize>,
    /// And the other way around.
    pub newly_hidden: Vec<usize>,
    /// How much of those is hidden in the reference and in this setting, and which of the
    /// `DISTANCES` they stand at. First all of `revealed`, then all of `newly_hidden`.
    pub changed: Vec<([f32; 2], usize)>,
    /// Share of pixels whose distance differs by more than a tenth. Has no limit: a leaf that
    /// moves by a pixel counts here, but nobody could see or use that.
    pub moved: f32,
}

impl Difference {
    /// How much the light of blocks may differ.
    pub fn block_light_limit(&self) -> f32 {
        if self.has_other_shadows {
            limits::BLOCK_LIGHT_OF_SHADOWS
        } else {
            limits::BLOCK_LIGHT
        }
    }

    pub fn new(reference: &Look, setting: &Look, figures: &[Figure]) -> Self {
        assert_eq!(reference.size, setting.size);
        let count = reference.colors.len();
        let labs = |look: &Look| -> Vec<_> { (0..count).map(|at| lab(look.color(at))).collect() };
        let [before, after] = [labs(reference), labs(setting)];
        // On average for the whole picture.
        let change = [0, 1, 2].map(|part| {
            let pairs = before.iter().zip(&after);
            pairs.map(|(a, b)| b[part] - a[part]).sum::<f32>() / count as f32
        });
        let pairs = before.iter().zip(&after);
        let block_light = percentile_95(pairs.map(|(a, b)| (b[0] - a[0]).abs()).collect());

        let covers = |at: usize| {
            let [a, b] = [reference.cover(at), setting.cover(at)];
            [0, 1, 2, 3].map(|distance| b[distance] - a[distance])
        };
        let per_distance = [0, 1, 2, 3];
        let block_covers = per_distance.map(|distance| {
            percentile_95((0..count).map(|at| covers(at)[distance].abs()).collect())
        });

        let mut difference = Self {
            light: change[0],
            block_light,
            color: change[1].hypot(change[2]),
            contrast: setting.contrast() / reference.contrast().max(1e-6) - 1.0,
            cover: per_distance.map(|distance| {
                (0..count).map(|at| covers(at)[distance]).sum::<f32>() / count as f32
            }),
            block_cover: block_covers.into_iter().fold(0.0, f32::max),
            ..Self::default()
        };
        let mut standing = [0.0; DISTANCES.len()];
        for (number, figure) in figures.iter().enumerate() {
            let [a, b] = [reference, setting].map(|look| look.hidden(number));
            difference.figures[figure.distance] += b - a;
            standing[figure.distance] += 1.0;
            if (b - a).abs() < limits::FIGURE_CHANGE {
                continue;
            }
            if a >= HIDDEN && b < HIDDEN {
                difference.revealed.push(number);
            } else if a < HIDDEN && b >= HIDDEN {
                difference.newly_hidden.push(number);
            }
        }
        let changed = difference.revealed.iter().chain(&difference.newly_hidden);
        difference.changed = changed
            .map(|number| {
                let shares = [reference, setting].map(|look| look.hidden(*number));
                (shares, figures[*number].distance)
            })
            .collect();
        for (sum, count) in difference.figures.iter_mut().zip(standing) {
            *sum /= f32::max(count, 1.0);
        }
        let pairs = reference.nearness.iter().zip(&setting.nearness);
        let moved = pairs.filter(|(a, b)| {
            let [a, b] = [*a / reference.pictures, *b / setting.pictures];
            (a - b).abs() > 0.1 * a.max(b)
        });
        difference.moved = moved.count() as f32 / reference.nearness.len() as f32;
        difference
    }

    /// Everything that has a limit, as its part of that limit: more than 1 fails.
    pub fn checks(&self) -> [(&'static str, f32); 8] {
        let most = |all: [f32; DISTANCES.len()]| all.into_iter().map(f32::abs).fold(0.0, f32::max);
        // None at all may change sides. The first one is already too many.
        let changed = (self.revealed.len() + self.newly_hidden.len()) as f32;
        [
            ("light", self.light.abs() / limits::LIGHT),
            (
                "light of blocks",
                self.block_light / self.block_light_limit(),
            ),
            ("colour", self.color / limits::COLOR),
            ("contrast", self.contrast.abs() / limits::CONTRAST),
            ("cover", most(self.cover) / limits::COVER),
            ("cover of blocks", self.block_cover / limits::BLOCK_COVER),
            ("figures", most(self.figures) / limits::FIGURES),
            ("figures that changed", changed * 2.0),
        ]
    }

    /// The largest part of a limit.
    pub fn worst(&self) -> f32 {
        self.checks()
            .into_iter()
            .map(|(_, part)| part)
            .fold(0.0, f32::max)
    }

    /// What is over its limit, or over this part of it.
    pub fn failures(&self, most: f32) -> Vec<&'static str> {
        let over = self.checks().into_iter().filter(|(_, part)| *part > most);
        over.map(|(name, _)| name).collect()
    }
}

/// For every block: how much more is covered up to the distance where that changed most, and
/// how much lighter it is. Both as a part of the limit for blocks, which is `light_limit` for
/// light.
pub fn maps(reference: &Look, setting: &Look, light_limit: f32) -> Vec<[f32; 2]> {
    let block = |at: usize| {
        let [a, b] = [reference, setting].map(|look| (look.cover(at), lab(look.color(at))[0]));
        let covers = a.0.iter().zip(b.0).map(|(a, b)| b - a);
        let cover = covers.fold(
            0.0f32,
            |most, new| if new.abs() > most.abs() { new } else { most },
        );
        [cover / limits::BLOCK_COVER, (b.1 - a.1) / light_limit]
    };
    (0..reference.colors.len()).map(block).collect()
}

#[cfg(test)]
mod tests {
    use ecs::WorldPosition;
    use render::SKY;

    use super::*;

    const SIZE: [usize; 2] = [320, 184];
    const CAMERA: Camera = Camera {
        position: WorldPosition::ORIGIN,
        yaw: 0.0,
        pitch: 0.0,
        vertical_fov: 1.0,
    };

    /// One figure at every distance, straight ahead, at the height of the camera.
    fn figures() -> Vec<Figure> {
        let numbers = 0..DISTANCES.len();
        let figure = |at: usize| Figure::new(&CAMERA, SIZE, at, [0.0, -0.9, -DISTANCES[at]]);
        numbers.filter_map(figure).collect()
    }

    /// Looks at a made-up picture: the colour and distance of every pixel.
    fn look(pixel: impl Fn(usize, usize) -> ([u8; 3], f32)) -> Look {
        let places = (0..SIZE[0] * SIZE[1]).map(|at| (at % SIZE[0], at / SIZE[0]));
        let (colors, metres): (Vec<_>, Vec<_>) = places
            .map(|(x, y)| {
                let ([r, g, b], metres) = pixel(x, y);
                ([r, g, b, 255], metres)
            })
            .unzip();
        let shot = Shot {
            colors: &colors,
            metres: &metres,
        };
        let figures = figures();
        let mut look = Look::new(SIZE, figures.len());
        let lights = std::array::from_fn(|byte| light(byte as u8));
        look.add(&shot, &figures, &lights);
        look.add(&shot, &figures, &lights);
        look
    }

    fn compare(a: &Look, b: &Look) -> Difference {
        Difference::new(a, b, &figures())
    }

    const GREY: [u8; 3] = [100; 3];

    #[test]
    fn a_picture_is_equal_to_itself() {
        let forest = look(|x, y| ([x as u8, y as u8, 40], 1.0 + (x * y % 90) as f32));
        let difference = compare(&forest, &forest);
        assert_eq!(difference, Difference::default());
        assert!(difference.failures(1.0).is_empty() && difference.worst() == 0.0);
    }

    #[test]
    fn lightness_goes_from_black_to_white_in_the_steps_of_the_standard() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.2, "{a} {b}");
        close(lab([0.0; 3])[0], 0.0);
        close(lab([1.0; 3])[0], 100.0);
        // The usual example: a grey card reflects 18% of the light and looks half as bright.
        close(lab([0.184; 3])[0], 50.0);
        // A grey has no colour.
        close(lab([0.5; 3])[1], 0.0);
        close(lab([0.5; 3])[2], 0.0);
        // Pure red on a screen.
        let [l, a, b] = lab([1.0, 0.0, 0.0]);
        close(l, 53.2);
        close(a, 80.1);
        close(b, 67.2);
    }

    #[test]
    fn figures_are_where_the_camera_sees_them() {
        let figures = figures();
        assert_eq!(figures.len(), 4);
        let pixels_per_metre = |far: f32| SIZE[1] as f32 / (2.0 * 0.5f32.tan() * far);
        for (figure, far) in figures.iter().zip(DISTANCES) {
            let [left, top, right, bottom] = figure.frame.map(|at| at as f32);
            // In the middle of the picture, and as tall as a person.
            assert!(
                (left + right - SIZE[0] as f32).abs() <= 2.0,
                "{left} {right}"
            );
            assert!(
                (top + bottom - SIZE[1] as f32).abs() <= 2.0,
                "{top} {bottom}"
            );
            let tall = FIGURE[0] * pixels_per_metre(far);
            assert!((bottom - top - tall).abs() < 2.0, "{far} {tall}");
        }
        // Behind the camera, and beside the picture.
        assert!(Figure::new(&CAMERA, SIZE, 0, [0.0, -0.9, 10.0]).is_none());
        assert!(Figure::new(&CAMERA, SIZE, 0, [30.0, -0.9, -10.0]).is_none());
    }

    #[test]
    fn losing_a_bush_reveals_only_what_stood_behind_it() {
        let open = look(|_, _| (GREY, SKY));
        // It is 30 m away and covers the middle.
        let bush = look(|x, _| (GREY, if x.abs_diff(160) < 24 { 30.0 } else { SKY }));
        let [now, back] = [compare(&bush, &open), compare(&open, &bush)];
        assert_eq!(now.revealed, [2, 3], "those at 50 and 100 m");
        assert_eq!((now.newly_hidden.len(), back.newly_hidden.len()), (0, 2));
        assert_eq!(now.figures, [0.0, 0.0, -1.0, -1.0]);
        assert_eq!(now.changed, [([1.0, 0.0], 2), ([1.0, 0.0], 3)]);
        let share = 47.0 / 320.0;
        for (cover, expected) in now.cover.into_iter().zip([0.0, 0.0, -share, -share]) {
            assert!((cover - expected).abs() < 1e-3, "{cover} {expected}");
        }
        assert!((now.moved - share).abs() < 1e-3);
        for name in [
            "cover",
            "cover of blocks",
            "figures",
            "figures that changed",
        ] {
            assert!(now.failures(1.0).contains(&name), "{name}");
        }
        assert_eq!((now.light, now.color), (0.0, 0.0));
    }

    #[test]
    fn leaves_that_move_by_a_few_pixels_pass() {
        // Stripes 4 pixels wide: the figures behind them stay half hidden.
        let leaves =
            |shift: usize| look(move |x, _| (GREY, if (x + shift) % 8 < 4 { 5.0 } else { 200.0 }));
        let difference = compare(&leaves(0), &leaves(4));
        assert_eq!(difference.moved, 1.0, "every single pixel");
        assert_eq!(difference.block_cover, 0.0);
        assert!(difference.revealed.is_empty() && difference.newly_hidden.is_empty());
    }

    #[test]
    fn one_figure_that_appears_is_enough_to_fail() {
        let difference = Difference {
            revealed: vec![7],
            ..Difference::default()
        };
        assert_eq!(difference.failures(1.0), ["figures that changed"]);
    }

    #[test]
    fn darker_flatter_and_greener_pictures_are_told_apart() {
        let checks = |strong: u8, all: u8, green: u8| {
            look(move |x, _| {
                let value = all + if x / 32 % 2 == 0 { strong } else { 0 };
                ([value, value + green, value], 10.0)
            })
        };
        let normal = checks(60, 80, 0);
        let darker = compare(&normal, &checks(60, 60, 0));
        assert!(darker.light < -limits::LIGHT, "{darker:?}");
        assert_eq!(darker.color.round(), 0.0);
        let flatter = compare(&normal, &checks(20, 100, 0));
        assert!(flatter.contrast < -limits::CONTRAST, "{flatter:?}");
        let greener = compare(&normal, &checks(60, 80, 10));
        assert!(greener.color > limits::COLOR, "{greener:?}");
        for difference in [darker, flatter, greener] {
            assert_eq!(difference.cover, [0.0; 4]);
            assert!(!difference.failures(1.0).is_empty());
        }
    }

    #[test]
    fn only_other_shadows_may_move_more_light() {
        let with = |block_light, has_other_shadows| {
            let difference = Difference {
                block_light,
                has_other_shadows,
                ..Difference::default()
            };
            difference.failures(1.0)
        };
        assert!(with(9.9, false).is_empty() && with(14.9, true).is_empty());
        assert_eq!(with(10.1, false), ["light of blocks"]);
        assert_eq!(with(15.1, true), ["light of blocks"]);
        // Everything else has the same limit with any shadows.
        let lighter = Difference {
            light: limits::LIGHT * 1.1,
            has_other_shadows: true,
            ..Difference::default()
        };
        assert_eq!(lighter.failures(1.0), ["light"]);
    }

    #[test]
    fn maps_show_where_something_changed() {
        let a = look(|_, _| (GREY, 200.0));
        let b = look(|x, y| {
            let is_there = x < BLOCK && y < BLOCK;
            (GREY, if is_there { 5.0 } else { 200.0 })
        });
        let maps = maps(&a, &b, limits::BLOCK_LIGHT);
        assert_eq!(maps.len(), 20 * 12);
        assert_eq!(maps[0], [1.0 / limits::BLOCK_COVER, 0.0]);
        assert!(maps[1..].iter().all(|both| *both == [0.0; 2]));
    }
}
