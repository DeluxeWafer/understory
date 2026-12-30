//! Turns what the ground lab exports into files for the game: pictures of all five places on
//! three slopes, and the sticks that lie on them in 3D. `tools/ground_lab/export.ps1` makes what
//! this reads.

use std::{error::Error, fs, thread};

use game::{LAB_GROUND_HEAPS, LAB_GROUND_PILES};
use render::{
    GROUND, MOSAIC_PICTURE, MosaicImage, MosaicPictures, Species, TreeMesh, TreeShape, TreeVertex,
};

use crate::{
    floor::{scaled, tube},
    floor_images::{self, Picture},
    tree_images::mix,
    trees::{Vector, add, cross, unit},
};

/// How many slopes there are of every place, and how many places.
const SLOPES: usize = 3;
const PLACES: usize = 5;

/// One piece of a branch: places with half of the thickness, colours in linear light, and whether
/// there is bark.
struct Part {
    path: Vec<(Vector, f32)>,
    colors: Vec<Vector>,
    has_bark: bool,
    snapped: [bool; 2],
}

/// What the lab made of one place on one slope: 2 m wide, and downhill is towards +z.
struct Patch {
    side: usize,
    /// How high the soil is on average, in metres.
    soil: f32,
    heights: Vec<f32>,
    /// Linear light.
    colors: Vec<Vector>,
    sticks: Vec<Vec<Part>>,
}

impl Patch {
    fn read(bytes: &[u8]) -> Result<Self, String> {
        let words = bytes.as_chunks::<4>().0;
        let word = |at: usize| words.get(at).copied().ok_or("the file is cut off");
        let number = |at: usize| Ok::<_, &str>(u32::from_le_bytes(word(at)?) as usize);
        let float = |at: usize| Ok::<_, &str>(f32::from_le_bytes(word(at)?));
        let [side, sticks, floats] = [number(0)?, number(1)?, number(2)?];
        let count = side * side;
        if !side.is_power_of_two() || words.len() != 4 + 2 * count + floats {
            return Err("not a file of the ground lab".into());
        }
        let heights = (0..count)
            .map(|at| float(4 + at))
            .collect::<Result<_, _>>()?;
        let light = |part: u8| (f32::from(part) / 255.0).powi(2);
        let colors = (0..count).map(|at| {
            let [r, g, b, _] = word(4 + count + at)?;
            Ok::<_, &str>([light(r), light(g), light(b)])
        });
        let colors = colors.collect::<Result<_, _>>()?;
        let mut at = 4 + 2 * count;
        let mut next = || {
            at += 1;
            float(at - 1)
        };
        let mut all = Vec::new();
        for _ in 0..sticks {
            let mut parts = Vec::new();
            for _ in 0..next()? as usize {
                let points = next()? as usize;
                let snapped = [next()? > 0.0, next()? > 0.0];
                let (mut path, mut colors, mut bark) = (Vec::new(), Vec::new(), 0);
                for _ in 0..points {
                    path.push(([next()?, next()?, next()?], next()?));
                    colors.push([next()?, next()?, next()?]);
                    bark += usize::from(next()? > 0.0);
                }
                parts.push(Part {
                    path,
                    colors,
                    has_bark: bark * 2 > points,
                    snapped,
                });
            }
            all.push(parts);
        }
        Ok(Self {
            side,
            soil: float(3)?,
            heights,
            colors,
            sticks: all,
        })
    }

    /// The patch repeats.
    fn index(&self, x: i32, z: i32) -> usize {
        let last = self.side as i32 - 1;
        ((z & last) as usize) * self.side + (x & last) as usize
    }

    /// How much of the sky a place sees between what stands higher around it, from 0 to 1, as
    /// in the game's ground_pictures.rs.
    fn sky(&self, x: i32, z: i32) -> f32 {
        const AWAY: [i32; 5] = [1, 2, 5, 12, 28];
        const AROUND: [[i32; 2]; 8] = [
            [1, 0],
            [1, 1],
            [0, 1],
            [-1, 1],
            [-1, 0],
            [-1, -1],
            [0, -1],
            [1, -1],
        ];
        let step = MOSAIC_PICTURE / self.side as f32;
        let here = self.heights[self.index(x, z)];
        let hidden: f32 = (AROUND.into_iter())
            .map(|[right, down]| {
                let long = step * (right as f32).hypot(down as f32);
                let steepest = AWAY.into_iter().fold(0.0f32, |steepest, away| {
                    let there = self.heights[self.index(x + right * away, z + down * away)];
                    steepest.max((there - here) / (long * away as f32))
                });
                steepest * steepest / (1.0 + steepest * steepest)
            })
            .sum();
        1.0 - hidden / AROUND.len() as f32
    }

