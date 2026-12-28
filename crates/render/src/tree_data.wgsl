// What choosing and drawing trees have in common. Must match trees.rs.

struct Tree {
    // Metres from the corner of the world, and height.
    place: vec3f,
    // Many small numbers: see `tree_bytes` in trees.rs, and the functions below.
    look: u32,
}

struct Model {
    // In metres.
    height: f32,
    radius: f32,
    // Where its first list of trees to draw begins, and how many trees there is
    // room for in each: as many as there are of this model.
    first: u32,
    room: u32,
}

// What to multiply the colours of leaves with.
struct LeafColors {
    // Where a twig begins, and at its tip.
    near_branch: vec4f,
    tips: vec4f,
    // The last number is how much of this there is at the top of the tree.
    top: vec4f,
}

// When a model changes to simpler levels of detail.
struct Change {
    // Trees at least this many pixels tall are drawn with every twig.
    near_pixels: f32,
    // The same for the simpler mesh. Smaller ones are pictures.
    middle_pixels: f32,
    // Trees at most this many metres away are drawn with every twig, or with either
    // mesh, whatever their size.
    near_metres: vec2f,
}

struct Forest {
    // Pointing into the view: left, right, bottom and top edge, and how far it is from
    // there to the camera.
    planes: array<vec4f, 4>,
    models: array<Model, 84>,
    // For every model.
    leaves: array<LeafColors, 84>,
    changes: array<Change, 84>,
    count: u32,
    // Something 1 m tall at 1 m away is this many pixels tall.
    pixels: f32,
    // Around the sizes in `changes`, a tree fades from one level to the next. The width of
    // that range, as a part of the size.
    fade: f32,
    // In seconds. Starts again after WIND_CYCLE.
    time: f32,
    // 0 for things on the ground: see `Forest` in trees.rs.
    are_trees: f32,
    // What `time` was one frame ago.
    time_before: f32,
    // Which way the wind blows, and how strongly: 1 long for a storm.
    wind: vec2f,
    // Which materials have no holes, with one bit for each.
    solid: vec4u,
    // For every model of things on the ground, up to how many metres away pictures of it are
    // drawn. 0 for those that end where their meshes do.
    pictures: array<vec4f, 21>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> forest: Forest;
@group(0) @binding(2) var<storage, read> trees: array<Tree>;

// Where a place in the world is, seen from the camera.
fn relative(place: vec3f) -> vec3f {
    // Whole steps first: those are exact.
    let flat = place.xz - vec2f(view.camera_index) * view.spacing - view.camera_past;
    return vec3f(flat.x, place.y - view.camera_height, flat.y);
}

fn relative_place(tree: Tree) -> vec3f {
    return relative(tree.place);
}

fn model_number(tree: Tree) -> u32 {
    return tree.look >> 25;
}

// 256 steps for a whole turn.
fn turn(tree: Tree) -> f32 {
    return f32((tree.look & 63) * 4);
}

// The height and radius of a tree.
fn measure(tree: Tree) -> vec2f {
    let model = forest.models[model_number(tree)];
    return vec2f(model.height, model.radius) * size(tree);
}

// How much of a tree the near mesh draws, and how much either mesh does, from 0
// to 1. The picture draws the rest.
fn shares(tree: Tree) -> vec2f {
    let tall = measure(tree).x;
    let center = relative_place(tree) + vec3f(0.0, tall * 0.5, 0.0);
    let pixels = tall * forest.pixels / max(length(center), 0.1);
    let change = forest.changes[model_number(tree)];
    let sizes = vec2f(change.near_pixels, change.middle_pixels);
    let by_size = saturate((pixels / sizes - 1.0) / forest.fade + 0.5);
    // To the closest part of the trunk, so that tall trees aren't further away.
    let foot = relative_place(tree);
    let away = length(vec3f(foot.x, clamp(0.0, foot.y, foot.y + tall), foot.z));
    // Whole up to that distance, and then it fades.
    var ends = change.near_metres;
    if forest.are_trees == 0.0 {
        // What is low can't be seen from as far: 33 m for 15 cm.
        ends.y = min(ends.y, LOW_ENDS + 50.0 * tall);
        if pictures_end(tree) > 0.0 {
            ends.y = min(ends.y, PICTURES_FROM + PICTURES_LATER * tall);
        }
        // Someone can stand at the end of a long log, far from its middle.
        ends.x += max(measure(tree).y - 5.0, 0.0);
    }
    let by_distance = saturate((ends / max(away, 0.1) - 1.0) / forest.fade + 1.0);
    if forest.are_trees == 0.0 {
        // Even large ones have to end there: nothing takes over, or a picture does.
        return min(max(by_size, by_distance), vec2f(by_distance.y));
    }
    return max(by_size, by_distance);
}

// Metres. Must match trees.rs.
const LOW_ENDS = 25.0;
// Pictures of plants on the ground take over after this many metres, and so many more for each
// metre of their height: where a plant is about 50 pixels tall.
const PICTURES_FROM = 12.0;
const PICTURES_LATER = 12.0;

fn pictures_end(tree: Tree) -> f32 {
    let model = model_number(tree);
    return forest.pictures[model / 4u][model % 4u];
}

// How much of the picture there is, from 0 to 1. Those of trees never end.
fn picture_share(tree: Tree) -> f32 {
    if forest.are_trees > 0.0 {
        return 1.0;
    }
    // Small ones can't be seen from as far.
    let end = min(pictures_end(tree), 40.0 + 120.0 * measure(tree).x);
    let away = length(relative_place(tree));
    return select(0.0, saturate((end / max(away, 0.1) - 1.0) / forest.fade + 1.0),
        pictures_end(tree) > 0.0);
}

fn size(tree: Tree) -> f32 {
    return 0.5 + f32((tree.look >> 6) & 127) / 127.0;
}

const TURN = 6.2831853;

// How a tree stands on a slope: metres down for each metre downhill, and how much its trunk
// bulges out there, from 0 to 1. Must match `tree_bytes` in trees.rs.
fn foot(tree: Tree) -> vec2f {
    let bits = bitcast<u32>(tree.place.y);
    return forest.are_trees * vec2f(f32(bits & 31) * 0.04, f32((bits >> 5) & 7) / 7.0);
}

// Along x and z. The game turns a tree so that its x axis points uphill, or nearly.
fn downhill(tree: Tree) -> vec2f {
    return turned(vec3f(-1.0, 0.0, 0.0), turn(tree) / 256.0 * TURN).xz;
}

fn turned(v: vec3f, angle: f32) -> vec3f {
    let s = sin(angle);
    let c = cos(angle);
    return vec3f(c * v.x + s * v.z, v.y, c * v.z - s * v.x);
}

fn may_see(center: vec3f, radius: f32) -> bool {
    for (var side = 0; side < 4; side++) {
        // The wind can move a treetop a little out of its ball.
        if dot(forest.planes[side], vec4f(center, 1.0)) < -radius - 1.5 {
            return false;
        }
    }
    return true;
}
