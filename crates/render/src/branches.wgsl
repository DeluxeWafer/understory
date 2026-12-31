// Draws shared branches: twigs on small cards, groups of twigs, wood, and whole
// branches as a few cards. shared.wgsl, tree_data.wgsl, trees.wgsl and
// branch_data.wgsl go before this file.
//
// Every branch of a kind has the same corners, so those are in memory only once. The
// vertex shaders look them up in `rows` themselves.

@group(1) @binding(0) var<uniform> settings: BranchSettings;
// Four for every card, and two for every piece of wood.
@group(1) @binding(1) var<storage, read> rows: array<vec4f>;
@group(1) @binding(2) var<storage, read> places: array<Place>;
@group(1) @binding(3) var<storage, read> kinds: array<Kind>;
// Several pictures of groups on each.
@group(1) @binding(4) var group_pictures: texture_2d_array<f32>;
@group(1) @binding(5) var branch_pictures: texture_2d_array<f32>;
// How everything on those lies: see lying.rs, and `lying`.
@group(1) @binding(6) var branch_facing: texture_2d_array<f32>;
@group(1) @binding(7) var spray_pictures: texture_2d_array<f32>;
@group(1) @binding(8) var group_facing: texture_2d_array<f32>;
@group(1) @binding(9) var spray_facing: texture_2d_array<f32>;

// Around a piece of wood. Must match branches.rs.
const WOOD_SIDES = 6u;

struct BranchCorner {
    @builtin(position) @invariant clip: vec4f,
    // From the camera.
    @location(0) position: vec3f,
    // For whole branches, which way the branch grows.
    @location(1) normal: vec3f,
    // The colour, and how much light there is.
    @location(2) color: vec4f,
    @location(3) uv: vec2f,
    @location(4) @interpolate(flat) layer: u32,
    // Which part of the branch this level of detail draws, from 0 to 1.
    @location(5) @interpolate(flat) share: vec2f,
    // The place on the tree without wind.
    @location(6) still: vec3f,
    @location(7) uneven: f32,
    // For whole branches, groups and sprays: to their side. For small cards: whether it is
    // the tip of a twig.
    @location(8) @interpolate(flat) side: vec3f,
    // See `risen` in trees.wgsl.
    @location(9) risen: f32,
    // For groups and sprays: along them. Then which picture of its image a group shows.
    @location(10) @interpolate(flat) along: vec4f,
}

// A branch on a tree.
struct Branch {
    tree: Tree,
    place: Place,
    // Which part of it is drawn. For all of a branch, it changes nothing.
    twig: Twig,
    tip: vec4f,
    angle: f32,
    // Which part of it is groups, and which part isn't a picture of the whole tree.
    detailed: f32,
    near: f32,
}

fn branch(entry: vec2u) -> Branch {
    let chosen = unpacked(entry);
    let tree = trees[chosen.tree];
    let place = places[chosen.place];
    return Branch(tree, place, twig_of(chosen), kinds[place.kind].tip,
        turn(tree) / 256.0 * TURN, chosen.share, shares(tree).y);
}

fn twig_of(chosen: Entry) -> Twig {
    if chosen.twig == 0 {
        return Twig(vec3f(0.0), 1.0, vec3f(1.0, 0.0, 0.0), 1.0, vec3f(0.0, 0.0, 1.0), 1e9);
    }
    let row = settings.twig_row + (chosen.twig - 1) * 4;
    return Twig(rows[row].xyz, rows[row].w, rows[row + 1].xyz, rows[row + 1].w,
        rows[row + 2].xyz, rows[row + 2].w);
}

