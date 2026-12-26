// Hills from a map of heights. The mesh is a set of flat square blocks, and
// each corner looks up its height here. All positions are relative to the
// camera. shared.wgsl goes before this file.

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var heights: texture_2d<f32>;
// Colours to show instead of the ground's own, one per square patch, covering
// the whole map. A single pixel means there are none.
@group(0) @binding(2) var overlay: texture_2d<f32>;
// Which way the ground faces at every height, and averages of that.
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;

// Linear light, not sRGB.
const MOSS = vec3f(0.074, 0.104, 0.027);
const SOIL = vec3f(0.150, 0.110, 0.075);
// Fallen needles, twigs and scales of bark: old and new ones.
const OLD_LITTER = vec3f(0.060, 0.040, 0.026);
const NEW_LITTER = vec3f(0.225, 0.140, 0.074);
const ROCK = vec3f(0.215, 0.212, 0.205);
const SMALL_LINE = vec3f(0.060, 0.075, 0.045);
const LARGE_LINE = vec3f(0.300, 0.160, 0.030);

// Must match terrain.rs. Distances are in mesh squares.
const BLOCK_CORNERS = 33u;
const MORPH_START = 81.0;
const MORPH_END = 94.0;

struct Corner {
    @builtin(position) clip: vec4f,
    @location(0) position: vec3f,
}

// Each level has its own averaged heights, with every second point of the one
// before.
fn height(index: vec2i, level: u32) -> f32 {
    let inside = clamp(index, vec2i(0), vec2i(view.last_index));
    return textureLoad(heights, inside >> vec2u(level), level).r;
}

// The ground at a place in the map, at a level of detail.
fn point(unclamped: vec2i, level: u32) -> vec3f {
    let index = clamp(unclamped, vec2i(0), vec2i(view.last_index));
    // Whole numbers don't round, so this is precise near the camera wherever
    // in the world that is.
    let place = vec2f(index - view.camera_index) * view.spacing - view.camera_past;
    return vec3f(place.x, height(index, level) - view.camera_height, place.y);
}

// Which way the ground faces, 1 long. Looked up for every pixel and not for
// every corner, because the triangles of a narrow ridge would show otherwise.
fn normal_at(position: vec2f) -> vec3f {
    let index = vec2f(view.camera_index) + (view.camera_past + position) / view.spacing;
    // Whole numbers are in the middles of the texture's pixels.
    let place = (index + 0.5) / vec2f(textureDimensions(normals));
    // Must match `pack` in terrain.rs.
    let stored = textureSample(normals, smooth_sampler, place).xyz;
    return normalize(stored * 1023.0 - 512.0);
}

@vertex
fn vertex(
    @builtin(vertex_index) number: u32,
    // The block's first corner in the map, and its level of detail.
    @location(0) origin: vec2i,
    @location(1) level: u32,
) -> Corner {
    let step = 1i << level;
    let corner = vec2i(vec2u(number % BLOCK_CORNERS, number / BLOCK_CORNERS));
    let fine = point(origin + corner * step, level);

    // Towards the outer edge of its level, the mesh turns into the next level's
    // by sliding every second corner onto the one before it. At the edge the two
    // levels are then the same, so there are no gaps and nothing pops.
    let distance = max(abs(fine.x), abs(fine.z));
    let squares = distance / (f32(step) * view.spacing);
    var morph = saturate((squares - MORPH_START) / (MORPH_END - MORPH_START));
    if level == view.last_level {
        morph = 0.0;
    }
    let coarse = point(origin + (corner & vec2i(~1)) * step, min(level + 1u, view.last_level));
    let position = mix(fine, coarse, morph);

    return Corner(to_clip(position, view), position);
}

// How strongly lines `spacing` metres apart cover a pixel, from 0 to 1.
// `footprint` is how many metres of ground the pixel covers along x and z.
fn lines(position: vec2f, footprint: vec2f, spacing: f32, width: f32) -> f32 {
    let to_line = abs(fract(position / spacing - 0.5) - 0.5) * spacing;
    // At least a pixel wide, with edges that blend over one pixel.
    let half_width = max(vec2f(width), footprint) * 0.5;
    let cover = saturate((half_width - to_line) / footprint + 0.5);
    // Lines flicker once there are fewer than two pixels per gap, so they are
    // gone before there are three.
    let visible = 1.0 - smoothstep(vec2f(0.1), vec2f(0.35), footprint / spacing);
    let both = cover * visible;
    return max(both.x, both.y);
}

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

// Moss, needles and soil. `place` is in metres, and `pixel` is how many of those a
// pixel covers: bumps that are too small for it are left out before they flicker.
fn forest_floor(place: vec2f, pixel: f32, normal: vec3f) -> Floor {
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
    let moss = smoothstep(0.44, 0.58, patches + 0.09 * flat - 0.06);
    let light = 0.72 + 0.32 * small.x + 0.26 * tiny.x;
    let litter = mix(OLD_LITTER, NEW_LITTER, saturate(needles * 1.15 + small.x * 0.3 - 0.38));
    let green = MOSS * (0.5 + 1.0 * tiny.x);
    let ground = mix(SOIL * (0.7 + 0.6 * tiny.x), litter, smoothstep(0.6, 0.85, normal.y));
    // Solid rock, in layers, where nothing else can stay.
    let bare = smoothstep(0.62, 0.52, normal.y + 0.12 * (middle.x - 0.5));
    let rock = ROCK * (0.55 + 0.5 * small.x + 0.4 * tiny.x);
    var result: Floor;
    result.color = mix(mix(ground, green, moss) * light, rock, bare);
    // Moss makes cushions, and litter is flatter.
    result.slope = middle.yz * 0.10 + small.yz * mix(0.035, 0.06, moss)
        + tiny.yz * mix(0.006, 0.014, moss);
    return result;
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4f {
    let wide_normal = normal_at(corner.position.xz);
    let covers = max(length(dpdx(corner.position.xz)), length(dpdy(corner.position.xz)));
    // Whole numbers first: those are exact.
    let steps = view.camera_index % vec2i(i32(REPEAT / view.spacing));
    let on_floor = vec2f(steps) * view.spacing + view.camera_past + corner.position.xz;
    let ground = forest_floor(on_floor, covers, wide_normal);
    let normal = normalize(wide_normal - vec3f(ground.slope.x, 0.0, ground.slope.y));
    var color = ground.color;

    let patches = vec2i(textureDimensions(overlay));
    if patches.x > 1 {
        // From the corner of the world, in patches.
        let place = vec2f(view.camera_index) * view.spacing + view.camera_past + corner.position.xz;
        let patch_width = f32(view.last_index) * view.spacing / f32(patches.x);
        let index = clamp(vec2i(floor(place / patch_width)), vec2i(0), patches - 1);
        color = textureLoad(overlay, index, 0).rgb;
    }

    let footprint = max(fwidth(corner.position.xz), vec2f(1e-6));
    let on_grid = corner.position.xz + view.phase;
    color = mix(color, SMALL_LINE, view.lines * lines(on_grid, footprint, 1.0, 0.02));
    color = mix(color, LARGE_LINE, view.lines * lines(on_grid, footprint, 100.0, 0.2));

    let sun = sun_share(corner.position, wide_normal, 0.0, SMOOTH, corner.clip.xy);
    return vec4f(lit(color, normal, 1.0, 0.0, corner.position, view.haze, sun,
        sky_share(corner.position)), 1.0);
}
