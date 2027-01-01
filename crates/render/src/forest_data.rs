//! Everything about a forest as the GPU wants it. Making it takes a while, so
//! games do that on another thread.

use std::{ops::Range, sync::Arc};

use jobs::Pool;

use crate::{
    branch_file::{BranchChange, BranchedTrees, Standing},
    branches::{BranchData, SHARED_BUFFERS},
    canopy::{Canopy, covers},
    forest::{
        BLOCK, DRAW_BYTES, FADE, FOREST_BYTES, LEVELS, LeafColors, MAX_MODELS, MAX_TREES,
        MIDDLE_PIXELS, NEAR_PIXELS, Tree, TreeModel, Wind, tree_bytes,
    },
    impostor::{ALL_SIDES, HEIGHT, Pictures, ROWS, WIDTH},
    materials::{GROUND, Materials},
    mesh::vertex_bytes,
    pixels::{Cards, mip_levels},
    resources::Images,
    view::View,
};

pub struct ForestData {
    pub(crate) count: u32,
    /// Heights and radii.
    measures: [[f32; 2]; MAX_MODELS],
    pub(crate) lists: [Lists; MAX_MODELS],
    /// The draw calls of every model before any tree has been counted. None of them knows yet
    /// where its list begins.
    draws: Vec<[Draw; LEVELS]>,
    pub(crate) shapes: Arc<Shapes>,
    trees: Vec<u8>,
    blocks: Vec<u8>,
    /// Only for trees that share their branches.
    pub(crate) branches: Option<BranchData>,
    /// The number of the first picture of every model. 0 for those without any.
    first_pictures: [u32; MAX_MODELS],
    /// How much of the picture of every model is tree.
    covers: [f32; MAX_MODELS],
    /// Which models are made of the forest floor.
    pub(crate) are_ground: [bool; MAX_MODELS],
    /// Only for trees that shade each other: see `with_canopy`.
    pub(crate) canopy: Option<Canopy>,
}

/// All the trees, and how to draw them.
#[derive(Clone, Copy)]
pub struct Forest<'a> {
    pub data: &'a ForestData,
    /// Whether materials have holes. If not, leaves have to be meshes.
    pub leaves_are_cards: bool,
    /// Whether to draw only depths first, and then only the pixels in front.
    pub depth_first: bool,
    /// Trees at most this many metres away are drawn with every twig, and as either
    /// mesh, even if they are too small in the picture for that. Those that share their
    /// branches follow `branch_change` instead.
    pub near_metres: [f32; 2],
    /// For trees that share their branches: when those change. `None` for the way their
    /// file says.
    pub branch_change: Option<BranchChange>,
    /// How damp the air is, from 0 for the driest places to 1 for the wettest. Tufts on
    /// branches grow where it is damp enough for them: see [`crate::Tuft`]. Less than 0 for
    /// none at all. Trees can stand in damper or drier places than this: see
    /// [`ForestData::with_branches`].
    pub tufts: f32,
    /// Between how many metres above the sea other tufts begin and all of them grow: those
    /// that [`crate::Tuft::needs_height`]. Two different numbers.
    pub high: [f32; 2],
    pub wind: Wind,
    /// If not, they are things on the ground: only their leaves move in the wind, and
    /// [`Tree::pull`] comes from [`crate::tilt`].
    pub are_trees: bool,
    /// For every model of things on the ground, up to how many metres away pictures of it are
    /// drawn. They have to stand upright: see [`Tree::pull`]. 0 or nothing for those that end
    /// where their meshes do.
    pub picture_metres: &'a [f32],
    /// What rocks and logs show where [`crate::set_moss`] says how much moss they have. `None` if
    /// it was never called.
    pub moss: Option<Moss>,
    /// For every model. Leaves of models without any look like their pictures.
    pub leaf_colors: &'a [LeafColors],
    /// Another number for other data, which then gets sent to the GPU over the
    /// next frames. Until it is there, no trees are drawn.
    pub version: u32,
}

/// Which of [`Materials::images`] things on the ground show with and without moss.
#[derive(Clone, Copy, Debug)]
pub struct Moss {
    pub picture: u8,
    /// What is below it, on models before `wood_from` and from there on: rock and wood.
    pub below: [u8; 2],
    pub wood_from: u8,
}

