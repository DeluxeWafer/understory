//! Draws near trees whose branches are shared: a tree is a list of places, and at each
//! is one of a few kinds of branches. Every branch chooses its own level of detail.
//!
//! Every frame the GPU goes through all branches of the near trees, and sorts those in
//! view into lists: one for every kind and level. See choose_branches.wgsl. It has
//! already made the lists of near trees: see trees.rs. Trees further away are pictures.
//!
//! Branches are made of a few kinds of twigs in the same way. Only close up those are drawn
//! one by one. Further away, the branch has a picture of each.

use std::{cell::Cell, ops::Range, sync::Arc};

use jobs::Pool;
use wgpu::util::DeviceExt;

use crate::{
    branch_file::{BranchChange, BranchedTrees, CARDS, Kind, MOST_SHARING, Standing},
    forest::DRAW_BYTES,
    furthest::Turn,
    lying::EVEN,
    outline::{self, GROUP_CORNERS},
    pixels::{Cards, Image},
    resources::{Images, buffers_group},
    target::DEPTH_FORMAT,
    view::EYES,
};

/// At most this many trees of a model near the camera have branches. Any more would only be
/// trunks.
const MOST_TREES: u32 = 1024;
/// All lists of close branches and twigs of a forest together have this many entries. If
/// more are close, the furthest of them show their pictures.
const POOL: u32 = 1 << 16;
/// The same for whole branches. If more are in view, the furthest are left out.
const WHOLE_POOL: u32 = 1 << 18;
/// At most this many twigs of each kind are drawn in detail at once, where every list has to
/// have a fixed place.
const MOST_TWIGS: u32 = 4096;
/// Lists for every kind: small cards, groups with the wood of their twigs, sprays, and
/// the wood of the branch itself.
const LISTS: usize = 4;
/// Draw calls for every kind. Must match `STAGES` in branch_data.wgsl.
const STAGES: usize = 5;
/// Records after the draw calls for counting, twice: see `ring_call` and `packing` in
/// choose_branches.wgsl.
const RINGS: usize = 64;
/// Must match choose_branches.wgsl.
const MOST_CALLS: usize = 1280;
/// The list that each of them draws.
const LIST_OF: [usize; STAGES] = [0, 1, 1, 2, 3];
/// Rows of four numbers for every card, and for every piece of wood.
const CARD_ROWS: usize = 4;
/// At most this many pictures of groups next to each other on one image.
const ACROSS: usize = 8;
/// Must match branches.wgsl.
const WOOD_SIDES: u32 = 6;
/// Must match `BranchSettings` in branch_data.wgsl.
pub(crate) const SETTINGS_BYTES: usize = 144 + MOST_SHARING * 16;
/// Must match `Kind` there.
pub(crate) const KIND_BYTES: usize = 336;

/// How many of `BranchData::buffers` are the same for all forests with the same branches.
/// Those come first.
pub(crate) const SHARED_BUFFERS: usize = 3;

/// Everything about the branches of some trees as the GPU wants it.
pub(crate) struct BranchData {
    shapes: Arc<BranchShapes>,
    kinds: Vec<u8>,
    /// For every kind, and then every twig, how many branches each of its lists needs room
    /// for if it has a fixed place.
    rooms: Vec<u32>,
    /// How many trees of each model with branches there are.
    trees: Vec<u32>,
    /// All settings but those in `BranchChange` and `Lists`.
    settings: [f32; SETTINGS_BYTES / 4],
    /// How damp the dampest tree of every model stands, compared to the forest.
    dampest: Vec<f32>,
}

/// Which part of the chosen branches each list is, in bytes.
#[derive(Clone, Debug, PartialEq)]
struct Lists {
    /// How many entries the lists of all kinds share. The GPU finds places for them in every
    /// frame. 0 if they have fixed ones.
    pool: u32,
    /// Those fixed ones, for every kind and then every twig.
    kinds: Vec<[Range<u64>; LISTS]>,
    whole: Range<u64>,
    /// For every model, those of its trees that have tufts.
    tufts: Vec<Range<u64>>,
    /// All entries of the pool again, before they are in order, and where each belongs.
    unsorted: Range<u64>,
}

/// What branches look like. By far the most bytes, so forests can share it.
struct BranchShapes {
    change: BranchChange,
    /// The number of every model with branches, among all models of the forest.
    models: Vec<usize>,
    /// Which kinds of branches each of them has, once for every place.
    kinds_of: Vec<Vec<usize>>,
    /// How many of the kinds are branches. The rest are twigs.
    first_twig: usize,
    rows: Vec<u8>,
    indices: Vec<u8>,
    places: Vec<u8>,
    /// The kinds, without where their lists are.
    kinds: Vec<u8>,
    directions: Vec<u8>,
    groups: Images,
    branches: Images,
    facing: Images,
    sprays: Images,
    /// How everything on groups and sprays lies.
    group_facing: Images,
    spray_facing: Images,
    /// The draw calls before any branch has been counted.
    /// See `call_of`. None of them knows yet where its list begins.
    empty_draws: Vec<[u32; DRAW_BYTES / 4]>,
    has_sprays: bool,
    /// For every model: how damp each of its tufts needs it, in that order. Below 0 for those
    /// that need height instead, see [`crate::Tuft::order`].
    tufts: Vec<Vec<f32>>,
    /// All settings but those in `BranchChange`, and those that depend on the trees.
    settings: [f32; SETTINGS_BYTES / 4],
}

/// How branches change, pixels per metre, how damp it is, and [`crate::Forest::high`].
type Sent = (BranchChange, f32, f32, [f32; 2]);

/// Bytes for every branch in a list.
const ENTRY_BYTES: u64 = 8;

impl BranchData {
    /// For a forest in which the `shared` trees have these numbers among all `models`, and so
    /// many `trees` of each of those. `own` has the model of every tree, and
    /// how it stands. `small_first` is the first picture of small
    /// cards among its materials.
    pub fn new(
        shared: &BranchedTrees,
        models: &[usize],
        trees: &[u32],
        own: &[(u8, Standing)],
        small_first: usize,
        pool: &Pool,
    ) -> Self {
        // A twig is a kind too, but no tree has it in one of its places.
        let twigs = shared.twigs.iter().map(|twig| Kind {
            small: twig.small.clone(),
            groups: twig.groups.clone(),
            wood: twig.wood.clone(),
            ..Kind::default()
        });
        let kinds: Vec<Kind> = shared.kinds.iter().cloned().chain(twigs).collect();
        let first_twig = shared.kinds.len();
        let pieces = Pieces::new(&kinds, first_twig);
        let outlines = outlines(shared, pool);
        let (indices, empty_draws) = triangles(shared, &pieces, &outlines);
        let dampest = models.iter().map(|number| {
            let trees = (own.iter()).filter(|(model, _)| usize::from(*model) == *number);
            trees.map(|(_, own)| own.damper).fold(0.0, f32::max)
        });
        let dampest = dampest.collect();
        let directions: Vec<_> = (shared.directions.iter())
            .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
            .collect();
        let across = across(shared.groups.len());
        let on_sheets = |pictures, side, cut_out| {
            let sheets = sheets(pictures, side, across);
            images(&sheets, side * across, across, cut_out, pool)
        };
        // A single picture is enough where everything lies the same way: for any other
        // number, the GPU reads the last one.
        let even = || images(&[vec![EVEN; 64]], 8, 1, false, pool);
        let shapes = BranchShapes {
            change: shared.change,
            models: models.to_vec(),
            kinds_of: (shared.trees.iter())
                .map(|tree| tree.places.iter().map(|place| place.kind).collect())
                .collect(),
            first_twig,
            rows: rows(shared, &kinds, &pieces, &outlines, own),
            indices: indices.into_iter().flat_map(u32::to_le_bytes).collect(),
            places: place_bytes(shared),
            kinds: kind_bytes(shared, &kinds, &pieces.parts),
            directions: float_bytes(&directions),
            groups: on_sheets(&shared.groups, shared.group_side, true),
            branches: images(&shared.branches, shared.branch_side, 1, true, pool),
            facing: images(&shared.facing, shared.branch_side / 2, 1, false, pool),
            // The GPU always wants at least one.
            sprays: if shared.sprays.is_empty() {
                images(&[vec![[0; 4]; 64]], 8, 1, true, pool)
            } else {
                images(&shared.sprays, shared.spray_side, 1, true, pool)
            },
            group_facing: if shared.group_facing.is_empty() {
                even()
            } else {
                on_sheets(&shared.group_facing, shared.group_side / 2, false)
            },
            spray_facing: if shared.spray_facing.is_empty() {
                even()
            } else {
                images(&shared.spray_facing, shared.spray_side / 2, 1, false, pool)
            },
            empty_draws,
            has_sprays: !shared.sprays.is_empty(),
            tufts: (shared.trees.iter())
                .map(|tree| tree.tufts.iter().map(crate::Tuft::order).collect())
                .collect(),
            settings: fixed_settings(shared, &kinds, &pieces, outlines.len(), models, small_first),
        };
        Self::of(Arc::new(shapes), trees, dampest)
    }