// `on_branch` is the place on the branch, and `at` the same on the tree. `normal` is on
// the tree too. `color` is multiplied with the material.
fn branch_corner(
    branch: Branch,
    on_branch: vec3f,
    at: vec3f,
    normal: vec3f,
    color: vec3f,
    uv: vec2f,
    layer: f32,
    share: vec2f,
) -> BranchCorner {
    let tree = branch.tree;
    let tall = measure(tree).x;
    let size = size(tree);
    let part = grown(tree, turned(at, branch.angle) * size, tall);
    let moment = fract(dot(branch.place.at, vec3f(3.7, 7.3, 5.9)));
    let along = max(on_branch.x, 0.0) * branch.place.size * size;
    let up_down = bob(tree, along, moment, forest.time);
    let position = relative_place(tree) + part + bend(tree, part, tall) + vec3f(0.0, up_down, 0.0);
    var out = saturate(on_branch.x / branch.tip.w);
    if settings.is_model > 0 {
        // Must match `open_sky` in the baker's trees.rs.
        out *= out;
    }
    let light = saturate(mix(branch.place.light_in, branch.place.light_out, out));
    var clip = to_clip(position, view);
    if share.x >= share.y {
        clip = vec4f(2.0, 2.0, 2.0, 1.0);
    }
    return BranchCorner(clip, position, turned(normal, branch.angle),
        vec4f(color * tint(tree), light), uv, u32(layer), share, part, 0.0, vec3f(0.0),
        risen(tree, along, moment, up_down), vec4f(0.0));
}

// The colour of leaves at a corner, given how far along their twig they are. Thin wood
// in the same picture gets it too: telling them apart in every pixel takes too long.
// `on_branch` is where along the branch the corner is.
fn with_leaves(corner: BranchCorner, branch: Branch, along: f32, on_branch: f32) -> vec4f {
    let leaves = leaf_tint(branch.tree, along, corner.still.y / measure(branch.tree).x);
    // Must match `browned` in the baker's trees.rs.
    let inner = saturate(1.0 - 1.6 * on_branch / branch.tip.w);
    let brown = mix(branch.place.brown_out, branch.place.brown_in, inner);
    let withered = mix(vec3f(1.0), settings.withered, brown);
    return vec4f(corner.color.rgb * leaves * withered * withered, corner.color.a);
}

fn groups_share(branch: Branch) -> vec2f {
    return vec2f(0.0, min(branch.detailed, branch.near));
}

// Leaves of models face away from the trunk, and a little to where their card does. Must
// match `leaf_corner` in the baker's trees.rs.
fn away_from_trunk(at: vec3f) -> vec3f {
    let away = max(length(at.xz), 0.05);
    return vec3f(at.x / away, 0.25, at.z / away);
}
const CARD_FACING = 0.8;
// How much more needles at the edges of a twig lean aside. Must match `PIECE` in the lab.
const ROUND = 1.4;

// Needles face away from their branch, and a bit away from the trunk.
fn needle_normal(branch: Branch, at: vec3f, up: vec3f) -> vec3f {
    let along = turn_on_branch(branch.place, branch.tip.xyz) * branch.place.size;
    let past = at - branch.place.at;
    let long = length(along);
    let aside = past - along * saturate(dot(past, along) / (long * long));
    let away = max(length(at.xz), 0.05);
    let out = vec3f(at.x / away * 0.55, 0.3, at.z / away * 0.55);
    return normalize(normalize(out + aside / max(long * 0.25, 0.05)) + up * 0.5);
}

// The corners of a card: 0 and 1 where it begins, and 2 and 3 at its end.
fn corner_of(vertex: u32) -> vec2f {
    return vec2f(f32(vertex & 1), f32(vertex >> 1 & 1));
}

// From -1 to 1, and always the same for a place.
fn dice(place: vec3f) -> f32 {
    let v = bitcast<vec3u>(place);
    var h = v.x * 73856093 ^ v.y * 19349663 ^ v.z * 83492791;
    h = (h ^ (h >> 15)) * 2246822519;
    h = (h ^ (h >> 13)) * 3266489917;
    return f32((h ^ (h >> 16)) & 65535) / 32767.5 - 1.0;
}

// How far from the camera a place on a branch is, without wind.
fn distance_of(branch: Branch, on_branch: vec3f) -> f32 {
    let place = turned(on_tree(branch.place, on_branch), branch.angle) * size(branch.tree);
    return length(relative_place(branch.tree) + place);
}

fn nothing() -> BranchCorner {
    var corner: BranchCorner;
    corner.clip = vec4f(2.0, 2.0, 2.0, 1.0);
    return corner;
}