/// What models look like. By far the most bytes, so forests can share it.
pub(crate) struct Shapes {
    vertices: Vec<u8>,
    indices: Vec<u8>,
    materials: Images,
    colors: Images,
    normals: Images,
    barks: Images,
    /// See `are_solid`.
    solid: [u32; 4],
    /// See `first_bumpy`.
    first_bumpy: u32,
}

/// A piece that is small enough to be sent to the GPU in one frame.
#[derive(Debug)]
pub(crate) enum Part {
    /// Some bytes of one of `ForestData::buffers`.
    Buffer { number: usize, bytes: Range<usize> },
    /// One version of one of `ForestData::images`.
    Image {
        number: usize,
        layer: usize,
        level: usize,
    },
}

const PART_BYTES: usize = 1 << 20;

impl ForestData {
    /// At most [`MAX_MODELS`] and [`MAX_TREES`]. Whole blocks of 64 trees are
    /// left out if they are out of view, so trees that follow each other should
    /// be close together.
    pub fn new(models: &[TreeModel], materials: &Materials, trees: &[Tree], pool: &Pool) -> Self {
        assert!(models.len() <= MAX_MODELS, "too many tree models");
        assert!(trees.len() <= MAX_TREES, "too many trees");
        // Four corners after all meshes are for the pictures.
        let picture = models.iter().flat_map(|model| &model.meshes);
        let picture = picture.map(|mesh| mesh.indices.len() as u32).sum();
        let mut draws = Vec::new();
        let (mut first_index, mut base_vertex) = (0u32, 0u32);
        for model in models {
            let mut levels = [[4, 0, picture, 0, 0]; LEVELS];
            for (draw, mesh) in levels.iter_mut().zip(&model.meshes) {
                let indices = mesh.indices.len() as u32;
                *draw = [indices, 0, first_index, base_vertex, 0];
                first_index += indices;
                base_vertex += mesh.vertices.len() as u32;
            }
            draws.push(levels);
        }
        let mut measures = [[0.0; 2]; MAX_MODELS];
        for (measure, model) in measures.iter_mut().zip(models) {
            *measure = [model.height, model.radius];
        }
        let meshes = || models.iter().flat_map(|model| &model.meshes);
        let slices: Vec<_> = materials.images.iter().map(Vec::as_slice).collect();
        let side = materials.side;
        // The shader needs something to read, even if no tree has such bark.
        let no_bark = [[255; 4]; 16];
        let (barks, bark_size) = if materials.barks.is_empty() {
            (vec![no_bark.as_slice()], [4; 2])
        } else {
            let barks = materials.barks.iter().map(Vec::as_slice);
            (barks.collect(), materials.bark_size)
        };
        let nothing = vec![[0; 4]; ALL_SIDES * HEIGHT];
        let pictures = |choose: fn(&Pictures) -> &[Vec<[u8; 4]>; ROWS], cut_out| {
            let mut rows: Vec<_> = (models.iter())
                .filter(|model| !model.pictures.is_none())
                .flat_map(|model| choose(&model.pictures))
                .map(Vec::as_slice)
                .collect();
            // The shader needs something to read, even if no model has any.
            if rows.is_empty() {
                rows.push(&nothing);
            }
            // Down to where one side is one pixel wide.
            let levels = WIDTH.ilog2() + 1;
            Images::new(&rows, [ALL_SIDES, HEIGHT], levels, cut_out, None, pool)
        };
        let shapes = Shapes {
            vertices: meshes()
                .flat_map(|mesh| mesh.vertices.iter().flat_map(vertex_bytes))
                .collect(),
            indices: meshes()
                .flat_map(|mesh| mesh.indices.iter().copied())
                .chain(0..4)
                .flat_map(u32::to_le_bytes)
                .collect(),
            materials: with_small_cards(&slices, side, materials.small_cards, pool),
            colors: pictures(|pictures| &pictures.colors, true),
            normals: pictures(|pictures| &pictures.normals, false),
            barks: large_images(&barks, bark_size, materials.has_large_leaves(), pool),
            solid: are_solid(&slices),
            first_bumpy: first_bumpy(materials),
        };
        Self {
            count: 0,
            measures,
            lists: Lists::new(&[]),
            draws,
            shapes: Arc::new(shapes),
            trees: Vec::new(),
            blocks: Vec::new(),
            branches: None,
            first_pictures: first_pictures(models),
            covers: covers(models),
            are_ground: are_ground(models),
            canopy: None,
        }
        .with_trees(trees)
    }

