//! Everything about a forest as the GPU wants it. Making it takes a while, so
//! games do that on another thread.

use std::{ops::Range, sync::Arc};

use jobs::Pool;

use crate::{
    branch_file::BranchedTrees,
    branches::BranchData,
    canopy::{Canopy, covers},
    compress::Blocks,
    impostor::{
        ALL_SIDES, Cards, GROUND, HEIGHT, Materials, Pictures, ROWS, WIDTH, card_levels, mip_levels,
    },
    terrain::View,
    trees::{
        BLOCK, DRAW_BYTES, FADE, FOREST_BYTES, Forest, LEVELS, LeafColors, MAX_MODELS, MAX_TREES,
        MIDDLE_PIXELS, NEAR_PIXELS, Tree, TreeModel, tree_bytes, vertex_bytes,
    },
};

pub struct ForestData {
    pub(crate) count: u32,
    /// Heights and radii.
    measures: [[f32; 2]; MAX_MODELS],
    pub(crate) lists: [Lists; MAX_MODELS],
    /// The draw calls before any tree has been counted.
    pub(crate) empty_draws: Vec<u8>,
    pub(crate) shapes: Arc<Shapes>,
    trees: Vec<u8>,
    blocks: Vec<u8>,
    /// Only for trees that share their branches.
    pub(crate) branches: Option<BranchData>,
    /// How much of the picture of every model is tree.
    covers: [f32; MAX_MODELS],
    /// Which models are made of the forest floor.
    pub(crate) are_ground: [bool; MAX_MODELS],
    /// Only for trees that shade each other: see `with_canopy`.
    pub(crate) canopy: Option<Canopy>,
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
}

