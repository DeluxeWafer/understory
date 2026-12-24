// Finds the trees in view and sorts them into lists: one for every model and
// level of detail. Runs on the GPU, for many trees at the same time.
// shared.wgsl and tree_data.wgsl go before this file.

// What an indirect draw call reads from memory.
struct Draw {
    index_count: u32,
    tree_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

@group(0) @binding(3) var<storage, read_write> draws: array<Draw>;
@group(0) @binding(4) var<storage, read_write> chosen: array<u32>;

const LEVELS = 3u;

@compute @workgroup_size(64)
fn choose(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= forest.count {
        return;
    }
    let tree = trees[id.x];
    let number = tree.look >> 24;
    let model = forest.models[number];
    let measure = vec2f(model.height, model.radius) * size(tree);
    // A ball around the whole tree.
    let center = relative_place(tree) + vec3f(0.0, measure.x * 0.5, 0.0);
    let radius = length(vec2f(measure.x * 0.5, measure.y));
    for (var side = 0; side < 4; side++) {
        if dot(forest.planes[side].xyz, center) < -radius {
            return;
        }
    }
    let pixels = measure.x * forest.pixels / max(length(center), 0.1);
    var level = 2u;
    if pixels >= forest.near_pixels {
        level = 0u;
    } else if pixels >= forest.middle_pixels {
        level = 1u;
    }
    let at = atomicAdd(&draws[number * LEVELS + level].tree_count, 1u);
    chosen[model.first + level * model.room + at] = id.x;
}