    /// The same branches for other trees: so many of every model of the forest. All of them
    /// stand as damp as the forest.
    pub fn of_others(&self, trees: &[u32]) -> Self {
        let dampest = vec![0.0; self.dampest.len()];
        let mut data = Self::of(self.shapes.clone(), trees, dampest);
        data.settings[29] = 0.0;
        data
    }

    /// Makes room for these trees.
    fn of(shapes: Arc<BranchShapes>, trees: &[u32], dampest: Vec<f32>) -> Self {
        let near = |model: &usize| trees[*model].min(MOST_TREES);
        // How many branches there may be of each kind.
        let mut kinds = shapes.kinds.clone();
        let mut rooms = vec![MOST_TWIGS; kinds.len() / KIND_BYTES];
        rooms[..shapes.first_twig].fill(0);
        for (model, kinds) in shapes.models.iter().zip(&shapes.kinds_of) {
            for kind in kinds {
                rooms[*kind] += near(model);
            }
        }
        let mut first = 0u32;
        for (kind, room) in kinds.as_chunks_mut::<KIND_BYTES>().0.iter_mut().zip(&rooms) {
            // Must match `lists` in branch_data.wgsl.
            kind[32..36].copy_from_slice(&first.to_le_bytes());
            kind[36..40].copy_from_slice(&room.to_le_bytes());
            first += room * LISTS as u32;
        }
        Self {
            kinds,
            rooms,
            trees: shapes.models.iter().map(|model| trees[*model]).collect(),
            settings: shapes.settings,
            shapes,
            dampest,
        }
    }

    /// Where the lists are. `has_pool` is whether draw calls can say where theirs begins.
    fn lists(&self, has_pool: bool) -> Lists {
        let mut end = 0;
        let mut next = |room| {
            end += room;
            bytes_of(end - room..end)
        };
        let mut kinds = Vec::new();
        if has_pool {
            next(POOL);
        } else {
            for room in &self.rooms {
                // All of them may need the same level.
                kinds.push([0; LISTS].map(|_| next(*room)));
            }
        }
        let near = |trees: &u32| (*trees).min(MOST_TREES);
        let of_models = self.shapes.kinds_of.iter().zip(&self.trees);
        let whole = if has_pool {
            let all = of_models.map(|(kinds, trees)| kinds.len() as u64 * u64::from(*trees));
            all.sum::<u64>().min(u64::from(WHOLE_POOL)) as u32
        } else {
            of_models
                .map(|(kinds, trees)| kinds.len() as u32 * near(trees))
                .sum()
        };
        let pool = if has_pool { POOL } else { 0 };
        Lists {
            pool,
            kinds,
            whole: next(whole),
            tufts: self.trees.iter().map(|trees| next(near(trees))).collect(),
            unsorted: next(pool * 2),
        }
    }

    /// Whether trees of this model of the forest have branches.
    pub fn has(&self, model: usize) -> bool {
        self.shapes.models.contains(&model)
    }

    /// The way the file with the trees says.
    pub fn change(&self) -> BranchChange {
        self.shapes.change
    }

    pub fn buffers(&self) -> [&[u8]; SHARED_BUFFERS + 1] {
        let shapes = &self.shapes;
        [&shapes.rows, &shapes.indices, &shapes.places, &self.kinds]
    }

    /// Of groups and of whole branches, how those lie, of sprays, and how groups and sprays
    /// lie.
    pub fn images(&self) -> [&Images; 6] {
        let shapes = &self.shapes;
        [
            &shapes.groups,
            &shapes.branches,
            &shapes.facing,
            &shapes.sprays,
            &shapes.group_facing,
            &shapes.spray_facing,
        ]
    }

    /// Whether draw calls have any triangles, for every stage of every kind.
    fn has_any(&self) -> Vec<[bool; STAGES]> {
        let kinds = self.rooms.len();
        let has_any = |kind, stage| self.shapes.empty_draws[call_of(kinds, kind, stage)][0] > 0;
        (0..kinds)
            .map(|kind| std::array::from_fn(|stage| has_any(kind, stage)))
            .collect()
    }

    /// The draw calls before branches are counted, and then what counting needs. With a pool,
    /// all of them use the same buffer, and each says where in it its list begins.
    fn draws(&self, lists: &Lists) -> Vec<u8> {
        let mut draws = self.shapes.empty_draws.clone();
        if lists.pool > 0 {
            // The GPU does that for all kinds.
            let others = &mut draws[STAGES * self.rooms.len()..];
            let lists = std::iter::once(&lists.whole).chain(&lists.tufts);
            for (draw, list) in others.iter_mut().zip(lists) {
                draw[4] = first_in(list);
            }
        }
        draws.extend([[0; DRAW_BYTES / 4]; RINGS * 2]);
        // At first, branches may be at any distance.
        let any = 1e9f32.to_bits();
        draws.push([0, 0, any, 0, any]);
        (draws.into_iter().flatten().flat_map(u32::to_le_bytes)).collect()
    }

    /// How many of a model's tufts grow on its dampest tree. They are in that order, so the
    /// rest never gets to the GPU. Those that need height always do: only the shader knows
    /// how high a tree stands.
    fn tufts_on(&self, model: usize, damp: f32) -> usize {
        let needs = &self.shapes.tufts[model];
        let most = how_damp(damp, self.dampest[model]);
        needs.partition_point(|needs| damp >= 0.0 && *needs <= most)
    }

