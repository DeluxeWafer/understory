// Hills from a map of heights. The mesh is a set of flat square blocks, and
// each corner looks up its height here. All positions are relative to the
// camera. shared.wgsl, shadows.wgsl and ground.wgsl go before this file.

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var heights: texture_2d<f32>;
// Colours to show instead of the ground's own, one per square patch, covering
// the whole map. A single pixel means there are none.
@group(0) @binding(2) var overlay: texture_2d<f32>;
// Which way the ground faces at every height, and averages of that.
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;
// What grows in every square patch of the world, to show where plants are too far away to be
// drawn: large plants, and then low ones. The square root of their colour, and how much of the
// ground large ones cover, or how well low ones grow. A single pixel means there are none.
@group(0) @binding(5) var plants: texture_2d_array<f32>;

// Linear light, not sRGB.
const SMALL_LINE = vec3f(0.060, 0.075, 0.045);
const LARGE_LINE = vec3f(0.300, 0.160, 0.030);

// Must match terrain.rs. Distances are in mesh squares.
const BLOCK_CORNERS = 33u;
const MORPH_START = 81.0;
const MORPH_END = 94.0;

struct GroundCorner {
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
    // Must match `pack` in heights.rs.
    let stored = textureSample(normals, smooth_sampler, place).xyz;
    return normalize(stored * 1023.0 - 512.0);
}

// Where a corner of a block is, relative to the camera.
fn corner_at(number: u32, origin: vec2i, level: u32) -> vec3f {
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
    return mix(fine, coarse, morph);
}

@vertex
fn vertex(
    @builtin(vertex_index) number: u32,
    // The block's first corner in the map, and its level of detail.
    @location(0) origin: vec2i,
    @location(1) level: u32,
) -> GroundCorner {
    let position = corner_at(number, origin, level);
    return GroundCorner(to_clip(position, view), position);
}

