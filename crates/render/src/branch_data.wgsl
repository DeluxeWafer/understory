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
    // Its colour.
    wood: vec3f,
    // How much more small cards go from dark to light.
    uneven: f32,
    // Small cards change to groups between these distances from the camera.
    small: vec2f,
    // How many branches a tree has, and how many trees there is room for.
    places: u32,
    trees: u32,
    // Where the pieces of wood begin in `rows`.
    wood_row: u32,
    kinds: u32,
    // Where the list of whole branches begins.
    whole_first: u32,
    // How many pictures of groups are next to each other on one image.
    across: u32,
    // How far small cards reach to the left and right, for two of them each.
    reach: array<vec4f, 3>,
    // 1 for a model of the forest, whose light and bark follow the rules of its mesh, and
    // 0 for a tree from the lab.
    is_model: u32,
    // Where the outlines of the pictures of groups begin.
    outline_row: u32,
    // The first picture of small cards among the materials.
    small_first: u32,
    // How many pictures of groups there are. The outlines of sprays are after theirs.
    group_pictures: u32,
    // Groups change to sprays between these distances.
    sprays: vec2f,
}

// A branch that many places share. It grows along x, with y up.
struct Kind {
    // Where it ends, and how long it is.
    tip: vec4f,
    // Around all of it: the middle and the radius.
    ball: vec4f,
    // Where its lists of branches to draw begin, and how long each is: see `LISTS` in
    // branches.rs.
    lists: vec2u,
    // The first of its rows for a whole branch, and how many cards that is.
    card_row: u32,
    cards: u32,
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
