//! How much a tree shades itself, for its far-away pictures. A near tree is made of many cards
//! that lie differently, so one can tell its branches apart. A picture is flat, and without
//! this it would be one even green.

use crate::{
    materials::{GROUND, GROWN_BARK, Materials},
    mesh::TreeMesh,
};

/// How many boxes there are along the height of a tree.
const LAYERS: usize = 128;
/// No box is smaller than this, in metres.
const LEAST_BOX: f32 = 0.08;
/// How strongly the shade shows: 0 for not at all, and 1 for as worked out. Chosen so that
/// pictures have about as much contrast as the trees they stand for.
const STRENGTH: f32 = 0.4;
/// The darkest and the brightest it makes anything.
const LIMITS: [f32; 2] = [0.55, 1.6];
/// Light comes from straight above and from so many sides, at these slopes: how far to the
/// side for each metre up. The last number is how much of the light each ring gives.
const AROUND: usize = 6;
const RINGS: [[f32; 2]; 2] = [[0.6, 0.5], [1.5, 0.35]];

/// Boxes around a tree that say how bright it is there, compared to the rest of the tree at
/// about that height.
pub(crate) struct Shade {
    side: f32,
    /// How many boxes there are across, up and across.
    counts: [usize; 3],
    bright: Vec<f32>,
}

impl Shade {
    pub fn new(mesh: &TreeMesh, materials: &Materials, height: f32, radius: f32) -> Self {
        let side = (height / LAYERS as f32).max(LEAST_BOX);
        // One empty box on every side, where light comes in.
        let across = (2.0 * radius / side).ceil() as usize + 3;
        let counts = [across, (height / side).ceil() as usize + 2, across];
        let mut shade = Self {
            side,
            counts,
            bright: Vec::new(),
        };
        let filled = shade.filled(mesh, materials);
        let light = shade.light(&filled);
        shade.bright = shade.compared(&light, &filled);
        shade
    }

    /// Where a place is, counted in boxes.
    fn place(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let middle = (self.counts[0] as f32 - 1.0) * 0.5;
        [
            x / self.side + middle,
            y / self.side,
            z / self.side + middle,
        ]
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (y * self.counts[2] + z) * self.counts[0] + x
    }

    /// How many square metres of leaves and wood there are in each box, for each square metre
    /// of one of its sides.
    fn filled(&self, mesh: &TreeMesh, materials: &Materials) -> Vec<f32> {
        // Only the pictures that this tree has, and only some of their pixels, because this
        // runs for every tree while the game starts.
        let mut covers = vec![None; materials.images.len()];
        let cover_of = |image: &Vec<[u8; 4]>| {
            let some = image
                .iter()
                .step_by(if image.len() > 4096 { 61 } else { 1 });
            let solid = some.clone().filter(|pixel| pixel[3] >= 128).count();
            solid as f32 / some.count().max(1) as f32
        };
        let mut filled = vec![0.0; self.counts.iter().product()];
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corners = triangle.map(|index| &mesh.vertices[index as usize]);
            let number = corners[0].material;
            let cover = if number == GROUND || number >= GROWN_BARK {
                1.0
            } else {
                let number = usize::from(number);
                *covers[number].get_or_insert_with(|| cover_of(&materials.images[number]))
            };
            let [a, b, c] = corners.map(|corner| self.place(corner.position));
            let [ab, ac] = [b, c].map(|to| [0, 1, 2].map(|axis| to[axis] - a[axis]));
            let cross = [0, 1, 2].map(|axis| {
                let [next, last] = [(axis + 1) % 3, (axis + 2) % 3];
                ab[next] * ac[last] - ab[last] * ac[next]
            });
            let area = cross.iter().map(|part| part * part).sum::<f32>().sqrt() * 0.5;
            // Spread over the triangle, so that large ones don't miss a box.
            let long = [ab, ac].map(|side| side.iter().map(|part| part.abs()).fold(0.0, f32::max));
            let steps = (long[0].max(long[1]) * 1.5).ceil().clamp(1.0, 64.0) as usize;
            let share = area * cover / (steps * steps) as f32;
            for one in 0..steps * steps {
                let [mut u, mut v] =
                    [one % steps, one / steps].map(|at| (at as f32 + 0.5) / steps as f32);
                if u + v > 1.0 {
                    [u, v] = [1.0 - u, 1.0 - v];
                }
                let at = [0, 1, 2].map(|axis| {
                    let at = a[axis] + ab[axis] * u + ac[axis] * v;
                    (at.round().max(0.0) as usize).min(self.counts[axis] - 1)
                });
                filled[self.index(at)] += share;
            }
        }
        filled
    }

    /// How much light from the sky reaches each box, from 0 to 1.
    fn light(&self, filled: &[f32]) -> Vec<f32> {
        let [wide, tall, deep] = self.counts;
        let layer = wide * deep;
        let above = 1.0 - RINGS.iter().map(|[_, share]| share).sum::<f32>();
        let mut ways = vec![([0.0; 2], above, 1.0)];
        for (number, [slope, share]) in RINGS.into_iter().enumerate() {
            for one in 0..AROUND {
                let turn = (one as f32 + 0.5 * number as f32) / AROUND as f32;
                let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                // Slanted light goes a longer way through each layer.
                let long = slope.hypot(1.0);
                ways.push(([cos * slope, sin * slope], share / AROUND as f32, long));
            }
        }
        let mut light = vec![0.0; filled.len()];
        let mut last = vec![1.0; layer];
        let mut here = vec![1.0; layer];
        let mut through = Vec::new();
        let mut last_long = 0.0;
        for (slope, share, long) in ways {
            if long != last_long {
                // What gets through a box. Leaves lie in all directions, so half of them count.
                through.clear();
                through.extend(filled.iter().map(|much| (-0.5 * much * long).exp()));
                last_long = long;
            }
            last.fill(1.0);
            // From the top down: every layer gets what the one above lets through.
            for y in (0..tall).rev() {
                for z in 0..deep {
                    for x in 0..wide {
                        let from = [x as f32 + slope[0], z as f32 + slope[1]];
                        let comes = if y + 1 == tall {
                            1.0
                        } else {
                            sample(&last, [wide, deep], from)
                        };
                        let at = z * wide + x;
                        light[y * layer + at] += share * comes;
                        here[at] = comes * through[y * layer + at];
                    }
                }
                std::mem::swap(&mut last, &mut here);
            }
        }
        light
    }

    /// The same compared to its average at about that height. How dark a crown is as a whole
    /// is in the `open_sky` of its corners.
    fn compared(&self, light: &[f32], filled: &[f32]) -> Vec<f32> {
        let layer = self.counts[0] * self.counts[2];
        let sums: Vec<[f32; 2]> = (light.chunks(layer).zip(filled.chunks(layer)))
            .map(|(light, filled)| {
                let all = light.iter().zip(filled).map(|(light, much)| light * much);
                [all.sum(), filled.iter().sum()]
            })
            .collect();
        let reach = self.counts[1] / 12;
        let averages: Vec<f32> = (0..sums.len())
            .map(|y| {
                let near = &sums[y.saturating_sub(reach)..(y + reach + 1).min(sums.len())];
                let [light, much] =
                    [0, 1].map(|part| near.iter().map(|sum| sum[part]).sum::<f32>());
                if much > 0.0 { light / much } else { 1.0 }
            })
            .collect();
        (light.iter().enumerate())
            .map(|(index, light)| {
                let much = (light / averages[index / layer].max(0.01)).powf(STRENGTH);
                much.clamp(LIMITS[0], LIMITS[1])
            })
            .collect()
    }

    /// How bright it is at a place, compared to around there.
    pub fn at(&self, place: [f32; 3]) -> f32 {
        let [x, y, z] = self.place(place);
        let [wide, tall, deep] = self.counts;
        let layer = wide * deep;
        let y = y.clamp(0.0, (tall - 1) as f32);
        let low = y as usize;
        let [a, b] = [low, (low + 1).min(tall - 1)].map(|y| {
            let layer = &self.bright[y * layer..][..layer];
            sample(layer, [wide, deep], [x, z])
        });
        a + (b - a) * y.fract()
    }
}

