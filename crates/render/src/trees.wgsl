// Draws trees: the wood and leaves of near ones, and pictures of far ones.
// shared.wgsl and tree_data.wgsl go before this file.

@group(0) @binding(3) var material_sampler: sampler;
// What the meshes are made of: bark, twigs and so on. The square root of the
// colour, and where there is anything.
@group(0) @binding(4) var materials: texture_2d_array<f32>;
// Every model from every side: its colour, and which way its surface faces.
@group(0) @binding(5) var picture_colors: texture_2d_array<f32>;
@group(0) @binding(6) var picture_normals: texture_2d_array<f32>;
@group(0) @binding(7) var picture_sampler: sampler;
// Large images of bark. The colour is stored like that of the materials.
@group(0) @binding(8) var barks: texture_2d_array<f32>;

// Must match impostor.rs.
const SIDES = 8.0;
// Must match mesh.rs.
const REPEATS = 64.0;
const LONGEST_BRANCH = 32.0;
// Materials from this number on are in `barks`. Must match materials.rs.
const GROWN_BARK = 128u;
// Leaves on the ground say how they really lie. For their light, this much is added upwards, so
// that one can't see that they are flat.
const LEAF_UPWARDS = 0.4;
// How steep a normal map can be. Must match materials.rs.
const STEEPEST_LEAF = 1.5;
// This material is that of the ground. Must match materials.rs.
const GROUND = 127u;
const BARK_STEPS = 16.0;
// See `lit` in shared.wgsl.
const LEAF_SOFTNESS = 0.4;
// The other bits say which level it is: see choose_trees.wgsl.
const TREE_BITS = 0x3FFFFFFFu;
// From how many heights there are pictures, and the angle between them: 30
// degrees. LEVEL_ROW is level with the tree. Must match impostor.rs.
const ROWS = 3.0;
const LEVEL_ROW = 1.0;
const ROW_ANGLE = 0.52359878;

// Set when the pipelines are made, so that trees don't pay for what only the floor has.
override ARE_LOW: bool = false;

struct Corner {
    // "invariant": both passes with a depth prepass get exactly the same depth.
    @builtin(position) @invariant clip: vec4f,
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    // The colour, and how much sky reaches this place.
    @location(2) color: vec4f,
    @location(3) uv: vec2f,
    @location(4) @interpolate(flat) material: u32,
    // Which part of the tree this level of detail draws, from 0 to 1.
    @location(5) @interpolate(flat) share: vec2f,
    @location(6) leaf_tint: vec3f,
    // How many barks after the first one a trunk has here.
    @location(7) bark: f32,
    // See `risen`.
    @location(8) risen: f32,
    // How high above the ground a trunk is here, in metres. Much for everything else. Rocks and
    // logs that say how much moss they have: `MOSS_SAID` and how much, from 0 to 1.
    @location(9) above: f32,
}

// A number from 0 to 1 for every pixel, without a visible pattern. While a tree
// fades from one level to the next, one takes the pixels below a number, and the
// other takes the rest. ("Interleaved gradient noise")
fn noise(pixel: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(floor(pixel) + view.moment * 5.588238, vec2f(0.06711056, 0.00583715))));
}

fn tint(tree: Tree) -> vec3f {
    let amount = f32((tree.look >> 13) & 15) / 15.0;
    return mix(vec3f(0.75, 0.85, 0.9), vec3f(1.25, 1.1, 0.8), amount);
}

// What to multiply leaves with. `along` goes from 0 where their twig begins to 1
// at its tip, and `up` from the ground to the top of the tree.
fn leaf_tint(tree: Tree, along: f32, up: f32) -> vec3f {
    let colors = forest.leaves[model_number(tree)];
    let twig = mix(colors.near_branch.rgb, colors.tips.rgb, saturate(along));
    return mix(twig, colors.top.rgb, colors.top.a * saturate(up));
}

// Leaves are green and wood isn't, so the pictures needn't say which is which.
// Must match `leaf_share` in forest.rs.
fn leaf_share(color: vec3f) -> f32 {
    return saturate((color.g / max(color.r, 1e-4) - 1.1) * 5.0);
}

fn with_leaf_tint(color: vec3f, tint: vec3f) -> vec3f {
    return color * mix(vec3f(1.0), tint, leaf_share(color));
}

// How many metres a part of a branch has risen since the frame before, given how far up it
// is now. Swaying to the side is left out: close to the camera it is much less, except in
// the tops of the smallest trees.
fn risen(tree: Tree, out: f32, moment: f32, now: f32) -> f32 {
    // Always the same for shadows, and without smooth edges.
    if forest.time == forest.time_before {
        return 0.0;
    }
    return now - bob(tree, out, moment, forest.time_before);
}

// Metres that something 1 m away can rise in one frame, at most: about 28 pixels of 1080.
// Must match smooth.wgsl and smooth.rs.
const MOST_RISEN = 0.03;

