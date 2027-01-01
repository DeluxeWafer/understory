//! Turns what the ground lab exports into files for the game: pictures of all five places on
//! three slopes, bare soil, moss, fine red debris, the ground below broad leaves and loose pieces that
//! lie on all of them, and single sticks as models.
//! `tools/ground_lab/export.ps1` makes what this reads.

use std::{error::Error, f32::consts::TAU, fs, thread};

use game::{LAB_SHOWS, LAB_STICKS, LAB_WOODS, Random, Wood};
use render::{
    DEBRIS_PICTURE, LOOSE_COVERS, LOOSE_PICTURE, MOSAIC_PICTURE, MOSAIC_PICTURES, MosaicImage,
    MosaicPictures, SOIL_PICTURE, Species, TreeMesh, TreeShape, TreeVertex,
};

use crate::{
    floor::{scaled, tube},
    floor_images::{self, Picture, step},
    soil::Square,
    tree_images::{bumps, mix},
    trees::{Vector, add, cross, length, unit},
};

/// How many slopes there are of every place, and how many places.
const SLOPES: usize = 3;
const PLACES: usize = 5;
const _: () = assert!(PLACES * SLOPES == SOIL_PICTURE && SOIL_PICTURE + 1 == DEBRIS_PICTURE);

/// Linear light of bare soil on average: dark, as deep soil in the shade of trees is. By eye.
const SOIL: Vector = [0.062, 0.043, 0.028];
/// The same for moss. By eye, and about as on stones and logs.
const MOSS: Vector = [0.100, 0.135, 0.035];

