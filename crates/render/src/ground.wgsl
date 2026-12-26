// What the ground looks like: moss, needles, soil and rock. For the terrain, and for things
// that are made of the same. shared.wgsl goes before this file.

// Linear light, not sRGB.
const MOSS = vec3f(0.074, 0.104, 0.027);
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

const LAYERS = 5;

// How light the needles are that lie at a place, from 0 to 1. Every layer is a grid of
// squares with one needle in each, which lies in any direction.
fn fallen_needles(place: vec2f) -> f32 {
    var light = 0.12;
    for (var layer = 0; layer < LAYERS; layer++) {
        let at = place * 40.0 + f32(layer) * vec2f(0.37, 0.61);
        let square = vec2i(floor(at)) & vec2i(0xFFFF);
        let first = luck(square + vec2i(layer * 65536, 0));
        // More digits of the same number.
        let second = fract(first * 97.0);
        let third = fract(first * 7919.0);
        let angle = first * 3.1415927;
        let along = vec2f(cos(angle), sin(angle));
        let offset = fract(at) - 0.5 - (vec2f(second, third) - 0.5) * 0.3;
        let far = max(abs(dot(offset, along)) - 0.30, 0.0);
        let beside = dot(offset, vec2f(-along.y, along.x));
        let away = length(vec2f(far, beside));
        let cover = smoothstep(0.075, 0.04, away);
        // One side is in the shade.
        light = mix(light, 0.3 + 0.7 * third - beside * 3.0, cover);
    }
    return light;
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

// Moss, needles and soil. `place` is in metres, and `pixel` is how many of those a
// pixel covers: bumps that are too small for it are left out before they flicker.
// `fallen` is how much more has fallen here than elsewhere, from 0 to 1.
fn forest_floor(place: vec2f, pixel: f32, normal: vec3f, fallen: f32) -> Floor {
    let seen = 1.0 - smoothstep(vec4f(0.22), vec4f(0.55), pixel * vec4f(4.0, 16.0, 64.0, 256.0));
    // Which one lies here, in patches of 4 m, 1 m and 25 cm.
    let wide = bumps(place, 0.25);
    let middle = bumps(place + 31.0, 1.0);
    var small = vec3f(0.5, 0.0, 0.0);
    var tiny = vec3f(0.5, 0.0, 0.0);
    var needles = 0.5;
    if seen.x > 0.0 {
        small = mix(small, bumps(place, 4.0), seen.x);
    }
    if seen.y > 0.0 {
        tiny = mix(tiny, bumps(place, 16.0), seen.y);
    }
    if seen.z > 0.0 {
        needles = mix(needles, fallen_needles(place), seen.z);
    }
    let patches = wide.x * 0.45 + middle.x * 0.3 + small.x * 0.17 + tiny.x * 0.08;
    // Moss needs soil that stays where it is.
    let flat = smoothstep(0.74, 0.92, normal.y);
    let moss = smoothstep(0.44, 0.58, patches + 0.09 * flat - 0.06 - 0.2 * fallen);
    let light = 0.72 + 0.32 * small.x + 0.26 * tiny.x;
    let litter = mix(OLD_LITTER, NEW_LITTER, saturate(needles * 1.15 + small.x * 0.3 - 0.38 + 0.12 * fallen));
    let green = MOSS * (0.5 + 1.0 * tiny.x);
    let ground = mix(SOIL * (0.7 + 0.6 * tiny.x), litter, smoothstep(0.6, 0.85, normal.y + 0.25 * fallen));
    // Solid rock, in layers, where nothing else can stay.
    let bare = smoothstep(0.62, 0.52, normal.y + 0.12 * (middle.x - 0.5) + 0.3 * fallen);
    let rock = ROCK * (0.55 + 0.5 * small.x + 0.4 * tiny.x);
    var result: Floor;
    result.color = mix(mix(ground, green, moss) * light, rock, bare);
    // Moss makes cushions, and litter is flatter.
    result.slope = middle.yz * 0.10 + small.yz * mix(0.035, 0.06, moss)
        + tiny.yz * mix(0.006, 0.014, moss);
    return result;
}
