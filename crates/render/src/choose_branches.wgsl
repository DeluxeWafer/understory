// Goes through all branches of the trees that are close, and sorts those in view into
// lists: small cards, groups of twigs, sprays, and whole branches as a few cards. Close up it
// also goes through the twigs of a branch. shared.wgsl, tree_data.wgsl and branch_data.wgsl go
// before this file.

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

// The lists of near trees, which choose_trees.wgsl has just made, and their lengths.
@group(0) @binding(3) var<storage, read> near_trees: array<u32>;
@group(0) @binding(4) var<storage, read> tree_draws: array<u32>;
@group(0) @binding(5) var<uniform> settings: BranchSettings;
@group(0) @binding(6) var<storage, read> places: array<Place>;
@group(0) @binding(7) var<storage, read> kinds: array<Kind>;
// First small cards for every kind, then groups for every kind, then wood of twigs, sprays,
// and the branch itself. After those one for whole branches, and one for the tufts of every
// model. See `draw_of`.
@group(0) @binding(8) var<storage, read_write> branch_draws: array<Draw>;
@group(0) @binding(9) var<storage, read_write> chosen: array<vec2u>;
@group(0) @binding(10) var<storage, read_write> dispatch: Dispatch;
// Towards the camera, for every number in `Kind.lacks`.
@group(0) @binding(11) var<uniform> directions: array<vec4f, 49>;
@group(0) @binding(12) var<storage, read> rows: array<vec4f>;

// Branches of up to so many metres look right as pictures from `settings.most` on.
const WHOLE_LONG = 4.0;

// How many near trees have branches, of one of the models with branches. Draw calls
// have 5 numbers, and the second one is the count. These are in the second level: its calls
// come after those of the first one, for 64 models.
fn near_of(model: u32) -> u32 {
    return min(tree_draws[(64 + settings.places[model].w) * 5 + 1], settings.trees);
}

// Every tree takes this many workgroups: enough for the model with the most branches.
@compute @workgroup_size(1)
fn count_trees() {
    var most = 0u;
    var count = 0u;
    for (var model = 0u; model < settings.models; model++) {
        let near = near_of(model);
        if near > 0 {
            count += near;
            most = max(most, settings.places[model].y);
        }
    }
    dispatch.x = (most + 63) / 64;
    dispatch.y = count;
    dispatch.z = 1u;
}

// The draw call of a kind in one of the STAGES. Must match `call_of` in branches.rs.
fn draw_of(kind: u32, stage: u32) -> u32 {
    return stage * settings.kinds + kind;
}

fn add_to(draw: u32, first: u32, branch: vec2u) {
    chosen[first + atomicAdd(&branch_draws[draw].count, 1u)] = branch;
}

// There is only room for so many twigs. The rest is left out.
fn add_twig(draw: u32, first: u32, room: u32, twig: vec2u) -> bool {
    let at = atomicAdd(&branch_draws[draw].count, 1u);
    if at >= room {
        atomicSub(&branch_draws[draw].count, 1u);
        return false;
    }
    chosen[first + at] = twig;
    return true;
}

