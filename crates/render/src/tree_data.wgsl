// What choosing and drawing trees have in common. Must match forest.rs.

struct Tree {
    // Metres from the corner of the world, and height.
    place: vec3f,
    // Many small numbers: see `tree_bytes` in forest.rs, and the functions below.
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
    // Where a twig begins, and at its tip. The last number of the first is the
    // number of the model's first picture.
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
    models: array<Model, 96>,
    // For every model.
    leaves: array<LeafColors, 96>,
    changes: array<Change, 96>,
    count: u32,
    // Something 1 m tall at 1 m away is this many pixels tall.
    pixels: f32,
    // Around the sizes in `changes`, a tree fades from one level to the next. The width of
    // that range, as a part of the size.
    fade: f32,
    // In seconds. Starts again after WIND_CYCLE.
    time: f32,
    // 0 for things on the ground: see `Forest` in forest_data.rs.
    are_trees: f32,
    // What `time` was one frame ago.
    time_before: f32,
    // Which way the wind blows, and how strongly: 1 long for a storm.
    wind: vec2f,
    // Which materials have no holes, with one bit for each.
    solid: vec4u,
    // First the number of the first wood that has a normal map, in the material after it. Then
    // `Moss` in forest_data.rs: its picture, those of rock and wood in 8 bits each, and the
    // first model of wood.
    bumpy: vec4u,
    // For every model of things on the ground, up to how many metres away pictures of it are
    // drawn. 0 for those that end where their meshes do.
    pictures: array<vec4f, 24>,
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

// Metres to the closest part of the trunk, so that tall trees aren't further away.
fn away(tree: Tree) -> f32 {
    let foot = relative_place(tree);
    return length(vec3f(foot.x, clamp(0.0, foot.y, foot.y + measure(tree).x), foot.z));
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
    let away = away(tree);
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

// Metres. Must match forest.rs.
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
// bulges out there, from 0 to 1. Must match `tree_bytes` in forest.rs.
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

// Which way wind and light have pulled a tree while it grew, along x and z. At
// most 1 long.
fn pull(tree: Tree) -> vec2f {
    // Four bits each, with a sign.
    return forest.are_trees * vec2f(f32(i32(tree.look << 11) >> 28), f32(i32(tree.look << 7) >> 28)) / 7.0;
}

// How much longer branches are in a direction. The wind kills the buds on its
// side, and there is little light on the side of other trees.
fn reach(pull: vec2f, direction: vec2f) -> f32 {
    let along = dot(pull, direction);
    return 1.0 + along * select(0.6, 0.3, along > 0.0);
}

// How far a trunk leans at a height. Must match `LEAN` in forest_data.rs.
fn lean(pull: vec2f, height: f32, tall: f32) -> vec3f {
    let up = saturate(height / tall);
    return vec3f(pull.x, 0.0, pull.y) * tall * 0.045 * up * up;
}

// How many metres something on the ground rises for each metre along its x axis. Must
// match `tilt` in forest.rs.
fn tilt(tree: Tree) -> f32 {
    return (1.0 - forest.are_trees) * f32(i32(tree.look << 7) >> 24) / 100.0;
}

// How many metres a trunk bulges out downhill, for each metre that the ground falls on 1 m. A
// guess, by eye.
const BELLY = 0.55;

// The belly of a trunk on a slope: soil that creeps downhill pushes a young tree over, and it
// grows upright again above that. `direction` is where a part is, seen from the trunk's middle.
fn belly(tree: Tree, height: f32, direction: vec2f, tall: f32) -> vec2f {
    let foot = foot(tree);
    if foot.y == 0.0 {
        return vec2f(0.0);
    }
    let down = downhill(tree);
    // Widest right at the ground (Ales, 2026-12-30), and nothing left at 3 m. Less on small trees.
    let up = 1.0 - smoothstep(0.0, 3.0, height);
    // The uphill side follows only a little.
    let side = mix(0.35, 1.0, 0.5 + 0.5 * dot(direction, down));
    return down * foot.x * foot.y * BELLY * up * side * saturate(tall / 20.0);
}

// Moves a part of a tree to where it is after a life in wind and shade.
fn grown(tree: Tree, part: vec3f, tall: f32) -> vec3f {
    let pull = pull(tree);
    let out = length(part.xz);
    let direction = part.xz / max(out, 1e-3);
    // Only branches, and not the trunk.
    let branch = max(out - tall * 0.018, 0.0);
    let aside = direction * branch * (reach(pull, direction) - 1.0)
        + belly(tree, part.y, direction, tall);
    return part + vec3f(aside.x, 0.0, aside.y) + lean(pull, part.y, tall);
}

// Must match forest.rs. Everything that swings does so a whole number of times
// in it, so that nothing jumps when the time starts again.
const WIND_CYCLE = 600.0;

fn swing(period: f32, phase: f32) -> f32 {
    return swing_at(period, phase, forest.time);
}

fn swing_at(period: f32, phase: f32, time: f32) -> f32 {
    return sin(round(WIND_CYCLE / period) * TURN / WIND_CYCLE * time + phase);
}

// How far the wind moves a part of a tree. `part` is its place in the tree, in
// metres and already turned. The same for meshes and pictures, so that they
// stay together while a tree fades from one to the other.
fn bend(tree: Tree, part: vec3f, tall: f32) -> vec3f {
    // Gusts are waves that travel with the wind, 300 to 800 m apart.
    let downwind = dot(tree.place.xz, normalize(forest.wind + vec2f(1e-5, 0.0)));
    let beside = dot(tree.place.xz, vec2f(0.007, -0.004));
    let gust = 0.55 + 0.25 * swing(29.0, -downwind * 0.016 + beside)
        + 0.2 * swing(17.0, -downwind * 0.021 - beside * 1.7);
    // Tall trees swing slowly, and every tree at its own moment.
    let luck = turn(tree) * 0.7;
    let period = 1.5 + tall * 0.06;
    let sway = 0.6 + 0.4 * swing(period, luck);
    let aside = 0.25 * swing(period * 1.3, luck * 1.9);
    let up = saturate(part.y / tall);
    let far = tall * 0.022 * gust * up * up;
    let along = forest.wind * sway + vec2f(-forest.wind.y, forest.wind.x) * aside;
    return vec3f(along.x, 0.0, along.y) * far * forest.are_trees;
}

// How far a branch moves up and down in the wind, on top of that. It turns
// around the place where it leaves the trunk, as one stiff piece: `out` is how
// far away that is in metres, and `moment` is the same for the whole branch.
// Trunks have an `out` of 0, so their bark keeps still.
fn bob(tree: Tree, out: f32, moment: f32, time: f32) -> f32 {
    return length(forest.wind) * out * 0.035 * swing_at(1.9, turn(tree) + moment * TURN, time);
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