@vertex
fn small_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let row = vertex & ~3u;
    let branch = branch(entry);
    let twig = branch.twig;
    var start = rows[row];
    start = vec4f(on_twig(twig, start.xyz), start.w);
    // Most twigs of a branch are too far away. No card is longer than the rest.
    if distance_of(branch, start.xyz) > settings.small.y + 0.6 {
        return nothing();
    }
    var end = rows[row + 1];
    end = vec4f(on_twig(twig, end.xyz), end.w * twig.size);
    var across = rows[row + 2];
    across = vec4f(turn_on_twig(twig, across.xyz), across.w);
    var up = rows[row + 3];
    up = vec4f(turn_on_twig(twig, up.xyz) * twig.bright, up.w);
    let corner = corner_of(vertex);
    let picture = u32(start.w) % 4;
    let plane = floor(start.w / 4.0);
    let kind = branch.place.kind;
    let both = kinds[kind].reach[u32(plane)];
    let reach = select(both.xy, both.zw, picture % 2 == 1);
    let aside = mix(-reach.x, reach.y, corner.x);
    let x = aside / (2.0 * max(reach.x, reach.y));
    let on_branch = mix(start.xyz, end.xyz, corner.y) + across.xyz * aside * end.w;
    let turned_up = turn_on_branch(branch.place, up.xyz);
    var normal = needle_normal(branch, on_tree(branch.place, start.xyz), turned_up)
        + turn_on_branch(branch.place, across.xyz) * x * 0.7;
    if settings.is_model > 0 {
        normal = away_from_trunk(on_tree(branch.place, start.xyz))
            + (normalize(turned_up) + turn_on_branch(branch.place, across.xyz) * x * ROUND)
                * CARD_FACING;
    }
    let uv = vec2f(0.5 + select(x, -x, across.w < 0.0), up.w + corner.y * abs(across.w));
    var result = branch_corner(branch, on_branch, on_tree(branch.place, on_branch), normal,
        // How bright it is, is how long this direction is.
        vec3f(length(up.xyz)), uv, f32(settings.small_first + kinds[kind].small + picture), groups_share(branch));
    result.color = with_leaves(result, branch, 0.55, on_branch.x);
    result.side = vec3f(f32(picture % 2));
    // Pieces of a twig that follow each other agree where they meet.
    result.uneven = kinds[kind].uneven * mix(dice(start.xyz + plane), dice(end.xyz + plane), corner.y);
    return result;
}

// Must match outline.rs.
const GROUP_CORNERS = 8u;

// How far from the camera the middle of a card is, and how far its corners are from there.
fn card_distance(vertex: u32, branch: Branch) -> vec2f {
    let row = vertex / GROUP_CORNERS * 4;
    let aside = (rows[row + 1].xyz + rows[row + 2].xyz) * 0.5;
    let larger = branch.twig.size * branch.place.size * size(branch.tree);
    let middle = on_twig(branch.twig, rows[row].xyz + aside);
    // Wind moves it a little.
    return vec2f(distance_of(branch, middle), length(aside) * larger + 0.3);
}

// A group or a spray. `first` is the first outline of its kind of picture.
fn card_corner(vertex: u32, branch: Branch, first: u32) -> BranchCorner {
    let row = vertex / GROUP_CORNERS * 4;
    let twig = branch.twig;
    let start = vec4f(on_twig(twig, rows[row].xyz), rows[row].w);
    let along = turn_on_twig(twig, rows[row + 1].xyz) * twig.size;
    let across = turn_on_twig(twig, rows[row + 2].xyz) * twig.size;
    // Two corners of the outline are in each row.
    let on_outline = (first + u32(start.w)) * GROUP_CORNERS + vertex % GROUP_CORNERS;
    let corners = rows[settings.outline_row + on_outline / 2];
    let corner = select(corners.zw, corners.xy, on_outline % 2 == 0);
    let up = turn_on_branch(branch.place, turn_on_twig(twig, rows[row + 3].xyz));
    let middle = on_tree(branch.place, start.xyz + (along + across) * 0.5);
    var normal = needle_normal(branch, middle, up)
        + normalize(turn_on_branch(branch.place, across)) * (corner.x - 0.5) * 0.6;
    let on_branch = start.xyz + along * corner.y + across * corner.x;
    let at = on_tree(branch.place, on_branch);
    if settings.is_model > 0 {
        normal = away_from_trunk(at) + up * CARD_FACING;
    }
    var result = branch_corner(branch, on_branch, at, normal,
        vec3f(settings.groups.y * rows[row + 3].w * twig.bright), corner, start.w,
        groups_share(branch));
    result.color = with_leaves(result, branch, corner.y, on_branch.x);
    // Upright cards show the same twigs, so directions aren't those of the card.
    let way = normalize(turn_on_branch(branch.place, along));
    result.along = vec4f(turned(way, branch.angle), 0.0);
    result.side = turned(normalize(cross(way, up)), branch.angle);
    return result;
}

