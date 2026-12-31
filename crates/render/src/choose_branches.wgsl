// Goes through all branches of the trees that are close, and sorts those in view into
// lists: small cards, groups of twigs, sprays, and whole branches as a few cards. Close up it
// also goes through the twigs of a branch. shared.wgsl, tree_data.wgsl, hidden.wgsl or
// nothing_hidden.wgsl, and branch_data.wgsl go before this file.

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
    // The same if branches have to be chosen again, and 0 if not.
    again_x: u32,
    again_y: u32,
    again_z: u32,
    // For `fill_lists`.
    fill_x: u32,
    fill_y: u32,
    fill_z: u32,
}

// The lists of near trees, which choose_trees.wgsl has just made, and their lengths.
@group(0) @binding(3) var<storage, read> near_trees: array<u32>;
@group(0) @binding(4) var<storage, read> tree_draws: array<u32>;
@group(0) @binding(5) var<uniform> settings: BranchSettings;
@group(0) @binding(6) var<storage, read> places: array<Place>;
@group(0) @binding(7) var<storage, read> kinds: array<Kind>;
// First small cards for every kind, then groups for every kind, then wood of twigs, sprays,
// and the branch itself. After those one for whole branches, and one for the tufts of every
// model. See `draw_of`. The last ones are never drawn: in some, `count`
// is how many branches are at a distance: see `ring_call`. And see `packing` for the last one.
@group(0) @binding(8) var<storage, read_write> branch_draws: array<Draw>;
@group(0) @binding(9) var<storage, read_write> chosen: array<vec2u>;
@group(0) @binding(10) var<storage, read_write> dispatch: Dispatch;
// Towards the camera, for every number in `Kind.lacks`.
@group(0) @binding(11) var<uniform> directions: array<vec4f, 49>;
@group(0) @binding(12) var<storage, read> rows: array<vec4f>;

// Branches of up to so many metres look right as pictures from `settings.most` on.
const WHOLE_LONG = 4.0;

// As in choose_trees.wgsl.
const MODELS = 96u;

