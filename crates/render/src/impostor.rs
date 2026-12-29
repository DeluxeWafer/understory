//! Pictures of a tree from all around, to draw instead of it when it is far
//! away. Made on the CPU, long before drawing.

use crate::{
    self_shade::Shade,
    trees::{TreeMesh, TreeVertex},
};

/// From how many sides. Must match `SIDES` in trees.wgsl.
pub const SIDES: usize = 8;
/// From how many heights, and how much higher each is than the one before, in
/// radians. Must match trees.wgsl.
pub const ROWS: usize = 3;
/// Which of them is level with the tree. The one before looks up at it, as one does from
/// the ground.
pub(crate) const LEVEL_ROW: usize = 1;
const ROW_ANGLE: f32 = std::f32::consts::PI / 6.0;
pub(crate) const WIDTH: usize = 128;
pub(crate) const HEIGHT: usize = 256;
/// Drawn this many times as large first, so that thin twigs get averaged.
const FINER: usize = 2;

/// What tree meshes are made of: pictures of bark, twigs and so on. They repeat
/// endlessly in both directions.
#[derive(Clone, Copy)]
pub struct Materials<'a> {
    /// The square root of the colour, and 255 where there is anything, or else
    /// 0. At least two images.
    pub images: &'a [Vec<[u8; 4]>],
    /// All are squares with this many pixels along each side.
    pub side: usize,
    /// Bark that is too large for that: taller than wide, and without holes.
    /// Corners with a `material` of [`GROWN_BARK`] or more use these.
    ///
    /// Things on the ground have no such bark, but can have large pictures of leaves here,
    /// with holes. Then every second image says how the surface of the one before lies: see
    /// [`slope_pixel`]. Only the near meshes may use them.
    pub barks: &'a [Vec<[u8; 4]>],
    /// How wide and tall those are.
    pub bark_size: [usize; 2],
    /// How many of the images, at the end, are for the small cards of shared branches, where
    /// noise chooses the pixels from far away.
    pub small_cards: usize,
}

impl Materials<'_> {
    /// Whether `barks` are leaves with holes.
    pub(crate) fn has_large_leaves(&self) -> bool {
        have_holes(self.barks)
    }
}

pub(crate) fn have_holes(images: &[Vec<[u8; 4]>]) -> bool {
    images.iter().flatten().any(|pixel| pixel[3] < 255)
}

/// The steepest slope that [`slope_pixel`] can store. Must match trees.wgsl.
const STEEPEST_LEAF: f32 = 1.5;

/// A pixel of a normal map: how far a surface leans to the right and down the picture, for
/// each metre that it faces up from it. Green and the last number keep most detail when they
/// are compressed. Blue has how much the surface shines, from 0 to 1. It is the same
/// for a whole leaf, so it takes nothing away from the others. Red is empty.
pub fn slope_pixel(slope: [f32; 2], shine: f32) -> [u8; 4] {
    let [right, down] =
        slope.map(|part| (128.0 + (part / STEEPEST_LEAF).clamp(-1.0, 1.0) * 127.0).round() as u8);
    [
        0,
        down,
        (shine.clamp(0.0, 1.0) * 255.0).round() as u8,
        right,
    ]
}

/// What the pictures of shared branches are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cards {
    /// One twig.
    Small,
    /// Several of them, or a whole branch.
    Large,
}

/// From which to which smaller version of a picture noise takes over from the solid
/// parts, for small and large cards. In the order of [`Cards`]. Must
/// match branches.wgsl.
const CARD_NOISE: [[f32; 2]; 2] = [[2.5, 5.0], [0.3, 2.5]];

/// Metres of trunk until bark in [`Materials::barks`] repeats.
pub const BARK_TALL: f32 = 8.0;

/// The number of the first bark in [`Materials::barks`]. Must match trees.wgsl.
pub const GROWN_BARK: u8 = 128;

/// A `material` that is no image: it looks like the ground at the same place. How much more
/// litter lies there is in the first number of `uv`. Must match trees.wgsl.
pub const GROUND: u8 = 127;