    /// Other trees of the same models, with the same branches. This is quick, and the
    /// renderer only sends the new places to the GPU, so there is no moment without any trees.
    pub fn with_trees(&self, trees: &[Tree]) -> Self {
        assert!(trees.len() <= MAX_TREES, "too many trees");
        let lists = Lists::new(trees);
        let branches = self.branches.as_ref();
        Self {
            count: trees.len() as u32,
            measures: self.measures,
            lists,
            draws: self.draws.clone(),
            shapes: self.shapes.clone(),
            trees: trees.iter().flat_map(tree_bytes).collect(),
            blocks: blocks(trees, &self.measures)
                .as_flattened()
                .as_flattened()
                .to_vec(),
            branches: branches.map(|branches| branches.of_others(&rooms(&lists))),
            first_pictures: self.first_pictures,
            covers: self.covers,
            are_ground: self.are_ground,
            canopy: None,
        }
    }

    pub(crate) fn models(&self) -> usize {
        self.draws.len()
    }

    /// The draw calls before any tree has been counted: see `call_of`. If all of them use the
    /// same buffer, each says where in it its list begins.
    pub(crate) fn empty_draws(&self, share_buffer: bool) -> Vec<u8> {
        let mut all = [[0; DRAW_BYTES / 4]; MAX_MODELS * LEVELS];
        for (model, (levels, list)) in self.draws.iter().zip(&self.lists).enumerate() {
            for (level, draw) in levels.iter().enumerate() {
                let call = &mut all[call_of(model, level)];
                *call = *draw;
                if share_buffer {
                    call[4] = list.first + list.room * level as u32;
                }
            }
        }
        let numbers = all.as_flattened().iter();
        numbers.flat_map(|number| number.to_le_bytes()).collect()
    }

    /// Adds a coarse map of all crowns, for `Shadows::canopy`. `trees` have to be the same
    /// as those here.
    pub fn with_canopy(mut self, trees: &[Tree]) -> Self {
        self.canopy = Some(Canopy::new(trees, &self.measures, &self.covers));
        self
    }

    /// Adds branches to the trees of some models, which have none in their meshes, only a
    /// trunk. `models` are their numbers here, for every one of `shared`. The last images of
    /// the materials are those of small cards. `trees` are the same as those here, each with
    /// how it stands.
    pub fn with_branches(
        mut self,
        shared: &BranchedTrees,
        models: &[usize],
        trees: impl Iterator<Item = (Tree, Standing)>,
        pool: &Pool,
    ) -> Self {
        assert!(models.len() == shared.trees.len(), "other models");
        // Pictures of small cards come last, if they are there.
        let small_first = (self.shapes.materials.layers.len()).saturating_sub(shared.small.len());
        let counts = rooms(&self.lists);
        let own: Vec<_> = trees.map(|(tree, own)| (tree.model, own)).collect();
        assert!(own.len() == self.count as usize, "other trees");
        self.branches = Some(BranchData::new(
            shared,
            models,
            &counts,
            &own,
            small_first,
            pool,
        ));
        self
    }

    /// Whether any trees share their branches.
    pub fn has_branches(&self) -> bool {
        self.branches.is_some()
    }

    /// Corners, triangles, trees and blocks, and then what branches need.
    pub(crate) fn buffers(&self) -> [&[u8]; 8] {
        let [a, b, c, d] = (self.branches.as_ref()).map_or([&[][..]; 4], BranchData::buffers);
        let [vertices, indices] = [&self.shapes.vertices, &self.shapes.indices];
        [vertices, indices, &self.trees, &self.blocks, a, b, c, d]
    }

    pub(crate) fn images(&self) -> impl Iterator<Item = &Images> {
        let branches = self.branches.iter().flat_map(BranchData::images);
        let Shapes {
            materials,
            colors,
            normals,
            barks,
            ..
        } = &*self.shapes;
        [materials, colors, normals, barks]
            .into_iter()
            .chain(branches)
    }

    /// The buffers with the trees' places in small pieces.
    pub(crate) fn places(&self) -> Vec<Part> {
        let mut parts = self.parts();
        let own = [2, 3, 4 + SHARED_BUFFERS];
        parts.retain(|part| matches!(part, Part::Buffer { number, .. } if own.contains(number)));
        parts
    }