    fn picture(&self) -> MosaicImage {
        /// What is left of the light in the deepest gap, as in the game, and the largest step in
        /// metres that is still a slope and not the edge of something.
        const LEAST_SKY: f32 = 0.12;
        const STEP: f32 = 0.004;
        let side = self.side as i32;
        let pixels = || (0..side).flat_map(|z| (0..side).map(move |x| [x, z]));
        let colors: Vec<_> = (pixels().zip(&self.colors))
            .map(|([x, z], color)| scaled(*color, mix(LEAST_SKY, 1.0, self.sky(x, z))))
            .collect();
        let slopes: Vec<_> = pixels()
            .map(|[x, z]| {
                let here = self.heights[self.index(x, z)];
                [[1, 0], [0, 1]].map(|[right, down]| {
                    let rise = |way: i32| {
                        let there = self.heights[self.index(x + right * way, z + down * way)];
                        Some(there - here)
                            .filter(|rise| rise.abs() < STEP)
                            .unwrap_or(0.0)
                    };
                    (rise(1) - rise(-1)) * self.side as f32 / (2.0 * MOSAIC_PICTURE)
                })
            })
            .collect();
        MosaicImage::new(&colors, &self.heights, &slopes)
    }

    /// Average heights in squares of about 3 cm, smoothed over about 30 cm.
    fn smooth(&self) -> Smooth {
        const CELLS: i32 = 64;
        let each = self.side as i32 / CELLS;
        let mut cells: Vec<f32> = (0..CELLS * CELLS)
            .map(|index| {
                let [x, z] = [index % CELLS, index / CELLS].map(|at| at * each);
                let inside = (0..each * each)
                    .map(|at| self.heights[self.index(x + at % each, z + at / each)]);
                inside.sum::<f32>() / (each * each) as f32
            })
            .collect();
        // Twice along each axis is close to a round, soft shape.
        for step in [[1, 0], [0, 1], [1, 0], [0, 1]] {
            let [x, z] = step;
            cells = (0..CELLS * CELLS)
                .map(|index| {
                    let near = (-3..=3).map(|far| {
                        let at = [index % CELLS + x * far, index / CELLS + z * far];
                        let [x, z] = at.map(|at| at.rem_euclid(CELLS));
                        cells[(z * CELLS + x) as usize]
                    });
                    near.sum::<f32>() / 7.0
                })
                .collect();
        }
        Smooth {
            cells,
            side: CELLS as usize,
        }
    }
}

struct Smooth {
    cells: Vec<f32>,
    side: usize,
}

impl Smooth {
    fn at(&self, x: f32, z: f32) -> f32 {
        let last = self.side as i32 - 1;
        let [x, z] = [x, z].map(|at| at / MOSAIC_PICTURE * self.side as f32 - 0.5);
        let [i, j] = [x, z].map(|at| at.floor());
        let read = |right: i32, down: i32| {
            let [x, z] = [i as i32 + right, j as i32 + down].map(|at| (at & last) as usize);
            self.cells[z * self.side + x]
        };
        let along = |down| mix(read(0, down), read(1, down), x - i);
        mix(along(0), along(1), z - j)
    }
}