// A colour, with how far its place has risen as its fourth number, for smooth.wgsl. Nothing
// else needs that one, and a picture of its own took 0.1 to 0.3 ms. It has room for 256
// steps, so slow movement gets finer ones. 1 means that nothing moves, as on the ground.
fn with_risen(light: vec3f, position: vec3f, risen: f32) -> vec4f {
    let part = clamp(risen / dot(position, view.forward) / MOST_RISEN, -1.0, 1.0);
    let step = sign(part) * sqrt(abs(part)) * 126.0;
    return vec4f(light, select((127.0 + step) / 255.0, 1.0, risen == 0.0));
}

// Must match `set_moss` in forest.rs.
const MOSS_STEPS = 30.0;
const MOSS_SAID = 200.0;

// 0 if a thing has the moss of its model, or else 1 more than how much it has.
fn moss_steps(tree: Tree) -> u32 {
    // Without a picture of moss, those bits are a part of the height.
    return select(0u, bitcast<u32>(tree.place.y) & 31u, forest.bumpy.y > 0u);
}

// The square roots of what rock and rotten wood get multiplied with, where a model has moss that
// has to go. As in the baker's floor.rs.
const BARE_ROCK = vec3f(0.886, 0.886, 0.894);
const BARE_WOOD = vec3f(0.886, 0.808, 0.745);

@vertex
fn mesh_vertex(
    @location(0) entry: u32,
    @location(1) position: vec3f,
    @location(2) normal: vec4f,
    @location(3) color: vec4f,
    @location(4) uv: vec2f,
    @location(5) branch: vec2f,
) -> Corner {
    return mesh_corner(entry, position, normal, color, uv, branch);
}

fn mesh_corner(
    entry: u32,
    position: vec3f,
    // The direction, and how much sky reaches this place.
    normal: vec4f,
    // The square root of a colour to multiply with, and which material.
    color: vec4f,
    uv: vec2f,
    // How far out along its branch, and at which moment that moves.
    branch: vec2f,
) -> Corner {
    let tree = trees[entry & TREE_BITS];
    let all = shares(tree);
    // The near mesh, or the simpler one.
    let share = select(vec2f(all.x, all.y), vec2f(0.0, all.x), entry >> 30 == 0);
    let angle = turn(tree) / 256.0 * TURN;
    var part = grown(tree, turned(position, angle) * size(tree), measure(tree).x);
    part.y += position.x * size(tree) * tilt(tree);
    // What is tilted faces another way.
    let facing = vec3f(normal.x - tilt(tree) * normal.y, normal.yz);
    let tall = measure(tree).x;
    let out = branch.x * LONGEST_BRANCH * size(tree);
    let up_down = bob(tree, out, branch.y, forest.time);
    let moved = bend(tree, part, tall) + vec3f(0.0, up_down, 0.0);
    let place = relative_place(tree) + part + moved;
    var material = u32(color.a * 255.0 + 0.5);
    var own = color.rgb * color.rgb;
    if ARE_LOW && moss_steps(tree) > 0u {
        // Moss comes back in `with_moss`, as much as this one has.
        let is_wood = model_number(tree) >= forest.bumpy.w;
        let bare = select(BARE_ROCK, BARE_WOOD, is_wood);
        let is_moss = material == forest.bumpy.y;
        own = mix(own, bare * bare, select(leaf_share(own), 1.0, is_moss));
        if is_moss {
            material = select(forest.bumpy.z & 255u, forest.bumpy.z >> 8u, is_wood);
        }
    }
    let shade = vec4f(own * tint(tree), normal.w);
    // Bark that hasn't grown for this trunk doesn't say how old it is.
    let old = LAST_BARK * saturate((tall - TALL.x) / (TALL.y - TALL.x));
    return Corner(to_clip(place, view), place, turned(facing, angle), shade, uv * REPEATS,
        material, share, leaf_tint(tree, uv.y * REPEATS, part.y / tall),
        select(old, branch.y * BARK_STEPS, material >= GROWN_BARK),
        risen(tree, out, branch.y, up_down), above(tree, part, branch.x));
}

fn above(tree: Tree, part: vec3f, out: f32) -> f32 {
    if ARE_LOW {
        let moss = moss_steps(tree);
        return select(MOSS_SAID + (f32(moss) - 1.0) / MOSS_STEPS, 100.0, moss == 0u);
    }
    if out > 0.0 || forest.are_trees == 0.0 {
        return 100.0;
    }
    return part.y + foot(tree).x * dot(part.xz, downhill(tree));
}

// Dirt thins out with the inverse square of how high it is: at this many metres about a sixth is
// left. Then where it ends, in metres. First beside the blanket, then everywhere else, where it
// has no grains. Guesses, by eye.
const DIRT_NEAR = vec2f(0.8, 2.0);
const DIRT_FAR = vec2f(1.0, 1.8);
// How many times as high it gets on the side that faces up a slope of 45 degrees, where it piles
// up against the trunk. On the side that faces down it gets lower by as much.
const DIRT_UPHILL = 2.0;
// Russet, as Ales has seen it.
const DIRT = vec3f(0.180, 0.112, 0.0592);