@vertex
fn spray_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    // Nothing is left of those that are close.
    let branch = branch(entry);
    let far = card_distance(vertex, branch);
    if far.x + far.y < settings.sprays.x {
        return nothing();
    }
    return card_corner(vertex, branch, settings.group_pictures);
}

// A tuft needs at least so many pixels to be visible at all, and twice as many to be there
// completely. What is smaller only costs time, and shimmers.
const TUFT_PIXELS = 7.0;
// Hanging lichen is high up, and seen against the sky.
const HANGING_PIXELS = 2.5;
// How much damper it has to be than where a tuft begins to grow, until it has its full size.
const TUFT_GROWS = 0.35;

// `entry` is the number of the tree and how damp its place is.
@vertex
fn tuft_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let row = settings.tuft_row + (vertex & ~3u);
    let start = rows[row];
    let along = rows[row + 1];
    let across = rows[row + 2];
    let look = rows[row + 3];
    let tree = trees[entry.x];
    // Below 0 if it needs height and not damp air: see `Tuft::order`.
    let needs_height = along.w < 0.0;
    let height = saturate((tree.place.y - settings.high.x) / (settings.high.y - settings.high.x));
    let more = select(bitcast<f32>(entry.y) - along.w, height - along.w - 2.0, needs_height);
    if more < 0.0 {
        return nothing();
    }
    let size = size(tree);
    // What is wrapped around wood would have gaps if it were smaller.
    let grown_up = select(mix(0.45, 1.0, saturate(more / TUFT_GROWS)), 1.0, look.w < 0.0);
    let long = max(length(along.xyz), length(across.xyz)) * size * grown_up;
    let angle = turn(tree) / 256.0 * TURN;
    let place = relative_place(tree) + turned(start.xyz, angle) * size;
    let far = max(length(place), 0.1);
    let least = select(TUFT_PIXELS, HANGING_PIXELS, needs_height);
    let share = min(long * forest.pixels / (far * least) - 1.0,
        (TUFTS_END - far) / (TUFTS_END * 0.2));
    if share <= 0.0 {
        return nothing();
    }
    let corner = corner_of(vertex);
    let on_tree = start.xyz + (across.xyz * (corner.x - 0.5) + along.xyz * corner.y) * grown_up;
    let tall = measure(tree).x;
    let part = grown(tree, turned(on_tree, angle) * size, tall);
    var position = relative_place(tree) + part + bend(tree, part, tall);
    let up_down = bob(tree, look.x * size, look.y, forest.time);
    position.y += up_down;
    // What hangs swings, and every tuft at its own moment.
    let hangs = (1.0 - look.z) * corner.y * length(along.xyz) * size;
    let swings = 0.12 + 0.2 * swing(2.3, dot(start.xyz, vec3f(5.1, 3.3, 7.9)));
    position += vec3f(forest.wind.x, 0.0, forest.wind.y) * hangs * swings;
    let normal = mix(away_from_trunk(on_tree), vec3f(0.0, 1.0, 0.0), look.z);
    return BranchCorner(to_clip(position, view), position, turned(normal, angle),
        vec4f(vec3f(abs(look.w)) * tint(tree), across.w), corner, u32(start.w),
        vec2f(0.0, saturate(share)), part, 0.0, vec3f(0.0),
        risen(tree, look.x * size, look.y, up_down), vec4f(0.0));
}