/// How much of a heap is left at a place, from 1 inside to 0 at its round edge.
fn left(x: f32, z: f32) -> f32 {
    let far = (x - 1.0).hypot(z - 1.0);
    let part = ((1.0 - far) / 0.45).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// From the lab's axes to those of the game's models: their x axis follows the slope, and here
/// it points downhill.
fn turned([x, y, z]: Vector) -> Vector {
    [z - 1.0, y, 1.0 - x]
}

/// The average light of a picture of wood, which the colours get multiplied with.
fn light_of(image: &[[u8; 4]]) -> Vector {
    [0, 1, 2].map(|part| {
        let light = image
            .iter()
            .map(|pixel| (f32::from(pixel[part]) / 255.0).powi(2));
        (light.sum::<f32>() / image.len() as f32).max(0.01)
    })
}

struct Woods {
    bare: Vector,
    bark: Vector,
}

/// All 3D sticks of a patch, lying on level ground, or on their heap if there is one.
fn pile(patch: &Patch, woods: &Woods, has_heap: bool) -> TreeShape {
    let smooth = patch.smooth();
    let lower = |[x, y, z]: Vector| {
        let ground = smooth.at(x, z);
        let heap = if has_heap {
            left(x, z) * (ground - patch.soil)
        } else {
            0.0
        };
        turned([x, y - ground + heap, z])
    };
    let mut meshes = [TreeMesh::default(), TreeMesh::default()];
    for stick in &patch.sticks {
        for (number, part) in stick.iter().enumerate() {
            let thickest = part.path.iter().fold(0.0, |most, (_, r)| r.max(most));
            let sides = match thickest {
                0.025.. => 8,
                0.012.. => 6,
                0.004.. => 4,
                _ => 3,
            };
            add_part(&mut meshes[0], part, woods, sides, 1, lower);
            // Further away only what is thick enough to be seen from there.
            if number == 0 {
                add_part(&mut meshes[1], part, woods, 4, 3, lower);
            } else if thickest > 0.005 {
                add_part(&mut meshes[1], part, woods, 3, 3, lower);
            }
        }
    }
    shape(meshes)
}

fn shape(meshes: [TreeMesh; 2]) -> TreeShape {
    let most = |size: fn(Vector) -> f32| {
        let corners = meshes.iter().flat_map(|mesh| &mesh.vertices);
        corners.fold(0.05, |most: f32, corner| most.max(size(corner.position)))
    };
    TreeShape {
        height: most(|[_, y, _]| y),
        radius: most(|[x, _, z]| x.hypot(z)),
        meshes,
    }
}

/// One stick or side twig, with only every so many of its bends.
fn add_part(
    mesh: &mut TreeMesh,
    part: &Part,
    woods: &Woods,
    sides: u32,
    every: usize,
    lower: impl Fn(Vector) -> Vector,
) {
    let last = part.path.len() - 1;
    let kept = (0..=last).filter(|at| at % every == 0 && at + every / 2 < last || *at == last);
    let (mut path, mut colors) = (Vec::new(), Vec::new());
    for at in kept {
        let (place, r) = part.path[at];
        path.push((lower(place), r));
        colors.push(part.colors[at]);
    }
    // Broken ends are closed by a flat cone. The others are thin enough to need nothing.
    let end = |here: usize, before: usize| {
        let (place, r) = path[here];
        let out = unit(add(place, path[before].0, -1.0));
        (add(place, out, r * 0.5), r * 0.15)
    };
    let [front, back] = [end(0, 1), end(path.len() - 1, path.len() - 2)];
    if part.snapped[1] {
        path.push(back);
        colors.push(colors[colors.len() - 1]);
    }
    if part.snapped[0] {
        path.insert(0, front);
        colors.insert(0, colors[0]);
    }
    let first = mesh.vertices.len();
    tube(mesh, &path, sides, [255; 3]);
    let (picture, light) = if part.has_bark && part.path[last / 2].1 > 0.008 {
        (Picture::Bark, woods.bark)
    } else {
        (Picture::BareWood, woods.bare)
    };
    let rings = mesh.vertices[first..].chunks_mut(sides as usize + 1);
    for (ring, color) in rings.zip(colors) {
        let color =
            [0, 1, 2].map(|part| ((color[part] / light[part]).sqrt() * 255.0).min(255.0) as u8);
        for vertex in ring {
            vertex.color = color;
            vertex.material = picture as u8;
        }
    }
}

/// The litter below a storm pile, which is far too thick to be only a picture.
fn heap(patch: &Patch) -> TreeShape {
    let smooth = patch.smooth();
    let high = |x: f32, z: f32| left(x, z) * (smooth.at(x, z) - patch.soil);
    let meshes = [20u32, 10].map(|cells| {
        let mut mesh = TreeMesh::default();
        for index in 0..(cells + 1).pow(2) {
            // Squeezed into a circle, so that nothing sticks out of its edge.
            let [u, v] = [index % (cells + 1), index / (cells + 1)]
                .map(|at| at as f32 / cells as f32 * 2.0 - 1.0);
            let most = u.abs().max(v.abs()) / u.hypot(v).max(1e-6);
            let [x, z] = [u, v].map(|part| 1.0 + part * most * 1.02);
            let place = |x: f32, z: f32| turned([x, high(x, z), z]);
            let steps = [
                add(place(x + 0.04, z), place(x - 0.04, z), -1.0),
                add(place(x, z + 0.04), place(x, z - 0.04), -1.0),
            ];
            let mut position = place(x, z);
            // The edge goes into the ground.
            position[1] -= mix(0.06, 0.0, left(x, z).min(0.2) * 5.0);
            mesh.vertices.push(TreeVertex {
                position,
                normal: unit(cross(steps[1], steps[0])),
                open_sky: 1.0,
                color: [255; 3],
                material: GROUND,
                uv: [0.0; 2],
                along_branch: 0.0,
                moment: 0.0,
            });
        }
        for z in 0..cells {
            for x in 0..cells {
                let here = z * (cells + 1) + x;
                let below = here + cells + 1;
                (mesh.indices).extend([here, below, here + 1, here + 1, below, below + 1]);
            }
        }
        mesh
    });
    shape(meshes)
}

/// The files with all pictures, and with all piles and heaps in the order that the game knows.
pub fn bake(from: &str) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let mut patches = Vec::new();
    for number in 0..PLACES * SLOPES {
        let file = format!("{from}/{}-{}.ground", number / SLOPES, number % SLOPES);
        let bytes = fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
        patches.push(Patch::read(&bytes).map_err(|error| format!("{file}: {error}"))?);
    }
    let images: Vec<_> = thread::scope(|scope| {
        let work: Vec<_> = (patches.iter())
            .map(|patch| scope.spawn(|| patch.picture()))
            .collect();
        (work.into_iter())
            .map(|work| work.join().expect("a picture failed"))
            .collect()
    });
    let pictures = MosaicPictures::new(&images, patches[0].side, &jobs::Pool::new("baker", 8));
    let all = floor_images::all();
    let woods = Woods {
        bare: light_of(&all[Picture::BareWood as usize]),
        bark: light_of(&all[Picture::Bark as usize]),
    };
    let is_heap = |number: usize| LAB_GROUND_HEAPS.contains(&number);
    let piles = LAB_GROUND_PILES.map(|number| pile(&patches[number], &woods, is_heap(number)));
    let heaps = LAB_GROUND_HEAPS.map(|number| heap(&patches[number]));
    let shapes: Vec<_> = piles.into_iter().chain(heaps).collect();
    for shape in &shapes {
        let triangles = shape.meshes.each_ref().map(|mesh| mesh.indices.len() / 3);
        let (height, radius) = (shape.height, shape.radius);
        println!("{height:.2} m tall, radius {radius:.2} m: {triangles:?} triangles");
    }
    let species = Species {
        shapes,
        // The game uses those of floor.trees: only their numbers count.
        images: vec![vec![[0; 4]; 16]; all.len()],
        image_side: 4,
        ..Species::default()
    };
    Ok((pictures.write(), species.write()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trees::length;

    /// A slope with one stick on it, as the lab would write it.
    fn file() -> Vec<u8> {
        let mut words: Vec<[u8; 4]> = [64u32, 1, 3 + 1 + 3 * 8].map(u32::to_le_bytes).to_vec();
        words.push(0.1f32.to_le_bytes());
        words.extend((0..4096).map(|at| (0.1 + (at / 64) as f32 * 0.000_25).to_le_bytes()));
        words.extend([[128, 128, 128, 0]; 4096]);
        let mut stick = vec![1.0f32, 3.0, 1.0, 0.0];
        for step in 0..3 {
            stick.extend([0.5 + step as f32 * 0.5, 0.15, 1.0, 0.01, 0.2, 0.2, 0.2, 1.0]);
        }
        words.extend(stick.into_iter().map(f32::to_le_bytes));
        words.concat()
    }

    #[test]
    fn a_patch_of_the_lab_becomes_a_picture_and_a_pile() {
        let patch = Patch::read(&file()).expect("it is whole");
        assert_eq!(patch.sticks.len(), 1);
        let picture = patch.picture();
        assert!(picture.colors.len() == 4096 && picture.colors[40][0] > 90);
        let woods = Woods {
            bare: [0.5; 3],
            bark: [0.5; 3],
        };
        let shape = pile(&patch, &woods, false);
        // Across the slope in the lab is along z here.
        let corners = || shape.meshes[0].vertices.iter().map(|v| v.position);
        assert!(corners().all(|[x, y, _]| x.abs() < 0.02 && (0.0..0.08).contains(&y)));
        assert!(corners().any(|[_, _, z]| z > 0.45) && corners().any(|[_, _, z]| z < -0.45));
        assert!(Patch::read(&file()[4..]).is_err());
    }

    #[test]
    fn a_heap_faces_up_and_ends_in_the_ground() {
        let mut patch = Patch::read(&file()).expect("it is whole");
        patch.heights.fill(0.4);
        let shape = heap(&patch);
        for mesh in &shape.meshes {
            assert!(mesh.vertices.iter().all(|vertex| vertex.normal[1] > 0.3));
            let edge = (mesh.vertices.iter()).filter(|v| v.position[0].hypot(v.position[2]) > 0.99);
            assert!(edge.clone().count() >= 40 && edge.clone().all(|v| v.position[1] < 0.0));
            for triangle in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|at| mesh.vertices[at as usize].position);
                let up = cross(add(b, a, -1.0), add(c, a, -1.0));
                assert!(length(up) < 1e-9 || up[1] > 0.0, "{up:?}");
            }
        }
        assert!((0.25..0.35).contains(&shape.height));
    }
}