// For maps of shadows. They only know the shape of the ground, and nothing in the other
// groups.
@vertex
fn depth_vertex(
    @builtin(vertex_index) number: u32,
    @location(0) origin: vec2i,
    @location(1) level: u32,
) -> @builtin(position) vec4f {
    return to_clip(corner_at(number, origin, level), view);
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

// Between these distances in metres, the colour of the ground takes over from low plants and
// from pictures of large ones. The game's floor.rs says where those end.
const LOW_BLOBS = vec2f(22.0, 38.0);
const LARGE_BLOBS = vec2f(95.0, 155.0);

// As `low_plants` in ground.rs: the same patches. `pixel` is how much ground is in one, in
// metres: smaller patches are left out before they flicker.
fn low_cover(place: vec2f, growth: f32, pixel: f32) -> f32 {
    let wide = mix(bumps(place, 0.25).x, 0.5, smoothstep(1.5, 4.0, pixel));
    let middle = mix(bumps(place + 31.0, 1.0).x, 0.5, smoothstep(0.4, 1.0, pixel));
    let lush = bumps(place + 77.0, 1.0 / 64.0).x;
    let patches = wide * 0.45 + middle * 0.3 + 0.125 + (lush - 0.5) * 0.2 + (growth - 0.502) * 0.5;
    return saturate((patches + 0.03 - 0.5) / 0.1);
}

struct Plants {
    color: vec3f,
    // How much of the ground they hide, from 0 to 1.
    share: f32,
    // As of the ground's bumps: plants are round.
    slope: vec2f,
}

// Plants that are too far away to be drawn, as blobs of their colour.
fn plants_from_afar(position: vec3f, normal: vec3f) -> Plants {
    let away = length(position);
    var result = Plants(vec3f(), 0.0, vec2f());
    if textureDimensions(plants).x == 1 || away < LOW_BLOBS.x {
        return result;
    }
    let metres = f32(view.last_index) * view.spacing;
    let at = (vec2f(view.camera_index) * view.spacing + view.camera_past + position.xz) / metres;
    let large = textureSampleLevel(plants, smooth_sampler, at, 0, 0.0);
    let low = textureSampleLevel(plants, smooth_sampler, at, 1, 0.0);
    let place = on_floor(position);
    // About how much ground a pixel covers, at 1080p. Not from dpdx: this is after an "if".
    let facing = max(dot(to_eye(position, view), normal), 0.03);
    let pixel = away * 0.001 / facing;
    // Seen at a slant, plants hide the ground behind them too.
    let slant = min(1.0 / facing - 1.0, 12.0);
    let stays = smoothstep(0.55, 0.72, normal.y);

    // Bare spots and shadows between their leaves, about half a metre wide.
    let gaps = mix(bumps(place + 11.0, 2.0).x, 0.5, smoothstep(0.2, 0.6, pixel));
    let low_most = low_cover(place, low.a, pixel) * (0.25 + 0.6 * gaps);
    let low_share = 1.0 - pow(1.0 - low_most, 1.0 + 0.1 * slant);
    result.share = low_share * smoothstep(LOW_BLOBS.x, LOW_BLOBS.y, away) * stays;
    result.color = low.rgb * low.rgb * (0.5 + 0.5 * gaps);

    let begun = smoothstep(LARGE_BLOBS.x, LARGE_BLOBS.y, away) * stays;
    if begun > 0.0 {
        let cover = 1.0 - pow(1.0 - min(large.a, 0.95), 1.0 + 0.3 * slant);
        let bump = bumps(place + 57.0, 0.5) * 0.4 + bumps(place + 113.0, 1.0) * 0.6;
        // So high that about `cover` of the ground is above it.
        let edge = 0.5 + (0.5 - cover) * 0.5;
        let is_small = smoothstep(0.5, 2.0, pixel);
        let round = smoothstep(edge - 0.1, edge + 0.1, bump.x) * saturate(cover * 12.0);
        let blob = mix(round, cover, is_small) * begun;
        let light = mix(0.4 + 1.2 * saturate((bump.x - edge) * 2.5), 0.7, is_small);
        result.color = mix(result.color, large.rgb * large.rgb * light, blob);
        result.share = 1.0 - (1.0 - result.share) * (1.0 - blob);
        result.slope = bump.yz * 0.5 * (1.0 - is_small) * blob;
    }
    return result;
}

@fragment
fn fragment(corner: GroundCorner) -> @location(0) vec4f {
    let wide_normal = normal_at(corner.position.xz);
    let ground = forest_floor(wide_normal, 0.0);
    let plants = plants_from_afar(corner.position, wide_normal);
    let slope = ground.slope * (1.0 - plants.share) + plants.slope;
    let normal = normalize(wide_normal - vec3f(slope.x, 0.0, slope.y));
    var color = mix(ground.color, plants.color, plants.share);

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
    let open = open_above(corner.position, wide_normal, corner.clip.xy, LOOKS_GROUND);
    let crowns = through_crowns(corner.position);
    let sky = sky_towards(normal, 0.0, crowns);
    // The bed of a stream, where no litter lies.
    var water = Water(vec3f(), vec3f());
    if blanket.is_there > 0.0 && dot(corner.position, corner.position) < BLANKET_ENDS.y * BLANKET_ENDS.y {
        let below = blanket_below(corner.position.xz);
        let left = 1.0 - blanket_ends(corner.position.xz);
        let logged = waterlogged(below.w, wide_normal) * left * (1.0 - smoothstep(0.0, 0.02, below.x));
        if logged > 0.01 {
            // In patches, with ground that sticks out between them.
            let place = on_floor(corner.position);
            let high = 0.6 * bumps(place, 1.0).x + 0.4 * bumps(place + 5.0, 4.0).x;
            let wet = logged * (1.0 - smoothstep(0.45, 0.65, high));
            color *= mix(1.0, BELOW_WATER, wet);
            water = water_at(corner.position, wide_normal, wet, sun, crowns);
        }
    }
    return vec4f(lit(color, normal, open, 0.0, corner.position, view.haze, sun, sky,
        water.shine, water.glint), 1.0);
}