@fragment
fn tuft_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let picture = textureSample(spray_pictures, picture_sampler, corner.uv, corner.layer);
    let side = f32(textureDimensions(spray_pictures).x);
    let least = least_solid(dpdx(corner.uv) * side, dpdy(corner.uv) * side, corner.still,
        max(abs(dpdx(corner.still)), abs(dpdy(corner.still))), LARGE_NOISE);
    if picture.a < least || is_other_level(corner) {
        discard;
        return vec4f();
    }
    return branch_light(corner, picture.rgb, corner.normal);
}

@vertex
fn group_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let branch = branch(entry);
    let far = card_distance(vertex, branch);
    if far.x - far.y > settings.sprays.y || far.x + far.y < settings.small.x {
        return nothing();
    }
    var result = card_corner(vertex, branch, 0);
    // Dividing whole numbers is slow, so it happens here and not for every pixel.
    let number = result.layer;
    let cell = number % (settings.across * settings.across);
    result.layer = number / (settings.across * settings.across);
    result.along.w = f32(cell);
    return result;
}

@vertex
fn whole_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let branch = branch(entry);
    let kind = kinds[branch.place.kind];
    let number = vertex >> 2;
    let row = kind.card_row + number * 4;
    let start = rows[row];
    let along = rows[row + 1];
    let across = rows[row + 2];
    let corner = corner_of(vertex);
    let on_branch = start.xyz + along.xyz * corner.y + across.xyz * corner.x;
    var result = branch_corner(branch, on_branch, on_tree(branch.place, on_branch),
        branch.place.along, vec3f(settings.whole.y),
        vec2f(corner.x, mix(along.w, across.w, corner.y)), start.w,
        vec2f(branch.detailed, branch.near));
    // Leaves are 0.55 along their twig on average.
    result.color = with_leaves(result, branch, 0.55, on_branch.x);
    result.side = turned(branch.place.side, branch.angle);
    // Seen from their edge, cards would only leave thin dashes.
    let middle = relative_place(branch.tree) + turned(on_tree(branch.place,
        start.xyz + (along.xyz + across.xyz) * 0.5), branch.angle) * size(branch.tree);
    let front = turned(turn_on_branch(branch.place, normalize(cross(along.xyz, across.xyz))),
        branch.angle);
    if number >= kind.cards || abs(dot(front, to_eye(middle, view))) < 0.07 {
        result.clip = vec4f(2.0, 2.0, 2.0, 1.0);
    }
    return result;
}

// Metres of wood that one image of bark covers. Must match the baker's trees.rs.
const BARK_SIZE = 1.6;

@vertex
fn wood_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let row = settings.wood_row + vertex / (WOOD_SIDES * 2) * 2;
    let corner = vertex % (WOOD_SIDES * 2);
    let branch = branch(entry);
    let start = on_twig(branch.twig, rows[row].xyz);
    let end = on_twig(branch.twig, rows[row + 1].xyz);
    let along = normalize(end - start + vec3f(1e-7, 0.0, 0.0));
    let helper = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(along.y) < 0.9);
    let right = normalize(cross(along, helper));
    let angle = f32(corner % WOOD_SIDES) / f32(WOOD_SIDES) * TURN;
    let normal = right * cos(angle) + cross(right, along) * sin(angle);
    let is_end = corner >= WOOD_SIDES;
    let radius = rows[row + select(0u, 1u, is_end)].w * branch.twig.size;
    let on_branch = select(start, end, is_end) + normal * min(radius, branch.twig.thick);
    return branch_corner(branch, on_branch, on_tree(branch.place, on_branch),
        turn_on_branch(branch.place, normal), kinds[branch.place.kind].wood,
        // There and back again, so that there is no seam.
        vec2f(abs(f32(corner % WOOD_SIDES) / f32(WOOD_SIDES) - 0.5), on_branch.x / BARK_SIZE),
        f32(kinds[branch.place.kind].bark), groups_share(branch));
}

fn is_other_level(corner: BranchCorner) -> bool {
    let noise = noise(corner.clip.xy);
    return noise < corner.share.x || noise >= corner.share.y;
}

// A number from 0 to 1 for a place.
fn speckle(place: vec3f) -> f32 {
    var p = fract(place * vec3f(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.x + p.y) * p.z);
}