/// Barks of one trunk follow each other, from young to old. The `moment` of its
/// corners, times this, says how many barks after the first one it has there, and
/// anything between two is a blend. Must match trees.wgsl.
pub const BARK_STEPS: f32 = 16.0;
/// Less than this much of a bark isn't there. Must match trees.wgsl.
pub(crate) const ALMOST_NONE: f32 = 0.001;

/// How much of the older of two barks there is `part` of the way to it, given
/// how much brighter it is. Dark cracks come first and grey plates last. Must
/// match trees.wgsl.
fn older(part: f32, brighter: f32) -> f32 {
    let place = ((part - 0.3 * brighter - 0.3) / 0.4).clamp(0.0, 1.0);
    place * place * (3.0 - 2.0 * place)
}

/// One image for every height, with all sides next to each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Pictures {
    /// The square root of the colour, and whether there is any tree.
    pub colors: [Vec<[u8; 4]>; ROWS],
    /// Which way the surface faces: 0 to 255 for -1 to 1. Its
    /// length is 1 where it sees all of the sky, and half as long where it sees nothing. Must
    /// match `picture_light` in trees.wgsl.
    pub normals: [Vec<[u8; 4]>; ROWS],
}

/// How wide those images are.
pub(crate) const ALL_SIDES: usize = WIDTH * SIDES;

impl Pictures {
    /// Whether there is any tree, for every pixel of one side seen from the
    /// ground. For tests.
    pub fn outline(&self, side: usize) -> impl Iterator<Item = bool> {
        self.outline_from(LEVEL_ROW, side)
    }

    /// The same from one of the [`ROWS`] heights.
    pub fn outline_from(&self, row: usize, side: usize) -> impl Iterator<Item = bool> {
        let rows = self.colors[row].chunks(ALL_SIDES);
        rows.flat_map(move |row| {
            let side = &row[side * WIDTH..][..WIDTH];
            side.iter().map(|pixel| pixel[3] >= 128)
        })
    }
}