/// Which place is the wet hollow, and how much brighter its deepest gaps and its highest parts
/// are than in the lab. Together about twice as bright: Ales, 2026-12-31. The top of debris always
/// seems to be dry, even if the layer right below is wet.
const WET: usize = 2;
const DRIES: [f32; 2] = [1.2, 2.5];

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
    /// What lies on top: 0 for soil, 1 for litter and 2 for wood from 5 mm and bark. In pictures of
    /// loose pieces, 0 where there is none, and another number for each piece.
    tops: Vec<u8>,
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
        let tops = (0..count).map(|at| Ok::<_, &str>(word(4 + count + at)?[3]));
        let tops = tops.collect::<Result<_, _>>()?;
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
            tops,
            sticks: all,
        })
    }

    /// Lets everything on top dry. What lies as low as a tenth of it stays wet.
    fn dry_on_top(&mut self) {
        let mut sorted = self.heights.clone();
        sorted.sort_by(f32::total_cmp);
        let [low, high] = [sorted.len() / 10, sorted.len() * 7 / 10].map(|at| sorted[at]);
        for (color, height) in self.colors.iter_mut().zip(&self.heights) {
            let part = ((height - low) / (high - low).max(1e-6)).clamp(0.0, 1.0);
            *color = scaled(*color, mix(DRIES[0], DRIES[1], part));
        }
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
        Self::drawn(square, vec![0; side * side], SOIL)
    }

    /// Moss everywhere. What lies on top is its rank: see `Square::moss`.
    fn moss(side: usize) -> Self {
        let (square, ranks) = Square::moss(&mut Random(3), side);
        Self::drawn(square, ranks, MOSS)
    }

    /// A picture that doesn't come from the lab, with this light on average.
    fn drawn(square: Square, tops: Vec<u8>, light: Vector) -> Self {
        let mut drawn = Self {
            side: (tops.len() as f64).sqrt() as usize,
            heights: square.heights.iter().map(|high| high / 1000.0).collect(),
            colors: square.colors,
            tops,
            sticks: Vec::new(),
        };
        let shaded = drawn.shaded();
        let much: Vector = std::array::from_fn(|part| {
            let sum: f64 = shaded.iter().map(|color| f64::from(color[part])).sum();
            light[part] / (sum / shaded.len() as f64) as f32
        });
        for color in &mut drawn.colors {
            *color = std::array::from_fn(|part| color[part] * much[part]);
        }
        drawn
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

    /// How much of it each of the three things covers.
    fn shows(&self) -> [f32; 3] {
        [0, 1, 2].map(|what| {
            let count = self.tops.iter().filter(|top| **top == what).count();
            count as f32 / self.tops.len() as f32
        })
    }

    fn picture(&self, is_loose: bool) -> MosaicImage {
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
        if is_loose {
            MosaicImage::loose(&colors, &self.tops, &slopes)
        } else {
            MosaicImage::new(&colors, &self.heights, &slopes)
        }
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
        Wood::Bark | Wood::Mossy if radius > 2.0 * THIN => {
            (Picture::Bark, divided(DARK, lights.bark))
        }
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
    let mut lowest = 0.0;
    for (number, part) in stick.iter().enumerate() {
        let thickest = part.path.iter().fold(0.0, |most, (_, r)| r.max(most));
        let look = look(wood, thickest, lights);
        let sides = match thickest {
            0.02.. => 10,
            0.01.. => 8,
            0.006.. => 6,
            0.003.. => 4,
            _ => 3,
        };
        let seed = 7000 + (stick.len() * 100 + number) as u64 + (thickest * 1e5) as u64;
        let path: Vec<_> = (part.path.iter()).map(|(at, r)| (lower(*at), *r)).collect();
        let first = meshes[0].vertices.len();
        rough_part(&mut meshes[0], &path, part.snapped, look, sides, seed);
        if number == 0 {
            let corners = meshes[0].vertices[first..].iter();
            lowest = corners.fold(f32::MAX, |low, corner| low.min(corner.position[1]));
        }
        // Further away only what is thick enough to be seen from there.
        if number == 0 {
            add_part(&mut meshes[1], part, look, 4, 3, lower);
        } else if thickest > 0.005 {
            add_part(&mut meshes[1], part, look, 3, 3, lower);
        }
    }
    let path: Vec<_> = (stick[0].path.iter())
        .map(|(at, r)| (lower(*at), *r))
        .collect();
    match wood {
        Wood::Lichen => {
            for (mesh, every) in meshes.iter_mut().zip([1, 2]) {
                beards(mesh, &path, every);
            }
        }
        Wood::Mossy => {
            for (mesh, is_near) in meshes.iter_mut().zip([true, false]) {
                moss(mesh, &path, is_near);
            }
        }
        _ => {}
    }
    // Winding has taken it a little below the ground.
    for corner in &mut meshes[0].vertices {
        corner.position[1] -= lowest;
    }
    shape(meshes)
}

/// Metres between two rings of a stick up close.
const RING: f32 = 0.032;
/// How far a stick twists around itself, in turns for each metre. One turn also takes about this
/// long to wind the whole stick once around its middle line.
const TWIST: f32 = 1.7;
/// How far it winds away from that line, and how far its sides are from round, both in parts of
/// its radius. By eye.
const WINDS: f32 = 0.5;
const UNEVEN: f32 = 0.32;
/// Metres of a stick until its picture repeats.
const PICTURE_LONG: f32 = 1.1;
/// How much of its width goes around a stick.
const PICTURE_AROUND: f32 = 0.5;

/// The places on a path that are so far apart, on a smooth curve through all of its bends.
fn smoothed(path: &[(Vector, f32)], apart: f32) -> Vec<(Vector, f32)> {
    let last = path.len() - 1;
    let mut result = vec![path[0]];
    for at in 0..last {
        let four = [at.max(1) - 1, at, at + 1, (at + 2).min(last)].map(|at| path[at]);
        let long = length(add(four[2].0, four[1].0, -1.0));
        let steps = (long / apart).round().max(1.0) as usize;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            // Catmull-Rom: it goes through the second and third, and its direction there is
            // from the one before to the one after.
            let share = [
                -0.5 * t + t * t - 0.5 * t * t * t,
                1.0 - 2.5 * t * t + 1.5 * t * t * t,
                0.5 * t + 2.0 * t * t - 1.5 * t * t * t,
                -0.5 * t * t + 0.5 * t * t * t,
            ];
            let place = std::array::from_fn(|axis| {
                (four.iter().zip(share))
                    .map(|((place, _), share)| place[axis] * share)
                    .sum()
            });
            result.push((place, mix(four[1].1, four[2].1, t)));
        }
    }
    result
}