    /// All of the buffers and images in small pieces.
    pub(crate) fn parts(&self) -> Vec<Part> {
        let buffers = (self.buffers().into_iter().enumerate()).flat_map(|(number, contents)| {
            let starts = (0..contents.len()).step_by(PART_BYTES);
            starts.map(move |start| Part::Buffer {
                number,
                bytes: start..(start + PART_BYTES).min(contents.len()),
            })
        });
        let images = self.images().enumerate().flat_map(|(number, images)| {
            (0..images.layers.len()).flat_map(move |layer| {
                (0..images.layers[layer].len()).map(move |level| Part::Image {
                    number,
                    layer,
                    level,
                })
            })
        });
        buffers.chain(images).collect()
    }

    /// The part of these models from the first to the last one that has anything to draw at this
    /// level. wgpu checks every draw call, even those without a single triangle.
    pub(crate) fn with_any(&self, models: Range<usize>, level: usize) -> Range<usize> {
        let has_any =
            |model: &usize| self.lists[*model].room > 0 && self.draws[*model][level][0] > 0;
        let first = models.clone().find(has_any).unwrap_or(models.end);
        let end = models.rev().find(has_any).map_or(first, |last| last + 1);
        first..end
    }

    /// The contents of `Forest` in tree_data.wgsl. `eye` decides what is in view, and
    /// `camera` how detailed it is.
    pub(crate) fn forest_bytes(
        &self,
        eye: &View,
        camera: Seen,
        forest: &Forest,
        // The time of the wind one frame ago.
        seconds_before: f32,
    ) -> [u8; FOREST_BYTES] {
        let mut bytes = [0; FOREST_BYTES];
        // This runs for every eye and every forest, so it is written for speed: with iterators
        // for everything, it took 0.05 ms per frame.
        let mut places = bytes.as_chunks_mut::<4>().0.iter_mut();
        let mut put = |numbers: &[f32]| {
            for (number, place) in numbers.iter().zip(&mut places) {
                *place = number.to_le_bytes();
            }
        };
        put(eye.sides().as_flattened());
        for ([height, radius], lists) in self.measures.iter().zip(&self.lists) {
            let [first, room] = [lists.first, lists.room].map(f32::from_bits);
            put(&[*height, *radius, first, room]);
        }
        for (model, &picture) in self.first_pictures.iter().enumerate() {
            let LeafColors {
                near_branch: [a, b, c],
                tips: [d, e, f],
                top: [g, h, i],
                top_share,
            } = forest.leaf_colors.get(model).copied().unwrap_or_default();
            put(&[a, b, c, picture as f32, d, e, f, 0.0, g, h, i, top_share]);
        }
        // Solid leaves aren't cut out, so they can't fade.
        let fade = if forest.leaves_are_cards { FADE } else { 1e-4 };
        let of_metre = camera.view.pixels_per_metre(camera.height);
        let least = camera.shapes.levels().start;
        let sooner = picture_distance(camera.height);
        for model in 0..MAX_MODELS {
            let branches = (self.branches.as_ref()).filter(|branches| branches.has(model));
            let (mut pixels, mut metres) = match branches {
                // So many times its height away, a tree is this tall. Its near mesh is only a
                // trunk, like the simpler one.
                Some(branches) => {
                    let change = forest.branch_change.unwrap_or(branches.change());
                    let heights = change.picture_heights * sooner;
                    let pixels = [f32::MAX, of_metre / heights.max(1e-6)];
                    (pixels, [0.0, change.picture * sooner])
                }
                None => ([NEAR_PIXELS, MIDDLE_PIXELS], forest.near_metres),
            };
            pixels[..least].fill(f32::MAX);
            metres[..least].fill(0.0);
            put([pixels, metres].as_flattened());
        }
        put(&[
            f32::from_bits(self.count),
            of_metre,
            fade,
            forest.wind.seconds,
            f32::from(u8::from(forest.are_trees)),
            seconds_before,
            forest.wind.towards[0],
            forest.wind.towards[1],
        ]);
        put(&self.shapes.solid.map(f32::from_bits));
        let moss = forest.moss.map_or([0; 3], |moss| {
            let [rock, wood] = moss.below.map(u32::from);
            [
                u32::from(moss.picture),
                rock | wood << 8,
                moss.wood_from.into(),
            ]
        });
        put(&[self.shapes.first_bumpy, moss[0], moss[1], moss[2]].map(f32::from_bits));
        // Shadows of plants are only close to the camera, where those are meshes.
        let has_pictures = camera.shapes == Detail::EveryTwig;
        for model in 0..MAX_MODELS {
            let metres = forest.picture_metres.get(model).filter(|_| has_pictures);
            put(&[metres.copied().unwrap_or(0.0)]);
        }
        bytes
    }
}

