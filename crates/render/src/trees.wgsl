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
// Must match trees.rs.
const REPEATS = 64.0;
const LONGEST_BRANCH = 32.0;
// Materials from this number on are in `barks`. Must match impostor.rs.
const GROWN_BARK = 128u;
// Leaves on the ground say how they really lie. For their light, this much is added upwards, so
// that one can't see that they are flat.
const LEAF_UPWARDS = 0.4;
// How steep a normal map can be. Must match impostor.rs.
const STEEPEST_LEAF = 1.5;
// This material is that of the ground. Must match impostor.rs.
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
    // How high above the ground a trunk is here, in metres. Much for everything else.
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
// Must match `leaf_share` in trees.rs.
fn leaf_share(color: vec3f) -> f32 {
    return saturate((color.g / max(color.r, 1e-4) - 1.1) * 5.0);
}

fn with_leaf_tint(color: vec3f, tint: vec3f) -> vec3f {
    return color * mix(vec3f(1.0), tint, leaf_share(color));
}

// Which way wind and light have pulled a tree while it grew, along x and z. At
// most 1 long.
fn pull(tree: Tree) -> vec2f {
    // Four bits each, with a sign.
    return forest.are_trees * vec2f(f32(i32(tree.look << 11) >> 28), f32(i32(tree.look << 7) >> 28)) / 7.0;
}

// How much longer branches are in a direction. The wind kills the buds on its
// side, and there is little light on the side of other trees.
fn reach(pull: vec2f, direction: vec2f) -> f32 {
    let along = dot(pull, direction);
    return 1.0 + along * select(0.6, 0.3, along > 0.0);
}

// How far a trunk leans at a height. Must match `LEAN` in forest_data.rs.
fn lean(pull: vec2f, height: f32, tall: f32) -> vec3f {
    let up = saturate(height / tall);
    return vec3f(pull.x, 0.0, pull.y) * tall * 0.045 * up * up;
}

// How many metres something on the ground rises for each metre along its x axis. Must
// match `tilt` in trees.rs.
fn tilt(tree: Tree) -> f32 {
    return (1.0 - forest.are_trees) * f32(i32(tree.look << 7) >> 24) / 100.0;
}

// How many metres a trunk bulges out downhill, for each metre that the ground falls on 1 m. A
// guess, by eye.
const BELLY = 0.55;

// The belly of a trunk on a slope: soil that creeps downhill pushes a young tree over, and it
// grows upright again above that. `direction` is where a part is, seen from the trunk's middle.
fn belly(tree: Tree, height: f32, direction: vec2f, tall: f32) -> vec2f {
    let foot = foot(tree);
    if foot.y == 0.0 {
        return vec2f(0.0);
    }
    let down = downhill(tree);
    // Widest at 1 m, and nothing left at 3.5 m. Less on small trees.
    let up = smoothstep(-0.6, 1.0, height) * (1.0 - smoothstep(1.0, 3.5, height));
    // The uphill side follows only a little.
    let side = mix(0.35, 1.0, 0.5 + 0.5 * dot(direction, down));
    return down * foot.x * foot.y * BELLY * up * side * saturate(tall / 20.0);
}

// Moves a part of a tree to where it is after a life in wind and shade.
fn grown(tree: Tree, part: vec3f, tall: f32) -> vec3f {
    let pull = pull(tree);
    let out = length(part.xz);
    let direction = part.xz / max(out, 1e-3);
    // Only branches, and not the trunk.
    let branch = max(out - tall * 0.018, 0.0);
    let aside = direction * branch * (reach(pull, direction) - 1.0)
        + belly(tree, part.y, direction, tall);
    return part + vec3f(aside.x, 0.0, aside.y) + lean(pull, part.y, tall);
}

// Must match trees.rs. Everything that swings does so a whole number of times
// in it, so that nothing jumps when the time starts again.
const WIND_CYCLE = 600.0;

fn swing(period: f32, phase: f32) -> f32 {
    return swing_at(period, phase, forest.time);
}

fn swing_at(period: f32, phase: f32, time: f32) -> f32 {
    return sin(round(WIND_CYCLE / period) * TURN / WIND_CYCLE * time + phase);
}

// How far the wind moves a part of a tree. `part` is its place in the tree, in
// metres and already turned. The same for meshes and pictures, so that they
// stay together while a tree fades from one to the other.
fn bend(tree: Tree, part: vec3f, tall: f32) -> vec3f {
    // Gusts are waves that travel with the wind, 300 to 800 m apart.
    let downwind = dot(tree.place.xz, normalize(forest.wind + vec2f(1e-5, 0.0)));
    let beside = dot(tree.place.xz, vec2f(0.007, -0.004));
    let gust = 0.55 + 0.25 * swing(29.0, -downwind * 0.016 + beside)
        + 0.2 * swing(17.0, -downwind * 0.021 - beside * 1.7);
    // Tall trees swing slowly, and every tree at its own moment.
    let luck = turn(tree) * 0.7;
    let period = 1.5 + tall * 0.06;
    let sway = 0.6 + 0.4 * swing(period, luck);
    let aside = 0.25 * swing(period * 1.3, luck * 1.9);
    let up = saturate(part.y / tall);
    let far = tall * 0.022 * gust * up * up;
    let along = forest.wind * sway + vec2f(-forest.wind.y, forest.wind.x) * aside;
    return vec3f(along.x, 0.0, along.y) * far * forest.are_trees;
}