    fn settings(
        &self,
        change: BranchChange,
        pixels_per_metre: f32,
        damp: f32,
        high: [f32; 2],
        lists: &Lists,
    ) -> [u8; SETTINGS_BYTES] {
        let mut settings = self.settings;
        settings[14] = f32::from_bits(first_in(&lists.whole));
        settings[30] = f32::from_bits(lists.pool);
        settings[31] = f32::from_bits(first_in(&lists.unsorted));
        if lists.pool > 0 {
            // As many trees as a dispatch can have on every GPU.
            settings[11] = f32::from_bits(65_535 / self.trees.len().max(1) as u32);
        }
        let models = settings[36..].as_chunks_mut::<4>().0;
        for (settings, list) in models.iter_mut().zip(&lists.tufts) {
            settings[2] = f32::from_bits(first_in(list));
        }
        let [least, most] = change.groups;
        settings[0] = pixels_per_metre * pixels_per_metre / change.pixels.max(1.0);
        settings[1..4].copy_from_slice(&[least, most.max(least), change.fade.max(1e-3)]);
        settings[8..10].copy_from_slice(&change.small);
        // Without sprays, groups stay.
        let sprays = if self.shapes.has_sprays {
            change.sprays
        } else {
            [1e9, 2e9]
        };
        settings[20..22].copy_from_slice(&sprays);
        settings[27] = damp;
        settings[32] = change.crowded;
        settings[34..36].copy_from_slice(&high);
        let mut bytes = [0; SETTINGS_BYTES];
        for (place, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(settings) {
            *place = number.to_le_bytes();
        }
        bytes
    }
}

/// How damp it is at a tree that stands `damper` than its forest. Less so in the driest and
/// the wettest ones, so that both ends of the scale are the same for all trees. Must match
/// choose_branches.wgsl.
fn how_damp(damp: f32, damper: f32) -> f32 {
    let ends = damp.min(1.0 - damp);
    (damp + damper * (ends * 2.5).min(1.0)).clamp(0.0, 1.0)
}

/// Where the cards and the wood of one kind of branch are.
struct Parts {
    small: Range<u32>,
    groups: Range<u32>,
    sprays: Range<u32>,
    whole: Range<u32>,
    limb: Range<u32>,
    twigs: Range<u32>,
}

/// All cards of all kinds, and all pieces of wood, one kind after the other.
struct Pieces {
    /// Those of whole branches have an empty row at the end.
    cards: Vec<[f32; 16]>,
    wood: Vec<[f32; 8]>,
    /// Which of them belong to each kind.
    parts: Vec<Parts>,
}

impl Pieces {
    /// Kinds from `first_twig` on are twigs.
    fn new(kinds: &[Kind], first_twig: usize) -> Self {
        // Cards of whole branches come last, with an empty row after each.
        let whole = |card: &[f32; 12]| {
            let mut rows = [0.0; 16];
            rows[..12].copy_from_slice(card);
            rows
        };
        let mut cards: Vec<[f32; 16]> = Vec::new();
        let mut wood: Vec<[f32; 8]> = Vec::new();
        let mut parts = Vec::new();
        for (number, kind) in kinds.iter().enumerate() {
            let mut part = |more: &mut dyn Iterator<Item = [f32; 16]>| {
                let start = cards.len() as u32;
                cards.extend(more);
                start..cards.len() as u32
            };
            let small = part(&mut kind.small.iter().copied());
            let groups = part(&mut kind.groups.iter().copied());
            let sprays = part(&mut kind.sprays.iter().copied());
            let whole = part(&mut kind.cards.iter().map(whole));
            let start = wood.len() as u32;
            wood.extend(&kind.wood);
            let all = start..wood.len() as u32;
            let [limb, twigs] = if number < first_twig {
                [all.clone(), all.end..all.end]
            } else {
                [all.start..all.start, all]
            };
            parts.push(Parts {
                small,
                groups,
                sprays,
                whole,
                limb,
                twigs,
            });
        }
        Self { cards, wood, parts }
    }
}

/// The corners around what is in every picture of a group, and then of a spray.
fn outlines(shared: &BranchedTrees, pool: &Pool) -> Vec<Vec<[f32; 2]>> {
    // Groups have triangles of their own, around what is in their picture: it takes
    // time to find out that there is nothing in a pixel.
    let mut outlines = vec![Vec::new(); shared.groups.len() + shared.sprays.len()];
    let pictures = (shared
        .groups
        .iter()
        .map(|picture| (picture, shared.group_side)))
    .chain(
        shared
            .sprays
            .iter()
            .map(|picture| (picture, shared.spray_side)),
    )
    .zip(&mut outlines);
    pool.for_each_chunk(&mut pictures.collect::<Vec<_>>(), 16, |_, part| {
        for ((picture, side), outline) in part {
            **outline = outline::around(picture, *side);
        }
    });
    outlines
}

/// Three corners for every triangle, and the draw calls that use them: see `call_of`.
fn triangles(
    shared: &BranchedTrees,
    pieces: &Pieces,
    outlines: &[Vec<[f32; 2]>],
) -> (Vec<u32>, Vec<[u32; DRAW_BYTES / 4]>) {
    // Two triangles for every card, and then two for every side of the wood.
    const QUAD: [u32; 6] = [0, 1, 2, 1, 3, 2];
    let quads =
        (0..pieces.cards.len() as u32).flat_map(|card| QUAD.map(|corner| card * 4 + corner));
    let tubes = (0..pieces.wood.len() as u32).flat_map(|piece| {
        (0..WOOD_SIDES).flat_map(move |side| {
            let next = (side + 1) % WOOD_SIDES;
            let [a, b] = [side, next].map(|side| piece * WOOD_SIDES * 2 + side);
            [a, b, a + WOOD_SIDES, b, b + WOOD_SIDES, a + WOOD_SIDES]
        })
    });
    let mut indices: Vec<u32> = quads.chain(tubes).collect();
    // And two triangles for every tuft.
    let mut tuft_indices = Vec::new();
    let mut corners = 0;
    for tree in &shared.trees {
        let start = indices.len() as u32;
        for _ in &tree.tufts {
            indices.extend(QUAD.map(|corner| corners + corner));
            corners += 4;
        }
        tuft_indices.push(start..indices.len() as u32);
    }
    let mut trimmed = |list: &Range<u32>, first: usize| {
        let start = indices.len() as u32;
        for card in list.clone() {
            let picture = first + pieces.cards[card as usize][3] as usize;
            let corners = outline::triangles(outlines[picture].len() as u32);
            indices.extend(corners.map(|corner| card * GROUP_CORNERS + corner));
        }
        start..indices.len() as u32
    };
    let groups: Vec<_> = (pieces.parts.iter())
        .map(|part| {
            [
                trimmed(&part.groups, 0),
                trimmed(&part.sprays, shared.groups.len()),
            ]
        })
        .collect();
    let mut empty_draws = Vec::new();
    let mut draw = |indices: Range<u32>| {
        empty_draws.push([indices.end - indices.start, 0, indices.start, 0, 0]);
    };
    let wood_start = pieces.cards.len() as u32 * 6;
    for (part, [groups, sprays]) in pieces.parts.iter().zip(groups) {
        let index = |piece| wood_start + piece * WOOD_SIDES * 6;
        draw(part.small.start * 6..part.small.end * 6);
        draw(groups);
        draw(index(part.twigs.start)..index(part.twigs.end));
        draw(sprays);
        draw(index(part.limb.start)..index(part.limb.end));
    }
    // The same stage of all kinds follows each other, so that one call can draw it.
    let of_kinds = std::mem::take(&mut empty_draws);
    for stage in 0..STAGES {
        empty_draws.extend(of_kinds.iter().skip(stage).step_by(STAGES));
    }
    let mut draw = |indices: Range<u32>| {
        empty_draws.push([indices.end - indices.start, 0, indices.start, 0, 0]);
    };
    // The shader finds the cards of each kind on its own.
    draw(0..CARDS as u32 * 6);
    // How many of them is known once it is known how damp it is.
    tuft_indices.into_iter().for_each(draw);
    (indices, empty_draws)
}

/// Every kind as `Kind` in branch_data.wgsl.
fn kind_bytes(shared: &BranchedTrees, kinds: &[Kind], parts: &[Parts]) -> Vec<u8> {
    let mut twig_first = 0;
    let mut kind_bytes = Vec::new();
    let species: Vec<_> = std::iter::once(&shared.looks)
        .chain(&shared.other_looks)
        .collect();
    for (kind, part) in kinds.iter().zip(parts) {
        let cards = [part.whole.start * CARD_ROWS as u32, kind.cards.len() as u32];
        let twigs = [twig_first, kind.twigs.len() as u32];
        twig_first += kind.twigs.len() as u32;
        let floats = (kind.tip.iter().copied())
            .chain(kind.ball())
            .map(f32::to_bits);
        // Twigs don't have any of their own: shaders ask the branch.
        let looks = species[kind.species];
        let numbers = [looks.bark, looks.first_small].map(|number| number as u32);
        let [red, green, blue] = looks.wood;
        let mut own = [0.0; 16];
        own[..4].copy_from_slice(&[red, green, blue, looks.uneven]);
        let reach = looks.reach.as_flattened();
        own[4..4 + reach.len()].copy_from_slice(reach);
        let lacks = own.into_iter().chain(kind.lacks.iter().copied());
        let all = (floats.chain([0; 2]).chain(cards).chain(twigs)).chain(numbers);
        let all = all.chain(lacks.map(f32::to_bits));
        let all = all.chain(std::iter::repeat(0)).take(KIND_BYTES / 4);
        kind_bytes.extend(all.flat_map(u32::to_le_bytes));
    }
    kind_bytes
}

/// Every place on every tree as `Place` in branch_data.wgsl.
fn place_bytes(shared: &BranchedTrees) -> Vec<u8> {
    let places = shared.trees.iter().flat_map(|tree| &tree.places);
    let places = places.flat_map(|place| {
        let floats = [place.at, place.along, place.side];
        let floats = floats.into_iter().flatten().map(f32::to_bits);
        let [inner, outer] = place.brown.map(f32::to_bits);
        floats
            .chain([place.kind as u32, inner, outer, 0])
            .collect::<Vec<_>>()
    });
    places.flat_map(u32::to_le_bytes).collect()
}

/// What the shaders call `rows`: many things of different sizes, one after the other. Where
/// each begins is in [`fixed_settings`], which has to have them in the same order.
fn rows(
    shared: &BranchedTrees,
    kinds: &[Kind],
    pieces: &Pieces,
    outlines: &[Vec<[f32; 2]>],
    own: &[(u8, Standing)],
) -> Vec<u8> {
    let mut rows = float_bytes(pieces.cards.as_flattened());
    rows.extend(float_bytes(pieces.wood.as_flattened()));
    for outline in outlines {
        let corners = (0..GROUP_CORNERS as usize).map(|at| outline[at.min(outline.len() - 1)]);
        rows.extend(float_bytes(corners.collect::<Vec<_>>().as_flattened()));
    }
    for place in kinds.iter().flat_map(|kind| &kind.twigs) {
        let number = [place.twig as f32, 0.0, 0.0, 0.0];
        rows.extend(float_bytes(
            [place.at, place.along, place.side, number].as_flattened(),
        ));
    }
    for tuft in shared.trees.iter().flat_map(|tree| &tree.tufts) {
        rows.extend(float_bytes(&tuft.row()));
    }
    // Whole rows, and at least one.
    let mut standing: Vec<u32> = own.iter().map(|(_, own)| own.packed()).collect();
    standing.resize(standing.len().next_multiple_of(4).max(4), 0);
    rows.extend(standing.into_iter().flat_map(u32::to_le_bytes));
    rows
}

/// `BranchSettings` in branch_data.wgsl, without what depends on the trees or on
/// `BranchChange`. See [`rows`] for the order of what those say.
fn fixed_settings(
    shared: &BranchedTrees,
    kinds: &[Kind],
    pieces: &Pieces,
    outlines: usize,
    models: &[usize],
    small_first: usize,
) -> [f32; SETTINGS_BYTES / 4] {
    let looks = &shared.looks;
    let across = across(shared.groups.len());
    // Shaders read whole numbers from the same bytes.
    let whole_number = f32::from_bits;
    let mut settings = [0.0; SETTINGS_BYTES / 4];
    let is_model = shared.trees.iter().any(|tree| tree.model.is_some());
    settings[4..8].copy_from_slice(&[
        looks.groups[0],
        looks.groups[1],
        looks.branches[0],
        looks.branches[1],
    ]);
    settings[10..16].copy_from_slice(&[
        whole_number(shared.trees.len() as u32),
        whole_number(MOST_TREES),
        whole_number((pieces.cards.len() * CARD_ROWS) as u32),
        whole_number(kinds.len() as u32),
        // Where the list of whole branches begins comes from `Lists`.
        0.0,
        whole_number(across as u32),
    ]);
    settings[16] = whole_number(u32::from(is_model));
    let outline_row = pieces.cards.len() * CARD_ROWS + pieces.wood.len() * 2;
    settings[17] = whole_number(outline_row as u32);
    settings[18] = whole_number(small_first as u32);
    settings[19] = whole_number(shared.groups.len() as u32);
    let twig_row = outline_row + outlines * GROUP_CORNERS as usize / 2;
    settings[22] = whole_number(twig_row as u32);
    settings[23] = whole_number(shared.kinds.len() as u32);
    settings[24..27].copy_from_slice(&looks.withered);
    let tuft_row = twig_row + kinds.iter().map(|kind| kind.twigs.len()).sum::<usize>() * 4;
    settings[28] = whole_number(tuft_row as u32);
    let all_tufts = || shared.trees.iter().flat_map(|tree| &tree.tufts);
    settings[29] = whole_number((tuft_row + all_tufts().count() * 4) as u32);
    let mut first_place = 0;
    let of_models = settings[36..].as_chunks_mut::<4>().0;
    for ((tree, model), number) in shared.trees.iter().zip(of_models).zip(models) {
        let count = tree.places.len() as u32;
        *model = [first_place, count, 0, *number as u32].map(whole_number);
        first_place += count;
    }
    settings
}

fn float_bytes(numbers: &[f32]) -> Vec<u8> {
    numbers.iter().copied().flat_map(f32::to_le_bytes).collect()
}

/// Which draw call is for a stage of a kind. Must match `draw_of` in choose_branches.wgsl.
fn call_of(kinds: usize, kind: usize, stage: usize) -> usize {
    stage * kinds + kind
}

/// The number of the first branch in this part of the chosen ones.
fn first_in(list: &Range<u64>) -> u32 {
    (list.start / ENTRY_BYTES) as u32
}

fn bytes_of(branches: Range<u32>) -> Range<u64> {
    u64::from(branches.start) * ENTRY_BYTES..u64::from(branches.end) * ENTRY_BYTES
}

impl Kind {
    /// The middle and radius of a ball around all of it.
    fn ball(&self) -> [f32; 4] {
        let mut low = [0.0f32; 3];
        let mut high = [0.0f32; 3];
        for card in self.groups.iter().chain(&self.sprays) {
            for [x, y] in [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]] {
                for axis in 0..3 {
                    let place = card[axis] + card[4 + axis] * x + card[8 + axis] * y;
                    low[axis] = low[axis].min(place);
                    high[axis] = high[axis].max(place);
                }
            }
        }
        // A bare one is only wood.
        for piece in &self.wood {
            for end in [&piece[..3], &piece[4..7]] {
                for axis in 0..3 {
                    low[axis] = low[axis].min(end[axis]);
                    high[axis] = high[axis].max(end[axis]);
                }
            }
        }
        let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
        let half = [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 2.0);
        let radius = half.iter().map(|part| part * part).sum::<f32>().sqrt();
        [middle[0], middle[1], middle[2], radius]
    }
}

