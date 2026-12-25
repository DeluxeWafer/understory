// Goes through all branches of the trees that are close, and sorts those in view into
// lists: small cards, groups of twigs, sprays, and whole branches as a few cards. shared.wgsl,
// tree_data.wgsl and branch_data.wgsl go before this file.

struct Draw {
    index_count: u32,
    count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

struct Dispatch {
    x: u32,
    y: u32,
    z: u32,
}

// The list of near trees, which choose_trees.wgsl has just made, and its length.
@group(0) @binding(3) var<storage, read> near_trees: array<u32>;
@group(0) @binding(4) var<storage, read> tree_draws: array<vec4u>;
@group(0) @binding(5) var<uniform> settings: BranchSettings;
@group(0) @binding(6) var<storage, read> places: array<Place>;
@group(0) @binding(7) var<storage, read> kinds: array<Kind>;
// For every kind small cards, groups, wood of twigs, sprays, and the branch itself. The
// last one is for whole branches.
@group(0) @binding(8) var<storage, read_write> branch_draws: array<Draw>;
@group(0) @binding(9) var<storage, read_write> chosen: array<vec2u>;
@group(0) @binding(10) var<storage, read_write> dispatch: Dispatch;
// Towards the camera, for every number in `Kind.lacks`.
@group(0) @binding(11) var<uniform> directions: array<vec4f, 49>;

// Every tree takes this many workgroups.
@compute @workgroup_size(1)
fn count_trees() {
    // The second draw call of the first model: 5 numbers each, and the second one is
    // the count. So number 6 of all.
    let count = min(tree_draws[1].z, settings.trees);
    dispatch.x = select((settings.places + 63) / 64, 0u, count == 0);
    dispatch.y = count;
    dispatch.z = 1u;
}

fn add_to(draw: u32, first: u32, branch: vec2u) {
    chosen[first + atomicAdd(&branch_draws[draw].count, 1u)] = branch;
}

@compute @workgroup_size(64)
fn choose_branches(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) index: u32,
) {
    let number = group.x * 64 + index;
    if number >= settings.places {
        return;
    }
    let model = forest.models[0];
    let id = near_trees[model.first + model.room + group.y] & 0x3FFFFFFFu;
    let tree = trees[id];
    let size = size(tree);
    let angle = turn(tree) / 256.0 * TURN;
    let place = places[number];
    let kind = kinds[place.kind];

    let ball = relative_place(tree) + turned(on_tree(place, kind.ball.xyz), angle) * size;
    let radius = kind.ball.w * place.size * size;
    if !may_see(ball, radius) {
        return;
    }
    // From where on the tree the camera is.
    let eye = turned(-relative_place(tree), -angle) / size;
    let middle = place.at + turn_on_branch(place, kind.tip.xyz) * place.size * 0.55;
    let away = eye - middle;
    let far = max(length(away), 0.1);
    let towards = away / far;
    let seen = vec3f(dot(towards, place.along), dot(towards, place_up(place)), dot(towards, place.side));
    // How much a whole branch lacks from here: mostly what the nearest directions say.
    // Opposite directions are the same, and an even power makes them so.
    var sum = 0.0;
    var all = 1e-30;
    for (var i = 0u; i < 49; i++) {
        var weight = dot(directions[i].xyz, seen);
        for (var doubled = 0; doubled < 6; doubled++) {
            weight *= weight;
        }
        sum += weight * kind.lacks[i / 4][i % 4];
        all += weight;
    }
    // Up to there, more than the allowed number of pixels would appear.
    let limit = clamp(sqrt(settings.scale * sum / all) * place.size * size, settings.least,
        settings.most);
    let share = saturate((limit / (far * size) - 1.0) / settings.fade + 1.0);

    let branch = vec2u(id, number | u32(round(share * 65535.0)) << 16);
    let first = place.kind * STAGES;
    if share > 0.0 {
        let nearest = length(ball) - radius;
        let list = kind.lists.x;
        let room = kind.lists.y;
        // A range that ends at almost 0 turns a level off.
        if settings.small.y > 0.01 && nearest < settings.small.y + 0.3 {
            add_to(first, list, branch);
        }
        if settings.sprays.y > 0.01 && nearest < settings.sprays.y {
            add_to(first + 1, list + room, branch);
            // The wood of twigs uses the same list.
            atomicAdd(&branch_draws[first + 2].count, 1u);
        }
        if nearest + radius * 2.0 > settings.sprays.x {
            add_to(first + 3, list + room * 2, branch);
        }
        add_to(first + 4, list + room * 3, branch);
    }
    if share < 1.0 {
        add_to(settings.kinds * STAGES, settings.whole_first, branch);
    }
}
