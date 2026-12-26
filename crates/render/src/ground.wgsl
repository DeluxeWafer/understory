// What the ground looks like: low plants, needles, soil and rock. For the terrain, and for things
// that are made of the same. shared.wgsl goes before this file.

// Linear light, not sRGB.
const LEAST_GREEN = 0.62;
const ALL_GREEN = 0.72;
const LUSH = 0.3;
const GROWTH = 0.5;
const USUAL_GROWTH = 128.0 / 255.0;
const LOW_PLANTS = vec3f(0.060, 0.098, 0.028);
// Dry ones are nearly white, and wet ones dark.
const TWIGS = vec3f(0.42, 0.40, 0.37);
const SOIL = vec3f(0.150, 0.110, 0.075);
// Fallen needles, twigs and scales of bark: old and new ones.
const OLD_LITTER = vec3f(0.060, 0.040, 0.026);
const NEW_LITTER = vec3f(0.225, 0.140, 0.074);
const ROCK = vec3f(0.215, 0.212, 0.205);

// A number from 0 to 1 for every square, the same every time. ("PCG")
fn luck(square: vec2i) -> f32 {
    let mixed = (u32(square.x) * 1664525u + u32(square.y)) * 747796405u + 2891336453u;
    let word = ((mixed >> ((mixed >> 28u) + 4u)) ^ mixed) * 277803737u;
    return f32((word >> 22u) ^ word) / 4294967295.0;
}

// The noise repeats after this many metres. A power of two, like all of `squares`.
const REPEAT = 1024.0;

// Smooth bumps with a number of squares per metre: the height from 0 to 1, and how
// steeply that rises along x and z.
fn bumps(place: vec2f, squares: f32) -> vec3f {
    let at = place * squares;
    let square = floor(at);
    let part = at - square;
    let last = i32(REPEAT * squares) - 1;
    let first = vec2i(square) & vec2i(last);
    let next = (first + 1) & vec2i(last);
    let a = luck(first);
    let b = luck(vec2i(next.x, first.y));
    let c = luck(vec2i(first.x, next.y));
    let d = luck(next);
    let blend = part * part * (3.0 - 2.0 * part);
    let slope = 6.0 * part * (1.0 - part) * squares;
    let k = a - b - c + d;
    return vec3f(
        a + (b - a) * blend.x + (c - a) * blend.y + k * blend.x * blend.y,
        slope.x * (b - a + k * blend.y),
        slope.y * (c - a + k * blend.x),
    );
}

// Many of the same thing, lying in any direction: how light it is at a place, from 0 to 1,
// and how much of the ground there is covered. Every layer is a grid of squares with one
// thing in each, and lies at another angle than the last. There are `squares` for each metre, and `half` is half of the length and
// the width of a thing, in squares.
fn strewn(place: vec2f, squares: f32, layers: i32, half: vec2f) -> vec2f {
    // How far things can be from the middle of their square without leaving it.
    let loose = max(1.0 - 2.0 * (half.x + half.y * 1.3), 0.25);
    var light = 0.12;
    var covered = 0.0;
    for (var layer = 0; layer < layers; layer++) {
        let turn = f32(layer) * 0.7;
        let grid = mat2x2f(cos(turn), sin(turn), -sin(turn), cos(turn));
        let at = grid * place * squares + f32(layer) * vec2f(0.37, 0.61);
        let square = vec2i(floor(at)) & vec2i(0xFFFF);
        let first = luck(square + vec2i(layer * 65536, 0));
        // More digits of the same number.
        let second = fract(first * 97.0);
        let third = fract(first * 7919.0);
        let angle = first * 3.1415927;
        let along = vec2f(cos(angle), sin(angle));
        let offset = fract(at) - 0.5 - (vec2f(second, third) - 0.5) * loose;
        let far = max(abs(dot(offset, along)) - half.x, 0.0);
        let beside = dot(offset, vec2f(-along.y, along.x));
        let away = length(vec2f(far, beside));
        let cover = smoothstep(half.y * 1.3, half.y * 0.7, away);
        // One side is in the shade.
        light = mix(light, 0.3 + 0.7 * third - beside * 0.17 / half.y, cover);
        covered = max(covered, cover);
    }
    return vec2f(light, covered);
}

struct Floor {
    color: vec3f,
    // How steeply its small bumps rise along x and z.
    slope: vec2f,
}

// Where a place is on the pattern of the ground, given where it is from the camera.
fn on_floor(position: vec3f) -> vec2f {
    // Whole numbers first: those are exact.
    let steps = view.camera_index % vec2i(i32(REPEAT / view.spacing));
    return vec2f(steps) * view.spacing + view.camera_past + position.xz;
}