@compute @workgroup_size(64)
fn choose_branches(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) index: u32,
) {
    // The trees of all models follow each other.
    var number = 0u;
    var at = group.y;
    while number + 1 < settings.models && at >= near_of(number) {
        at -= near_of(number);
        number++;
    }
    let of_model = settings.places[number];
    let place_number = of_model.x + group.x * 64 + index;
    if place_number >= of_model.x + of_model.y {
        return;
    }
    let model = forest.models[of_model.w];
    let id = near_trees[model.first + model.room + at] & 0x3FFFFFFFu;
    let tree = trees[id];
    let size = size(tree);
    let angle = turn(tree) / 256.0 * TURN;
    if group.x == 0 && index == 0 {
        add_tufts_of(tree, id, number);
    }
    let place = places[place_number];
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
    // The picture of a long branch has fewer pixels for every metre, so it only does from
    // further away.
    let most = settings.most * max(kind.tip.w * place.size * size / WHOLE_LONG, 1.0);
    let limit = clamp(sqrt(settings.scale * sum / all) * place.size * size, settings.least, most);
    let share = saturate((limit / (far * size) - 1.0) / settings.fade + 1.0);

    let branch = packed(Entry(id, place_number, 0u, share));
    if share > 0.0 {
        let nearest = length(ball) - radius;
        let list = kind.lists.x;
        let room = kind.lists.y;
        // A range that ends at almost 0 turns a level off.
        let small = settings.small.y > 0.01 && nearest < settings.small.y + 0.3;
        let groups = settings.sprays.y > 0.01 && nearest < settings.sprays.y + 0.3;
        if kind.twigs.y > 0 {
            for (var i = 0u; i < kind.twigs.y && groups; i++) {
                add_twig_of(place, tree, Entry(id, place_number, kind.twigs.x + i + 1, share));
            }
        } else {
            if small {
                add_to(draw_of(place.kind, 0u), list, branch);
            }
            if groups {
                add_to(draw_of(place.kind, 1u), list + room, branch);
            }
        }
        if nearest + radius * 2.0 > settings.sprays.x {
            add_to(draw_of(place.kind, 3u), list + room * 2, branch);
        }
        add_to(draw_of(place.kind, 4u), list + room * 3, branch);
    }
    if share < 1.0 {
        add_to(settings.kinds * STAGES, settings.whole_first, branch);
    }
}

// Once for every tree: whether anything on its wood could be visible.
fn add_tufts_of(tree: Tree, id: u32, model: u32) {
    if settings.tufts < 0.0 {
        return;
    }
    // Trees below the canopy stand as damp as the forest.
    var own = 0.0;
    if settings.own_row > 0 {
        own = rows[settings.own_row + id / 4][id % 4];
    }
    let measure = measure(tree);
    let foot = relative_place(tree);
    let nearest = length(vec3f(foot.x, clamp(0.0, foot.y, foot.y + measure.x), foot.z));
    let middle = foot + vec3f(0.0, measure.x * 0.5, 0.0);
    if nearest - measure.y > TUFTS_END || !may_see(middle, length(vec2f(measure.x * 0.5, measure.y))) {
        return;
    }
    // The draw calls for tufts come after the one for whole branches.
    let draw = settings.kinds * STAGES + 1 + model;
    // Must match `how_damp` in branches.rs.
    let ends = min(settings.tufts, 1.0 - settings.tufts);
    let damp = saturate(settings.tufts + own * min(ends * 2.5, 1.0));
    add_to(draw, settings.places[model].z, vec2u(id, bitcast<u32>(damp)));
}

// Most twigs of a large branch are too far away to show more than their picture.
fn add_twig_of(place: Place, tree: Tree, entry: Entry) {
    let row = settings.twig_row + (entry.twig - 1) * 4;
    let twig = Twig(rows[row].xyz, rows[row].w, rows[row + 1].xyz, rows[row + 1].w,
        rows[row + 2].xyz, rows[row + 2].w);
    let number = settings.first_twig + u32(rows[row + 3].x);
    let kind = kinds[number];
    let size = size(tree);
    let angle = turn(tree) / 256.0 * TURN;
    let ball = relative_place(tree)
        + turned(on_tree(place, on_twig(twig, kind.ball.xyz)), angle) * size;
    let radius = kind.ball.w * twig.size * place.size * size;
    let nearest = length(ball) - radius;
    if nearest > settings.sprays.y + 0.3 || !may_see(ball, radius) {
        return;
    }
    let packed = packed(entry);
    if settings.small.y > 0.01 && nearest < settings.small.y + 0.3 {
        add_twig(draw_of(number, 0u), kind.lists.x, kind.lists.y, packed);
    }
    if add_twig(draw_of(number, 1u), kind.lists.x + kind.lists.y, kind.lists.y, packed) {
        // The wood of twigs uses the same list.
        atomicAdd(&branch_draws[draw_of(number, 2u)].count, 1u);
    }
}
