//! Pictures of a tree from all around, to draw instead of it when it is far
//! away. Made on the CPU, long before drawing.

use crate::trees::{TreeMesh, TreeVertex};

/// From how many sides. Must match `SIDES` in trees.wgsl.
pub const SIDES: usize = 8;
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
}

/// One after the other, for every side.
pub struct Pictures {
    /// The square root of the colour, and whether there is any tree.
    pub colors: Vec<[u8; 4]>,
    /// Which way the surface faces: 0 to 255 for -1 to 1.
    pub normals: Vec<[u8; 4]>,
}

/// Draws `mesh` from every side. It stands on the ground at 0, and fits a
/// cylinder with this height and radius.
pub fn pictures(mesh: &TreeMesh, materials: &Materials, height: f32, radius: f32) -> Pictures {
    let mut result = Pictures {
        colors: Vec::with_capacity(SIDES * WIDTH * HEIGHT),
        normals: Vec::with_capacity(SIDES * WIDTH * HEIGHT),
    };
    for side in 0..SIDES {
        let (sin, cos) = (side as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        // Across the picture, down it, and towards the camera.
        let place = |vertex: &TreeVertex| {
            let [x, y, z] = vertex.position;
            let across = (x * cos - z * sin) / radius * 0.5 + 0.5;
            [
                across * (WIDTH * FINER) as f32,
                (1.0 - y / height) * (HEIGHT * FINER) as f32,
                x * sin + z * cos,
            ]
        };
        let pixels = WIDTH * HEIGHT * FINER * FINER;
        let mut nearest = vec![f32::MIN; pixels];
        // The colour and the normal, both 0 where nothing is.
        let mut seen = vec![[[0.0f32; 3]; 2]; pixels];
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corners = triangle.map(|index| &mesh.vertices[index as usize]);
            draw(corners.map(place), |pixel, depth, weights| {
                let blend = |part: &dyn Fn(&TreeVertex) -> f32| -> f32 {
                    (0..3).map(|i| part(corners[i]) * weights[i]).sum()
                };
                let side = materials.side;
                let at = |axis: usize| {
                    let place = blend(&|vertex| vertex.uv[axis]).rem_euclid(1.0);
                    ((place * side as f32) as usize).min(side - 1)
                };
                let image = &materials.images[usize::from(corners[0].material)];
                let material = image[at(1) * side + at(0)];
                if material[3] < 128 {
                    return;
                }
                if depth <= nearest[pixel] {
                    return;
                }
                nearest[pixel] = depth;
                let sky = blend(&|vertex| vertex.open_sky);
                seen[pixel] = [
                    [0, 1, 2].map(|part| {
                        let color = blend(&|vertex| f32::from(vertex.color[part]));
                        // Out of the square root, or averages get too dark.
                        (color / 255.0 * f32::from(material[part]) / 255.0).powi(2) * sky
                    }),
                    [0, 1, 2].map(|axis| blend(&|vertex| vertex.normal[axis])),
                ];
            });
        }
        let whole: Vec<_> = (0..WIDTH * HEIGHT)
            .map(|index| {
                let corner = [index % WIDTH, index / WIDTH].map(|at| at * FINER);
                average((0..FINER * FINER).filter_map(|part| {
                    let at = [corner[0] + part % FINER, corner[1] + part / FINER];
                    let pixel = at[1] * WIDTH * FINER + at[0];
                    (nearest[pixel] > f32::MIN).then_some((seen[pixel], 1.0))
                }))
            })
            .collect();
        let filled = fill_holes(&whole, WIDTH);
        for ((_, cover), [color, normal]) in whole.iter().zip(filled) {
            let [r, g, b] = color.map(|part| (part.sqrt() * 255.0) as u8);
            let cover = cover / (FINER * FINER) as f32;
            result.colors.push([r, g, b, (cover * 255.0) as u8]);
            let long = normal.map(|part| part * part).iter().sum::<f32>().sqrt();
            let [x, y, z] = normal.map(|part| (part / long.max(0.01) * 127.0 + 128.0) as u8);
            result.normals.push([x, y, z, 0]);
        }
    }
    result
}

/// A colour and a normal.
type Seen = [[f32; 3]; 2];

/// The average, and the sum of the weights.
fn average(parts: impl Iterator<Item = (Seen, f32)>) -> (Seen, f32) {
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
fn fill_holes(image: &[(Seen, f32)], width: usize) -> Vec<Seen> {
    if width == 1 {
        return image.iter().map(|(seen, _)| *seen).collect();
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
/// index, its depth and how much each corner counts there.
fn draw([a, b, c]: [[f32; 3]; 3], mut pixel: impl FnMut(usize, f32, [f32; 3])) {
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
    for y in range(1, HEIGHT * FINER) {
        for x in range(0, WIDTH * FINER) {
            let here = [x as f32 + 0.5, y as f32 + 0.5];
            let weights = [
                area(flat(b), flat(c), here) / whole,
                area(flat(c), flat(a), here) / whole,
                area(flat(a), flat(b), here) / whole,
            ];
            if weights.iter().all(|weight| *weight >= 0.0) {
                let depth = a[2] * weights[0] + b[2] * weights[1] + c[2] * weights[2];
                pixel(y * WIDTH * FINER + x, depth, weights);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall from the trunk to x = 1, facing z.
    fn wall() -> TreeMesh {
        let vertex = |x, y| TreeVertex {
            position: [x, y, 0.5],
            normal: [0.0, 0.0, 1.0],
            open_sky: 1.0,
            color: [200, 100, 50],
            material: 0,
            uv: [0.0; 2],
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
        };
        let pictures = pictures(&wall(), &materials, 2.0, 1.0);
        assert_eq!(pictures.colors.len(), SIDES * WIDTH * HEIGHT);
        let at = |side: usize, x: usize| {
            pictures.colors[(side * HEIGHT + HEIGHT / 2) * WIDTH + x][3] == 255
        };
        // From +z, x goes to the right. From the other side, to the left.
        let (left, right) = (WIDTH / 4, WIDTH * 3 / 4);
        assert!(at(0, right) && !at(0, left));
        assert!(at(SIDES / 2, left) && !at(SIDES / 2, right));
        // From +x it is seen edge-on, which has no area.
        assert!(!at(SIDES / 4, left) && !at(SIDES / 4, right));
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
}
