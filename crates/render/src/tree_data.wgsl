// What choosing and drawing trees have in common. Must match trees.rs.

struct Tree {
    // Metres from the corner of the world, and height.
    place: vec3f,
    // One byte each, lowest first: turn, size, tint and model.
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

struct Forest {
    // Pointing into the view: left, right, bottom and top edge.
    planes: array<vec4f, 4>,
    models: array<Model, 16>,
    count: u32,
    // Something 1 m tall at 1 m away is this many pixels tall.
    pixels: f32,
    // Trees at least this many pixels tall are drawn with every twig.
    near_pixels: f32,
    // The same for the simpler mesh. Smaller ones are pictures.
    middle_pixels: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> forest: Forest;
@group(0) @binding(2) var<storage, read> trees: array<Tree>;

fn relative_place(tree: Tree) -> vec3f {
    // Whole steps first: those are exact.
    let place = tree.place.xz - vec2f(view.camera_index) * view.spacing - view.camera_past;
    return vec3f(place.x, tree.place.y - view.camera_height, place.y);
}

fn size(tree: Tree) -> f32 {
    return 0.5 + f32((tree.look >> 8) & 255) / 255.0;
}
