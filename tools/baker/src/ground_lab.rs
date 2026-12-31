//! Turns what the ground lab exports into files for the game: pictures of all five places on
//! three slopes and one of bare soil, and single sticks that lie on them, as models. `tools/ground_lab/export.ps1` makes what
//! this reads.

use std::{error::Error, fs, thread};

use game::{LAB_STICKS, LAB_WOODS, Random, Wood};
use render::{
    MOSAIC_PICTURE, MosaicImage, MosaicPictures, SOIL_PICTURE, Species, TreeMesh, TreeShape,
    TreeVertex,
};

use crate::{
    floor::{scaled, tube},
    floor_images::{self, Picture},
    soil::Square,
    tree_images::mix,
    trees::{Vector, add, cross, length, unit},
};

/// How many slopes there are of every place, and how many places.
const SLOPES: usize = 3;
const PLACES: usize = 5;
const _: () = assert!(PLACES * SLOPES == SOIL_PICTURE);

/// Linear light of bare soil on average: dark, as deep soil in the shade of trees is. By eye.
const SOIL: Vector = [0.062, 0.043, 0.028];

/// One piece of a branch: places with half of the thickness.
struct Part {
    path: Vec<(Vector, f32)>,
    snapped: [bool; 2],
}

/// What the lab made of one place on one slope: 2 m wide, and downhill is towards +z.
struct Patch {
    side: usize,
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
                let mut path = Vec::new();
                for _ in 0..points {
                    path.push(([next()?, next()?, next()?], next()?));
                    // Its colour in the lab, and whether there is bark.
                    for _ in 0..4 {
                        next()?;
                    }
                }
                parts.push(Part { path, snapped });
            }
            all.push(parts);
        }
        Ok(Self {
            side,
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

    /// How much of the sky a place sees between what stands higher around it, from 0 to 1.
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

    /// Bare soil.
    fn soil(side: usize) -> Self {
        let square = Square::soil(&mut Random(2), side);
        let mut soil = Self {
            side,
            heights: square.heights.iter().map(|high| high / 1000.0).collect(),
            colors: square.colors,
            sticks: Vec::new(),
        };
        let shaded = soil.shaded();
        let much: Vector = std::array::from_fn(|part| {
            let sum: f64 = shaded.iter().map(|color| f64::from(color[part])).sum();
            SOIL[part] / (sum / shaded.len() as f64) as f32
        });
        for color in &mut soil.colors {
            *color = std::array::from_fn(|part| color[part] * much[part]);
        }
        soil
    }

    fn pixels(&self) -> impl Iterator<Item = [i32; 2]> + use<> {
        let side = self.side as i32;
        (0..side).flat_map(move |z| (0..side).map(move |x| [x, z]))
    }

    /// Its colours, darker where little of the sky can be seen.
    fn shaded(&self) -> Vec<Vector> {
        /// What is left of the light in the deepest gap.
        const LEAST_SKY: f32 = 0.12;
        (self.pixels().zip(&self.colors))
            .map(|([x, z], color)| scaled(*color, mix(LEAST_SKY, 1.0, self.sky(x, z))))
            .collect()
    }

    fn picture(&self) -> MosaicImage {
        /// The largest step in metres that is still a slope and not the edge of something.
        const STEP: f32 = 0.004;
        let colors = self.shaded();
        let slopes: Vec<_> = (self.pixels())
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

/// Half as thick as this in metres, wood shows no bark in pieces.
const THIN: f32 = 0.004;

/// The average light of the pictures of bare wood and of bark.
struct Lights {
    bare: Vector,
    bark: Vector,
}

/// What a piece of a stick shows, and the colour to multiply that with. The lab's own colours
/// are for its picture of the ground: in the game, it matters how a stick lies.
fn look(wood: Wood, radius: f32, lights: &Lights) -> (Picture, Vector) {
    const DARK: Vector = [0.062, 0.036, 0.021];
    const PALE: Vector = [0.235, 0.185, 0.130];
    let divided = |color: Vector, light: Vector| [0, 1, 2].map(|part| color[part] / light[part]);
    match wood {
        Wood::Pale => (Picture::BareWood, divided(PALE, lights.bare)),
        Wood::Lichen if radius > THIN => (Picture::LichenBark, [1.0; 3]),
        Wood::Patchy if radius > THIN => (Picture::PatchyBark, [1.0; 3]),
        Wood::Bark if radius > 2.0 * THIN => (Picture::Bark, divided(DARK, lights.bark)),
        _ => (Picture::BareWood, divided(DARK, lights.bare)),
    }
}

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How long a stick is in centimetres, and how thick on average in millimetres.
fn size_of(stick: &[Part]) -> [f32; 2] {
    let path = &stick[0].path;
    let long = length(add(path[path.len() - 1].0, path[0].0, -1.0));
    let radius = path.iter().map(|(_, r)| r).sum::<f32>() / path.len() as f32;
    [long * 100.0, radius * 2000.0]
}

/// For each stick that the game wants, the one of the lab that is closest to it. None comes twice.
fn chosen(sticks: &[&Vec<Part>]) -> Vec<usize> {
    let mut chosen: Vec<usize> = Vec::new();
    for [long, thick] in LAB_STICKS {
        let off = |number: &usize| {
            let [has_long, has_thick] = size_of(sticks[*number]);
            (has_long / long as f32).ln().abs() + (has_thick / thick as f32).ln().abs()
        };
        // The same stick lies in the pictures of all three slopes.
        let is_new = |number: &usize| {
            let [long, thick] = size_of(sticks[*number]);
            chosen.iter().all(|other| {
                let other = size_of(sticks[*other]);
                (other[0] - long).abs() > 0.1 || (other[1] - thick).abs() > 0.1
            })
        };
        let best = (0..sticks.len())
            .filter(is_new)
            .min_by(|a, b| off(a).total_cmp(&off(b)));
        chosen.push(best.expect("the lab has more sticks than the game wants"));
    }
    chosen
}

/// A stick by itself, lying along the x axis on level ground, with its flattest side down.
fn single(stick: &[Part], wood: Wood, lights: &Lights) -> TreeShape {
    let path = &stick[0].path;
    let (from, to) = (path[0].0, path[path.len() - 1].0);
    let along = unit(add(to, from, -1.0));
    let middle = add(from, add(to, from, -1.0), 0.5);
    let side = unit(cross(along, [0.0, 1.0, 0.0]));
    let up = cross(side, along);
    // Turned around its own length: where everything goes, and how high the lowest wood is.
    let place = |roll: f32, at: Vector| {
        let off = add(at, middle, -1.0);
        let [y, z] = [dot(off, up), dot(off, side)];
        let (sin, cos) = roll.sin_cos();
        [dot(off, along), y * cos - z * sin, y * sin + z * cos]
    };
    let ends = |roll: f32, parts: &[Part]| {
        let points = parts.iter().flat_map(|part| &part.path);
        points.fold([f32::MAX, f32::MIN], |[low, high], (at, r)| {
            let y = place(roll, *at)[1];
            [low.min(y - r), high.max(y + r)]
        })
    };
    // Side twigs may go into the ground a little, but they don't hold it up.
    let rolls = (0..48).map(|step| step as f32 / 48.0 * std::f32::consts::TAU);
    let height = |roll: f32| {
        let [low, _] = ends(roll, &stick[..1]);
        let [lowest, highest] = ends(roll, stick);
        (highest - low) + 0.7 * (low - lowest)
    };
    let roll = rolls
        .min_by(|a, b| height(*a).total_cmp(&height(*b)))
        .unwrap_or(0.0);
    let [low, _] = ends(roll, &stick[..1]);
    let lower = |at: Vector| add(place(roll, at), [0.0, low, 0.0], -1.0);
    let mut meshes = [TreeMesh::default(), TreeMesh::default()];
    for (number, part) in stick.iter().enumerate() {
        let thickest = part.path.iter().fold(0.0, |most, (_, r)| r.max(most));
        let look = look(wood, thickest, lights);
        let sides = match thickest {
            0.025.. => 8,
            0.012.. => 6,
            0.004.. => 4,
            _ => 3,
        };
        add_part(&mut meshes[0], part, look, sides, 1, lower);
        // Further away only what is thick enough to be seen from there.
        if number == 0 {
            add_part(&mut meshes[1], part, look, 4, 3, lower);
        } else if thickest > 0.005 {
            add_part(&mut meshes[1], part, look, 3, 3, lower);
        }
    }
    if wood == Wood::Lichen {
        let path: Vec<_> = (stick[0].path.iter())
            .map(|(at, r)| (lower(*at), *r))
            .collect();
        for (mesh, every) in meshes.iter_mut().zip([1, 2]) {
            beards(mesh, &path, every);
        }
    }
    shape(meshes)
}

/// Strands of beard lichen for each metre of a stick.
const BEARDS: f32 = 9.0;

/// They hang down from both sides of a stick, a little outwards so that some show where it
/// lies on the ground. `every` leaves some out, for further away.
fn beards(mesh: &mut TreeMesh, path: &[(Vector, f32)], every: usize) {
    let [first, last] = [path[0].0, path[path.len() - 1].0];
    let long = length(add(last, first, -1.0));
    let mut random = Random(9000 + (long * 1000.0) as u64);
    for number in 0..(long * BEARDS) as usize {
        let [part, tall, wide, out, light, sways] = [
            (0.08, 0.92),
            (0.05, 0.2),
            (0.05, 0.11),
            (0.15, 0.7),
            (0.75, 1.0),
            (-0.35, 0.35),
        ]
        .map(|(low, high)| random.between(low, high));
        if number % every != 0 {
            continue;
        }
        let at = part * (path.len() - 1) as f32;
        let [(from, r), (to, _)] = [path[at as usize], path[at as usize + 1]];
        let middle: Vector = std::array::from_fn(|axis| mix(from[axis], to[axis], at.fract()));
        let side = if (number / every).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let start = mesh.vertices.len() as u32;
        for corner in 0..4 {
            let [x, down] = [corner & 1, corner >> 1].map(|part| part as f32);
            let off = side * (r * 0.8 + down * out * tall);
            // Wisps end in a point, or nearly.
            let across = (x - 0.5) * wide * every as f32 * (1.0 - 0.75 * down);
            let place = [across + down * sways * tall, r * 0.5 - down * tall, off];
            mesh.vertices.push(TreeVertex {
                position: add(middle, place, 1.0),
                normal: unit([0.0, 0.8, side]),
                open_sky: 1.0,
                color: [(light * 255.0) as u8; 3],
                material: Picture::Beard as u8,
                uv: [x, down * 0.998],
                along_branch: 0.0,
                moment: 0.0,
            });
        }
        mesh.indices
            .extend([0, 1, 3, 0, 3, 2].map(|corner| start + corner));
    }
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
    (picture, color): (Picture, Vector),
    sides: u32,
    every: usize,
    lower: impl Fn(Vector) -> Vector,
) {
    let last = part.path.len() - 1;
    let kept = (0..=last).filter(|at| at % every == 0 && at + every / 2 < last || *at == last);
    let mut path = Vec::new();
    for at in kept {
        let (place, r) = part.path[at];
        path.push((lower(place), r));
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
    }
    if part.snapped[0] {
        path.insert(0, front);
    }
    let first = mesh.vertices.len();
    tube(mesh, &path, sides, [255; 3]);
    for vertex in &mut mesh.vertices[first..] {
        vertex.color = color.map(|part| (part.sqrt() * 255.0).min(255.0) as u8);
        vertex.material = picture as u8;
    }
}

/// The files with all pictures, and with all sticks in the order that the game knows.
pub fn bake(from: &str) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let mut patches = Vec::new();
    for number in 0..PLACES * SLOPES {
        let file = format!("{from}/{}-{}.ground", number / SLOPES, number % SLOPES);
        let bytes = fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
        patches.push(Patch::read(&bytes).map_err(|error| format!("{file}: {error}"))?);
    }
    let sticks: Vec<_> = patches.iter().flat_map(|patch| &patch.sticks).collect();
    let soil = Patch::soil(patches[0].side);
    let images: Vec<_> = thread::scope(|scope| {
        let work: Vec<_> = (patches.iter().chain([&soil]))
            .map(|patch| scope.spawn(|| patch.picture()))
            .collect();
        (work.into_iter())
            .map(|work| work.join().expect("a picture failed"))
            .collect()
    });
    let pictures = MosaicPictures::new(&images, patches[0].side, &jobs::Pool::new("baker", 8));
    let all = floor_images::all();
    let lights = Lights {
        bare: light_of(&all[Picture::BareWood as usize]),
        bark: light_of(&all[Picture::Bark as usize]),
    };
    let shapes: Vec<_> = (chosen(&sticks).into_iter().zip(LAB_WOODS))
        .map(|(number, wood)| single(sticks[number], wood, &lights))
        .collect();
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
    fn soil_is_dark_and_has_no_pale_twigs() {
        let shaded = Patch::soil(256).shaded();
        for (part, right) in SOIL.into_iter().enumerate() {
            let sum: f32 = shaded.iter().map(|color| color[part]).sum();
            assert!((sum / shaded.len() as f32 / right - 1.0).abs() < 0.01);
        }
        // Nothing is far brighter than the rest.
        let bright = shaded.iter().filter(|color| color[0] > 3.5 * SOIL[0]);
        assert!(bright.count() < shaded.len() / 500);
    }

    #[test]
    fn a_patch_of_the_lab_becomes_a_picture_and_a_stick() {
        let patch = Patch::read(&file()).expect("it is whole");
        assert_eq!(patch.sticks.len(), 1);
        let picture = patch.picture();
        assert!(picture.colors.len() == 4096 && picture.colors[40][0] > 90);
        let lights = Lights {
            bare: [0.5; 3],
            bark: [0.5; 3],
        };
        let shape = single(&patch.sticks[0], Wood::Patchy, &lights);
        let is_patchy = |mesh: &TreeMesh| {
            let mut corners = mesh.vertices.iter();
            corners.all(|corner| corner.material == Picture::PatchyBark as u8)
        };
        assert!(shape.meshes.iter().all(is_patchy));
        // It lies on the ground, along the x axis, with its middle in the middle.
        let corners = || shape.meshes[0].vertices.iter().map(|v| v.position);
        assert!(corners().all(|[_, y, z]| z.abs() < 0.02 && (-0.001..0.03).contains(&y)));
        assert!(corners().any(|[x, _, _]| x > 0.49) && corners().any(|[x, _, _]| x < -0.49));
        assert!(Patch::read(&file()[4..]).is_err());
    }
}
