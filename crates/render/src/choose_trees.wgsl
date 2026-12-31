// Finds the trees in view and sorts them into lists: one for every model and
// level of detail. Runs on the GPU, for many trees at the same time.
// shared.wgsl, tree_data.wgsl, and hidden.wgsl or nothing_hidden.wgsl go before this file.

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
const MODELS = 96u;
// All models of the first level come first, so that one call can draw them.
const LISTS = 288u;
// The level is in the highest two bits of what is chosen. Must match trees.wgsl.
const LEVEL_BIT = 30u;

@compute @workgroup_size(64)
fn choose_blocks(@builtin(global_invocation_id) id: vec3u) {
    if id.x * BLOCK >= forest.count {
        return;
    }
    let block = blocks[id.x];
    let center = relative(block.xyz);
    // The wind can move a treetop a little out of its ball.
    let radius = block.w + 1.5;
    if may_have_turn(length(center) - radius, length(center) + radius)
        && may_see(center, block.w)
        && !is_hidden(center, vec3f(radius))
    {
        seen_blocks[atomicAdd(&dispatch.x, 1u)] = id.x;
    }
}

// `center` is its middle, and `size` its height and radius.
fn is_tree_hidden(tree: Tree, center: vec3f, size: vec2f) -> bool {
    let wind = length(forest.wind);
    let pull = pull(tree);
    // Half of how far the trunk leans.
    let half = lean(pull, size.x, size.x) * 0.5;
    // Longer branches on one side, a trunk's belly, and swaying: see `grown` and `bend`.
    let aside = size.y * (1.0 + 0.3 * length(pull)) + 0.7 * forest.are_trees
        + size.x * 0.03 * wind * forest.are_trees + 0.2;
    let up = size.x * 0.5 + size.y * (abs(tilt(tree)) + 0.035 * wind) + 0.5;
    return is_hidden(center + half, vec3f(aside, up, aside) + abs(half));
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
        if has_turn(away(tree))
            && may_see(center, length(vec2f(size.x * 0.5, reach)))
            && !is_tree_hidden(tree, center, size)
        {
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
    // The first tree of each list does this for all of them. So the number of lists doesn't
    // matter: going through every one took longer with more models.
    for (var level = 0u; level < LEVELS; level++) {
        if levels[level] && places[level] == 0 {
            let list = level * MODELS + number;
            starts[list] = atomicAdd(&draws[list].tree_count, atomicLoad(&counts[list]));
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