/// Between the four nearest numbers. Outside, the nearest one at the edge counts.
fn sample(layer: &[f32], [wide, deep]: [usize; 2], [x, z]: [f32; 2]) -> f32 {
    let x = x.clamp(0.0, (wide - 1) as f32);
    let z = z.clamp(0.0, (deep - 1) as f32);
    let [left, front] = [x as usize, z as usize];
    let [right, back] = [(left + 1).min(wide - 1), (front + 1).min(deep - 1)];
    let row = |z: usize| {
        let [a, b] = [left, right].map(|x| layer[z * wide + x]);
        a + (b - a) * x.fract()
    };
    let [a, b] = [row(front), row(back)];
    a + (b - a) * z.fract()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::TreeVertex;

    /// Flat squares from -1 to 1, at these heights.
    fn floors(heights: &[f32]) -> TreeMesh {
        let mut mesh = TreeMesh::default();
        for height in heights {
            let first = mesh.vertices.len() as u32;
            for [x, z] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                mesh.vertices.push(TreeVertex {
                    position: [x, *height, z],
                    normal: [0.0, 1.0, 0.0],
                    open_sky: 1.0,
                    color: [255; 3],
                    material: 0,
                    uv: [0.0; 2],
                    along_branch: 0.0,
                    moment: 0.0,
                });
            }
            let corners = [0, 1, 2, 0, 2, 3];
            (mesh.indices).extend(corners.map(|corner| first + corner));
        }
        mesh
    }

    fn shade(heights: &[f32], image: Vec<[u8; 4]>) -> Shade {
        let materials = Materials {
            images: &[image.clone(), image],
            side: 2,
            barks: &[],
            bark_size: [4; 2],
            small_cards: 0,
            bumpy: 0,
        };
        Shade::new(&floors(heights), &materials, 4.0, 1.5)
    }

    #[test]
    fn it_is_darker_between_branches_than_on_top_of_them() {
        let shade = shade(&[1.8, 1.9, 2.0, 2.1, 2.2], vec![[255; 4]; 4]);
        let [below, above] = [1.7, 2.4].map(|height| shade.at([0.0, height, 0.0]));
        assert!(below < 0.95 && above > 1.05, "{below} {above}");
        // Light gets in from the side.
        let edge = shade.at([1.0, 1.7, 0.0]);
        assert!(edge > below + 0.02, "{edge} {below}");
    }

    #[test]
    fn what_has_only_holes_gives_no_shade() {
        let shade = shade(&[2.0], vec![[255, 255, 255, 0]; 4]);
        assert!(
            shade
                .bright
                .iter()
                .all(|bright| (bright - 1.0).abs() < 1e-3)
        );
    }

    #[test]
    fn places_outside_are_like_the_edge() {
        let shade = shade(&[1.0, 2.0], vec![[255; 4]; 4]);
        for place in [[90.0, 1.0, 0.0], [0.0, -9.0, 0.0], [0.0, 99.0, -90.0]] {
            let much = shade.at(place);
            assert!((LIMITS[0]..=LIMITS[1]).contains(&much), "{much}");
        }
    }
}