/// How many of so many pictures go next to each other: 1, 2, 4 or 8.
fn across(pictures: usize) -> usize {
    let mut across = 1;
    while across < ACROSS && across * across < pictures {
        across *= 2;
    }
    across
}

/// Many small pictures on each image: a GPU may only have 256 layers.
fn sheets(pictures: &[Image], side: usize, across: usize) -> Vec<Image> {
    let wide = side * across;
    (pictures.chunks(across * across))
        .map(|pictures| {
            let mut sheet = vec![[0; 4]; wide * wide];
            for (number, picture) in pictures.iter().enumerate() {
                let corner = [number % across, number / across].map(|at| at * side);
                for (y, row) in picture.chunks(side).enumerate() {
                    let start = (corner[1] + y) * wide + corner[0];
                    sheet[start..start + side].copy_from_slice(row);
                }
            }
            sheet
        })
        .collect()
}

/// `parts` pictures are next to each other along each side.
fn images(images: &[Image], side: usize, parts: usize, cut_out: bool, pool: &Pool) -> Images {
    let slices: Vec<_> = images.iter().map(Vec::as_slice).collect();
    // As long as a picture can be halved, and is a block of 4 pixels or about one.
    let part = side / parts;
    let levels = (part.trailing_zeros() + 1).min(part.ilog2());
    let cards = Some(Cards::Large);
    Images::new(&slices, [side; 2], levels, cut_out, cards, pool)
}

/// What the lists of near trees are made of.
pub(crate) struct NearTrees<'a> {
    /// For the camera, and for every map of shadows.
    pub views: &'a [wgpu::Buffer; EYES],
    pub forests: &'a [wgpu::Buffer; EYES],
    pub trees: &'a wgpu::Buffer,
    pub draws: &'a wgpu::Buffer,
    pub chosen: &'a wgpu::Buffer,
}