/// For how many rows of pixels the baker chose where trees with shared branches become one
/// picture: about where they are as tall as that picture.
const PICTURE_ROWS: f32 = 1080.0;

/// How much of the distance follows the number of rows, from 0 for none to 1 for all of it. At
/// 0.3 the parity test finds nothing new. With 0.6 and 1, trees hide one and two people more
/// at 960 x 600, because pictures don't fit the meshes exactly.
const FOLLOWS_ROWS: f32 = 0.3;

/// How far away such trees become pictures, compared to what their file says, if the camera's
/// picture has so many rows. With fewer rows a tree has fewer pixels, so meshes would show
/// more than the screen can. Never further away than the file says.
fn picture_distance(rows: u32) -> f32 {
    let missing = 1.0 - (rows as f32 / PICTURE_ROWS).min(1.0);
    1.0 - FOLLOWS_ROWS * missing
}

/// How the camera sees things. Their shadows have the same level of detail.
#[derive(Clone, Copy)]
pub(crate) struct Seen<'a> {
    pub view: &'a View,
    /// How many pixels tall the picture is.
    pub height: u32,
    pub shapes: Detail,
}

/// How detailed things may be at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detail {
    EveryTwig,
    /// The simpler mesh.
    Simple,
    /// Only trees, and those as pictures.
    Pictures,
}

impl Detail {
    /// Which levels of detail there can be.
    pub fn levels(self) -> std::ops::Range<usize> {
        self as usize..LEVELS
    }
}

/// The lists of trees to draw of one model: one for each level of detail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lists {
    /// Where the first one begins, counted in trees. The others follow.
    pub first: u32,
    /// How many trees fit in each: all there are of this model, because all of
    /// them may need the same level.
    pub room: u32,
}

/// What an indirect draw call reads: how many indices and trees, and the first index, vertex
/// and tree.
type Draw = [u32; DRAW_BYTES / 4];

/// Which draw call is for a level of a model. All models of a level follow each other, so that
/// one call can draw them. Must match choose_trees.wgsl.
pub(crate) fn call_of(model: usize, level: usize) -> usize {
    level * MAX_MODELS + model
}

/// How many trees there are of every model.
fn rooms(lists: &[Lists; MAX_MODELS]) -> [u32; MAX_MODELS] {
    lists.map(|lists| lists.room)
}

/// Barks, or leaves with holes. Then every second image is a normal map, whose last number is
/// no hole and must stay as it is.
fn large_images(images: &[&[[u8; 4]]], size: [usize; 2], are_leaves: bool, pool: &Pool) -> Images {
    let levels = size[0].ilog2() + 1;
    let mut all = Images::new(images, size, levels, are_leaves, None, pool);
    if are_leaves {
        for (image, layer) in images.iter().zip(&mut all.layers).skip(1).step_by(2) {
            *layer = (mip_levels(image, size[0], levels, false).iter().enumerate())
                .map(|(level, image)| all.blocks.compress(image, size[0] >> level))
                .collect();
        }
    }
    all
}

/// The last `small` images are those of small cards.
fn with_small_cards(images: &[&[[u8; 4]]], side: usize, small: usize, pool: &Pool) -> Images {
    let (others, cards) = images.split_at(images.len() - small);
    let levels = side.ilog2() + 1;
    let compress = |images, cards| Images::new(images, [side; 2], levels, true, cards, pool);
    let mut all = compress(others, None);
    (all.layers).append(&mut compress(cards, Some(Cards::Small)).layers);
    all
}

/// The number of the first wood with a normal map, and [`GROUND`] if there is none.
fn first_bumpy(materials: &Materials) -> u32 {
    if materials.bumpy == 0 {
        return GROUND.into();
    }
    (materials.images.len() - materials.small_cards - materials.bumpy) as u32
}

