// Draws trees: the wood and leaves of near ones, and pictures of far ones.
// shared.wgsl and tree_data.wgsl go before this file.

@group(0) @binding(3) var smooth_sampler: sampler;
// Brightness, and where there is a needle.
@group(0) @binding(4) var twig: texture_2d<f32>;
// Every model from every side: its colour, and which way its surface faces.
@group(0) @binding(5) var picture_colors: texture_2d_array<f32>;
@group(0) @binding(6) var picture_normals: texture_2d_array<f32>;

// Must match impostor.rs.
const SIDES = 8.0;
const TURN = 6.2831853;

struct Corner {
    // "invariant": both passes with a depth prepass get exactly the same depth.
    @builtin(position) @invariant clip: vec4f,
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    // The colour, and how much sky reaches this place.
    @location(2) color: vec4f,
    @location(3) uv: vec2f,
    // 1 for wood, which has no cut-out.
    @location(4) solid: f32,
}

fn tint(tree: Tree) -> vec3f {
    let amount = f32((tree.look >> 16) & 255) / 255.0;
    return mix(vec3f(0.75, 0.85, 0.9), vec3f(1.25, 1.1, 0.8), amount);
}

fn turned(v: vec3f, angle: f32) -> vec3f {
    let s = sin(angle);
    let c = cos(angle);
    return vec3f(c * v.x + s * v.z, v.y, c * v.z - s * v.x);
}

@vertex
fn mesh_vertex(
    @location(0) number: u32,
    @location(1) position: vec3f,
    // The direction, and how much sky reaches this place.
    @location(2) normal: vec4f,
    // The square root of the colour, and whether it is wood.
    @location(3) color: vec4f,
    @location(4) uv: vec2f,
) -> Corner {
    let tree = trees[number];
    let angle = f32(tree.look & 255) / 256.0 * TURN;
    let place = relative_place(tree) + turned(position, angle) * size(tree);
    let shade = vec4f(color.rgb * color.rgb * tint(tree), normal.w);
    return Corner(to_clip(place, view), place, turned(normal.xyz, angle), shade, uv, color.a);
}

fn has_needle(corner: Corner) -> bool {
    return max(textureSample(twig, smooth_sampler, corner.uv).a, corner.solid) >= 0.5;
}

@fragment
fn solid_fragment(corner: Corner) -> @location(0) vec4f {
    let normal = normalize(corner.normal);
    return vec4f(lit(corner.color.rgb, normal, corner.color.a, corner.position, view.haze), 1.0);
}

fn card(corner: Corner) -> vec4f {
    let brightness = max(textureSample(twig, smooth_sampler, corner.uv).r, corner.solid);
    let color = corner.color.rgb * brightness * brightness;
    let normal = normalize(corner.normal);
    return vec4f(lit(color, normal, corner.color.a, corner.position, view.haze), 1.0);
}

@fragment
fn card_fragment(corner: Corner) -> @location(0) vec4f {
    let color = card(corner);
    if !has_needle(corner) {
        discard;
    }
    return color;
}

// After a depth prepass, only pixels with a needle are left.
@fragment
fn card_after_depth(corner: Corner) -> @location(0) vec4f {
    return card(corner);
}

@fragment
fn card_depth(corner: Corner) {
    if !has_needle(corner) {
        discard;
    }
}

struct PictureCorner {
    @builtin(position) @invariant clip: vec4f,
    @location(0) position: vec3f,
    @location(1) uv: vec2f,
    // The first picture of the model, and which side is seen.
    @location(2) @interpolate(flat) first: u32,
    @location(3) @interpolate(flat) side: f32,
    @location(4) @interpolate(flat) angle: f32,
    @location(5) @interpolate(flat) tint: vec3f,
}

@vertex
fn picture_vertex(
    @builtin(vertex_index) corner: u32,
    @location(0) number: u32,
) -> PictureCorner {
    let tree = trees[number];
    let model = tree.look >> 24;
    let measure = forest.models[model].xy * size(tree);
    let place = relative_place(tree);
    let to_camera = normalize(-place.xz + vec2f(1e-4, 0.0));
    let uv = vec2f(f32(corner & 1), f32(corner >> 1));
    // Upright, and turned towards the camera.
    let across = vec3f(to_camera.y, 0.0, -to_camera.x) * (uv.x * 2.0 - 1.0) * measure.y;
    let position = place + across + vec3f(0.0, (1.0 - uv.y) * measure.x, 0.0);
    let angle = f32(tree.look & 255) / 256.0 * TURN;
    let side = fract((atan2(to_camera.x, to_camera.y) - angle) / TURN + 1.0) * SIDES;
    let first = model * u32(SIDES);
    return PictureCorner(to_clip(position, view), position, uv, first, side, angle, tint(tree));
}

// The two nearest sides, blended.
fn picture(corner: PictureCorner, pictures: texture_2d_array<f32>) -> vec4f {
    let sides = u32(SIDES);
    let one = u32(corner.side) % sides;
    let a = textureSample(pictures, smooth_sampler, corner.uv, corner.first + one);
    let b = textureSample(pictures, smooth_sampler, corner.uv, corner.first + (one + 1) % sides);
    return mix(a, b, fract(corner.side));
}

fn picture_light(corner: PictureCorner, color: vec4f) -> vec4f {
    let normal = picture(corner, picture_normals).xyz * 2.0 - 1.0;
    let turned_normal = normalize(turned(normal, corner.angle));
    let shade = color.rgb * color.rgb * corner.tint;
    return vec4f(lit(shade, turned_normal, 1.0, corner.position, view.haze), 1.0);
}

@fragment
fn picture_fragment(corner: PictureCorner) -> @location(0) vec4f {
    let color = picture(corner, picture_colors);
    let result = picture_light(corner, color);
    if color.a < 0.5 {
        discard;
    }
    return result;
}

@fragment
fn picture_after_depth(corner: PictureCorner) -> @location(0) vec4f {
    return picture_light(corner, picture(corner, picture_colors));
}

@fragment
fn picture_depth(corner: PictureCorner) {
    if picture(corner, picture_colors).a < 0.5 {
        discard;
    }
}
