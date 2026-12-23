// A flat, endless ground at height 0 with grid lines. There is no mesh: one
// triangle covers the screen, and each pixel works out where its line of sight
// meets the ground. All positions are relative to the camera.

struct View {
    // The direction to the right edge of the screen, and the camera's height.
    right: vec3f,
    height: f32,
    // The direction to the top edge, and the distance that has depth 1.
    up: vec3f,
    near: f32,
    forward: vec3f,
    unused: f32,
    // The size of the image in pixels.
    size: vec2f,
    // How far the camera is past the last 100 m line, along x and z.
    phase: vec2f,
}

@group(0) @binding(0) var<uniform> view: View;

// Linear light, not sRGB.
const GROUND = vec3f(0.030, 0.036, 0.030);
const SMALL_LINE = vec3f(0.11, 0.13, 0.11);
const LARGE_LINE = vec3f(0.75, 0.42, 0.08);

// Beyond this many metres the ground is drawn as if it were here, which keeps
// the numbers finite at the horizon.
const FARTHEST = 1e7;

struct Pixel {
    @location(0) color: vec4f,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // Corners at (-1, -1), (3, -1) and (-1, 3): the screen fits inside.
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    return vec4f(corner * 4.0 - 1.0, 0.0, 1.0);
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
fn fragment(@builtin(position) pixel: vec4f) -> Pixel {
    // From -1 to 1, with 1 at the top right.
    let screen = (pixel.xy / view.size * 2.0 - 1.0) * vec2f(1.0, -1.0);
    // `forward` is 1 long, so `t` steps along `ray` end up `t` metres in front.
    let ray = view.forward + screen.x * view.right + screen.y * view.up;
    // No ground here: this pixel looks at the sky, or along the ground.
    if ray.y * view.height >= 0.0 {
        discard;
    }
    let t = min(-view.height / ray.y, FARTHEST);
    let position = ray.xz * t;

    // How much `ray`, and with it `position`, changes from pixel to pixel.
    let across = view.right * 2.0 / view.size.x;
    let down = view.up * 2.0 / view.size.y;
    let stretch = t * t / view.height;
    let footprint = clamp(
        abs(across.xz * t + ray.xz * across.y * stretch)
            + abs(down.xz * t + ray.xz * down.y * stretch),
        vec2f(1e-6),
        vec2f(1e6),
    );

    let on_grid = position + view.phase;
    var color = mix(GROUND, SMALL_LINE, lines(on_grid, footprint, 1.0, 0.02));
    color = mix(color, LARGE_LINE, lines(on_grid, footprint, 100.0, 0.2));
    return Pixel(vec4f(color, 1.0), view.near / t);
}