/// Which images have no holes: one bit for each. Those are of wood, stone and moss, which
/// reflect the sky another way than leaves.
fn are_solid(images: &[&[[u8; 4]]]) -> [u32; 4] {
    let mut bits = [0; 4];
    for (number, image) in images.iter().enumerate().take(128) {
        let is_solid = image.iter().all(|pixel| pixel[3] > 127);
        bits[number / 32] |= u32::from(is_solid) << (number % 32);
    }
    bits
}

/// Where the pictures of every model begin: only some models have any.
fn first_pictures(models: &[TreeModel]) -> [u32; MAX_MODELS] {
    let mut result = [0; MAX_MODELS];
    let mut next = 0;
    for (first, model) in result.iter_mut().zip(models) {
        if !model.pictures.is_none() {
            *first = next;
            next += ROWS as u32;
        }
    }
    result
}

/// Which models are made of [`GROUND`]. Those have a shader of their own, so nothing else can
/// be part of them.
fn are_ground(models: &[TreeModel]) -> [bool; MAX_MODELS] {
    let mut result = [false; MAX_MODELS];
    for (is_ground, model) in result.iter_mut().zip(models) {
        let mut vertices = (model.meshes.iter()).flat_map(|mesh| &mesh.vertices);
        *is_ground = vertices.any(|vertex| vertex.material == GROUND);
        let all = (model.meshes.iter())
            .flat_map(|mesh| &mesh.vertices)
            .all(|vertex| vertex.material == GROUND);
        assert!(all || !*is_ground, "only a part of a model is ground");
    }
    result
}

impl Lists {
    fn new(trees: &[Tree]) -> [Self; MAX_MODELS] {
        let mut lists = [Self::default(); MAX_MODELS];
        for tree in trees {
            lists[usize::from(tree.model)].room += 1;
        }
        let mut first = 0;
        for list in &mut lists {
            list.first = first;
            first += list.room * LEVELS as u32;
        }
        lists
    }
}

/// How far the top of a tree leans over at most, as a part of its height. Must
/// match `lean` in tree_data.wgsl.
const LEAN: f32 = 0.045;