/// The branches of a tree on the GPU.
pub(crate) struct PlantedBranches {
    /// In the order of `BranchData::buffers`.
    buffers: [wgpu::Buffer; 4],
    /// For the camera, and for shadows.
    settings: [wgpu::Buffer; 2],
    draws: wgpu::Buffer,
    /// What `draws` are before branches are counted.
    empty_draws: wgpu::Buffer,
    chosen: wgpu::Buffer,
    dispatch: wgpu::Buffer,
    count_group: wgpu::BindGroup,
    pack_group: wgpu::BindGroup,
    fill_group: wgpu::BindGroup,
    choose_groups: [wgpu::BindGroup; EYES],
    /// For the camera, if some are hidden.
    rest_group: wgpu::BindGroup,
    draw_groups: [wgpu::BindGroup; 2],
    lists: Lists,
    /// Whether there is anything to draw, for every stage of every kind.
    has_any: Vec<[bool; STAGES]>,
    /// What the settings on the GPU were made for. Sending them takes longer than making them.
    sent: Cell<Option<Sent>>,
}

impl PlantedBranches {
    pub fn buffers(&self) -> impl Iterator<Item = wgpu::Buffer> {
        self.buffers.iter().cloned()
    }

    /// Call every frame before `choose`.
    pub fn start(
        &self,
        queue: &wgpu::Queue,
        data: &BranchData,
        change: BranchChange,
        pixels_per_metre: f32,
        damp: f32,
        high: [f32; 2],
    ) {
        // Most frames, and the other eyes of this one, want the same.
        let wanted = Some((change, pixels_per_metre, damp, high));
        if self.sent.replace(wanted) == wanted {
            return;
        }
        // Shadows only come from whole branches: they are never groups of twigs, and tufts
        // would hardly change them.
        let whole = BranchChange {
            groups: [0.0; 2],
            ..change
        };
        for (buffer, (change, damp)) in self.settings.iter().zip([(change, damp), (whole, -1.0)]) {
            let settings = data.settings(change, pixels_per_metre, damp, high, &self.lists);
            queue.write_buffer(buffer, 0, &settings);
        }
        for model in 0..self.lists.tufts.len() {
            let indices = data.tufts_on(model, damp) as u32 * 6;
            queue.write_buffer(
                &self.empty_draws,
                self.tuft_call(model),
                &indices.to_le_bytes(),
            );
        }
    }

    /// Forgets which branches were chosen for another eye.
    pub fn reset(&self, encoder: &mut wgpu::CommandEncoder) {
        let bytes = self.empty_draws.size();
        encoder.copy_buffer_to_buffer(&self.empty_draws, 0, &self.draws, 0, bytes);
    }

    /// What a draw call for this list reads.
    fn list(&self, list: &Range<u64>) -> wgpu::BufferSlice<'_> {
        if self.lists.pool > 0 {
            self.chosen.slice(..)
        } else {
            self.chosen.slice(list.clone())
        }
    }

    /// Where the draw call for the tufts of a model is.
    fn tuft_call(&self, model: usize) -> u64 {
        ((self.has_any.len() * STAGES + 1 + model) * DRAW_BYTES) as u64
    }

    fn draw_whole(&self, pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline) {
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.list(&self.lists.whole));
        let call = self.has_any.len() * STAGES * DRAW_BYTES;
        pass.draw_indexed_indirect(&self.draws, call as u64);
    }
}