/// Images of the same size.
pub(crate) struct Images {
    pub size: [usize; 2],
    pub blocks: Blocks,
    /// Each with smaller and smaller versions of itself, compressed.
    pub layers: Vec<Vec<Vec<u8>>>,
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

impl Images {
    /// If `cut_out`, the last byte of a pixel says what is a hole. If not, it is
    /// left out.
    pub fn new(
        images: &[&[[u8; 4]]],
        size: [usize; 2],
        levels: u32,
        cut_out: bool,
        cards: Option<Cards>,
        pool: &Pool,
    ) -> Self {
        let blocks = if cut_out { Blocks::Bc3 } else { Blocks::Bc1 };
        let mut layers = vec![Vec::new(); images.len()];
        pool.for_each_chunk(&mut layers, 1, |number, layer| {
            let levels = match cards {
                Some(cards) => card_levels(images[number], size[0], levels, cards),
                None => mip_levels(images[number], size[0], levels, cut_out),
            };
            layer[0] = (levels.iter().enumerate())
                .map(|(level, image)| blocks.compress(image, size[0] >> level))
                .collect();
        });
        Self {
            size,
            blocks,
            layers,
        }
    }
}

impl ForestData {
    /// At most [`MAX_MODELS`] and [`MAX_TREES`]. Whole blocks of 64 trees are
    /// left out if they are out of view, so trees that follow each other should
    /// be close together.
    pub fn new(models: &[TreeModel], materials: &Materials, trees: &[Tree], pool: &Pool) -> Self {
        assert!(models.len() <= MAX_MODELS, "too many tree models");
        assert!(trees.len() <= MAX_TREES, "too many trees");
        let mut empty_draws = Vec::new();
        let (mut first_index, mut base_vertex) = (0u32, 0u32);
        for model in models {
            for mesh in &model.meshes {
                let indices = mesh.indices.len() as u32;
                for number in [indices, 0, first_index, base_vertex, 0] {
                    empty_draws.extend(number.to_le_bytes());
                }
                first_index += indices;
                base_vertex += mesh.vertices.len() as u32;
            }
            // Four corners. The rest is for draw calls without indices, which
            // have one number less.
            for number in [4u32, 0, 0, 0, 0] {
                empty_draws.extend(number.to_le_bytes());
            }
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
        let pictures = |choose: fn(&Pictures) -> &[Vec<[u8; 4]>; ROWS], cut_out| {
            let rows: Vec<_> = (models.iter())
                .flat_map(|model| choose(&model.pictures))
                .map(Vec::as_slice)
                .collect();
            // Down to where one side is one pixel wide.
            let levels = WIDTH.ilog2() + 1;
            Images::new(&rows, [ALL_SIDES, HEIGHT], levels, cut_out, None, pool)
        };
        let shapes = Shapes {
            vertices: meshes()
                .flat_map(|mesh| mesh.vertices.iter().flat_map(vertex_bytes))
                .collect(),
            indices: meshes()
                .flat_map(|mesh| mesh.indices.iter().flat_map(|index| index.to_le_bytes()))
                .collect(),
            materials: Images::new(
                &slices,
                [side; 2],
                side.ilog2() + 1,
                true,
                materials.small_cards.then_some(Cards::Small),
                pool,
            ),
            colors: pictures(|pictures| &pictures.colors, true),
            normals: pictures(|pictures| &pictures.normals, false),
            barks: Images::new(
                &barks,
                bark_size,
                bark_size[0].ilog2() + 1,
                false,
                None,
                pool,
            ),
            solid: are_solid(&slices),
        };
        Self {
            count: 0,
            measures,
            lists: Lists::new(&[]),
            empty_draws,
            shapes: Arc::new(shapes),
            trees: Vec::new(),
            blocks: Vec::new(),
            branches: None,
            covers: covers(models),
            are_ground: are_ground(models),
            canopy: None,
        }
        .with_trees(trees)
    }

    /// Other trees of the same models. This is quick, and the renderer only sends the
    /// new places to the GPU, so there is no moment without any trees.
    ///
    /// Not for trees that share their branches: those have to be made anew.
    pub fn with_trees(&self, trees: &[Tree]) -> Self {
        assert!(trees.len() <= MAX_TREES, "too many trees");
        Self {
            count: trees.len() as u32,
            measures: self.measures,
            lists: Lists::new(trees),
            empty_draws: self.empty_draws.clone(),
            shapes: self.shapes.clone(),
            trees: trees.iter().flat_map(tree_bytes).collect(),
            blocks: blocks(trees, &self.measures)
                .as_flattened()
                .as_flattened()
                .to_vec(),
            branches: None,
            covers: self.covers,
            are_ground: self.are_ground,
            canopy: None,
        }
    }

    /// Adds a coarse map of all crowns, for `Shadows::canopy`. `trees` have to be the same
    /// as those here.
    pub fn with_canopy(mut self, trees: &[Tree]) -> Self {
        self.canopy = Some(Canopy::new(trees, &self.measures, &self.covers));
        self
    }

    /// Adds branches to trees that have none in their meshes, only a trunk. The models have
    /// to be the same as those here. The last images of the materials are those of small
    /// cards. `trees` are the same as those here, each with how much damper it stands than
    /// [`Forest::tufts`] says, and less than 0 if it is drier.
    pub fn with_branches(
        mut self,
        shared: &BranchedTrees,
        trees: impl Iterator<Item = (Tree, f32)>,
        pool: &Pool,
    ) -> Self {
        assert!(
            self.empty_draws.len() == shared.trees.len() * LEVELS * DRAW_BYTES,
            "other models"
        );
        // Pictures of small cards come last, if they are there.
        let small_first = (self.shapes.materials.layers.len()).saturating_sub(shared.small.len());
        let counts = self.lists.each_ref().map(|lists| lists.room);
        let own: Vec<_> = trees.map(|(tree, damper)| (tree.model, damper)).collect();
        assert!(own.len() == self.count as usize, "other trees");
        self.branches = Some(BranchData::new(shared, &counts, &own, small_first, pool));
        self
    }

    /// Whether the trees share their branches.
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
        parts.retain(|part| matches!(part, Part::Buffer { number: 2 | 3, .. }));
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
        let sides = eye.sides();
        let sides = sides.iter().flatten().map(|number| number.to_le_bytes());
        let models = (self.measures.iter().zip(&self.lists)).flat_map(|(measure, lists)| {
            let [height, radius] = measure.map(f32::to_le_bytes);
            [
                height,
                radius,
                lists.first.to_le_bytes(),
                lists.room.to_le_bytes(),
            ]
        });
        let leaves = (0..MAX_MODELS).flat_map(|model| {
            let colors = forest.leaf_colors.get(model).copied().unwrap_or_default();
            let LeafColors {
                near_branch: [a, b, c],
                tips: [d, e, f],
                top: [g, h, i],
                top_share,
            } = colors;
            [a, b, c, 0.0, d, e, f, 0.0, g, h, i, top_share].map(f32::to_le_bytes)
        });
        // Solid leaves aren't cut out, so they can't fade.
        let fade = if forest.leaves_are_cards { FADE } else { 1e-4 };
        let of_metre = camera.view.pixels_per_metre(camera.height);
        let mut pixels = match &self.branches {
            // So many times its height away, a tree is this tall.
            Some(branches) => {
                let change = forest.branch_change.unwrap_or(branches.change);
                [f32::MAX, of_metre / change.picture_heights.max(1e-6)]
            }
            None => [NEAR_PIXELS, MIDDLE_PIXELS],
        };
        let mut metres = forest.near_metres;
        for level in 0..camera.shapes.levels().start {
            pixels[level] = f32::MAX;
            metres[level] = 0.0;
        }
        let sizes = [
            of_metre,
            pixels[0],
            pixels[1],
            fade,
            forest.wind.seconds,
            forest.wind.towards[0],
            forest.wind.towards[1],
            metres[0],
            metres[1],
            f32::from(u8::from(forest.are_trees)),
            seconds_before,
        ];
        let all = (sides.chain(models))
            .chain(leaves)
            .chain([self.count.to_le_bytes()])
            .chain(sizes.map(f32::to_le_bytes))
            .chain(self.shapes.solid.map(u32::to_le_bytes));
        for (place, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(all) {
            *place = number;
        }
        bytes
    }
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
/// match `lean` in trees.wgsl.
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
    use crate::trees::Foot;
    use crate::trees::{TreeMesh, TreeVertex};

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
            pictures: Pictures {
                colors: std::array::from_fn(|_| Vec::new()),
                normals: std::array::from_fn(|_| Vec::new()),
            },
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
    #[should_panic(expected = "only a part")]
    fn a_model_cant_be_partly_ground() {
        are_ground(&[made_of(&[GROUND, 1])]);
    }

    #[test]
    fn parts_cover_every_byte_once() {
        let mut data = ForestData {
            count: 0,
            measures: [[0.0; 2]; MAX_MODELS],
            lists: Lists::new(&[]),
            empty_draws: Vec::new(),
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
            }),
            trees: vec![0; 1],
            blocks: Vec::new(),
            branches: None,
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
}