// How high a trunk is lit like the ground, and how high moss gets at most, in metres. Guesses, by
// eye.
const GROUND_UP = 0.4;
const MOSS_UP = vec2f(0.2, 1.8);
// How much higher moss grows on the driest and the dampest ground, compared to MOSS_UP.
const MOSS_DAMP = vec2f(0.2, 1.3);
// The last of Douglas-fir's barks, of a trunk 2 m thick. Other species count as old as they are
// tall: from 12 m to 52 m.
const LAST_BARK = 5.0;
const TALL = vec2f(12.0, 52.0);

// What goes on from the ground to the lowest part of a trunk, on the floor in layers.
struct FootOfTrunk {
    // 0 everywhere but close to the ground and the camera, or else 1.
    near: f32,
    // Metres above the litter.
    above: f32,
    // What lies right beside the trunk, folded up along it. The same at the edge between both.
    ground: vec3f,
    // Moss as on the ground, and how high it is there, from 0 to 1.
    moss: vec4f,
    // How damp the ground is, and how much of it is below moss, from 0 to 1.
    damp: f32,
    green: f32,
    // Metres along the trunk's side and up, and how many of them a pixel covers.
    place: vec2f,
    pixel: f32,
    // How steeply the ground rises from this side of the trunk, in metres per metre.
    uphill: f32,
}

// Everywhere else.
const NO_FOOT = FootOfTrunk(0.0, 100.0, vec3f(), vec4f(), 0.0, 0.0, vec2f(), 0.0, 0.0);

// How much of a trunk is dirty this high, from 1 at the ground to 0. See DIRT_NEAR.
fn dirt_share(above: f32, dirt: vec2f) -> f32 {
    let here = dirt.x / (dirt.x + above);
    let last = dirt.x / (dirt.x + dirt.y);
    return saturate((here * here - last * last) / (1.0 - last * last));
}

// How high moss gets where it is this damp. Old bark is rough: rain runs down slowly in its cracks,
// and moss has had more time.
fn moss_high(corner: Corner, damp: f32) -> f32 {
    return mix(MOSS_UP.x, MOSS_UP.y, saturate(corner.bark / LAST_BARK))
        * mix(MOSS_DAMP.x, MOSS_DAMP.y, damp);
}

// Whether a place may be part of one. What isn't a trunk is never low: see `above`.
fn is_foot(corner: Corner) -> bool {
    return !ARE_LOW && corner.above < max(moss_high(corner, 1.0), DIRT_NEAR.y) + THICKEST
        && dot(corner.position, corner.position) < BLANKET_ENDS.y * BLANKET_ENDS.y;
}

// `across` and `below` are how far the next pixels are from this place.
fn foot_of_trunk(corner: Corner, across: vec3f, below_it: vec3f) -> FootOfTrunk {
    var foot = NO_FOOT;
    foot.near = 1.0 - blanket_ends(corner.position.xz);
    if foot.near == 0.0 || textureDimensions(mosaic_cells).x == 1u {
        foot.near = 0.0;
        return foot;
    }
    let out = normalize(corner.normal + vec3f(0.0, 1e-4, 0.0)).xz;
    let below = blanket_below(corner.position.xz + out * 0.1);
    foot.above = max(corner.above - below.x, 0.0);
    foot.damp = below.w;
    foot.green = below.z;
    foot.uphill = corner.risen;
    if foot.above < DIRT_NEAR.y {
        let place = on_floor(corner.position) - out * corner.above;
        let right = across.xz - out * across.y;
        let down = below_it.xz - out * below_it.y;
        foot.ground = blanket_floor(place, right, down, below.x, below.y, below.z).color;
    }
    // Moss as large as on the ground, seen from the side that this place faces most. Bark's own
    // places won't do: they are stretched around thick trunks.
    let is_side = abs(out.x) > abs(out.y);
    let right_there = vec2f(select(across.x, across.z, is_side), across.y) / MOSAIC_PICTURE;
    let down_there = vec2f(select(below_it.x, below_it.z, is_side), below_it.y) / MOSAIC_PICTURE;
    let floor = on_floor(corner.position);
    foot.place = vec2f(select(floor.x, floor.y, is_side), corner.above);
    foot.pixel = max(length(across), length(below_it));
    let there = foot.place / MOSAIC_PICTURE;
    let moss = textureSampleGrad(mosaic_colors, ground_sampler, there, MOSS_PICTURE, right_there, down_there);
    foot.moss = vec4f(moss.rgb * moss.rgb, moss.a);
    return foot;
}

// How much dirt hides bark here, from 0 to 1. Single grains stick to it or don't, and fewer do
// further up. Some places catch more than others.
fn soiled(foot: FootOfTrunk, plate: f32) -> f32 {
    let uneven = 0.5 * bumps(foot.place, 2.0).x + 0.5 * bumps(foot.place + 5.0, 8.0).x;
    let reach = mix(0.3, 1.7, uneven) * pow(DIRT_UPHILL, foot.uphill);
    let share = dirt_share(foot.above / reach, DIRT_NEAR)
        * (1.0 - smoothstep(0.5, 1.0, foot.above / DIRT_NEAR.y));
    // Grains of about 2 cm, 8 mm and 4 mm.
    let grains = 0.3 * bumps(foot.place, 64.0).x + 0.35 * bumps(foot.place + 3.0, 128.0).x
        + 0.35 * bumps(foot.place + 7.0, 256.0).x;
    // The first grains stick in cracks.
    let rank = mix(smoothstep(0.25, 0.75, grains), plate, 0.2);
    let sharp = smoothstep(-0.05, 0.05, share * 1.1 - 0.05 - rank);
    // Grains smaller than a pixel would flicker.
    return mix(sharp, share, smoothstep(0.004, 0.02, foot.pixel));
}