/// One stick or side twig as it looks up close. Wood grows in a slight twist, with knots and
/// flat sides, so nothing about it is a smooth pipe.
fn rough_part(
    mesh: &mut TreeMesh,
    path: &[(Vector, f32)],
    snapped: [bool; 2],
    (picture, color): (Picture, Vector),
    sides: u32,
    seed: u64,
) {
    let path = smoothed(path, RING);
    let (first, last) = (path[0].0, path[path.len() - 1].0);
    let ahead = unit(add(last, first, -1.0));
    let other = if ahead[1].abs() < 0.8 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = unit(cross(ahead, other));
    let up = cross(right, ahead);
    let long = path.len() as f32 * RING;
    let mut random = Random(seed);
    let turns = TWIST
        * random.between(0.6, 1.4)
        * if random.bits().is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
    let start = random.between(0.0, TAU);
    // One knot or so on every 30 cm: how far along, on which side, and how large.
    let knots: Vec<_> = (0..(long * 3.5 + 0.5) as usize)
        .map(|_| [(0.0, long), (0.0, TAU), (0.15, 0.4)].map(|(from, to)| random.between(from, to)))
        .collect();
    let mut far = 0.0;
    let mut rings: Vec<Vec<Vector>> = Vec::new();
    // Along the stick for each ring, and how far it has twisted.
    let mut along: Vec<[f32; 2]> = Vec::new();
    for (index, (place, r)) in path.iter().enumerate() {
        if index > 0 {
            far += length(add(*place, path[index - 1].0, -1.0));
        }
        let part = far / long;
        let twist = start + far * turns * TAU + 1.2 * (bumps([part, 0.5], [8, 1], seed) - 0.5);
        // Ends stay where they are, because side twigs begin on others.
        let free = (far / 0.06).min((long - far).max(0.0) / 0.06).min(1.0);
        let winds = WINDS * r * free * mix(0.4, 1.4, bumps([part, 0.2], [9, 1], seed + 1));
        let middle = add(*place, right, winds * (twist * 0.8).cos());
        // Less up and down, or a stick would hardly touch the ground.
        let middle = add(middle, up, 0.5 * winds * (twist * 0.8).sin());
        let ring = (0..sides).map(|side| {
            let angle = side as f32 / sides as f32 * TAU;
            let on_wood = angle - twist;
            let patch = bumps(
                [part, on_wood.rem_euclid(TAU) / TAU],
                [(long / 0.07) as usize + 2, 4],
                seed + 2,
            );
            let lobes = 0.55 * (2.0 * on_wood).cos() + 0.25 * (3.0 * on_wood + 1.0).cos();
            let mut wide = 1.0 + UNEVEN * (lobes * 0.6 + (patch - 0.5) * 1.2);
            for [at, side, large] in &knots {
                let off = (far - at) / (0.012 + 1.2 * r);
                let facing = (angle - side).cos().max(0.0);
                wide += large * (-off * off).exp() * facing * facing;
            }
            let out = add(scaled(right, angle.cos()), up, angle.sin());
            add(middle, out, r * wide)
        });
        rings.push(ring.collect());
        along.push([far, twist]);
    }
    // Broken ends are closed by a ragged cone. The others are thin enough to need nothing.
    let mut close = |at_end: bool| {
        let here = if at_end { rings.len() - 1 } else { 0 };
        let r = path[if at_end { path.len() - 1 } else { 0 }].1;
        let out = scaled(ahead, if at_end { 1.0 } else { -1.0 });
        let middle = rings[here]
            .iter()
            .fold([0.0; 3], |sum, at| add(sum, *at, 1.0));
        let middle = scaled(middle, 1.0 / sides as f32);
        let ring: Vec<_> = (rings[here].iter())
            .map(|at| {
                let inwards = std::array::from_fn(|axis| mix(middle[axis], at[axis], 0.2));
                add(inwards, out, r * random.between(0.2, 1.1))
            })
            .collect();
        let [far, twist] = along[here];
        let look = [far + if at_end { r } else { -r }, twist];
        if at_end {
            rings.push(ring);
            along.push(look);
        } else {
            rings.insert(0, ring);
            along.insert(0, look);
        }
    };
    for (end, is_snapped) in [false, true].into_iter().zip(snapped) {
        if is_snapped {
            close(end);
        }
    }
    let first = mesh.vertices.len() as u32;
    let color = color.map(|part| (part.sqrt() * 255.0).min(255.0) as u8);
    let count = sides as usize;
    for (ring, places) in rings.iter().enumerate() {
        let [before, after] = [ring.max(1) - 1, (ring + 1).min(rings.len() - 1)];
        let middle = places.iter().fold([0.0; 3], |sum, at| add(sum, *at, 1.0));
        let middle = scaled(middle, 1.0 / sides as f32);
        let [far, twist] = along[ring];
        for side in 0..=count {
            let [left, here, next] = [side + count - 1, side, side + 1].map(|side| side % count);
            // How the surface lies between the corners around this one.
            let lengthwise = add(rings[after][here], rings[before][here], -1.0);
            let around = add(places[next], places[left], -1.0);
            let out = add(places[here], middle, -1.0);
            let normal = cross(around, lengthwise);
            let normal = if dot(normal, out) < 0.0 {
                scaled(normal, -1.0)
            } else {
                normal
            };
            let normal = if length(normal) > 1e-9 { normal } else { out };
            mesh.vertices.push(TreeVertex {
                position: places[here],
                normal: unit(normal),
                open_sky: open_sky(places[here][1]),
                color,
                material: picture as u8,
                // The grain twists as the wood does. Files have no numbers below 0.
                uv: [
                    (side as f32 / sides as f32 - twist / TAU) * PICTURE_AROUND + 4.0,
                    far / PICTURE_LONG + 1.0,
                ],
                along_branch: 0.0,
                moment: 0.0,
            });
        }
    }
    join(mesh, first, sides, rings.len() as u32);
}