// Pictures for close up, made by the game: needles, soil and low plants. They only say how a
// place differs from the colours above. So the ground looks the same far away, where they
// aren't looked up any more. Each has a root of its brightness and its height, and then how
// steeply it rises along x and z.
@group(3) @binding(0) var ground_colors: texture_2d_array<f32>;
@group(3) @binding(1) var ground_slopes: texture_2d_array<f32>;
@group(3) @binding(2) var ground_sampler: sampler;
// How well low plants grow in every patch of the world: see `Ground::growth` in terrain.rs.
@group(3) @binding(3) var growth_map: texture_2d<f32>;
@group(3) @binding(4) var growth_sampler: sampler;

// These three must match ground_pictures.rs. Metres that a picture covers:
const PICTURE = 1.6;
const BRIGHTEST = 4.0;
const STEEPEST = 2.0;
// How many times longer than wide the piece of ground in a pixel can be before it gets
// blurred. Must match the sampler. 4 is what flat ground needs up to 7 m away.
const STRETCHED = 4.0;
// The pictures get blurred faster than pixels grow, once those cover more than this many
// metres of ground: with 1.5, pixels that are 4 times as large see 8 times larger dots.
const BLUR_FROM = 0.002;
const BLUR_FASTER = 1.5;
// Pixels this large, in metres, begin to lose the pictures, and have lost them.
const PICTURES_END = vec2f(0.010, 0.028);

const LITTER_PICTURE = 0;
const SOIL_PICTURE = 1;
const LEAF_PICTURE = 2;

// Where to look at a picture. So that nobody sees it repeat, it is moved by another distance
// in every one of many winding patches. Where two of them meet, both are looked up.
struct Look {
    first: vec2f,
    second: vec2f,
    // How much of the second there is, from 0 to 1.
    share: f32,
    // How far the next pixels are, to the right and down.
    right: vec2f,
    down: vec2f,
}

// What a picture shows, compared to its average.
struct Detail {
    color: vec3f,
    // From 0 to 1, and 0.5 on average.
    height: f32,
    slope: vec2f,
}

fn moved(place: vec2f, patch_number: i32) -> vec2f {
    return place / PICTURE + vec2f(luck(vec2i(patch_number, 5)), luck(vec2i(patch_number, 6)));
}

// Which of two things that lie over each other is on top, given how much of the second there
// should be and how high both are. It is 0 or 1 where that share is, whatever the heights.
fn on_top(share: f32, first: f32, second: f32) -> f32 {
    let higher = clamp((second - first) * 1.5, -1.0, 1.0);
    // 0.5 where the second just comes through, and then a soft edge.
    return smoothstep(0.0, 1.0, (share * 3.0 - 1.5 + higher) * 1.5 + 0.5);
}

fn detail(picture: i32, look: Look, seen: f32) -> Detail {
    var color = textureSampleGrad(ground_colors, ground_sampler, look.first, picture,
        look.right, look.down);
    var slope = textureSampleGrad(ground_slopes, ground_sampler, look.first, picture,
        look.right, look.down).xy;
    if look.share > 0.0 {
        let other = textureSampleGrad(ground_colors, ground_sampler, look.second, picture,
            look.right, look.down);
        let other_slope = textureSampleGrad(ground_slopes, ground_sampler, look.second, picture,
            look.right, look.down).xy;
        let share = on_top(look.share, color.a, other.a);
        color = mix(color, other, share);
        slope = mix(slope, other_slope, share);
    }
    var result: Detail;
    result.color = mix(vec3f(1.0), color.rgb * color.rgb * BRIGHTEST, seen);
    result.height = mix(0.5, color.a, seen);
    result.slope = (slope * 255.0 - 128.0) / 127.0 * STEEPEST * seen;
    return result;
}

// How well plants grow in this part of the forest, compared to what is usual: more than 0
// is better. `position` is relative to the camera. Must match ground.rs.
fn lushness_at(position: vec3f) -> f32 {
    let luck = bumps(on_floor(position) + 77.0, 1.0 / 64.0).x;
    // The map covers the whole world.
    let place = vec2f(view.camera_index) * view.spacing + view.camera_past + position.xz;
    let uv = place / (f32(view.last_index) * view.spacing);
    let growth = textureSampleLevel(growth_map, growth_sampler, uv, 0.0).r;
    return (luck - 0.5) * LUSH + (growth - USUAL_GROWTH) * GROWTH;
}

