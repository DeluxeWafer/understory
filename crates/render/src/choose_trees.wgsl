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

// How many workgroups to run: one for every block in view.
struct Dispatch {
    x: atomic<u32>,
    y: u32,
    z: u32,
}

@group(0) @binding(3) var<storage, read_write> draws: array<Draw>;
@group(0) @binding(4) var<storage, read_write> chosen: array<u32>;
// Balls around 64 trees each, in the order of the trees. The last number is the
// radius.
@group(0) @binding(5) var<storage, read> blocks: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> seen_blocks: array<u32>;
@group(0) @binding(7) var<storage, read_write> dispatch: Dispatch;

const LEVELS = 3u;
const BLOCK = 64u;
const MODELS = 84u;
// All models of the first level come first, so that one call can draw them.
const LISTS = 252u;
// The level is in the highest two bits of what is chosen. Must match trees.wgsl.
const LEVEL_BIT = 30u;

@compute @workgroup_size(64)
fn choose_blocks(@builtin(global_invocation_id) id: vec3u) {
    if id.x * BLOCK >= forest.count {
        return;
    }
    let block = blocks[id.x];
    if may_see(relative(block.xyz), block.w) {
        seen_blocks[atomicAdd(&dispatch.x, 1u)] = id.x;
    }
}

// How many trees of this block go into each list. Counting them together first
// needs far fewer steps that all blocks have to take turns for.
var<workgroup> counts: array<atomic<u32>, LISTS>;
var<workgroup> starts: array<u32, LISTS>;

@compute @workgroup_size(64)
fn choose(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) index: u32,
) {
    let id = seen_blocks[group.x] * BLOCK + index;
    // While it fades from one level to the next, a tree is in two lists.
    var places: array<u32, LEVELS>;
    var levels = array<bool, LEVELS>(false, false, false);
    var number = 0u;
    if id < forest.count {
        let tree = trees[id];
        number = model_number(tree);
        let size = measure(tree);
        // A ball around the whole tree.
        let center = relative_place(tree) + vec3f(0.0, size.x * 0.5, 0.0);
        // What lies on a slope reaches further.
        let reach = size.y * select(1.35, 1.0, forest.are_trees > 0.0);
        if may_see(center, length(vec2f(size.x * 0.5, reach))) {
            let share = shares(tree);
            levels[0] = share.x > 0.0;
            levels[1] = share.x < 1.0 && share.y > 0.0;
            // Some things on the ground have none, and fade into nothing.
            levels[2] = share.y < 1.0 && picture_share(tree) > 0.0;
        }
        for (var level = 0u; level < LEVELS; level++) {
            if levels[level] {
                places[level] = atomicAdd(&counts[level * MODELS + number], 1u);
            }
        }
    }
    workgroupBarrier();
    // There are more lists than places in the workgroup.
    for (var list = index; list < LISTS; list += BLOCK) {
        let count = atomicLoad(&counts[list]);
        if count > 0 {
            starts[list] = atomicAdd(&draws[list].tree_count, count);
        }
    }
    workgroupBarrier();
    let model = forest.models[number];
    for (var level = 0u; level < LEVELS; level++) {
        if levels[level] {
            let at = starts[level * MODELS + number] + places[level];
            chosen[model.first + level * model.room + at] = id | (level << LEVEL_BIT);
        }
    }
}