// How far a branch moves up and down in the wind, on top of that. It turns
// around the place where it leaves the trunk, as one stiff piece: `out` is how
// far away that is in metres, and `moment` is the same for the whole branch.
// Trunks have an `out` of 0, so their bark keeps still.
fn bob(tree: Tree, out: f32, moment: f32, time: f32) -> f32 {
    return length(forest.wind) * out * 0.035 * swing_at(1.9, turn(tree) + moment * TURN, time);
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
    let shade = vec4f(color.rgb * color.rgb * tint(tree), normal.w);
    return Corner(to_clip(place, view), place, turned(facing, angle), shade, uv * REPEATS,
        u32(color.a * 255.0 + 0.5), share,
        leaf_tint(tree, uv.y * REPEATS, part.y / tall), branch.y * BARK_STEPS,
        risen(tree, out, branch.y, up_down), above(tree, part, branch.x));
}

fn above(tree: Tree, part: vec3f, out: f32) -> f32 {
    if out > 0.0 || forest.are_trees == 0.0 {
        return 100.0;
    }
    return part.y + foot(tree).x * dot(part.xz, downhill(tree));
}

// Up to where dirt gets into the cracks of bark, in metres. A guess, by eye.
const DIRT_HIGH = 0.9;
// Like the needles on the ground.
const DIRT = NEW_LITTER * 0.8;

// The colour of bark with the dust and dirt that packs into it near the ground: first only
// in the cracks, and further down on the plates too. `bark` is the square root of its colour.
fn with_dirt(corner: Corner, color: vec3f, bark: vec3f) -> vec3f {
    let low = saturate(1.0 - corner.above / DIRT_HIGH);
    if low == 0.0 || corner.material == GROUND {
        return color;
    }
    // Cracks are darker than the bark around them.
    var usual = 0.0;
    if corner.material < GROWN_BARK {
        usual = textureSampleLevel(materials, material_sampler, corner.uv, corner.material, 5.0).g;
    } else {
        let first = corner.material - GROWN_BARK + u32(corner.bark);
        usual = textureSampleLevel(barks, material_sampler, corner.uv, first, 5.0).g;
    }
    let plate = smoothstep(0.6, 1.2, bark.g / max(usual, 0.01));
    let much = 0.9 * smoothstep(0.0, 0.5, low * 1.5 - plate);
    // Still a little of the bark's light and dark.
    return mix(color, DIRT * mix(0.75, 1.15, plate), much);
}

// Set when the pipelines are made, so that trees don't pay for what only the floor has.
override ARE_LOW: bool = false;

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
    let right = dpdx(corner.position.xz);
    let down = dpdy(corner.position.xz);
    if is_hole(corner, 1.0) {
        discard;
        return vec4f();
    }
    let normal = normalize(corner.normal);
    let place = on_floor(corner.position);
    let ground = forest_floor(place, right, down, normal, corner.uv.x, 0.0);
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

fn mesh_light(corner: Corner, material: vec4f, lie: Lie) -> vec4f {
    let color = with_dirt(corner, corner.color.rgb
        * with_leaf_tint(material.rgb * material.rgb, corner.leaf_tint), material.rgb);
    var normal = normalize(corner.normal);
    // For what it reflects.
    var mirror = normal;
    var shine = 0.0;
    if ARE_LOW && !is_solid(corner.material) {
        if is_large_leaf(corner.material) {
            let bumps = bumpy(corner, normal, lie);
            mirror = bumps.xyz;
            shine = bumps.w;
        }
        normal = normalize(mirror + vec3f(0.0, LEAF_UPWARDS, 0.0));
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
            sun = sun_share(corner.position, normal, 0.0, SMOOTH, corner.clip.xy);
        }
    }
    let crowns = through_crowns(corner.position);
    let sky_light = sky_towards(normal, LEAF_SOFTNESS, crowns);
    var mirrored = needles_shine(sky_light, LEAF_SOFTNESS);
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
    let light = lit(color, normal, open, LEAF_SOFTNESS, corner.position, view.haze, sun,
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

@fragment
fn solid_fragment(corner: Corner) -> @location(0) vec4f {
    return mesh_light(corner, material(corner), lies(corner));
}

@fragment
fn card_fragment(corner: Corner) -> @location(0) vec4f {
    let lie = lies(corner);
    let material = material(corner);
    if is_hole(corner, material.a) {
        discard;
        return vec4f();
    }
    return mesh_light(corner, material, lie);
}

// After a depth prepass, only pixels with a needle are left.
@fragment
fn card_after_depth(corner: Corner) -> @location(0) vec4f {
    return mesh_light(corner, material(corner), lies(corner));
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
    let image = model_number(tree) * u32(ROWS);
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