// Between which versions of a picture noise takes over. Must match `CARD_NOISE` in
// pixels.rs.
const SMALL_NOISE = vec2f(2.5, 5.0);
const LARGE_NOISE = vec2f(0.3, 2.5);

// How solid a pixel of a card has to be to get drawn. `x` and `y` are how many pixels
// of the picture there are from one pixel on the screen to the next, and `places` how
// far it is on the tree.
//
// Close up, the most solid pixels are drawn. Far away needles are thinner than a
// pixel, so none is solid. There a third of the pixels is drawn where needles cover a
// third. Which ones is noise that sticks to the card.
fn least_solid(x: vec2f, y: vec2f, still: vec3f, places: vec3f, range: vec2f) -> f32 {
    // Which size of the picture the sampler reads. It reads twice at a slant.
    let long = max(dot(x, x), dot(y, y));
    let short = min(dot(x, x), dot(y, y));
    let level = 0.5 * log2(max(max(long * 0.25, short), 1e-8));
    let cell = exp2(floor(log2(max(length(places), 1e-6))));
    let luck = 0.02 + 0.98 * speckle(floor(still / cell) + 500.0);
    return mix(0.5, luck, smoothstep(range.x, range.y, level));
}

// Whether small cards draw this pixel, or else groups.
fn is_for_small(corner: BranchCorner) -> bool {
    let shown = 1.0 - smoothstep(settings.small.x, settings.small.y, length(corner.position));
    return noise(corner.clip.xy) < shown;
}

// Whether groups draw this pixel, or else sprays.
fn is_for_groups(corner: BranchCorner) -> bool {
    let shown = 1.0 - smoothstep(settings.sprays.x, settings.sprays.y, length(corner.position));
    return noise(corner.clip.xy) < shown;
}

fn branch_light(corner: BranchCorner, color: vec3f, normal: vec3f) -> vec4f {
    let facing = normalize(normal);
    // Shadows come from whole branches, which are a little beside the twigs.
    var sun = 0.0;
    if dot(facing, TO_SUN) > -LEAF_SOFTNESS {
        sun = sun_share(corner.position, facing, 0.04, NEEDLES, corner.clip.xy);
    }
    let sky_light = sky_light(corner.position, facing, LEAF_SOFTNESS);
    let reflected = color * color * corner.color.rgb;
    let light = lit(reflected, facing, corner.color.a, LEAF_SOFTNESS,
        corner.position, view.haze, sun, sky_light,
        needles_shine(sky_light, LEAF_SOFTNESS),
        through_needles(reflected, corner.position, sun, view) * leaf_share(reflected));
    return with_risen(light, corner.position, corner.risen);
}

// How something in a picture lies: how much it leans along the twig and to its side adds to
// the direction of the card. `sky` is how much more of the sky it sees than the average of
// its picture. Must match `direction` in lying.rs.
struct Lying {
    direction: vec3f,
    sky: f32,
}

fn lying(facing: vec4f, along: vec3f, side: vec3f) -> Lying {
    let aside = (facing.rb - 0.5) * 4.0 * CARD_FACING;
    return Lying(along * aside.x + side * aside.y, facing.g * 2.0);
}

// The light on something that lies like this.
fn leaning_light(corner: BranchCorner, color: vec3f, normal: vec3f, lying: Lying) -> vec4f {
    var shaded = corner;
    shaded.color.a *= lying.sky;
    return branch_light(shaded, color, normal + lying.direction);
}

// How fast something changes from pixel to pixel has to be known before an "if", so all
// of these start with that.

@fragment
fn small_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let picture = textureSample(materials, material_sampler, corner.uv, corner.layer);
    let side = f32(textureDimensions(materials).x);
    let least = least_solid(dpdx(corner.uv) * side, dpdy(corner.uv) * side, corner.still,
        max(abs(dpdx(corner.still)), abs(dpdy(corner.still))), SMALL_NOISE);
    // The very edge of a tip's picture could show its other end.
    let is_past_tip = corner.side.x > 0.5 && corner.uv.y > 0.985;
    if picture.a < least || is_past_tip || is_other_level(corner) || !is_for_small(corner) {
        discard;
        return vec4f();
    }
    let across = abs(corner.uv.x - 0.5) * 3.2 - 0.8;
    let color = max(picture.rgb * (1.0 + corner.uneven * across), vec3f(0.0));
    return branch_light(corner, color, corner.normal);
}