// How many near trees have branches, of one of the models with branches. Draw calls
// have 5 numbers, and the second one is the count. These are in the second level: its calls
// come after those of the first one, for all MODELS.
fn near_of(model: u32) -> u32 {
    return min(tree_draws[(MODELS + settings.places[model].w) * 5 + 1], settings.trees);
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

// With a pool, all lists of close branches and twigs follow each other in it without gaps.
// Where each begins is only known once all are counted. So `choose_branches` first puts them
// into one list without order, each with its draw call and its number there. `pack_lists`
// then finds places for the lists, and `fill_lists` moves everything to them.
//
// If there are too many, `pack_lists` finds out up to which distance there is room, and all
// branches are chosen once more: the closest keep their details, or are drawn at all.

// Branches at these distances are counted together. The last ring has no end.
const RINGS = 64u;
// Metres, for branches with details and for whole ones.
const RING = 0.5;
const WHOLE_RING = 5.0;
// At most this many trees of a model have tufts: there are never more so close. Must match
// `MOST_TREES` in branches.rs.
const MOST_TUFTS = 1024u;
// Most draw calls of kinds. Must match branches.rs.
const MOST_CALLS = 1280u;

// First the RINGS for details, and then those for whole branches.
fn ring_call(ring: u32) -> u32 {
    return settings.kinds * STAGES + 1 + settings.models + ring;
}

// This one's `count` is how many are in the list without order. `index_count` is 1 if they
// are being chosen again, and 2 once lists have their places. `first_index` and
// `first_instance` are up to how many metres away there are details, and whole branches, as
// bits of an f32.
fn packing() -> u32 {
    return ring_call(RINGS * 2);
}

// How many whole branches there is room for. The first list of tufts comes after them.
fn whole_room() -> u32 {
    return settings.places[0].z - settings.whole_first;
}

var<workgroup> firsts: array<u32, MOST_CALLS>;
var<workgroup> rings: array<u32, 128>;
// How many are in the lists that one invocation looks after.
var<workgroup> sums: array<u32, 128>;

// Up to which distance everything fits.
fn end_of(first: u32, wide: f32, room: u32) -> f32 {
    var ring = 0u;
    var inside = 0u;
    while ring < RINGS && inside + rings[first + ring] <= room {
        inside += rings[first + ring];
        ring++;
    }
    if ring == RINGS {
        return 1e9;
    }
    // The camera can be inside of a branch, so the first ring begins below 0.
    return select(-1e9, f32(ring) * wide, ring > 0);
}

@compute @workgroup_size(128)
fn pack_lists(@builtin(local_invocation_index) index: u32) {
    let state = branch_draws[packing()].index_count;
    let count = atomicLoad(&branch_draws[packing()].count);
    // `choose_branches` makes this too large as well if whole branches had too little room.
    let is_full = state == 0 && count > settings.pool;
    // Often nothing is close enough for details.
    let has_lists = !is_full && state < 2 && count > 0;
    // One invocation alone would take 0.07 ms for all lists. So each adds up a few that
    // follow each other.
    let calls = settings.kinds * STAGES;
    let share = (calls + 127) / 128;
    let begin = min(index * share, calls);
    let end = min(begin + share, calls);
    // The wood of twigs uses the list of their groups.
    let wood = settings.kinds * 2;
    if is_full {
        rings[index] = atomicLoad(&branch_draws[ring_call(index)].count);
    }
    // All have to know how full it is before anything is set to 0.
    workgroupBarrier();
    if is_full {
        // With the calls for whole branches and tufts, the rings, and `packing`.
        for (var call = index; call <= packing(); call += 128u) {
            atomicStore(&branch_draws[call].count, 0u);
        }
    } else if has_lists {
        var sum = 0u;
        for (var call = begin; call < end; call++) {
            firsts[call] = sum;
            if call < wood || call >= wood + settings.kinds {
                sum += atomicLoad(&branch_draws[call].count);
            }
        }
        sums[index] = sum;
    }
    workgroupBarrier();
    if index == 0 {
        if is_full {
            let near_end = end_of(0u, RING, settings.pool);
            let whole_end = end_of(RINGS, WHOLE_RING, whole_room());
            branch_draws[packing()].first_index = bitcast<u32>(near_end);
            branch_draws[packing()].first_instance = bitcast<u32>(whole_end);
            branch_draws[packing()].index_count = 1u;
            dispatch.again_x = dispatch.x;
            dispatch.again_y = dispatch.y;
        } else {
            dispatch.again_x = 0u;
            dispatch.again_y = 0u;
        }
        dispatch.again_z = 1u;
        if has_lists {
            var sum = 0u;
            for (var i = 0u; i < 128; i++) {
                let more = sums[i];
                sums[i] = sum;
                sum += more;
            }
            branch_draws[packing()].index_count = 2u;
        }
        if state < 2 {
            dispatch.fill_x = select(0u, (min(count, settings.pool) + 63) / 64, has_lists);
            dispatch.fill_y = 1u;
            dispatch.fill_z = 1u;
        }
    }
    workgroupBarrier();
    if has_lists {
        for (var call = begin; call < end; call++) {
            let is_wood = call >= wood && call < wood + settings.kinds;
            let list = select(call, call - settings.kinds, is_wood);
            branch_draws[call].first_instance = sums[list / share] + firsts[list];
        }
    }
}

@compute @workgroup_size(64)
fn fill_lists(@builtin(global_invocation_id) id: vec3u) {
    if id.x < atomicLoad(&branch_draws[packing()].count) && id.x < settings.pool {
        let source = settings.unsorted + id.x * 2;
        let place = chosen[source + 1];
        chosen[branch_draws[place.x].first_instance + place.y] = chosen[source];
    }
}

// The draw call of a kind in one of the STAGES. Must match `call_of` in branches.rs.
fn draw_of(kind: u32, stage: u32) -> u32 {
    return stage * settings.kinds + kind;
}

// For whole branches and for tufts, whose lists have a fixed place. False if there is no room.
// The count never stays above `room`: release builds don't check draw calls, and one that
// reads past its list can crash the graphics driver.
fn add_to(draw: u32, first: u32, room: u32, branch: vec2u) -> bool {
    let at = atomicAdd(&branch_draws[draw].count, 1u);
    if at >= room {
        atomicSub(&branch_draws[draw].count, 1u);
        return false;
    }
    chosen[first + at] = branch;
    return true;
}

// How many entries this branch needs in the pool.
var<private> needed: u32;

// Adds a branch or a twig to one of the LISTS of a kind, which this stage draws.
fn add(kind: u32, stage: u32, list: u32, entry: vec2u) -> bool {
    let draw = draw_of(kind, stage);
    let at = atomicAdd(&branch_draws[draw].count, 1u);
    if settings.pool > 0 {
        needed += 1u;
        let to = atomicAdd(&branch_draws[packing()].count, 1u);
        if to < settings.pool {
            chosen[settings.unsorted + to * 2] = entry;
            chosen[settings.unsorted + to * 2 + 1] = vec2u(draw, at);
        }
        return true;
    }
    // There is only room for so many twigs. The rest is left out.
    let lists = kinds[kind].lists;
    if at >= lists.y {
        atomicSub(&branch_draws[draw].count, 1u);
        return false;
    }
    chosen[lists.x + lists.y * list + at] = entry;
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

    let middle_of_ball = turned(on_tree(place, kind.ball.xyz), angle) * size;
    let ball = relative_place(tree) + middle_of_ball;
    let radius = kind.ball.w * place.size * size;
    if !may_see(ball, radius) || is_branch_hidden(tree, middle_of_ball, radius) {
        return;
    }
    // From where on the tree the camera is.
    let eye = turned(-relative_place(tree), -angle) / size;
    let middle = place.at + turn_on_branch(place, kind.tip.xyz) * place.size * 0.55;
    let away = eye - middle;
    let far = max(length(away), 0.1);
    // No branch shows details from further away than this. The picture of a long one has fewer
    // pixels for every metre, so it only does from further away.
    let long = max(kind.tip.w * place.size * size / WHOLE_LONG, 1.0);
    let most = settings.most * long;
    // Among crowded trees, there are too many branches this close, and they hide each other.
    let crowded = standing(id).y;
    let end = mix(most, min(most, settings.crowded * long), crowded);
    var share = 0.0;
    // Shadows have no details, and neither have branches that are too far away: `limit` is never
    // more than `end`.
    if far * size * (1.0 - settings.fade) < end {
        let towards = away / far;
        let seen =
            vec3f(dot(towards, place.along), dot(towards, place_up(place)), dot(towards, place.side));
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
        let appear = sqrt(settings.scale * sum / all) * place.size * size;
        var limit = clamp(appear, settings.least, most);
        limit = mix(limit, min(limit, settings.crowded * long), crowded);
        share = saturate((limit / (far * size) - 1.0) / settings.fade + 1.0);
    }
    let nearest = length(ball) - radius;
    if settings.pool > 0 {
        // All of them, unless there is too little room. Then details fade over the last metre.
        let ring = u32(clamp(nearest / WHOLE_RING, 0.0, f32(RINGS - 1)));
        atomicAdd(&branch_draws[ring_call(RINGS + ring)].count, 1u);
        share = min(share, saturate(bitcast<f32>(branch_draws[packing()].first_index) - nearest));
        if nearest >= bitcast<f32>(branch_draws[packing()].first_instance) {
            return;
        }
    }

    let branch = packed(Entry(id, place_number, 0u, share));
    if share > 0.0 {
        // A range that ends at almost 0 turns a level off.
        let small = settings.small.y > 0.01 && nearest < settings.small.y + 0.3;
        let groups = settings.sprays.y > 0.01 && nearest < settings.sprays.y + 0.3;
        if kind.twigs.y > 0 {
            for (var i = 0u; i < kind.twigs.y && groups; i++) {
                add_twig_of(place, tree, Entry(id, place_number, kind.twigs.x + i + 1, share));
            }
        } else {
            if small {
                add(place.kind, 0u, 0u, branch);
            }
            if groups {
                add(place.kind, 1u, 1u, branch);
            }
        }
        if nearest + radius * 2.0 > settings.sprays.x {
            add(place.kind, 3u, 2u, branch);
        }
        add(place.kind, 4u, 3u, branch);
        if settings.pool > 0 {
            let ring = u32(clamp(nearest / RING, 0.0, f32(RINGS - 1)));
            atomicAdd(&branch_draws[ring_call(ring)].count, needed);
        }
    }
    if share < 1.0 {
        let has_room =
            add_to(settings.kinds * STAGES, settings.whole_first, whole_room(), branch);
        if !has_room {
            // Has `pack_lists` choose again. For shadows, nothing reads this.
            atomicMax(&branch_draws[packing()].count, settings.pool + 1);
        }
    }
}

// For a ball around a branch, with its middle in metres from the foot of the tree.
fn is_branch_hidden(tree: Tree, middle: vec3f, radius: f32) -> bool {
    let tall = measure(tree).x;
    let place = relative_place(tree) + grown(tree, middle, tall) + bend(tree, middle, tall);
    // Branches can be up to 1.3 times as long, which also stretches the ball. The rest is for
    // the belly of a trunk, and for moving up and down.
    let swing = length(forest.wind) * 0.035 * (length(middle.xz) + radius);
    return is_hidden(place, vec3f(radius * 1.35 + swing + 0.3));
}

// How much damper a tree stands than the forest, and how crowded, from 0 to 1. Must match
// `Standing::packed`. Trees below the canopy stand like the forest.
fn standing(id: u32) -> vec2f {
    if settings.own_row == 0 {
        return vec2f();
    }
    return unpack2x16snorm(bitcast<u32>(rows[settings.own_row + id / 4][id % 4]));
}

// Once for every tree: whether anything on its wood could be visible.
fn add_tufts_of(tree: Tree, id: u32, model: u32) {
    if settings.tufts < 0.0 {
        return;
    }
    let own = standing(id).x;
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
    // Without a pool, a model with fewer trees has a shorter list, but it never has more trees.
    _ = add_to(draw, settings.places[model].z, MOST_TUFTS, vec2u(id, bitcast<u32>(damp)));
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
        add(number, 0u, 0u, packed);
    }
    if add(number, 1u, 1u, packed) {
        // The wood of twigs uses the same list.
        atomicAdd(&branch_draws[draw_of(number, 2u)].count, 1u);
    }
}