// Bark with that in front of it. `plate` is 0 in its cracks and 1 on its plates.
fn with_foot(corner: Corner, foot: FootOfTrunk, bark: vec3f, plate: f32) -> vec3f {
    // Ragged, or it would be a line around the trunk.
    let place = on_floor(corner.position) + vec2f(0.8, -0.6) * foot.above;
    let wide = bumps(place, 4.0).x;
    let small = bumps(place + 9.0, 32.0).x;
    let ragged = 0.6 * wide + 0.4 * small;
    var color = mix(bark, foot.ground, soiled(foot, plate));
    let old = saturate(corner.bark / LAST_BARK);
    let part = foot.above / moss_high(corner, foot.damp);
    // Less where the sun dries it.
    let shaded = -0.12 * dot(normalize(corner.normal), TO_SUN);
    let moss = 0.42 + 0.22 * old + 0.3 * foot.green - part - 0.4 * plate + (ragged - 0.5) * 1.6
        + shaded + (foot.moss.a - 0.5) * 0.5;
    // What lies on the ground has its own moss, so both are the same at the edge between them.
    let grows = smoothstep(0.0, 0.2, moss) * smoothstep(0.05, 0.4, foot.damp)
        * smoothstep(0.0, 0.12, foot.above + 0.06 * (ragged - 0.5))
        * (1.0 - smoothstep(0.7, 1.0, part));
    return mix(color, foot.moss.rgb, grows);
}

// How far bark is from its cracks to its plates here, from 0 to 1.
fn plate_of(corner: Corner, bark: vec3f) -> f32 {
    // Cracks are darker than the bark around them.
    var usual = 0.0;
    if corner.material < GROWN_BARK {
        usual = textureSampleLevel(materials, material_sampler, corner.uv, corner.material, 5.0).g;
    } else {
        let first = corner.material - GROWN_BARK + u32(corner.bark);
        usual = textureSampleLevel(barks, material_sampler, corner.uv, first, 5.0).g;
    }
    return smoothstep(0.6, 1.2, bark.g / max(usual, 0.01));
}

// The colour of bark with the dust and dirt that packs into it near the ground: first only
// in the cracks, and further down on the plates too. `bark` is the square root of its colour.
fn with_dirt(corner: Corner, color: vec3f, bark: vec3f, foot: FootOfTrunk) -> vec3f {
    let low = dirt_share(max(corner.above, 0.0), DIRT_FAR);
    if (low == 0.0 && foot.near == 0.0) || corner.material == GROUND {
        return color;
    }
    let plate = plate_of(corner, bark);
    let much = 0.9 * smoothstep(0.0, 0.5, low * 2.0 - plate);
    // Still a little of the bark's light and dark.
    let dirty = mix(color, DIRT * mix(0.75, 1.15, plate), much);
    if foot.near == 0.0 {
        return dirty;
    }
    return mix(dirty, with_foot(corner, foot, color, plate), foot.near);
}

// Things on the ground have no grown bark. Theirs are large pictures of leaves, and after each
// one its normal map.
fn is_large_leaf(material: u32) -> bool {
    return ARE_LOW && material >= GROWN_BARK;
}

fn material(corner: Corner) -> vec4f {
    // How fast the place changes has to be known before an "if".
    let x = dpdx(corner.uv);
    let y = dpdy(corner.uv);
    // For grown bark this reads something wrong, but that is thrown away.
    let small = textureSample(materials, material_sampler, corner.uv, corner.material % GROWN_BARK);
    if corner.material == GROUND {
        return vec4f(1.0);
    }
    if corner.material < GROWN_BARK {
        return small;
    }
    if is_large_leaf(corner.material) {
        return textureSampleGrad(barks, material_sampler, corner.uv, corner.material - GROWN_BARK, x, y);
    }
    // The wood is younger higher up, so its bark changes from one image to the
    // next. Must match `older` in impostor.rs.
    let first = corner.material - GROWN_BARK + u32(corner.bark);
    let part = fract(corner.bark);
    let young = textureSampleGrad(barks, material_sampler, corner.uv, first, x, y);
    if part < 0.001 {
        return young;
    }
    let old = textureSampleGrad(barks, material_sampler, corner.uv, first + 1u, x, y);
    // Dark cracks come first, and grey plates last.
    return mix(young, old, smoothstep(0.3, 0.7, part - 0.3 * (old.g - young.g)));
}

fn is_hole(corner: Corner, alpha: f32) -> bool {
    let noise = noise(corner.clip.xy);
    return alpha < 0.5 || noise < corner.share.x || noise >= corner.share.y;
}