pub(crate) struct Branches {
    count: wgpu::ComputePipeline,
    pack: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
    /// For every branch in view, and for those that aren't hidden.
    choose: [wgpu::ComputePipeline; 2],
    /// Small cards, groups, wood of twigs, sprays, the branch itself, and whole branches.
    draw: [wgpu::RenderPipeline; STAGES + 1],
    tufts: wgpu::RenderPipeline,
    /// Whole branches for shadows.
    depth: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Branches {
    /// `trees` is the layout of what drawing trees needs.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        trees: &wgpu::BindGroupLayout,
        shadows: &wgpu::BindGroupLayout,
    ) -> Self {
        let module = |label, code: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            })
        };
        let choose = module(
            "choose branches",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("nothing_hidden.wgsl"),
                include_str!("branch_data.wgsl"),
                include_str!("choose_branches.wgsl")
            ),
        );
        let choose_rest = module(
            "choose branches that aren't hidden",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("furthest_data.wgsl"),
                include_str!("hidden.wgsl"),
                include_str!("branch_data.wgsl"),
                include_str!("choose_branches.wgsl")
            ),
        );
        let shader = module(
            "branches",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("shadows.wgsl"),
                include_str!("ground.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("trees.wgsl"),
                include_str!("branch_data.wgsl"),
                include_str!("branches.wgsl")
            ),
        );
        let compute = |module, name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let layout = layout(device);
        let all = [Some(trees), Some(&layout), Some(shadows)];
        let targets = [Some(format.into())];
        let pipeline = |vertex, fragment, has_color: bool| {
            let used = if has_color { &all } else { &all[..2] };
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("branches"),
                bind_group_layouts: used,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: ENTRY_BYTES,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Uint32x2],
                    })],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    // Nearer things have the larger depth: see `NEAR`.
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: if has_color { &targets } else { &[] },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            count: compute(&choose, "count_trees"),
            pack: compute(&choose, "pack_lists"),
            fill: compute(&choose, "fill_lists"),
            choose: [&choose, &choose_rest].map(|module| compute(module, "choose_branches")),
            draw: [
                pipeline("small_vertex", "small_fragment", true),
                pipeline("group_vertex", "group_fragment", true),
                pipeline("wood_vertex", "twig_wood_fragment", true),
                pipeline("spray_vertex", "spray_fragment", true),
                pipeline("wood_vertex", "wood_fragment", true),
                pipeline("whole_vertex", "whole_fragment", true),
            ],
            tufts: pipeline("tuft_vertex", "tuft_fragment", true),
            depth: pipeline("whole_vertex", "whole_depth", false),
            layout,
        }
    }

    /// Makes room for branches. `pictures` are in the order of `BranchData::images`, and
    /// `shapes` the first buffers of another forest with the same branches.
    pub fn plant(
        &self,
        device: &wgpu::Device,
        data: &BranchData,
        near: NearTrees,
        pictures: &[wgpu::TextureView],
        shapes: Option<[wgpu::Buffer; SHARED_BUFFERS]>,
    ) -> PlantedBranches {
        let buffer = |label, bytes: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let indirect = storage | wgpu::BufferUsages::INDIRECT;
        let sizes = data.buffers().map(|contents| contents.len() as u64);
        let [rows, indices, places] = shapes.unwrap_or_else(|| {
            [
                buffer("branch cards", sizes[0], storage),
                buffer("branch triangles", sizes[1], wgpu::BufferUsages::INDEX),
                buffer("branch places", sizes[2], storage),
            ]
        });
        let kinds = buffer("branch kinds", sizes[3], storage);
        let settings: [_; 2] = std::array::from_fn(|_| {
            buffer(
                "branch settings",
                SETTINGS_BYTES as u64,
                wgpu::BufferUsages::UNIFORM,
            )
        });
        // One call for many kinds is much less work for the CPU, but not every GPU lets a call
        // that it wrote itself begin in the middle of a buffer.
        let has_pool = (device.features()).contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        let has_any = data.has_any();
        assert!(
            has_any.len() * STAGES <= MOST_CALLS,
            "too many kinds of branches"
        );
        let lists = data.lists(has_pool);
        let empty_draws = data.draws(&lists);
        let draws = buffer("branch draw calls", empty_draws.len() as u64, indirect);
        let empty_draws = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("no branches"),
            contents: &empty_draws,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        });
        let chosen = buffer(
            "chosen branches",
            lists.unsorted.end,
            storage | wgpu::BufferUsages::VERTEX,
        );
        let dispatch = buffer("near trees with branches", 36, indirect);
        let directions = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("directions"),
            contents: &data.shapes.directions,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let draw_groups = settings.each_ref().map(|settings| {
            let buffers = [settings, &rows, &places, &kinds].map(wgpu::Buffer::as_entire_binding);
            let pictures = pictures.iter().map(wgpu::BindingResource::TextureView);
            let entries: Vec<_> = (buffers.into_iter().chain(pictures).enumerate())
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource,
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("branches"),
                layout: &self.layout,
                entries: &entries,
            })
        });
        let choose_group = |pipeline, eye: usize| {
            buffers_group(
                device,
                pipeline,
                &[
                    (0, &near.views[eye]),
                    (1, &near.forests[eye]),
                    (2, near.trees),
                    (3, near.chosen),
                    (4, near.draws),
                    (5, &settings[eye.min(1)]),
                    (6, &places),
                    (7, &kinds),
                    (8, &draws),
                    (9, &chosen),
                    (11, &directions),
                    (12, &rows),
                ],
            )
        };
        PlantedBranches {
            count_group: buffers_group(
                device,
                &self.count,
                &[(4, near.draws), (5, &settings[0]), (10, &dispatch)],
            ),
            pack_group: buffers_group(
                device,
                &self.pack,
                &[(5, &settings[0]), (8, &draws), (10, &dispatch)],
            ),
            fill_group: buffers_group(
                device,
                &self.fill,
                &[(5, &settings[0]), (8, &draws), (9, &chosen)],
            ),
            choose_groups: std::array::from_fn(|eye| choose_group(&self.choose[0], eye)),
            rest_group: choose_group(&self.choose[1], 0),
            draw_groups,
            buffers: [rows, indices, places, kinds],
            settings,
            draws,
            empty_draws,
            chosen,
            dispatch,
            lists,
            has_any,
            sent: Cell::new(None),
        }
    }

    /// The pipeline that looks for hidden branches.
    pub fn rest(&self) -> &wgpu::ComputePipeline {
        &self.choose[1]
    }

    /// Call after the near trees have been chosen for the same eye in the same pass.
    pub fn choose(
        &self,
        pass: &mut wgpu::ComputePass,
        planted: &PlantedBranches,
        eye: usize,
        turn: Turn,
    ) {
        pass.set_pipeline(&self.count);
        pass.set_bind_group(0, &planted.count_group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        let visit = |pass: &mut wgpu::ComputePass, dispatch| {
            if let Turn::Rest([_, _, hidden]) = turn {
                pass.set_pipeline(&self.choose[1]);
                pass.set_bind_group(0, &planted.rest_group, &[]);
                pass.set_bind_group(1, hidden, &[]);
            } else {
                pass.set_pipeline(&self.choose[0]);
                pass.set_bind_group(0, &planted.choose_groups[eye], &[]);
            }
            pass.dispatch_workgroups_indirect(&planted.dispatch, dispatch);
        };
        visit(pass, 0);
        // Shadows only need whole branches. Checking whether all of those fit would take 0.03 ms
        // for each map, and the densest stand needs a third of `WHOLE_POOL`.
        if planted.lists.pool == 0 || eye > 0 {
            return;
        }
        let pack = |pass: &mut wgpu::ComputePass| {
            pass.set_pipeline(&self.pack);
            pass.set_bind_group(0, &planted.pack_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        };
        pack(pass);
        // Only does something if there was too little room: see `pack_lists`.
        visit(pass, 12);
        pack(pass);
        pass.set_pipeline(&self.fill);
        pass.set_bind_group(0, &planted.fill_group, &[]);
        pass.dispatch_workgroups_indirect(&planted.dispatch, 24);
    }

    /// Call with what drawing trees needs in bind group 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, planted: &PlantedBranches) {
        pass.set_bind_group(1, &planted.draw_groups[0], &[]);
        pass.set_index_buffer(planted.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
        let kinds = planted.has_any.len();
        // The nearest level first, because it hides the others.
        for (stage, pipeline) in self.draw[..STAGES].iter().enumerate() {
            pass.set_pipeline(pipeline);
            if planted.lists.pool > 0 {
                pass.set_vertex_buffer(0, planted.chosen.slice(..));
                // Only branches have some of the stages, and only twigs the others.
                let has_any = |kind: &usize| planted.has_any[*kind][stage];
                let first = (0..kinds).find(has_any).unwrap_or(kinds);
                let end = (first..kinds)
                    .rev()
                    .find(has_any)
                    .map_or(first, |last| last + 1);
                if first < end {
                    let call = (call_of(kinds, first, stage) * DRAW_BYTES) as u64;
                    pass.multi_draw_indexed_indirect(&planted.draws, call, (end - first) as u32);
                }
                continue;
            }
            for (kind, lists) in planted.lists.kinds.iter().enumerate() {
                let list = &lists[LIST_OF[stage]];
                if !list.is_empty() && planted.has_any[kind][stage] {
                    pass.set_vertex_buffer(0, planted.chosen.slice(list.clone()));
                    let call = call_of(kinds, kind, stage) * DRAW_BYTES;
                    pass.draw_indexed_indirect(&planted.draws, call as u64);
                }
            }
        }
        pass.set_pipeline(&self.tufts);
        if planted.lists.pool > 0 {
            let models = planted.lists.tufts.len() as u32;
            pass.set_vertex_buffer(0, planted.chosen.slice(..));
            pass.multi_draw_indexed_indirect(&planted.draws, planted.tuft_call(0), models);
            planted.draw_whole(pass, &self.draw[STAGES]);
            return;
        }
        for (model, list) in planted.lists.tufts.iter().enumerate() {
            if !list.is_empty() {
                pass.set_vertex_buffer(0, planted.list(list));
                pass.draw_indexed_indirect(&planted.draws, planted.tuft_call(model));
            }
        }
        planted.draw_whole(pass, &self.draw[STAGES]);
    }

    /// Draws only depths, for shadows. Call with what drawing trees needs in bind group 0.
    pub fn draw_depths(&self, pass: &mut wgpu::RenderPass, planted: &PlantedBranches) {
        pass.set_bind_group(1, &planted.draw_groups[1], &[]);
        pass.set_index_buffer(planted.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
        planted.draw_whole(pass, &self.depth);
    }
}
/// What the shaders in branches.wgsl can read, in the order of their bindings.
fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let images = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let storage = buffer(wgpu::BufferBindingType::Storage { read_only: true });
    let uniform = buffer(wgpu::BufferBindingType::Uniform);
    let types = [
        uniform, storage, storage, storage, images, images, images, images, images, images,
    ];
    let entries: Vec<_> = (types.into_iter().enumerate())
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("branches"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch_file::{DIRECTIONS, MOST_REACHES, Tuft, Twig, TwigPlace, tests::file};
    use crate::tests::constant;

    fn data(trees: u32) -> BranchData {
        let tree = BranchedTrees::read(&file()).unwrap();
        BranchData::new(&tree, &[0], &[trees], &[], 0, jobs::background())
    }

    fn whole_numbers(bytes: &[u8]) -> Vec<u32> {
        let words = bytes.as_chunks().0;
        words.iter().copied().map(u32::from_le_bytes).collect()
    }

    #[test]
    fn draw_calls_cover_their_own_cards() {
        let data = data(5);
        let draws = whole_numbers(&data.draws(&data.lists(false)));
        let draws: Vec<_> = draws
            .chunks(5)
            .take(7)
            .map(|draw| [draw[0], draw[1], draw[2]])
            .collect();
        // One small card, two groups, three cards for the whole branch, and one piece
        // of wood after all cards.
        // Groups have triangles of their own after those.
        let wood = [WOOD_SIDES * 6, 0, 6 * 6];
        let nothing = |start: u32| [0, 0, start];
        let after = 36 + WOOD_SIDES * 6;
        assert_eq!(
            draws,
            [
                [6, 0, 0],
                [12, 0, after],
                nothing(after),
                nothing(after + 12),
                wood,
                [CARDS as u32 * 6, 0, 0],
                // No tufts.
                nothing(after),
            ]
        );
        let indices = whole_numbers(&data.shapes.indices);
        let groups = &indices[after as usize..];
        assert_eq!(groups.len(), 12);
        // Rows of a card begin at a corner's number without its last two bits, and
        // those of a group without three.
        assert_eq!(indices[6..12], [4, 5, 6, 5, 7, 6]);
        assert_eq!(groups[..6], [8, 9, 11, 9, 10, 11]);
        let last = indices[36..after as usize].iter().max();
        assert_eq!(last, Some(&(WOOD_SIDES * 2 - 1)));
        // Three outlines come last, and a row for how damp each tree stands.
        assert_eq!(data.shapes.rows.len(), (6 * CARD_ROWS + 2 + 3 * 4 + 1) * 16);
    }

    #[test]
    fn draw_calls_stay_inside_their_buffers() {
        // Release builds have nothing else that checks this.
        for (trees, has_pool) in [(5, false), (5, true), (100_000, true)] {
            let data = data(trees);
            let lists = data.lists(has_pool);
            let draws = whole_numbers(&data.draws(&lists));
            let indices = data.shapes.indices.len() as u32 / 4;
            let calls = data.rooms.len() * STAGES + 1 + data.trees.len();
            for draw in draws.chunks(5).take(calls) {
                assert!(draw[2] + draw[0] <= indices, "{draw:?}");
                // The GPU counts them.
                assert_eq!(draw[1], 0);
                assert!(has_pool || draw[4] == 0);
            }
            for (model, tufts) in data.shapes.tufts.iter().enumerate() {
                let first = draws[(data.rooms.len() * STAGES + 1 + model) * 5 + 2];
                assert!(first + tufts.len() as u32 * 6 <= indices);
            }
            // Lists follow each other, so the shader's `whole_room` is what lies between them.
            assert_eq!(lists.whole.end, lists.tufts[0].start);
            for pair in lists.tufts.windows(2) {
                assert_eq!(pair[0].end, pair[1].start);
            }
            assert_eq!(lists.tufts.last().unwrap().end, lists.unsorted.start);
        }
    }

    #[test]
    fn groups_only_cover_what_is_in_their_picture() {
        let mut tree = BranchedTrees::read(&file()).unwrap();
        // Both groups have this one. Only its left half has something.
        for (index, pixel) in tree.groups[2].iter_mut().enumerate() {
            pixel[3] = if index % 8 < 4 { 255 } else { 0 };
        }
        let data = BranchData::new(&tree, &[0], &[1], &[], 5, jobs::background());
        let settings = data.settings.map(f32::to_bits);
        let start = settings[17] as usize * 16 + 2 * GROUP_CORNERS as usize * 8;
        let corners = data.shapes.rows[start..][..4 * 8].as_chunks().0;
        let corners: Vec<_> = corners
            .iter()
            .map(|part| f32::from_le_bytes(*part))
            .collect();
        let (x, y): (Vec<_>, Vec<_>) = corners.chunks(2).map(|at| (at[0], at[1])).unzip();
        assert_eq!(x.iter().copied().fold(0.0, f32::max), 0.5);
        assert_eq!(y.iter().copied().fold(0.0, f32::max), 1.0);
        assert_eq!(settings[18], 5);
    }

    #[test]
    fn every_branch_has_room_in_every_list() {
        // Two branches on each tree.
        let data = data(5);
        let room = 5 * 2 * ENTRY_BYTES;
        let lists = data.lists(false);
        assert_eq!(
            lists.kinds,
            [[0, 1, 2, 3].map(|list| room * list..room * (list + 1))]
        );
        assert_eq!(lists.whole, room * 4..room * 5);
        let many = super::tests::data(100_000);
        let whole = u64::from(MOST_TREES) * 2 * ENTRY_BYTES;
        assert_eq!(many.lists(false).whole.end, whole * 5);
        // With a pool, more trees or kinds only need room for whole branches.
        let lists = many.lists(true);
        let [pool, most] = [POOL, WHOLE_POOL].map(|room| u64::from(room) * ENTRY_BYTES);
        assert_eq!(
            lists.whole.end - lists.whole.start,
            most.min(200_000 * ENTRY_BYTES)
        );
        assert_eq!(lists.unsorted.end - lists.unsorted.start, pool * 2);
        assert_eq!((lists.pool, lists.kinds.len()), (POOL, 0));
        // Few trees never need all of that.
        assert_eq!(data.lists(true).whole, pool..pool + room);
        assert_eq!(many.kinds.len(), KIND_BYTES);
        assert_eq!(many.shapes.places.len(), 2 * 64);
        assert_eq!(many.shapes.directions.len(), DIRECTIONS * 16);
    }

    #[test]
    fn trees_only_make_room_for_their_own_branches() {
        let mut shared = BranchedTrees::read(&file()).unwrap();
        // The second tree has one place and another kind.
        let mut second = shared.trees[0].clone();
        second.places.truncate(1);
        second.places[0].kind = 1;
        second.places[0].brown = [0.5, 0.25];
        shared.trees.push(second);
        shared.kinds.push(shared.kinds[0].clone());
        let data = BranchData::new(
            &shared,
            &[2, 1],
            &[7, 100_000, 3],
            &[],
            0,
            jobs::background(),
        );
        let lists = data.lists(false);
        let rooms = lists
            .kinds
            .iter()
            .map(|lists| lists[0].end - lists[0].start);
        let rooms: Vec<_> = rooms.map(|bytes| bytes / ENTRY_BYTES).collect();
        assert_eq!(rooms, [2 * 3, u64::from(MOST_TREES)]);
        let whole = (lists.whole.end - lists.whole.start) / ENTRY_BYTES;
        assert_eq!(whole, 2 * 3 + u64::from(MOST_TREES));
        let settings = |lists: &Lists| -> Vec<u32> {
            whole_numbers(&data.settings(data.change(), 1.0, 0.5, [0.0, 1.0], lists))
        };
        let places = settings(&lists);
        assert_eq!(places[30], 0);
        assert_eq!(places[14], 4120);
        assert_eq!(places[36..44], [0, 2, 5150, 2, 2, 1, 5153, 1]);
        let places = settings(&data.lists(true));
        assert_eq!([places[14], places[30]], [POOL; 2]);
        let whole = 2 * 3 + 100_000;
        assert_eq!(
            [places[38], places[42]],
            [whole, whole + 3].map(|at| POOL + at)
        );
        assert_eq!(places[31], POOL + whole + 3 + MOST_TREES);
        let last = whole_numbers(&data.shapes.places[2 * 64 + 48..]);
        assert_eq!(last, [1, 0.5f32.to_bits(), 0.25f32.to_bits(), 0]);
    }

    #[test]
    fn only_tufts_for_the_dampest_tree_get_drawn() {
        let mut shared = BranchedTrees::read(&file()).unwrap();
        let tuft = |from| Tuft {
            from,
            ..Tuft::default()
        };
        shared.trees[0].tufts = [0.1, 0.3, 0.3, 0.8].map(tuft).to_vec();
        let mut second = shared.trees[0].clone();
        second.tufts.truncate(1);
        shared.trees.push(second);
        // Of three trees, one stands damper than the forest and one drier.
        let own = [(0, -0.2), (1, 0.0), (0, 0.25)].map(|(model, damper)| {
            let crowded = 0.5;
            (model, Standing { damper, crowded })
        });
        let data = BranchData::new(&shared, &[0, 1], &[2, 1], &own, 0, jobs::background());
        let drawn = |damp| [0, 1].map(|model| data.tufts_on(model, damp));
        // In the driest forest there are none on the damper one either.
        assert_eq!(drawn(0.0), [0, 0]);
        assert_eq!(drawn(0.25), [3, 1]);
        assert_eq!(drawn(0.55), [4, 1]);
        assert_eq!(drawn(1.0), [4, 1]);
        assert_eq!(drawn(-1.0), [0, 0]);
        // Each model has its own list, after those of the branches.
        let lists = data.lists(true);
        let rooms: Vec<_> = lists
            .tufts
            .iter()
            .map(|list| list.end - list.start)
            .collect();
        assert_eq!(rooms, [2 * ENTRY_BYTES, ENTRY_BYTES]);
        assert_eq!(lists.tufts[0].start, lists.whole.end);
        // How each tree stands comes last, in a whole row.
        let settings = data.settings.map(f32::to_bits);
        assert_eq!(settings[29], settings[28] + 5 * 4);
        assert_eq!(data.shapes.rows.len(), (settings[29] as usize + 1) * 16);
        let last = whole_numbers(&data.shapes.rows[settings[29] as usize * 16..]);
        let damper = last
            .iter()
            .map(|own| f32::from(*own as u16 as i16) / 32767.0);
        for (found, right) in damper.zip([-0.2, 0.0, 0.25, 0.0]) {
            assert!((found - right).abs() < 1e-4);
        }
        assert_eq!([last[0] >> 16, last[2] >> 16, last[3]], [16384, 16384, 0]);
    }

    #[test]
    fn twigs_are_kinds_of_their_own_after_the_branches() {
        let mut tree = BranchedTrees::read(&file()).unwrap();
        let count = tree.groups.len();
        tree.sprays = vec![vec![[0, 0, 0, 255]; 64]];
        tree.twigs = vec![Twig {
            small: std::mem::take(&mut tree.kinds[0].small),
            groups: std::mem::take(&mut tree.kinds[0].groups),
            wood: vec![[0.5; 8]; 2],
        }];
        let kind = &mut tree.kinds[0];
        kind.sprays = vec![[0.0; 16]];
        let place = TwigPlace {
            twig: 0,
            at: [0.25; 4],
            along: [1.0, 0.0, 0.0, 0.5],
            side: [0.0, 0.0, 1.0, 0.01],
        };
        kind.twigs = vec![place; 3];
        let data = BranchData::new(&tree, &[0], &[1], &[], 0, jobs::background());
        let [branch, twig] = [
            [false, false, false, true, true],
            [true, true, true, false, false],
        ];
        assert_eq!(data.has_any(), [branch, twig]);
        // With a pool, a draw call says where its list begins. The GPU finds places for the
        // first ten.
        let [fixed, lists] = [false, true].map(|has_pool| data.lists(has_pool));
        let firsts = |lists: &Lists| {
            let draws = whole_numbers(&data.draws(lists));
            draws.chunks(5).map(|draw| draw[4]).collect::<Vec<_>>()
        };
        assert_eq!(firsts(&fixed)[..12 + RINGS * 2], [0; 12 + RINGS * 2]);
        assert_eq!(firsts(&lists)[..10], [0; 10]);
        assert_eq!(
            firsts(&lists)[10..12],
            [&lists.whole, &lists.tufts[0]].map(first_in)
        );
        let draws = whole_numbers(&data.draws(&lists));
        // At first, details may be at any distance.
        let any = 1e9f32.to_bits();
        assert_eq!(draws[draws.len() - 5..], [0, 0, any, 0, any]);
        let counts: Vec<_> = draws.chunks(5).map(|draw| draw[0]).take(12).collect();
        let wood = WOOD_SIDES * 6;
        assert_eq!(
            counts,
            [0, 6, 0, 12, 0, wood * 2, 6, 0, wood, 0, CARDS as u32 * 6, 0]
        );
        let settings = data.settings.map(f32::to_bits);
        assert_eq!(settings[19] as usize, count);
        assert_eq!([settings[13], settings[23]], [2, 1]);
        // Their places are the last rows but one.
        let start = settings[22] as usize * 16;
        let rows = data.shapes.rows[start..data.shapes.rows.len() - 16]
            .as_chunks()
            .0;
        let rows: Vec<_> = rows.iter().map(|part| f32::from_le_bytes(*part)).collect();
        assert_eq!(rows.len(), 3 * 16);
        assert_eq!(rows[..8], [0.25, 0.25, 0.25, 0.25, 1.0, 0.0, 0.0, 0.5]);
        // The first kind has all three.
        assert_eq!(whole_numbers(&data.kinds[48..56]), [0, 3]);
        assert_eq!(whole_numbers(&data.kinds[KIND_BYTES + 48..][..8]), [3, 0]);
        // Trees without sprays keep their groups.
        let far = |data: &BranchData| {
            let bytes = data.settings(data.change(), 1.0, 0.5, [0.0, 1.0], &data.lists(true));
            f32::from_le_bytes(bytes.as_chunks().0[20])
        };
        assert_eq!(far(&data), data.shapes.change.sprays[0]);
        assert!(far(&super::tests::data(1)) > 1e6);
    }

    /// Must match `packed` in branch_data.wgsl.
    #[test]
    fn a_chosen_twig_fits_into_two_numbers() {
        const { assert!(crate::forest::MAX_TREES <= 1 << 22) };
    }

    #[test]
    fn fewer_pixels_that_may_appear_make_branches_change_further_away() {
        let data = data(1);
        let scale = |pixels| {
            let change = BranchChange {
                pixels,
                ..data.change()
            };
            let bytes = data.settings(change, 1000.0, 0.5, [0.0, 1.0], &data.lists(true));
            f32::from_le_bytes(bytes.as_chunks().0[0])
        };
        assert_eq!(scale(500.0), 2000.0);
        let bytes = data.settings(data.change(), 1000.0, 0.5, [0.0, 1.0], &data.lists(true));
        assert_eq!(bytes.as_chunks().0[32], data.change().crowded.to_le_bytes());
        // The distance is the root of this.
        assert_eq!(scale(125.0), 8000.0);
    }

    #[test]
    fn few_pictures_take_little_room() {
        assert_eq!([1, 3, 4, 5, 64, 100].map(across), [1, 2, 2, 4, 8, 8]);
        let pictures: Vec<Image> = (0..3).map(|number| vec![[number; 4]; 4]).collect();
        let sheets = sheets(&pictures, 2, 2);
        assert_eq!(sheets.len(), 1);
        assert_eq!([0, 2, 8, 10].map(|at| sheets[0][at][0]), [0, 1, 2, 0]);
    }

    #[test]
    fn a_ball_holds_the_whole_branch() {
        let mut kind = crate::branch_file::Kind::default();
        let mut card = [0.0; 16];
        card[4] = 2.0;
        card[10] = -1.0;
        kind.groups.push(card);
        assert_eq!(kind.ball(), [1.0, 0.0, -0.5, 1.25f32.sqrt()]);
        // Bare ones are wood, and others may only have pictures of twigs.
        let sprays = Kind {
            sprays: std::mem::take(&mut kind.groups),
            ..Kind::default()
        };
        assert_eq!(sprays.ball(), [1.0, 0.0, -0.5, 1.25f32.sqrt()]);
        kind.wood.push([0.0, 0.0, 0.0, 0.1, 4.0, 0.0, 0.0, 0.0]);
        assert_eq!(kind.ball(), [2.0, 0.0, 0.0, 2.0]);
    }

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let [data, choose, draw] = [
            include_str!("branch_data.wgsl"),
            include_str!("choose_branches.wgsl"),
            include_str!("branches.wgsl"),
        ];
        assert_eq!(constant(data, "STAGES"), STAGES as f32);
        assert_eq!(constant(choose, "RINGS"), RINGS as f32);
        assert_eq!(constant(choose, "MOST_CALLS"), MOST_CALLS as f32);
        assert_eq!(constant(choose, "MOST_TUFTS"), MOST_TREES as f32);
        assert_eq!(constant(draw, "GROUP_CORNERS"), GROUP_CORNERS as f32);
        assert_eq!(constant(draw, "WOOD_SIDES"), WOOD_SIDES as f32);
        // Rings are counted twice.
        for name in ["rings", "sums"] {
            let array = format!("var<workgroup> {name}: array<u32, {}>;", RINGS * 2);
            assert!(choose.contains(&array), "{array}");
        }
    }

    #[test]
    fn the_shaders_have_as_many_directions_and_trees() {
        let choose = include_str!("choose_branches.wgsl");
        assert!(choose.contains(&format!("directions: array<vec4f, {DIRECTIONS}>;")));
        assert!(choose.contains(&format!("i < {DIRECTIONS}; i++")));
        // Four numbers fit into a row.
        for (name, row, count) in [
            ("lacks", "vec4f", DIRECTIONS.div_ceil(4)),
            ("reach", "vec4f", MOST_REACHES.div_ceil(2)),
            ("places", "vec4u", MOST_SHARING),
        ] {
            let array = format!("    {name}: array<{row}, {count}>,");
            assert!(include_str!("branch_data.wgsl").contains(&array), "{array}");
        }
    }
}