@fragment
fn group_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let part = 1.0 / f32(settings.across);
    let row = floor(corner.along.w * part);
    let cell = vec2f(corner.along.w - row * f32(settings.across), row);
    let side = f32(textureDimensions(group_pictures).x) * part;
    // This stays away from the edge, where the next picture begins.
    let within = clamp(corner.uv, vec2f(1.0 / side), vec2f(1.0 - 1.0 / side));
    let uv = (cell + within) * part;
    let picture = textureSample(group_pictures, material_sampler, uv, corner.layer);
    let facing = textureSample(group_facing, material_sampler, uv, corner.layer);
    let least = least_solid(dpdx(corner.uv) * side, dpdy(corner.uv) * side, corner.still,
        max(abs(dpdx(corner.still)), abs(dpdy(corner.still))), LARGE_NOISE);
    if picture.a * settings.groups.x < least || is_other_level(corner) || is_for_small(corner)
        || !is_for_groups(corner) {
        discard;
        return vec4f();
    }
    return leaning_light(corner, picture.rgb, corner.normal,
        lying(facing, corner.along.xyz, corner.side));
}

@fragment
fn spray_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let picture = textureSample(spray_pictures, picture_sampler, corner.uv, corner.layer);
    let facing = textureSample(spray_facing, picture_sampler, corner.uv, corner.layer);
    let side = f32(textureDimensions(spray_pictures).x);
    let least = least_solid(dpdx(corner.uv) * side, dpdy(corner.uv) * side, corner.still,
        max(abs(dpdx(corner.still)), abs(dpdy(corner.still))), LARGE_NOISE);
    if picture.a < least || is_other_level(corner) || is_for_groups(corner) {
        discard;
        return vec4f();
    }
    return leaning_light(corner, picture.rgb, corner.normal,
        lying(facing, corner.along.xyz, corner.side));
}

@fragment
fn whole_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let picture = textureSample(branch_pictures, picture_sampler, corner.uv, corner.layer);
    let facing = textureSample(branch_facing, picture_sampler, corner.uv, corner.layer);
    let side = f32(textureDimensions(branch_pictures).x);
    let least = least_solid(dpdx(corner.uv) * side, dpdy(corner.uv) * side, corner.still,
        max(abs(dpdx(corner.still)), abs(dpdy(corner.still))), LARGE_NOISE);
    if picture.a * settings.whole.x < least || is_other_level(corner) {
        discard;
        return vec4f();
    }
    // The picture says how needles lie on the branch. Away from the trunk comes on top.
    let away = max(length(corner.still.xz), 0.05);
    let lab = vec3f(corner.still.x / away * 0.55, 0.3, corner.still.z / away * 0.55);
    let normal = select(lab, away_from_trunk(corner.still), settings.is_model > 0)
        + cross(corner.side, corner.normal) * CARD_FACING;
    return leaning_light(corner, picture.rgb, normal, lying(facing, corner.normal, corner.side));
}

// For shadows.
@fragment
fn whole_depth(corner: BranchCorner) {
    let solid = textureSample(branch_pictures, picture_sampler, corner.uv, corner.layer).a;
    if solid * settings.whole.x < 0.5 || is_other_level(corner) {
        discard;
    }
}

@fragment
fn wood_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let bark = textureSample(materials, material_sampler, corner.uv, corner.layer).rgb;
    if is_other_level(corner) {
        discard;
    }
    return branch_light(corner, select(vec3f(1.0), bark, settings.is_model > 0), corner.normal);
}

// Sprays have the wood of their twigs in the picture.
@fragment
fn twig_wood_fragment(corner: BranchCorner) -> @location(0) vec4f {
    let bark = textureSample(materials, material_sampler, corner.uv, corner.layer).rgb;
    if is_other_level(corner) || !is_for_groups(corner) {
        discard;
    }
    return branch_light(corner, bark, corner.normal);
}