// The same as the terrain at this place, so that nobody sees where one ends.
@fragment
fn ground_fragment(corner: Corner) -> @location(0) vec4f {
    if is_hole(corner, 1.0) {
        discard;
        return vec4f();
    }
    let normal = normalize(corner.normal);
    let ground = forest_floor(normal, corner.uv.x);
    let bumpy = normalize(normal - vec3f(ground.slope.x, 0.0, ground.slope.y));
    let sun = sun_share(corner.position, normal, 0.0, SMOOTH, corner.clip.xy);
    let open = min(corner.color.a, open_above(corner.position, normal, corner.clip.xy, LOOKS_GROUND));
    return vec4f(lit(ground.color, bumpy, open, 0.0, corner.position, view.haze, sun,
        sky_light(corner.position, bumpy, 0.0), vec3f(), vec3f()), 1.0);
}

// Whether what it is made of has no holes: wood, stone or moss, but no leaves.
fn is_solid(material: u32) -> bool {
    if is_large_leaf(material) {
        return false;
    }
    return material >= GROWN_BARK || (forest.solid[material / 32u] >> (material % 32u) & 1u) == 1u;
}

// What multiplies the picture of moss, and how high its cushions are.
const MOSS_TINT = vec3f(0.88, 0.88, 0.60);
const MOSS_HIGH = 0.035;
// How wide the edge of a patch is, as a part of all moss.
const MOSS_EDGE = 0.12;

struct Mossed {
    // How much of this place is moss, from 0 to 1.
    share: f32,
    // Linear light.
    color: vec3f,
    // How steeply its cushions rise along x and z.
    slope: vec2f,
}

// The moss that grows on a rock or a log: on top first, and further down the more there is.
fn with_moss(corner: Corner, normal: vec3f, lie: Lie) -> Mossed {
    let much = corner.above - MOSS_SAID;
    let here = much * smoothstep(-0.1 - 0.5 * much, 0.45, normal.y);
    if here < 0.01 {
        return Mossed(0.0, vec3f(), vec2f());
    }
    // In patches that belong to the place, so no two rocks have the same ones.
    let high = corner.position.y + view.camera_height;
    let place = on_floor(corner.position) + vec2f(0.8, -0.6) * high;
    let wide = bumps(place, 2.0);
    let small = bumps(place + 37.0, 8.0);
    let patches = 0.6 * wide.x + 0.4 * small.x;
    // Both together are rarely near 0 or 1. This makes every value about equally common.
    let rank = smoothstep(0.12, 0.88, patches);
    let uv = corner.uv * 2.0;
    let picture = textureSampleGrad(materials, material_sampler, uv, forest.bumpy.y,
        lie.x * 2.0, lie.y * 2.0).rgb;
    let least = mix(1.0, -MOSS_EDGE, here);
    // Stems reach out over the edge, and gaps between them don't.
    let share = smoothstep(least, least + MOSS_EDGE, rank + (picture.g - 0.47) * 0.35);
    let slope = (wide.yz * 0.6 + small.yz * 0.4) * MOSS_HIGH;
    return Mossed(share, picture * picture * MOSS_TINT * mix(0.7, 1.25, small.x), slope);
}

