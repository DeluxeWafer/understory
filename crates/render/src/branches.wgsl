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
// Which way everything on those faces, in the branch's own directions.
@group(1) @binding(6) var branch_facing: texture_2d_array<f32>;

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
    // For whole branches: to its side. For groups: the corner of their picture on the
    // image, and its size.
    @location(8) @interpolate(flat) side: vec3f,
}

// A branch on a tree.
struct Branch {
    tree: Tree,
    place: Place,
    tip: vec4f,
    angle: f32,
    // Which part of it is groups, and which part isn't a picture of the whole tree.
    detailed: f32,
    near: f32,
}

fn branch(entry: vec2u) -> Branch {
    let tree = trees[entry.x];
    let place = places[entry.y & 0xFFFF];
    return Branch(tree, place, kinds[place.kind].tip, turn(tree) / 256.0 * TURN,
        f32(entry.y >> 16) / 65535.0, shares(tree).y);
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
    let up_down = bob(tree, max(on_branch.x, 0.0) * branch.place.size * size, moment);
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
        vec4f(color * tint(tree), light), uv, u32(layer), share, part, 0.0, vec3f(0.0));
}

// The colour of leaves at a corner, given how far along their twig they are. Thin wood
// in the same picture gets it too: telling them apart in every pixel takes too long.
fn with_leaves(corner: BranchCorner, tree: Tree, along: f32) -> vec4f {
    let leaves = leaf_tint(tree, along, corner.still.y / measure(tree).x);
    return vec4f(corner.color.rgb * leaves, corner.color.a);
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

@vertex
fn small_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let row = vertex & ~3u;
    let start = rows[row];
    let end = rows[row + 1];
    let across = rows[row + 2];
    let up = rows[row + 3];
    let corner = corner_of(vertex);
    let branch = branch(entry);
    let picture = u32(start.w) % 4;
    let plane = floor(start.w / 4.0);
    let both = settings.reach[u32(plane)];
    let reach = select(both.xy, both.zw, picture % 2 == 1);
    let aside = mix(-reach.x, reach.y, corner.x);
    let x = aside / (2.0 * max(reach.x, reach.y));
    let on_branch = mix(start.xyz, end.xyz, corner.y) + across.xyz * aside * end.w;
    let turned_up = turn_on_branch(branch.place, up.xyz);
    let normal = needle_normal(branch, on_tree(branch.place, start.xyz), turned_up)
        + turn_on_branch(branch.place, across.xyz) * x * 0.7;
    let uv = vec2f(0.5 + select(x, -x, across.w < 0.0), up.w + corner.y * abs(across.w));
    var result = branch_corner(branch, on_branch, on_tree(branch.place, on_branch), normal,
        vec3f(1.0), uv, f32(picture), groups_share(branch));
    // Pieces of a twig that follow each other agree where they meet.
    result.uneven = settings.uneven * mix(dice(start.xyz + plane), dice(end.xyz + plane), corner.y);
    // Nothing is left of these. No card is longer than the rest.
    if length(result.position) > settings.small.y + 0.3 {
        result.clip = vec4f(2.0, 2.0, 2.0, 1.0);
    }
    return result;
}

// Must match `OUTLINE` in the baker's trees.rs.
const GROUP_CORNERS = 8u;
const OUTLINE = array<vec2f, 8>(vec2f(0.44, 0.0), vec2f(0.56, 0.0), vec2f(0.98, 0.42),
    vec2f(0.92, 0.68), vec2f(0.62, 0.99), vec2f(0.38, 0.99), vec2f(0.08, 0.68), vec2f(0.02, 0.42));