// Low plants, needles and soil. `place` is in metres, and `right` and `down` are how far the
// next pixels are from there: bumps that are too small for them are left out before they
// flicker. `fallen` is how much more has fallen here than elsewhere, from 0 to 1.
// `lushness` is that of the place.
fn forest_floor(place: vec2f, right: vec2f, down: vec2f, normal: vec3f, fallen: f32,
    lushness: f32) -> Floor {
    let sides = vec2f(length(right), length(down));
    let pixel = max(sides.x, sides.y);
    let seen_small = 1.0 - smoothstep(0.22, 0.55, pixel * 4.0);
    // Which one lies here, in patches of 4 m, 1 m and 25 cm.
    let wide = bumps(place, 0.25);
    let middle = bumps(place + 31.0, 1.0);
    var small = vec3f(0.5, 0.0, 0.0);
    if seen_small > 0.0 {
        small = mix(small, bumps(place, 4.0), seen_small);
    }
    // Must match ground.rs.
    let patches = wide.x * 0.45 + middle.x * 0.3 + small.x * 0.17 + 0.04
        + lushness;
    // Plants need soil that stays where it is.
    let flat = smoothstep(0.74, 0.92, normal.y);
    var low = smoothstep(LEAST_GREEN, ALL_GREEN, patches + 0.09 * flat - 0.06 - 0.42 * fallen);
    let light = 0.85 + 0.32 * small.x;
    // The rest is litter where the ground isn't too steep for it.
    var lying = smoothstep(0.6, 0.85, normal.y + 0.25 * fallen);
    var litter = mix(OLD_LITTER, NEW_LITTER, saturate(small.x * 0.3 + 0.195 + 0.12 * fallen));
    var soil = SOIL;
    var green = LOW_PLANTS;
    var slope = vec2f(0.0);

    // As the sampler sees it: long pixels are cut into up to 4 pieces.
    let piece = max(min(sides.x, sides.y), pixel / STRETCHED);
    let seen = 1.0 - smoothstep(PICTURES_END.x, PICTURES_END.y, piece);
    if seen > 0.0 {
        let blur = pow(max(piece / BLUR_FROM, 1.0), BLUR_FASTER - 1.0) / PICTURE;
        let patch_at = wide.x * 7.0 + middle.x * 4.0;
        let number = i32(floor(patch_at));
        var look: Look;
        look.first = moved(place, number);
        look.second = moved(place, number + 1);
        look.share = saturate(fract(patch_at) * 4.0 - 3.0);
        look.right = right * blur;
        look.down = down * blur;
        var height = 0.5;
        if low < 1.0 && lying > 0.0 {
            let needles = detail(LITTER_PICTURE, look, seen);
            litter *= needles.color;
            slope = needles.slope;
            height = needles.height;
        }
        if low < 1.0 && lying < 1.0 {
            let crumbs = detail(SOIL_PICTURE, look, seen);
            soil *= crumbs.color;
            // Needles stay in the hollows of the soil.
            lying = mix(lying, on_top(lying, crumbs.height, 0.5), seen);
            slope = mix(crumbs.slope, slope, lying);
            height = mix(crumbs.height, height, lying);
        }
        if low > 0.0 {
            let leaves = detail(LEAF_PICTURE, look, seen);
            green *= leaves.color;
            low = mix(low, on_top(low, height, leaves.height), seen);
            slope = mix(slope, leaves.slope, low);
        }
    }
    let ground = mix(soil, litter, lying);
    // Twigs of 12 to 25 cm lie on everything but the plants.
    var twigs = vec2f(0.0);
    let seen_twigs = 1.0 - smoothstep(0.005, 0.012, pixel);
    if seen_twigs > 0.0 && low < 1.0 {
        twigs = strewn(place + 3.0, 4.0, 2, vec2f(0.38, 0.018));
        twigs.y *= seen_twigs * (1.0 - low);
    }
    let strewn_ground = mix(ground, TWIGS * (0.12 + 0.95 * twigs.x * twigs.x), twigs.y);
    // Solid rock, in layers, where nothing else can stay.
    let bare = smoothstep(0.62, 0.52, normal.y + 0.12 * (middle.x - 0.5) + 0.3 * fallen);
    let rock = ROCK * (0.75 + 0.5 * small.x);
    var result: Floor;
    result.color = mix(mix(strewn_ground, green, low) * light, rock, bare);
    // Plants make cushions, and litter is flatter.
    result.slope = middle.yz * 0.10 + small.yz * mix(0.035, 0.06, low)
        + slope * (1.0 - bare) * (1.0 - twigs.y);
    return result;
}