fn mesh_light(plain: Corner, seen: vec4f, lie: Lie, foot: FootOfTrunk) -> vec4f {
    var corner = plain;
    var material = seen;
    var normal = normalize(corner.normal);
    var moss = Mossed(0.0, vec3f(), vec2f());
    if ARE_LOW && corner.above >= MOSS_SAID {
        moss = with_moss(corner, normal, lie);
        // What follows wants the square root of the picture, and what to multiply it with.
        let bare = corner.color.rgb * material.rgb * material.rgb;
        material = vec4f(sqrt(mix(bare, moss.color, moss.share)), material.a);
        corner.color = vec4f(1.0, 1.0, 1.0, corner.color.a);
    }
    let color = with_dirt(corner, corner.color.rgb
        * with_leaf_tint(material.rgb * material.rgb, corner.leaf_tint), material.rgb, foot);
    // Ground is matt, and lets no light through. Litter lies against the trunk, less and less
    // steeply, so the light goes on too.
    let as_ground = foot.near * saturate(1.0 - foot.above / GROUND_UP);
    let leans = as_ground * as_ground;
    let bark_normal = normal;
    normal = normalize(normal + vec3f(0.0, 2.5 * leans, 0.0));
    let soft = LEAF_SOFTNESS * (1.0 - leans);
    // For what it reflects.
    var mirror = normal;
    var shine = 0.0;
    if ARE_LOW && corner.material >= forest.bumpy.x && corner.material < GROUND {
        // Moss hides cracks.
        normal = normalize(mix(bumpy_wood(corner, normal, lie), normal, moss.share));
        mirror = normal;
    } else if ARE_LOW && !is_solid(corner.material) {
        if is_large_leaf(corner.material) {
            let bumps = bumpy(corner, normal, lie);
            mirror = bumps.xyz;
            shine = bumps.w;
        }
        normal = normalize(mirror + vec3f(0.0, LEAF_UPWARDS, 0.0));
    }
    if ARE_LOW && moss.share > 0.0 {
        normal = normalize(normal - vec3f(moss.slope.x, 0.0, moss.slope.y) * moss.share);
        mirror = normal;
    }
    var open = corner.color.a;
    let is_leaf = leaf_share(material.rgb * material.rgb) > 0.5;
    // Sides that the sun can't light need no look at its shadows: see `lit`. Leaves and
    // wood look on their own, so that leaves don't run a program with room for the many
    // looks of wood. Together that takes 0.4 ms less, with the same picture.
    var sun = 0.0;
    let is_large = ARE_LOW && is_large_leaf(corner.material);
    if is_large || dot(normal, TO_SUN) > -LEAF_SOFTNESS {
        if is_leaf {
            let leaf = select(LARGE_LEAF, NEEDLES, forest.are_trees > 0.0);
            sun = sun_share(corner.position, normal, 0.0, leaf, corner.clip.xy);
        } else {
            // How the bark lies, not the litter, or it would look inside the trunk.
            let out = select(bark_normal, normal, ARE_LOW);
            sun = sun_share(corner.position, out, 0.0, SMOOTH, corner.clip.xy);
        }
    }
    let crowns = through_crowns(corner.position);
    let sky_light = sky_towards(normal, soft, crowns);
    var mirrored = needles_shine(sky_light, soft) * (1.0 - as_ground);
    if ARE_LOW {
        let is_solid = is_solid(corner.material);
        // Not by how each triangle lies, or one would see them.
        mirrored = sky_shine(corner.position, mirror,
            select(mix(LEAF_REFLECTS, SMOOTH_REFLECTS, shine), WOOD_REFLECTS, is_solid),
            crowns, view, corner.clip.xy);
        // What is green and solid is moss. It is loose, and has little smooth surface.
        mirrored *= select(1.0, 0.4, is_solid && is_leaf);
    }
    var glow = vec3f();
    if ARE_LOW {
        open = min(open, open_above(corner.position, vec3f(0.0, 1.0, 0.0), corner.clip.xy,
            LOOKS_LEAVES));
        if !is_solid(corner.material) {
            glow = through_leaf(color, mirror, corner.position, sun, view)
                + sun_glint(mirror, corner.position, shine * sun, view);
        }
    } else if is_leaf {
        glow = through_needles(color, corner.position, sun, view);
    }
    let light = lit(color, normal, open, soft, corner.position, view.haze, sun,
        sky_light, mirrored, glow);
    return with_risen(light, corner.position, corner.risen);
}

// How the picture of a large leaf lies on the triangle below this pixel.
struct Lie {
    // Where the right and the lower side of its picture are.
    right: vec3f,
    down: vec3f,
    // How fast the place on the picture changes from pixel to pixel.
    x: vec2f,
    y: vec2f,
}

fn direction(v: vec3f) -> vec3f {
    // Triangles that one sees from the side can have none.
    return v / max(length(v), 1e-20);
}

// It has to be known before an "if".
fn lies(corner: Corner) -> Lie {
    let across = dpdx(corner.position);
    let below = dpdy(corner.position);
    if !ARE_LOW {
        return Lie(vec3f(), vec3f(), vec2f(), vec2f());
    }
    let x = dpdx(corner.uv);
    let y = dpdy(corner.uv);
    // The picture can be mirrored.
    let side = select(-1.0, 1.0, x.x * y.y > x.y * y.x);
    return Lie(direction((across * y.y - below * x.y) * side),
        direction((below * x.x - across * y.x) * side), x, y);
}

// `normal` with what the normal map of a large leaf adds to it, and how much the leaf shines: see `slope_pixel` in impostor.rs.
fn bumpy(corner: Corner, normal: vec3f, lie: Lie) -> vec4f {
    let map = textureSampleGrad(barks, material_sampler, corner.uv,
        corner.material - GROWN_BARK + 1u, lie.x, lie.y);
    let slope = (map.ag * 255.0 - 128.0) / 127.0 * STEEPEST_LEAF;
    return vec4f(normalize(normal + lie.right * slope.x + lie.down * slope.y), map.b);
}

// The same for wood, whose normal map is among the small pictures: see `Materials::bumpy`.
fn bumpy_wood(corner: Corner, normal: vec3f, lie: Lie) -> vec3f {
    let map = textureSampleGrad(materials, material_sampler, corner.uv, corner.material + 1u,
        lie.x, lie.y);
    let slope = (map.rg * 255.0 - 128.0) / 127.0 * STEEPEST_LEAF;
    return normalize(normal + lie.right * slope.x + lie.down * slope.y);
}

@fragment
fn solid_fragment(corner: Corner) -> @location(0) vec4f {
    return mesh_light(corner, material(corner), lies(corner), NO_FOOT);
}

@fragment
fn card_fragment(corner: Corner) -> @location(0) vec4f {
    let lie = lies(corner);
    let material = material(corner);
    if is_hole(corner, material.a) {
        discard;
        return vec4f();
    }
    return mesh_light(corner, material, lie, NO_FOOT);
}