/// Draws `mesh` from every side. It stands on the ground at 0, and fits a
/// cylinder with this height and radius.
pub fn pictures(mesh: &TreeMesh, materials: &Materials, height: f32, radius: f32) -> Pictures {
    let empty = || std::array::from_fn(|_| vec![[0; 4]; ALL_SIDES * HEIGHT]);
    let mut result = Pictures {
        colors: empty(),
        normals: empty(),
    };
    if mesh.indices.is_empty() {
        // Trees with shared branches have theirs from a file.
        return result;
    }
    let shade = Shade::new(mesh, materials, height, radius);
    for (row, side) in (0..ROWS).flat_map(|row| (0..SIDES).map(move |side| (row, side))) {
        let (sin, cos) = (side as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        let (above, level) = ((row as f32 - LEVEL_ROW as f32) * ROW_ANGLE).sin_cos();
        // From above, the lowest part of the cylinder is the near edge of its foot, and the
        // highest is the far edge of its top. From below it is the other way around.
        let edge = radius * above.abs();
        let (low, high) = (-edge, height * level + edge);
        // Across the picture, down it, and towards the camera.
        let place = |vertex: &TreeVertex| {
            let [x, y, z] = vertex.position;
            let across = (x * cos - z * sin) / radius * 0.5 + 0.5;
            let ahead = x * sin + z * cos;
            let up = y * level - ahead * above;
            [
                across * (WIDTH * FINER) as f32,
                (high - up) / (high - low) * (HEIGHT * FINER) as f32,
                ahead * level + y * above,
            ]
        };
        let pixels = WIDTH * HEIGHT * FINER * FINER;
        let places: Vec<_> = mesh.vertices.iter().map(place).collect();
        // The depth, the triangle, and how much each of its corners counts.
        let mut nearest = vec![(f32::MIN, 0, [0.0f32; 3]); pixels];
        let triangles = mesh.indices.as_chunks::<3>().0;
        // What is at a place inside a triangle, and its colour.
        let look = |triangle: usize, weights: [f32; 3]| {
            let corners = triangles[triangle].map(|index| &mesh.vertices[index as usize]);
            let number = corners[0].material;
            if number == GROUND {
                // About the colour of litter.
                return (corners, [100, 80, 60, 255]);
            }
            let is_grown = number >= GROWN_BARK;
            let size = if is_grown {
                materials.bark_size
            } else {
                [materials.side; 2]
            };
            let at = |axis: usize| {
                let place = blend(corners, weights, |vertex| vertex.uv[axis]);
                // Much faster than `rem_euclid`. It repeats and is never below 0.
                let place = place - place.trunc();
                ((place * size[axis] as f32) as usize).min(size[axis] - 1)
            };
            let pixel = at(1) * size[0] + at(0);
            if !is_grown {
                return (corners, materials.images[usize::from(number)][pixel]);
            }
            let step = bark_step(corners, weights);
            let first = usize::from(number - GROWN_BARK) + step as usize;
            let young = materials.barks[first][pixel];
            if step.fract() < ALMOST_NONE {
                return (corners, young);
            }
            let old = materials.barks[first + 1][pixel];
            let brighter = (f32::from(old[1]) - f32::from(young[1])) / 255.0;
            let much = older(step.fract(), brighter);
            let mixed = std::array::from_fn(|part| {
                let [young, old] = [young[part], old[part]].map(f32::from);
                (young + (old - young) * much) as u8
            });
            (corners, mixed)
        };
        for (number, triangle) in triangles.iter().enumerate() {
            let corners = triangle.map(|index| places[index as usize]);
            draw(
                [WIDTH, HEIGHT].map(|side| side * FINER),
                corners,
                |pixel, depth, weights| {
                    if depth > nearest[pixel].0 && look(number, weights).1[3] >= 128 {
                        nearest[pixel] = (depth, number, weights);
                    }
                },
            );
        }
        // Only what is in front gets a colour and a normal.
        let seen = |pixel: usize| {
            let (depth, number, weights) = nearest[pixel];
            (depth > f32::MIN).then(|| {
                let (corners, material) = look(number, weights);
                let sky = blend(corners, weights, |vertex| vertex.open_sky);
                let place =
                    [0, 1, 2].map(|axis| blend(corners, weights, |vertex| vertex.position[axis]));
                let sky = sky * shade.at(place);
                let direction =
                    [0, 1, 2].map(|axis| blend(corners, weights, |vertex| vertex.normal[axis]));
                let long = direction.map(|part| part * part).iter().sum::<f32>().sqrt();
                [
                    [0, 1, 2].map(|part| {
                        let color = blend(corners, weights, |vertex| f32::from(vertex.color[part]));
                        // Out of the square root, or averages get too dark.
                        (color / 255.0 * f32::from(material[part]) / 255.0).powi(2) * sky
                    }),
                    direction.map(|part| part / long.max(0.01) * (0.5 + 0.5 * sky.min(1.0))),
                ]
            })
        };
        let whole: Vec<_> = (0..WIDTH * HEIGHT)
            .map(|index| {
                let corner = [index % WIDTH, index / WIDTH].map(|at| at * FINER);
                average((0..FINER * FINER).filter_map(|part| {
                    let at = [corner[0] + part % FINER, corner[1] + part / FINER];
                    let pixel = at[1] * WIDTH * FINER + at[0];
                    seen(pixel).map(|seen| (seen, 1.0))
                }))
            })
            .collect();
        let filled = fill_holes(&whole, WIDTH);
        for (index, ((_, cover), [color, normal])) in whole.iter().zip(filled).enumerate() {
            let at = index / WIDTH * ALL_SIDES + side * WIDTH + index % WIDTH;
            let [r, g, b] = color.map(|part| (part.sqrt() * 255.0) as u8);
            let cover = cover / (FINER * FINER) as f32;
            result.colors[row][at] = [r, g, b, (cover * 255.0) as u8];
            let [x, y, z] = normal.map(|part| (part * 127.0 + 128.0) as u8);
            result.normals[row][at] = [x, y, z, 0];
        }
    }
    result
}

/// A part of three corners, in the middle of a triangle.
fn blend(corners: [&TreeVertex; 3], weights: [f32; 3], part: impl Fn(&TreeVertex) -> f32) -> f32 {
    (0..3).map(|i| part(corners[i]) * weights[i]).sum()
}

/// Which bark a trunk has there. In a very thin triangle the weights aren't
/// exact, but there may be no bark beyond that of its corners.
fn bark_step(corners: [&TreeVertex; 3], weights: [f32; 3]) -> f32 {
    let moments = corners.map(|corner| corner.moment);
    let low = moments.into_iter().fold(f32::MAX, f32::min);
    let high = moments.into_iter().fold(0.0, f32::max);
    blend(corners, weights, |vertex| vertex.moment).clamp(low, high) * BARK_STEPS
}

/// A colour and a normal.
pub type Seen = [[f32; 3]; 2];

/// The average, and the sum of the weights.
pub(crate) fn average(parts: impl Iterator<Item = (Seen, f32)>) -> (Seen, f32) {
    let mut sum = [[0.0; 3]; 2];
    let mut weights = 0.0;
    for (seen, weight) in parts {
        for (sum, part) in sum.as_flattened_mut().iter_mut().zip(seen.as_flattened()) {
            *sum += part * weight;
        }
        weights += weight;
    }
    if weights > 0.0 {
        sum = sum.map(|part| part.map(|part| part / weights));
    }
    (sum, weights)
}

/// Gives pixels where nothing is the average of what is around them. They are
/// cut out, but smaller versions and smooth edges mix them in. Any other
/// colour there makes trees change colour with distance.
pub fn fill_holes(image: &[(Seen, f32)], width: usize) -> Vec<Seen> {
    if width == 1 {
        return image.iter().map(|(seen, _)| *seen).collect();
    }
    if !width.is_multiple_of(2) {
        // It can't be halved any further.
        let (all, _) = average(image.iter().copied());
        let own = |(seen, cover): &(Seen, f32)| if *cover > 0.0 { *seen } else { all };
        return image.iter().map(own).collect();
    }
    let half = width / 2;
    let smaller: Vec<_> = (0..image.len() / 4)
        .map(|index| {
            let corner = index / half * 2 * width + index % half * 2;
            let four = [corner, corner + 1, corner + width, corner + width + 1];
            average(four.iter().map(|at| image[*at]))
        })
        .collect();
    let smaller = fill_holes(&smaller, half);
    (image.iter().enumerate())
        .map(|(index, (seen, cover))| {
            if *cover > 0.0 {
                *seen
            } else {
                smaller[index / width / 2 * half + index % width / 2]
            }
        })
        .collect()
}

/// Calls `pixel` for the middle of every pixel inside a triangle, with its
/// index, its depth and how much each corner counts there. Places are in pixels.
pub fn draw(
    [width, height]: [usize; 2],
    [a, b, c]: [[f32; 3]; 3],
    mut pixel: impl FnMut(usize, f32, [f32; 3]),
) {
    // Twice the area of a triangle, negative if it goes the other way around.
    let area = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let flat = |point: [f32; 3]| [point[0], point[1]];
    let whole = area(flat(a), flat(b), flat(c));
    if whole.abs() < 1e-6 {
        return;
    }
    let range = |axis: usize, end: usize| {
        let values = [a[axis], b[axis], c[axis]];
        let low = values.into_iter().fold(f32::MAX, f32::min).max(0.0) as usize;
        let high = values.into_iter().fold(0.0, f32::max).ceil() as usize;
        low..high.min(end)
    };
    // How much a corner counts changes by the same amount from pixel to pixel.
    let edges = [(b, c), (c, a), (a, b)].map(|(from, to)| {
        let [from, to] = [flat(from), flat(to)];
        let start = area(from, to, [0.5, 0.5]) / whole;
        [start, (from[1] - to[1]) / whole, (to[0] - from[0]) / whole]
    });
    let columns = range(0, width);
    for y in range(1, height) {
        let row = edges.map(|[start, _, down]| start + down * y as f32);
        for x in columns.clone() {
            let weights = [0, 1, 2].map(|corner| row[corner] + edges[corner][1] * x as f32);
            if weights.iter().all(|weight| *weight >= 0.0) {
                let depth = a[2] * weights[0] + b[2] * weights[1] + c[2] * weights[2];
                pixel(y * width + x, depth, weights);
            }
        }
    }
}

/// Smaller and smaller averages of an image, starting with the image itself.
///
/// If `keep_cover`, the last byte says what is cut out: below 128 is a hole.
/// Averages of thin needles are all below that, and trees would get bald far
/// away. So it is raised until as much is covered as in the image itself.
pub(crate) fn mip_levels(
    image: &[[u8; 4]],
    width: usize,
    levels: u32,
    keep_cover: bool,
) -> Vec<Vec<[u8; 4]>> {
    let covered = |image: &[[u8; 4]], scale: f32| {
        let inside = image
            .iter()
            .filter(|pixel| f32::from(pixel[3]) * scale >= 127.5);
        inside.count() as f32 / image.len() as f32
    };
    let wanted = covered(image, 1.0);
    // The averages themselves, so that raising one level doesn't raise the next.
    let mut plain = image.to_vec();
    let mut result = vec![plain.clone()];
    for level in 1..levels {
        let wide = width >> (level - 1);
        let half = wide / 2;
        let rows = plain.len() / wide / 2;
        plain = (0..half * rows)
            .map(|index| {
                let corner = index / half * 2 * wide + index % half * 2;
                let four = [corner, corner + 1, corner + wide, corner + wide + 1];
                std::array::from_fn(|part| {
                    let sum: u32 = four.iter().map(|at| u32::from(plain[*at][part])).sum();
                    ((sum + 2) / 4) as u8
                })
            })
            .collect();
        let mut raised = plain.clone();
        if keep_cover {
            // Halving the range 10 times is precise to 1/1000 of it.
            let (mut low, mut high) = (1.0, 16.0);
            for _ in 0..10 {
                let middle = (low + high) / 2.0;
                if covered(&plain, middle) < wanted {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            for pixel in &mut raised {
                pixel[3] = (f32::from(pixel[3]) * low).min(255.0) as u8;
            }
        }
        result.push(raised);
    }
    result
}

/// The same for the cards of shared branches. Every version says how much of a pixel is
/// covered, so that far away as many pixels can be drawn as needles cover: see
/// `least_solid` in branches.wgsl.
///
/// Close up, the most solid pixels should be drawn, as many as in the image itself. So
/// all are moved up or down until those are above a half. The more noise there is
/// instead, the less that is.
pub(crate) fn card_levels(
    image: &[[u8; 4]],
    width: usize,
    levels: u32,
    cards: Cards,
) -> Vec<Vec<[u8; 4]>> {
    let [from, to] = CARD_NOISE[cards as usize];
    // Colours times how solid they are, or holes would mix into them.
    let mut plain: Vec<[f32; 4]> = (image.iter())
        .map(|pixel| {
            let [red, green, blue, solid] = pixel.map(|part| f32::from(part) / 255.0);
            [red * solid, green * solid, blue * solid, solid]
        })
        .collect();
    let sum = |part: usize| plain.iter().map(|pixel| pixel[part]).sum::<f32>();
    let all = [0, 1, 2, 3].map(sum);
    let mean = [0, 1, 2].map(|part| all[part] / all[3].max(1e-3));
    let wanted = if cards == Cards::Large {
        // Their pictures are small, so needles are thinner than a pixel there.
        all[3] / image.len() as f32
    } else {
        let solid = image.iter().filter(|pixel| pixel[3] >= 128);
        solid.count() as f32 / image.len() as f32
    };
    let mut result = Vec::new();
    for level in 0..levels {
        if level > 0 {
            let wide = width >> (level - 1);
            let half = wide / 2;
            plain = (0..plain.len() / 4)
                .map(|index| {
                    let corner = index / half * 2 * wide + index % half * 2;
                    let four = [corner, corner + 1, corner + wide, corner + wide + 1];
                    std::array::from_fn(|part| {
                        four.iter().map(|at| plain[*at][part]).sum::<f32>() / 4.0
                    })
                })
                .collect();
        }
        let mut solid: Vec<f32> = plain.iter().map(|pixel| pixel[3]).collect();
        solid.sort_by(|a, b| b.total_cmp(a));
        let last = ((wanted * solid.len() as f32).round() as usize).clamp(1, solid.len()) - 1;
        let cut = solid[last].clamp(0.04, 0.9);
        let noise = ((level as f32 - from) / (to - from)).clamp(0.0, 1.0);
        let noise = noise * noise * (3.0 - 2.0 * noise);
        let down = (1.0 - noise) * (cut - 0.5);
        let pixels = plain.iter().map(|[red, green, blue, solid]| {
            let color = if *solid > 1e-3 {
                [red, green, blue].map(|part| part / solid)
            } else {
                mean
            };
            let [red, green, blue] = color.map(|part| (part * 255.0).round() as u8);
            // What is empty stays empty.
            let solid = if *solid > 0.0 { solid - down } else { 0.0 };
            let solid = solid.clamp(0.0, 1.0);
            [red, green, blue, (solid * 255.0).round() as u8]
        });
        result.push(pixels.collect());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_versions_of_cards_cover_as_much() {
        // Needles a pixel wide, with three times as much room between them.
        const SIDE: usize = 128;
        let needles: Vec<_> = (0..SIDE * SIDE)
            .map(|at| {
                [
                    90,
                    120,
                    60,
                    if (at % SIDE).is_multiple_of(4) {
                        255
                    } else {
                        0
                    },
                ]
            })
            .collect();
        for cards in [Cards::Small, Cards::Large] {
            let levels = card_levels(&needles, SIDE, 8, cards);
            assert_eq!(levels.len(), 8);
            let solid = levels[0].iter().filter(|pixel| pixel[3] >= 128);
            assert_eq!(solid.count(), SIDE * SIDE / 4);
            for (level, image) in levels.iter().enumerate() {
                assert_eq!(image.len(), (SIDE >> level).pow(2));
                // Holes don't change the colour.
                assert!(image.iter().all(|pixel| pixel[1] == 120));
                // Where noise chooses the pixels, as many as needles cover.
                if level as f32 >= CARD_NOISE[cards as usize][1] {
                    assert!(image.iter().all(|pixel| pixel[3] == 64), "{level}");
                }
            }
        }
    }

    /// A wall from the trunk to x = 1, facing z.
    fn wall() -> TreeMesh {
        let vertex = |x, y| TreeVertex {
            position: [x, y, 0.5],
            normal: [0.0, 0.0, 1.0],
            open_sky: 1.0,
            color: [200, 100, 50],
            material: 0,
            uv: [0.0; 2],
            along_branch: 0.0,
            moment: 0.0,
        };
        TreeMesh {
            vertices: vec![
                vertex(0.0, 0.0),
                vertex(1.0, 0.0),
                vertex(1.0, 2.0),
                vertex(0.0, 2.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    #[test]
    fn pictures_show_the_side_that_they_are_named_for() {
        let materials = Materials {
            images: &[vec![[255; 4]]],
            side: 1,
            barks: &[],
            bark_size: [0; 2],
            small_cards: 0,
        };
        let pictures = pictures(&wall(), &materials, 2.0, 1.0);
        let at =
            |side: usize, x: usize| pictures.outline(side).nth(HEIGHT / 2 * WIDTH + x).unwrap();
        // From +z, x goes to the right. From the other side, to the left.
        let (left, right) = (WIDTH / 4, WIDTH * 3 / 4);
        assert!(at(0, right) && !at(0, left));
        assert!(at(SIDES / 2, left) && !at(SIDES / 2, right));
        // From +x it is seen edge-on, which has no area.
        assert!(!at(SIDES / 4, left) && !at(SIDES / 4, right));
    }

    #[test]
    fn pictures_from_above_and_below_fit_the_whole_tree() {
        let materials = Materials {
            images: &[vec![[255; 4]]],
            side: 1,
            barks: &[],
            bark_size: [0; 2],
            small_cards: 0,
        };
        let mut floor = wall();
        // On the ground from the trunk towards z.
        for vertex in &mut floor.vertices {
            let [x, y, _] = vertex.position;
            vertex.position = [x, 0.0, y / 2.0];
        }
        let pictures = pictures(&floor, &materials, 2.0, 1.0);
        let rows = pictures.colors.map(|image| {
            let first_side = |index: &usize| index % ALL_SIDES < WIDTH;
            let covered = (0..image.len()).filter(|index| image[*index][3] >= 128);
            let lines: Vec<_> = covered
                .filter(first_side)
                .map(|at| at / ALL_SIDES)
                .collect();
            (lines.first().copied(), lines.last().copied())
        });
        // Edge-on from the ground. From 30 degrees above, it begins where the
        // tree stands, and ends at the near edge, which is the lowest line.
        assert_eq!(rows[LEVEL_ROW], (None, None));
        assert_eq!(rows[2].1, Some(HEIGHT - 1));
        let tall = 2.0 * 0.5 + 2.0 * 0.75f32.sqrt();
        let foot = HEIGHT as f32 * (1.0 - 0.5 / tall);
        assert!((rows[2].0.unwrap() as f32 - foot).abs() < 2.0, "{rows:?}");
        // From below, the near edge is above the foot.
        let near = HEIGHT as f32 * (1.0 - 1.0 / tall);
        let (first, last) = (rows[0].0.unwrap() as f32, rows[0].1.unwrap() as f32);
        assert!(
            (first - near).abs() < 2.0 && (last - foot).abs() < 2.0,
            "{rows:?}"
        );
    }

    #[test]
    fn bark_between_two_is_cracked_like_the_older_one_first() {
        for brighter in [-1.0, 0.0, 1.0] {
            assert_eq!(older(0.0, brighter), 0.0);
            assert_eq!(older(1.0, brighter), 1.0);
        }
        assert!(older(0.45, -0.3) > 0.5 && older(0.55, 0.3) < 0.5);
        let corner = TreeVertex {
            moment: 5.0 / BARK_STEPS,
            ..wall().vertices[0]
        };
        assert_eq!(bark_step([&corner; 3], [0.4, 0.4, 0.3]), 5.0);
        // Halfway up this wall, and halfway between a black bark and a white one.
        let mut wall = wall();
        for vertex in &mut wall.vertices {
            vertex.material = GROWN_BARK;
            vertex.moment = (2.0 - vertex.position[1]) / 2.0 / BARK_STEPS;
        }
        let materials = Materials {
            images: &[],
            side: 1,
            barks: &[vec![[0, 0, 0, 255]], vec![[200, 200, 200, 255]]],
            bark_size: [1; 2],
            small_cards: 0,
        };
        let pictures = pictures(&wall, &materials, 2.0, 1.0);
        let red = |y: usize| pictures.colors[LEVEL_ROW][y * ALL_SIDES + WIDTH * 3 / 4][0];
        assert!(
            red(2) < 10 && red(HEIGHT - 3) > 150,
            "{} {}",
            red(2),
            red(HEIGHT - 3)
        );
        assert!(red(HEIGHT * 5 / 12) < 10, "white comes last");
    }

    #[test]
    fn smaller_versions_stay_as_covered() {
        // One pixel in five, without a pattern.
        let image: Vec<[u8; 4]> = (0..64 * 64u32)
            .map(|i| {
                let covered = i.wrapping_mul(2_654_435_761).rotate_left(13) % 5 == 0;
                [255, 0, 0, if covered { 255 } else { 0 }]
            })
            .collect();
        let levels = mip_levels(&image, 64, 4, true);
        assert_eq!(levels[3].len(), 8 * 8);
        for level in &levels {
            let covered = level.iter().filter(|pixel| pixel[3] >= 128).count();
            let share = covered as f32 / level.len() as f32;
            assert!((0.1..0.4).contains(&share), "{share}");
            assert!(level.iter().all(|pixel| pixel[0] == 255));
        }
    }

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let trees = include_str!("trees.wgsl");
        for (name, expected) in [
            ("SIDES", SIDES as f32),
            ("ROWS", ROWS as f32),
            ("LEVEL_ROW", LEVEL_ROW as f32),
            ("ROW_ANGLE", ROW_ANGLE),
            ("STEEPEST_LEAF", STEEPEST_LEAF),
            ("GROWN_BARK", f32::from(GROWN_BARK)),
            ("GROUND", f32::from(GROUND)),
            ("BARK_STEPS", BARK_STEPS),
        ] {
            assert_eq!(crate::tests::constant(trees, name), expected, "{name}");
        }
        assert!(trees.contains(&format!("if part < {ALMOST_NONE:?} {{")));
        let branches = include_str!("branches.wgsl");
        for (cards, name) in [(Cards::Small, "SMALL_NOISE"), (Cards::Large, "LARGE_NOISE")] {
            let [from, to] = CARD_NOISE[cards as usize];
            let line = format!("const {name} = vec2f({from:?}, {to:?});");
            assert!(branches.contains(&line), "{line}");
        }
    }
}