/// Less near the ground, as for all wood on the floor: see `tube`.
fn open_sky(high: f32) -> f32 {
    mix(0.5, 0.95, step(-0.05, 0.35, high))
}

/// Triangles between rings of corners that follow each other, each with one more than `sides`.
fn join(mesh: &mut TreeMesh, first: u32, sides: u32, rings: u32) {
    for ring in 0..rings - 1 {
        for side in 0..sides {
            let here = first + ring * (sides + 1) + side;
            let above = here + sides + 1;
            mesh.indices
                .extend([here, here + 1, above + 1, here, above + 1, above]);
        }
    }
}

/// How thick moss lies on a stick at most, in metres, and how high its stems stand up from it.
const MOSS_THICK: f32 = 0.009;
const MOSS_HIGH: [f32; 2] = [0.02, 0.042];
/// Metres of moss until its two pictures repeat.
const MOSS_PICTURE: f32 = 0.45;
const FRINGE_PICTURE: f32 = 0.1;
/// Tufts of moss for each metre of stick, if it were covered all along.
const TUFTS: f32 = 230.0;

/// Cushions of moss on the upper side of a stick, in pieces, and up close with stems that stand
/// up from it, so that its outline is soft.
fn moss(mesh: &mut TreeMesh, path: &[(Vector, f32)], is_near: bool) {
    let path = smoothed(path, if is_near { RING } else { 0.12 });
    let seed = 9500 + (path[0].1 * 1e5) as u64;
    let long: f32 = (path.windows(2))
        .map(|pair| length(add(pair[1].0, pair[0].0, -1.0)))
        .sum();
    let ahead = unit(add(path[path.len() - 1].0, path[0].0, -1.0));
    let side = unit(cross(ahead, [0.0, 1.0, 0.0]));
    let up = cross(side, ahead);
    let out = |angle: f32| add(scaled(side, angle.sin()), up, angle.cos());
    // For every place how far along it is, and how much moss there is, from 0 to 1.
    let mut far = 0.0;
    let mut all = Vec::new();
    for (index, (place, r)) in path.iter().enumerate() {
        if index > 0 {
            far += length(add(*place, path[index - 1].0, -1.0));
        }
        let waves = [(long / 0.26) as usize + 2, 1];
        let patch = bumps([far / long * 0.98, 0.5], waves, seed);
        let ends = (far / 0.08).min((long - far) / 0.08).clamp(0.0, 1.0);
        all.push((*place, *r, far, step(0.36, 0.62, patch) * ends));
    }
    let vertex = |position: Vector, normal: Vector, picture: Picture, uv, light: f32| TreeVertex {
        position,
        normal: unit(normal),
        open_sky: open_sky(position[1]),
        color: [(light * 255.0) as u8; 3],
        material: picture as u8,
        uv,
        along_branch: 0.0,
        moment: 0.0,
    };
    // How far above the middle line its surface is, at an angle from straight up.
    let surface = |r: f32, far: f32, much: f32, angle: f32| {
        // Below the bark where it ends, so that it has no edge.
        let covers = much * (1.0 - step(0.9, 1.9, angle.abs()));
        let lumps = bumps(
            [far / long * 0.98, angle / TAU + 0.5],
            [(long / 0.05) as usize + 2, 5],
            seed + 1,
        );
        r * mix(0.8, 1.12, step(0.0, 0.35, covers)) + MOSS_THICK * covers * mix(0.4, 1.3, lumps)
    };
    const WIDEST: f32 = 1.9;
    let sides: u32 = if is_near { 8 } else { 4 };
    let first = mesh.vertices.len() as u32;
    for (place, r, far, much) in &all {
        for number in 0..=sides {
            let angle = (number as f32 / sides as f32 * 2.0 - 1.0) * WIDEST;
            let out = out(angle);
            mesh.vertices.push(vertex(
                add(*place, out, surface(*r, *far, *much, angle)),
                out,
                Picture::Moss,
                [
                    far / MOSS_PICTURE,
                    angle * (r + MOSS_THICK) / MOSS_PICTURE + 1.0,
                ],
                0.95,
            ));
        }
    }
    join(mesh, first, sides, all.len() as u32);
    if !is_near {
        return;
    }
    // Tufts of stems, each turned another way, so that they show from everywhere.
    let mut random = Random(seed + 2);
    for _ in 0..(long * TUFTS) as usize {
        let at = random.between(0.0, (all.len() - 1) as f32);
        let angle = random.between(-1.5, 1.5);
        let [turn, lean, tall, wide, picture, light] = [
            (0.0, TAU),
            (0.2, 1.3),
            (MOSS_HIGH[0], MOSS_HIGH[1]),
            (0.02, 0.036),
            (0.0, 1.0),
            (0.8, 1.05),
        ]
        .map(|(low, high)| random.between(low, high));
        let [here, next] = [all[at as usize], all[at as usize + 1]];
        let between = |one: f32, other: f32| mix(one, other, at.fract());
        let [r, far, much] = [
            between(here.1, next.1),
            between(here.2, next.2),
            between(here.3, next.3),
        ];
        // Small ones where moss ends, and none on bark.
        if much < 0.25 {
            continue;
        }
        let place = std::array::from_fn(|axis| between(here.0[axis], next.0[axis]));
        let up = out(angle);
        let around = cross(ahead, up);
        let along = |turn: f32| add(scaled(ahead, turn.cos()), around, turn.sin());
        let foot = add(place, up, surface(r, far, much, angle) - 0.004);
        let stem = scaled(unit(add(up, along(turn), lean)), tall * much);
        let aside = scaled(along(turn + TAU / 4.0), wide * 0.5);
        let start = mesh.vertices.len() as u32;
        for corner in 0..4 {
            let [x, high] = [corner & 1, corner >> 1].map(|part| part as f32);
            let position = add(add(foot, aside, x * 2.0 - 1.0), stem, high);
            let uv = [picture + x * wide / FRINGE_PICTURE, high * 0.97];
            let light = (light * mix(0.7, 1.0, high)).min(1.0);
            mesh.vertices
                .push(vertex(position, up, Picture::MossFringe, uv, light));
        }
        mesh.indices
            .extend([0, 1, 3, 0, 3, 2].map(|corner| start + corner));
    }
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

/// The game counts what lies on the ground with numbers that it has to know. They are wrong if the
/// lab makes other pictures.
fn check_shares(pictures: &[&Patch]) -> Result<(), String> {
    for (number, picture) in pictures.iter().enumerate() {
        let [none, litter, wood] = picture.shows();
        let is_right = if let Some(known) = LAB_SHOWS.get(number) {
            println!("picture {number}: {none:.3} soil, {litter:.3} litter, {wood:.3} wood");
            (known.iter().zip([none, litter, wood])).all(|(known, is)| (known - is).abs() < 0.01)
        } else {
            println!("picture {number}: pieces cover {:.3}", 1.0 - none);
            (LOOSE_COVERS[number - LOOSE_PICTURE] + none - 1.0).abs() < 0.01
        };
        if !is_right {
            return Err(format!(
                "picture {number} isn't what the game knows: export it again, or change SHOWS in \
                 lab_ground.rs and LOOSE_COVERS in mosaic.rs and ground.wgsl"
            ));
        }
    }
    Ok(())
}

/// The files with all pictures, and with all sticks in the order that the game knows.
pub fn bake(from: &str) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let mut patches = Vec::new();
    // All places on all slopes, and then fine debris, the ground below broad leaves and the loose
    // pieces, which have no slopes.
    let names = (0..PLACES * SLOPES).map(|number| [number / SLOPES, number % SLOPES]);
    let level = PLACES..PLACES + LOOSE_PICTURE + LOOSE_COVERS.len() - DEBRIS_PICTURE;
    for [place, slope] in names.chain(level.map(|place| [place, 0])) {
        let file = format!("{from}/{place}-{slope}.ground");
        let bytes = fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
        let mut patch = Patch::read(&bytes).map_err(|error| format!("{file}: {error}"))?;
        if place == WET {
            patch.dry_on_top();
        }
        patches.push(patch);
    }
    let sticks: Vec<_> = (patches[..PLACES * SLOPES].iter())
        .flat_map(|patch| &patch.sticks)
        .collect();
    let soil = Patch::soil(patches[0].side);
    // In the order of their numbers.
    let mut in_order: Vec<_> = patches.iter().collect();
    in_order.insert(SOIL_PICTURE, &soil);
    check_shares(&in_order)?;
    let moss = Patch::moss(patches[0].side);
    in_order.push(&moss);
    assert!(in_order.len() == MOSAIC_PICTURES);
    let images: Vec<_> = thread::scope(|scope| {
        let work: Vec<_> = (in_order.iter().enumerate())
            .map(|(number, patch)| scope.spawn(move || patch.picture(number >= LOOSE_PICTURE)))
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

    /// Ales, 2026-12-31: wet ground twice as bright, and the top of debris is always dry.
    #[test]
    fn wet_ground_is_dry_on_top_and_about_twice_as_bright() {
        let mut patch = Patch::read(&file()).unwrap();
        patch.colors = vec![[0.05, 0.03, 0.02]; 4096];
        patch.dry_on_top();
        let brighter = |index: usize| patch.colors[index][0] / 0.05;
        // The slope of the file goes up from row to row.
        assert!((brighter(0) - DRIES[0]).abs() < 0.01);
        assert!((brighter(4095) - DRIES[1]).abs() < 0.01);
        let average = (0..4096).map(brighter).sum::<f32>() / 4096.0;
        assert!((1.8..2.2).contains(&average), "{average}");
    }

    #[test]
    fn as_much_of_the_moss_shows_as_one_asks_for() {
        let moss = Patch::moss(256);
        for part in [0.1, 0.5, 0.9] {
            let least = ((1.0 - part) * 255.0) as u8;
            let shows = moss.tops.iter().filter(|rank| **rank > least).count();
            let shows = shows as f32 / moss.tops.len() as f32;
            assert!((shows - part).abs() < 0.01, "{shows} of {part}");
        }
        let green = moss.shaded();
        let green = green
            .iter()
            .filter(|color| color[1] > color[0] && color[0] > color[2]);
        assert!(green.count() > moss.tops.len() * 7 / 10);
    }

    #[test]
    fn the_game_knows_which_pictures_are_moss_rock_and_rotten_wood() {
        assert_eq!(game::MOSS.picture, Picture::Moss as u8);
        assert_eq!(
            game::MOSS.below,
            [Picture::Rock as u8, Picture::RottenWood as u8]
        );
    }

    /// A stick that is 1.2 m long and 4 cm thick, as the lab would give it.
    fn stick(wood: Wood) -> TreeShape {
        let path = (0..=6).map(|at| ([at as f32 * 0.2, 0.0, 0.02 * (at % 2) as f32], 0.02));
        let part = Part {
            path: path.collect(),
            snapped: [true, false],
        };
        let lights = Lights {
            bare: [0.5; 3],
            bark: [0.5; 3],
        };
        single(&[part], wood, &lights)
    }

    #[test]
    fn sticks_are_uneven_but_lie_on_the_ground() {
        for wood in LAB_WOODS {
            let shape = stick(wood);
            for vertex in shape.meshes.iter().flat_map(|mesh| &mesh.vertices) {
                assert!((length(vertex.normal) - 1.0).abs() < 1e-3);
                // Files can't hold others.
                assert!(
                    vertex.uv.iter().all(|at| (0.0..60.0).contains(at)),
                    "{vertex:?}"
                );
            }
        }
        let shape = stick(Wood::Bark);
        let corners = &shape.meshes[0].vertices;
        let lowest = corners
            .iter()
            .fold(f32::MAX, |low, v| low.min(v.position[1]));
        assert!(lowest.abs() < 1e-5, "{lowest}");
        // How wide it is from above, in pieces of 5 cm: a pipe is the same everywhere.
        let wide = (2..22).map(|piece| {
            let from = piece as f32 * 0.05 - 0.6;
            let here = corners
                .iter()
                .filter(|v| (from..from + 0.05).contains(&v.position[0]))
                .map(|v| v.position[2]);
            let [low, high] = here.fold([f32::MAX, f32::MIN], |[low, high], z| {
                [low.min(z), high.max(z)]
            });
            high - low
        });
        let [least, most] = wide.fold([f32::MAX, f32::MIN], |[least, most], wide| {
            [least.min(wide), most.max(wide)]
        });
        println!("{least} to {most} m wide");
        assert!(most > 1.25 * least && least > 0.02 && most < 0.09);
    }

    #[test]
    fn moss_is_on_top_of_sticks_and_stands_up_from_them() {
        let shape = stick(Wood::Mossy);
        let corners = |picture: Picture| {
            let all = shape.meshes[0].vertices.iter();
            all.filter(move |vertex| vertex.material == picture as u8)
        };
        let highest = |picture| corners(picture).fold(0.0f32, |high, v| high.max(v.position[1]));
        let [wood, cushion, stems] =
            [Picture::Bark, Picture::Moss, Picture::MossFringe].map(highest);
        assert!(
            stems > cushion + 0.005 && cushion > wood * 0.9,
            "{wood} {cushion} {stems}"
        );
        // Bark shows from below, and in gaps.
        assert!(corners(Picture::MossFringe).all(|v| v.normal[1] > -0.1));
        // From far away it is still green.
        let far = &shape.meshes[1].vertices;
        assert!(far.iter().any(|v| v.material == Picture::Moss as u8));
        assert!(far.iter().all(|v| v.material != Picture::MossFringe as u8));
    }

    #[test]
    fn a_patch_of_the_lab_becomes_a_picture_and_a_stick() {
        let patch = Patch::read(&file()).expect("it is whole");
        assert_eq!(patch.sticks.len(), 1);
        let picture = patch.picture(false);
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