// After a depth prepass, only pixels with a needle are left.
@fragment
fn card_after_depth(corner: Corner) -> @location(0) vec4f {
    return mesh_light(corner, material(corner), lies(corner), NO_FOOT);
}

// The feet of trunks near the camera once more, over what is there already. As a part of the
// program above, this slows down every needle, whether it runs for it or not: 0.2 to 1 ms. Like
// this it takes 0.1 to 0.6.
@vertex
fn foot_vertex(
    @location(0) entry: u32,
    @location(1) position: vec3f,
    @location(2) normal: vec4f,
    @location(3) color: vec4f,
    @location(4) uv: vec2f,
    @location(5) branch: vec2f,
) -> Corner {
    // Everything else gets no pixels. A trunk is a little wider than its middle.
    if branch.x > 0.0 || away(trees[entry & TREE_BITS]) > BLANKET_ENDS.y + 5.0 {
        var nowhere: Corner;
        nowhere.clip = vec4f(0.0, 0.0, -1.0, 1.0);
        return nowhere;
    }
    var corner = mesh_corner(entry, position, normal, color, uv, branch);
    // Trunks never rise, so this is free to say how steeply the ground does from here.
    let tree = trees[entry & TREE_BITS];
    let out = normalize(corner.normal + vec3f(0.0, 1e-4, 0.0)).xz;
    corner.risen = -foot(tree).x * dot(out, downhill(tree));
    return corner;
}

@fragment
fn foot_fragment(seen: Corner) -> @location(0) vec4f {
    var corner = seen;
    // Most of a trunk is above its foot. First of all, as reading bark takes longer than this.
    if !is_foot(corner) || is_hole(corner, 1.0) {
        discard;
    }
    let across = dpdx(corner.position);
    let below = dpdy(corner.position);
    let lie = lies(corner);
    let material = material(corner);
    let foot = foot_of_trunk(corner, across, below);
    corner.risen = 0.0;
    return mesh_light(corner, material, lie, foot);
}

@fragment
fn card_depth(corner: Corner) {
    if is_hole(corner, material(corner).a) {
        discard;
    }
}

struct PictureCorner {
    @builtin(position) @invariant clip: vec4f,
    @location(0) position: vec3f,
    // From where the trunk is, to the left and right, and down the picture. See
    // `on_picture`.
    @location(1) place: vec2f,
    // The first image of its model, and which of the sides on it.
    @location(2) @interpolate(flat) image: u32,
    @location(3) @interpolate(flat) side: f32,
    @location(4) @interpolate(flat) angle: f32,
    @location(5) @interpolate(flat) tint: vec3f,
    // Which part of the tree it draws, from 0 to 1: the meshes have what is below that.
    @location(6) @interpolate(flat) share: vec2f,
    @location(7) leaf_tint: vec3f,
    // How much longer branches are to the left and to the right.
    @location(8) @interpolate(flat) reaches: vec2f,
    // Between which heights it is seen from.
    @location(9) @interpolate(flat) row: f32,
    // How far its surface is in front of the picture, in metres, at about its middle.
    @location(10) @interpolate(flat) front: f32,
}

@vertex
fn picture_vertex(
    @builtin(vertex_index) corner: u32,
    @location(0) entry: u32,
) -> PictureCorner {
    let tree = trees[entry & TREE_BITS];
    let measure = measure(tree);
    let middle = vec3f(0.0, measure.x * 0.5, 0.0);
    let to_camera = normalize(to_eye(relative_place(tree) + middle, view) + vec3f(1e-6, 0.0, 0.0));
    // The sine and cosine of the angle that the camera looks down by.
    let up = to_camera.y;
    let flat = sqrt(1.0 - up * up);
    let around = normalize(to_camera.xz);
    // Turned towards the camera in every direction. As tall as a cylinder
    // around the tree looks from there: see impostor.rs.
    let uv = vec2f(f32(corner & 1), f32(corner >> 1));
    let across = vec3f(around.y, 0.0, -around.x);
    let upwards = vec3f(-up * around.x, flat, -up * around.y);
    let ahead = vec3f(flat * around.x, up, flat * around.y);
    let edge = measure.y * abs(up);
    let tall = measure.x * flat + 2.0 * edge;
    let pull = pull(tree);
    let reaches = vec2f(reach(pull, -across.xz), reach(pull, across.xz));
    let beside = select(reaches.y, -reaches.x, uv.x < 0.5);
    let part = across * beside * measure.y
        + upwards * ((1.0 - uv.y) * tall - edge)
        // Through the middle of the tree, not through its foot.
        + ahead * measure.x * 0.5 * up;
    let position = relative_place(tree) + part + lean(pull, part.y, measure.x)
        + bend(tree, part, measure.x);
    let angle = turn(tree) / 256.0 * TURN;
    let side = fract((atan2(around.x, around.y) - angle) / TURN + 1.0) * SIDES;
    let row = clamp(asin(up) / ROW_ANGLE + LEVEL_ROW, 0.0, ROWS - 1.0);
    let image = u32(forest.leaves[model_number(tree)].near_branch.w);
    return PictureCorner(to_clip(position, view), position, vec2f(beside, uv.y), image, side, angle, tint(tree),
        // Whole twigs are smaller than a pixel here. Leaves in view are 0.51 to
        // 0.55 along them on average, and those at the tips are brighter.
        vec2f(shares(tree).y, picture_share(tree)), leaf_tint(tree, 0.55, part.y / measure.x), reaches,
        row, measure.y * 0.5);
}