/// A ball around every 64 trees: its middle and its radius.
fn blocks(trees: &[Tree], measures: &[[f32; 2]]) -> Vec<[[u8; 4]; 4]> {
    (trees.chunks(BLOCK))
        .map(|trees| {
            // Around the lowest and highest corner of all of them.
            let mut low = [f32::MAX; 3];
            let mut high = [f32::MIN; 3];
            for tree in trees {
                let [height, radius] = measures[usize::from(tree.model)];
                // See `size` in tree_data.wgsl.
                let size = 0.5 + f32::from(tree.size) / 255.0;
                let tall = height * size;
                let [x, z] = tree.pull.map(f32::from);
                let pull = x.hypot(z) / 7.0;
                // See `reach` in trees.wgsl.
                let radius = radius * size * (1.0 + 0.3 * pull) + tall * LEAN * pull;
                let [x, z] = tree.at;
                for (axis, middle) in [(0, x), (2, z)] {
                    low[axis] = low[axis].min(middle - radius);
                    high[axis] = high[axis].max(middle + radius);
                }
                low[1] = low[1].min(tree.ground - radius);
                high[1] = high[1].max(tree.ground + tall);
            }
            let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
            let half = [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 2.0);
            let radius = half.iter().map(|part| part * part).sum::<f32>().sqrt();
            [middle[0], middle[1], middle[2], radius].map(f32::to_le_bytes)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forest::Foot;
    use crate::mesh::{TreeMesh, TreeVertex};

    /// A model with one corner of each of these materials.
    fn made_of(materials: &[u8]) -> TreeModel {
        let vertices = materials.iter().map(|material| TreeVertex {
            position: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            open_sky: 1.0,
            color: [255; 3],
            material: *material,
            uv: [0.0; 2],
            along_branch: 0.0,
            moment: 0.0,
        });
        let mesh = TreeMesh {
            vertices: vertices.collect(),
            indices: Vec::new(),
        };
        TreeModel {
            meshes: [mesh.clone(), mesh],
            pictures: Pictures::none(),
            height: 1.0,
            radius: 1.0,
        }
    }

    #[test]
    fn only_materials_without_holes_are_solid() {
        let (full, hole) = ([[9, 9, 9, 255]; 4], [[9, 9, 9, 255], [9, 9, 9, 0]]);
        let mut images = vec![&hole[..]; 40];
        images[1] = &full;
        images[33] = &full;
        assert_eq!(are_solid(&images), [2, 2, 0, 0]);
    }

    #[test]
    fn only_models_made_of_ground_get_its_shader() {
        let models = [&[1, 2][..], &[GROUND; 3], &[]].map(made_of);
        let found = are_ground(&models);
        assert_eq!(found[..4], [false, true, false, false]);
    }

    #[test]
    fn trees_become_pictures_sooner_only_with_fewer_rows() {
        for rows in [1080, 1440, 2160] {
            assert_eq!(picture_distance(rows), 1.0);
        }
        let deck = picture_distance(600);
        assert!((deck - 0.867).abs() < 0.001, "{deck}");
        assert!(deck < picture_distance(800) && picture_distance(800) < 1.0);
        // A picture is never stretched: where it takes over, a tree has at most as many
        // pixels as where the file says, with 1080 rows.
        assert!(deck >= 600.0 / PICTURE_ROWS);
    }

    #[test]
    fn models_without_pictures_take_no_room_between_the_others() {
        let mut models = [&[1][..], &[1], &[1]].map(made_of);
        for model in [0, 2] {
            models[model].pictures.colors[0] = vec![[0; 4]; ALL_SIDES * HEIGHT];
        }
        assert_eq!(first_pictures(&models)[..4], [0, 0, ROWS as u32, 0]);
    }

    #[test]
    #[should_panic(expected = "only a part")]
    fn a_model_cant_be_partly_ground() {
        are_ground(&[made_of(&[GROUND, 1])]);
    }

    #[test]
    fn draw_calls_of_a_level_follow_each_other() {
        let model = |corners| {
            let mut model = made_of(&vec![0; corners]);
            model.meshes[1].vertices.truncate(3);
            for mesh in &mut model.meshes {
                mesh.indices = (0..mesh.vertices.len() as u32).collect();
            }
            let pictures = &mut model.pictures;
            for picture in pictures.colors.iter_mut().chain(&mut pictures.normals) {
                *picture = vec![[0; 4]; ALL_SIDES * HEIGHT];
            }
            model
        };
        let tree = |model| Tree {
            at: [0.0; 2],
            ground: 0.0,
            turn: 0,
            size: 0,
            tint: 0,
            model,
            pull: [0; 2],
            foot: Foot::default(),
        };
        let materials = Materials {
            images: &[vec![[255; 4]; 16]],
            side: 4,
            barks: &[],
            bark_size: [0; 2],
            small_cards: 0,
            bumpy: 0,
        };
        let models = [model(6), model(9)];
        let trees = [1, 0, 1].map(tree);
        let data = ForestData::new(&models, &materials, &trees, jobs::background());
        let draws = |share_buffer| -> Vec<Vec<u32>> {
            let bytes = data.empty_draws(share_buffer);
            let numbers = bytes
                .as_chunks()
                .0
                .iter()
                .map(|part| u32::from_le_bytes(*part));
            let numbers: Vec<_> = numbers.collect();
            numbers
                .chunks(DRAW_BYTES / 4)
                .map(<[u32]>::to_vec)
                .collect()
        };
        let own = draws(false);
        assert_eq!(own.len(), MAX_MODELS * LEVELS);
        assert_eq!(own[..3], [[6, 0, 0, 0, 0], [9, 0, 9, 9, 0], [0; 5]]);
        assert_eq!(own[MAX_MODELS..][..2], [[3, 0, 6, 6, 0], [3, 0, 18, 18, 0]]);
        // The corners of pictures come after all meshes.
        assert_eq!(own[MAX_MODELS * 2..][..2], [[4, 0, 21, 0, 0]; 2]);
        assert_eq!(data.shapes.indices.len(), (21 + 4) * 4);
        // One tree of the first model, and two of the second one, for each level.
        let firsts: Vec<_> = draws(true).iter().map(|draw| draw[4]).collect();
        assert_eq!([0, 1].map(|call| firsts[call]), [0, 3]);
        assert_eq!([0, 1].map(|call| firsts[MAX_MODELS + call]), [1, 5]);
        assert_eq!([0, 1].map(|call| firsts[MAX_MODELS * 2 + call]), [2, 7]);
        // Release builds have nothing else that checks this.
        let indices = data.shapes.indices.len() as u32 / 4;
        assert!(draws(true).iter().all(|draw| draw[2] + draw[0] <= indices));
    }

    #[test]
    fn parts_cover_every_byte_once() {
        let mut data = ForestData {
            count: 0,
            measures: [[0.0; 2]; MAX_MODELS],
            lists: Lists::new(&[]),
            draws: Vec::new(),
            shapes: Arc::new(Shapes {
                vertices: vec![0; PART_BYTES * 2 + 5],
                indices: vec![0; PART_BYTES],
                materials: Images::new(
                    &[[[0; 4]; 16].as_slice(); 3],
                    [4; 2],
                    3,
                    true,
                    None,
                    jobs::background(),
                ),
                colors: Images::new(&[], [4; 2], 3, true, None, jobs::background()),
                normals: Images::new(&[], [4; 2], 3, true, None, jobs::background()),
                barks: Images::new(&[], [4; 2], 3, false, None, jobs::background()),
                solid: [0; 4],
                first_bumpy: GROUND.into(),
            }),
            trees: vec![0; 1],
            blocks: Vec::new(),
            branches: None,
            first_pictures: [0; MAX_MODELS],
            covers: [0.0; MAX_MODELS],
            are_ground: [false; MAX_MODELS],
            canopy: None,
        };
        let mut next = [0; 8];
        let mut images = 0;
        for part in data.parts() {
            match part {
                Part::Buffer { number, bytes } => {
                    assert_eq!(bytes.start, next[number]);
                    // The GPU wants multiples of 4.
                    assert_eq!(bytes.start % 4, 0);
                    next[number] = bytes.end;
                }
                Part::Image { number: 0, .. } => images += 1,
                part => panic!("{part:?}"),
            }
        }
        assert_eq!(next, data.buffers().map(<[u8]>::len));
        assert_eq!(images, 3 * 3);
        // Other trees need nothing else.
        assert_eq!(data.places().len(), 1);
        let shapes = Arc::get_mut(&mut data.shapes).expect("nobody else has them");
        shapes.materials.layers.clear();
        assert_eq!(data.parts().len(), 5);
    }

    #[test]
    fn blocks_hold_all_of_their_trees() {
        let trees: Vec<_> = (0..100)
            .map(|index| Tree {
                at: [index as f32 * 7.0, (index % 9) as f32],
                ground: (index % 13) as f32 * 3.0,
                turn: 0,
                size: (index * 2) as u8,
                tint: 0,
                model: 0,
                pull: [(index % 15) as i8 - 7, 0],
                foot: Foot::default(),
            })
            .collect();
        let blocks = blocks(&trees, &[[50.0, 5.0]]);
        assert_eq!(blocks.len(), 2);
        for (index, tree) in trees.iter().enumerate() {
            let [x, y, z, radius] = blocks[index / BLOCK].map(f32::from_le_bytes);
            let size = 0.5 + f32::from(tree.size) / 255.0;
            for up in [0.0, 50.0 * size] {
                let lean = f32::from(tree.pull[0]) / 7.0 * LEAN * up;
                let away = [tree.at[0] + lean - x, tree.ground + up - y, tree.at[1] - z];
                let away = away.iter().map(|part| part * part).sum::<f32>().sqrt();
                assert!(away <= radius, "{index}");
            }
        }
    }

    #[test]
    fn every_tree_has_room_in_every_list_of_its_model() {
        let tree = |model| Tree {
            at: [0.0; 2],
            ground: 0.0,
            turn: 0,
            size: 0,
            tint: 0,
            model,
            pull: [0; 2],
            foot: Foot::default(),
        };
        let lists = Lists::new(&[2, 0, 2, 2, 3].map(tree));
        let [a, b, c, d, ..] = lists.map(|list| [list.first, list.room]);
        assert_eq!([a, b, c, d], [[0, 1], [3, 0], [3, 3], [12, 1]]);
        // The last one ends where the buffer does.
        let end = |list: &Lists| list.first as usize + list.room as usize * LEVELS;
        assert!(lists.iter().all(|list| end(list) <= 5 * LEVELS));
        assert_eq!(end(&lists[MAX_MODELS - 1]), 5 * LEVELS);
    }

    #[test]
    fn trunks_lean_as_far_in_the_shader() {
        let line = format!("vec3f(pull.x, 0.0, pull.y) * tall * {LEAN:?} * up * up;");
        assert!(include_str!("tree_data.wgsl").contains(&line), "{line}");
    }
}