@vertex
fn group_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let row = vertex / GROUP_CORNERS * 4;
    let start = rows[row];
    let along = rows[row + 1].xyz;
    let across = rows[row + 2].xyz;
    var corner = corner_of(vertex);
    if settings.is_model > 0 {
        var outline = OUTLINE;
        corner = outline[vertex % GROUP_CORNERS];
    }
    let branch = branch(entry);
    let up = turn_on_branch(branch.place, rows[row + 3].xyz);
    let middle = on_tree(branch.place, start.xyz + (along + across) * 0.5);
    var normal = needle_normal(branch, middle, up)
        + normalize(turn_on_branch(branch.place, across)) * (corner.x - 0.5) * 0.6;
    let on_branch = start.xyz + along * corner.y + across * corner.x;
    let at = on_tree(branch.place, on_branch);
    if settings.is_model > 0 {
        normal = away_from_trunk(at) + up * CARD_FACING;
    }
    var result = branch_corner(branch, on_branch, at, normal,
        vec3f(settings.groups.y * rows[row + 3].w), corner, start.w, groups_share(branch));
    // Dividing whole numbers is slow, so it happens here and not for every pixel.
    let number = u32(start.w);
    let cell = number % (settings.across * settings.across);
    result.layer = number / (settings.across * settings.across);
    result.side = vec3f(f32(cell % settings.across), f32(cell / settings.across), 1.0)
        / f32(settings.across);
    result.color = with_leaves(result, branch.tree, corner.y);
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
    result.color = with_leaves(result, branch.tree, 0.55);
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

// Metres of wood that one image of bark covers, and its number. Must match the baker's
// trees.rs.
const BARK_SIZE = 1.6;
const YOUNG_BARK = 1.0;

@vertex
fn wood_vertex(@builtin(vertex_index) vertex: u32, @location(0) entry: vec2u) -> BranchCorner {
    let row = settings.wood_row + vertex / (WOOD_SIDES * 2) * 2;
    let start = rows[row];
    let end = rows[row + 1];
    let corner = vertex % (WOOD_SIDES * 2);
    let branch = branch(entry);
    let along = normalize(end.xyz - start.xyz + vec3f(1e-7, 0.0, 0.0));
    let helper = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(along.y) < 0.9);
    let right = normalize(cross(along, helper));
    let angle = f32(corner % WOOD_SIDES) / f32(WOOD_SIDES) * TURN;
    let normal = right * cos(angle) + cross(right, along) * sin(angle);
    let ring = select(start, end, corner >= WOOD_SIDES);
    let on_branch = ring.xyz + normal * ring.w;
    return branch_corner(branch, on_branch, on_tree(branch.place, on_branch),
        turn_on_branch(branch.place, normal), settings.wood,
        // There and back again, so that there is no seam.
        vec2f(abs(f32(corner % WOOD_SIDES) / f32(WOOD_SIDES) - 0.5), on_branch.x / BARK_SIZE),
        YOUNG_BARK, groups_share(branch));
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
// impostor.rs.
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

fn branch_light(corner: BranchCorner, color: vec3f, normal: vec3f) -> vec4f {
    let facing = normalize(normal);
    // Shadows come from whole branches, which are a little beside the twigs.
    let sun = sun_share(corner.position, facing, 0.04, NEEDLES, corner.clip.xy);
    return vec4f(lit(color * color * corner.color.rgb, facing, corner.color.a, LEAF_SOFTNESS,
        corner.position, view.haze, sun, shadows.sky), 1.0);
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
    let is_past_tip = corner.layer % 2 == 1 && corner.uv.y > 0.985;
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
    let side = f32(textureDimensions(group_pictures).x) * corner.side.z;
    // This stays away from the edge, where the next picture begins.
    let within = clamp(corner.uv, vec2f(0.5 / side), vec2f(1.0 - 0.5 / side));
    let uv = corner.side.xy + within * corner.side.z;
    let picture = textureSample(group_pictures, material_sampler, uv, corner.layer);
    let least = least_solid(dpdx(corner.uv) * side, dpdy(corner.uv) * side, corner.still,
        max(abs(dpdx(corner.still)), abs(dpdy(corner.still))), LARGE_NOISE);
    if picture.a * settings.groups.x < least || is_other_level(corner) || is_for_small(corner) {
        discard;
        return vec4f();
    }
    return branch_light(corner, picture.rgb, corner.normal);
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
    let on_branch = (facing.xyz - 0.5) * 4.0;
    let away = max(length(corner.still.xz), 0.05);
    let lab = vec3f(corner.still.x / away * 0.55, 0.3, corner.still.z / away * 0.55);
    let normal = select(lab, away_from_trunk(corner.still), settings.is_model > 0)
        + corner.normal * on_branch.x + cross(corner.side, corner.normal) * on_branch.y
        + corner.side * on_branch.z;
    return branch_light(corner, picture.rgb, normal);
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