// How fast the place on the image changes from pixel to pixel. Without this, an
// image can't be read after an "if".
struct Slopes {
    x: vec2f,
    y: vec2f,
}

// The place on the picture, from 0 to 1. Both halves are stretched on their own.
fn on_picture(corner: PictureCorner) -> vec2f {
    let side = select(corner.reaches.y, corner.reaches.x, corner.place.x < 0.0);
    return vec2f(corner.place.x / side * 0.5 + 0.5, corner.place.y);
}

fn slopes(corner: PictureCorner) -> Slopes {
    let uv = on_picture(corner);
    let scale = vec2f(1.0 / SIDES, 1.0);
    return Slopes(dpdx(uv) * scale, dpdy(uv) * scale);
}

// Whether a pixel shows the next one of two pictures. More and more of them do as `part` goes
// from 0 to 1. Blending both took up to 0.7 ms for heights. For sides it also cut off all that
// is elsewhere on the other one, like thin branches and leaning trunks.
// `shift` gives other noise than for the change to a mesh, or one would hide the other.
fn shows_next(corner: PictureCorner, part: f32, shift: vec2f, fade: vec2f) -> bool {
    let place = floor(corner.clip.xy) + shift;
    let luck = fract(52.9829189 * fract(dot(place, vec2f(0.00583715, 0.06711056))));
    return luck < smoothstep(fade.x, fade.y, part);
}

fn image_from(corner: PictureCorner) -> u32 {
    let first = floor(corner.row);
    let next = shows_next(corner, corner.row - first, vec2f(47.0, 113.0), vec2f(0.2, 0.8));
    return corner.image + min(u32(first) + select(0u, 1u, next), u32(ROWS) - 1);
}

// One of the two nearest sides.
fn picture(corner: PictureCorner, slopes: Slopes, pictures: texture_2d_array<f32>) -> vec4f {
    let first = floor(corner.side);
    let next = shows_next(corner, corner.side - first, vec2f(89.0, 31.0), vec2f(0.3, 0.7));
    // All sides are next to each other in one image. This stays away from the
    // edge, where the next side begins.
    let uv = on_picture(corner);
    let within = clamp(uv.x, 0.01, 0.99);
    let side = (first + select(0.0, 1.0, next)) % SIDES;
    return textureSampleGrad(pictures, picture_sampler, vec2f((side + within) / SIDES, uv.y),
        image_from(corner), slopes.x, slopes.y);
}

fn picture_light(corner: PictureCorner, slopes: Slopes, color: vec4f) -> vec4f {
    let normal = picture(corner, slopes, picture_normals).xyz * 2.0 - 1.0;
    let turned_normal = normalize(turned(normal, corner.angle));
    // Deep in a crown there is little sky to reflect. The colour has this already.
    let open_sky = saturate(length(normal) * 2.0 - 1.0);
    let shade = with_leaf_tint(color.rgb * color.rgb, corner.leaf_tint) * corner.tint;
    // The picture is flat and goes through the trunk, but what it shows is around that.
    // As in `mesh_light`: what faces away from the sun needs no look at its shadows.
    var sun = 0.0;
    if dot(turned_normal, TO_SUN) > -LEAF_SOFTNESS {
        sun = sun_share(corner.position, turned_normal, corner.front, NEEDLES, corner.clip.xy);
    }
    let sky_light = sky_light(corner.position, turned_normal, LEAF_SOFTNESS);
    return vec4f(lit(shade, turned_normal, 1.0, LEAF_SOFTNESS, corner.position, view.haze, sun,
        sky_light, needles_shine(sky_light, LEAF_SOFTNESS) * open_sky,
        through_needles(shade, corner.position, sun, view) * leaf_share(shade)), 1.0);
}

fn picture_is_hole(corner: PictureCorner, alpha: f32) -> bool {
    let luck = noise(corner.clip.xy);
    return alpha < 0.5 || luck < corner.share.x || luck >= corner.share.y;
}

@fragment
fn picture_fragment(corner: PictureCorner) -> @location(0) vec4f {
    let slopes = slopes(corner);
    let color = picture(corner, slopes, picture_colors);
    if picture_is_hole(corner, color.a) {
        discard;
        return vec4f();
    }
    return picture_light(corner, slopes, color);
}

@fragment
fn picture_after_depth(corner: PictureCorner) -> @location(0) vec4f {
    let slopes = slopes(corner);
    return picture_light(corner, slopes, picture(corner, slopes, picture_colors));
}

@fragment
fn picture_depth(corner: PictureCorner) {
    if picture_is_hole(corner, picture(corner, slopes(corner), picture_colors).a) {
        discard;
    }
}
