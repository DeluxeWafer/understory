// Hills from a map of heights. The mesh is a set of flat square blocks, and
// each corner looks up its height here. All positions are relative to the
// camera.

struct View {
    // For each clip space axis: the direction it measures along.
    right: vec3f,
    camera_height: f32,
    up: vec3f,
    // The distance that has depth 1.
    near: f32,
    forward: vec3f,
    // Metres between neighbouring heights in the map.
    spacing: f32,
    // The last height before the camera, along x and z, and how many metres
    // the camera is past it.
    camera_index: vec2i,
    camera_past: vec2f,
    // How far the camera is past the last 100 m line, along x and z.
    phase: vec2f,
    // The index of the last height along each side of the map.
    last_index: i32,
    // 1 to draw grid lines, 0 not to.
    lines: f32,
    // The colour far away things fade to.
    haze: vec3f,
    // The coarsest level of detail.
    last_level: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var heights: texture_2d<f32>;
// Colours to show instead of the ground's own, one per square patch, covering
// the whole map. A single pixel means there are none.
@group(0) @binding(2) var overlay: texture_2d<f32>;
// Which way the ground faces at every height, and averages of that.
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;

// Linear light, not sRGB.
const MOSS = vec3f(0.105, 0.150, 0.045);
const SOIL = vec3f(0.150, 0.110, 0.075);
const SMALL_LINE = vec3f(0.060, 0.075, 0.045);
const LARGE_LINE = vec3f(0.300, 0.160, 0.030);

// Towards the sun, 1 long. Low enough for hills to have a shaded side.
const TO_SUN = vec3f(0.6396, 0.5330, 0.5543);
const SUNLIGHT = vec3f(2.0, 1.85, 1.55);
const SKYLIGHT = vec3f(0.25, 0.32, 0.40);
// After this many metres, haze hides 63% of the ground.
const HAZE_DISTANCE = 9000.0;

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

    let clip = vec4f(
        dot(position, view.right),
        dot(position, view.up),
        view.near,
        dot(position, view.forward),
    );
    return Corner(clip, position);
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

@fragment
fn fragment(corner: Corner) -> @location(0) vec4f {
    let normal = normal_at(corner.position.xz);
    // Moss where it is flat enough, bare soil where it is steep.
    var color = mix(SOIL, MOSS, smoothstep(0.80, 0.92, normal.y));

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

    let sun = SUNLIGHT * saturate(dot(normal, TO_SUN));
    let sky = SKYLIGHT * (0.5 + 0.5 * normal.y);
    color *= sun + sky;
    let clear = exp(-length(corner.position) / HAZE_DISTANCE);
    return vec4f(mix(view.haze, color, clear), 1.0);
}
