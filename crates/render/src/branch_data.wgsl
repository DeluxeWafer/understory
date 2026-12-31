// What choosing and drawing shared branches have in common. shared.wgsl and
// tree_data.wgsl go before this file. Must match branches.rs.

struct BranchSettings {
    // The height in pixels of 1 m at 1 m away, in a picture 1080 pixels tall, squared
    // and divided by how many pixels may appear at once.
    scale: f32,
    // Closer than this many metres a branch is always groups, and further away than
    // the second number never.
    least: f32,
    most: f32,
    // Over which part of the distance it fades.
    fade: f32,
    // How solid and how bright groups are, and whole branches.
    groups: vec2f,
    whole: vec2f,
    // Small cards change to groups between these distances from the camera.
    small: vec2f,
    // How many models of trees there are, and at most how many trees of each have branches.
    models: u32,
    trees: u32,
    // Where the pieces of wood begin in `rows`.
    wood_row: u32,
    // With all twigs, which are like more kinds.
    kinds: u32,
    // Where the list of whole branches begins.
    whole_first: u32,
    // How many pictures of groups are next to each other on one image.
    across: u32,
    // 1 for a model of the forest, whose light and bark follow the rules of its mesh, and
    // 0 for a tree from the lab.
    is_model: u32,
    // Where the outlines of the pictures of groups begin.
    outline_row: u32,
    // The first picture of small cards among the materials. Every kind adds its own.
    small_first: u32,
    // How many pictures of groups there are. The outlines of sprays are after theirs.
    group_pictures: u32,
    // Groups change to sprays between these distances.
    sprays: vec2f,
    // Where the places of twigs begin in `rows`: 4 for each.
    twig_row: u32,
    // Which of the kinds is the first twig.
    first_twig: u32,
    // What the colour of dying needles is multiplied with, before it gets squared.
    withered: vec3f,
    // How damp the place is, from 0 to 1, for the tufts on the trees. Below 0 for none.
    tufts: f32,
    // Where they begin in `rows`: 4 for each. Then a number for every tree, 4 in each row,
    // of how it stands: see `standing`. 0 without those.
    tuft_row: u32,
    own_row: u32,
    // How many entries all lists of close branches have room for together. 0 if every list has
    // a fixed place instead: see `Kind.lists`.
    pool: u32,
    // Where the list of the same without any order begins: 2 for each. See `pack_lists`.
    unsorted: u32,
    // Where trees stand as crowded as they get, branches are never groups further away.
    crowded: f32,
    // How many metres above the sea those tufts begin that need height, and where all of them
    // grow.
    high: vec2f,
    // For every model with branches the first of its places, how many it has, where its list of
    // trees with tufts begins, and its number among all models of the forest.
    places: array<vec4u, 16>,
}

// A branch that many places share. It grows along x, with y up.
struct Kind {
    // Where it ends, and how long it is.
    tip: vec4f,
    // Around all of it: the middle and the radius.
    ball: vec4f,
    // Without a pool: where its lists of branches to draw begin, and how long each is. See
    // `LISTS` in branches.rs.
    lists: vec2u,
    // The first of its rows for a whole branch, and how many cards that is.
    card_row: u32,
    cards: u32,
    // The number of its first place for a twig, and how many it has.
    twigs: vec2u,
    // The number of its bark among the materials, and of its first picture of small cards.
    bark: u32,
    small: u32,
    // The colour of its wood.
    wood: vec3f,
    // How much more small cards go from dark to light.
    uneven: f32,
    // How far small cards reach to the left and right, for two of them each.
    reach: array<vec4f, 3>,
    // Square metres that whole branches don't show, from 49 directions.
    lacks: array<vec4f, 13>,
}

// Where a branch is on the tree. The third axis is up from it.
struct Place {
    at: vec3f,
    size: f32,
    along: vec3f,
    // Where it begins, and at its tip.
    light_in: f32,
    side: vec3f,
    light_out: f32,
    kind: u32,
    // Which part of its needles is dying, near the trunk and from 0.6 of it on.
    brown_in: f32,
    brown_out: f32,
}

// Where a twig is on a branch. The third axis is up from it.
struct Twig {
    at: vec3f,
    size: f32,
    along: vec3f,
    // What to multiply its colour with.
    bright: f32,
    side: vec3f,
    // How thick its wood is at most.
    thick: f32,
}

// A branch that was chosen, and maybe one twig of it: its tree, its place, 0 or the number
// of the twig's place and 1 more, and which part of it is drawn as twigs. A tree needs 22
// bits: see MAX_TREES in forest.rs.
struct Entry {
    tree: u32,
    place: u32,
    twig: u32,
    share: f32,
}

fn packed(entry: Entry) -> vec2u {
    return vec2u(entry.tree | u32(round(entry.share * 1023.0)) << 22, entry.place | entry.twig << 16);
}

fn unpacked(entry: vec2u) -> Entry {
    return Entry(entry.x & 0x3FFFFFu, entry.y & 0xFFFFu, entry.y >> 16, f32(entry.x >> 22) / 1023.0);
}

// Metres. No tuft is drawn from further away.
const TUFTS_END = 90.0;

fn turn_on_twig(twig: Twig, v: vec3f) -> vec3f {
    return twig.along * v.x + cross(twig.side, twig.along) * v.y + twig.side * v.z;
}

// From a place on the twig to one on the branch.
fn on_twig(twig: Twig, v: vec3f) -> vec3f {
    return twig.at + turn_on_twig(twig, v) * twig.size;
}

const STAGES = 5u;

fn place_up(place: Place) -> vec3f {
    return cross(place.side, place.along);
}

fn turn_on_branch(place: Place, v: vec3f) -> vec3f {
    return place.along * v.x + place_up(place) * v.y + place.side * v.z;
}

// From a place on the branch to one on the tree.
fn on_tree(place: Place, v: vec3f) -> vec3f {
    return place.at + turn_on_branch(place, v) * place.size;
}
