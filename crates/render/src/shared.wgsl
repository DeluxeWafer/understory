// What the ground and the trees have in common. Put in front of their shaders.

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

// Towards the sun, 1 long. Low enough for hills to have a shaded side.
const TO_SUN = vec3f(0.6396, 0.5330, 0.5543);
const SUNLIGHT = vec3f(2.0, 1.85, 1.55);
const SKYLIGHT = vec3f(0.25, 0.32, 0.40);
// After this many metres, haze hides 63% of the ground.
const HAZE_DISTANCE = 9000.0;

// The light that comes from something of this colour, through the haze.
// `open_sky` is how much of the sky reaches it, from 0 to 1. `soft` is 0 for
// ground, and more for trees, whose leaves let light through and scatter it:
// then some light also reaches the sides that face away from the sun and sky.
fn lit(
    color: vec3f,
    normal: vec3f,
    open_sky: f32,
    soft: f32,
    position: vec3f,
    haze: vec3f,
) -> vec3f {
    let sun = SUNLIGHT * saturate((dot(normal, TO_SUN) + soft) / (1.0 + soft));
    let sky = SKYLIGHT * mix(0.5 + 0.5 * normal.y, 1.0, soft);
    let clear = exp(-length(position) / HAZE_DISTANCE);
    return mix(haze, color * (sun + sky) * open_sky, clear);
}

// Where something is in the picture, given its place relative to the camera.
fn to_clip(position: vec3f, view: View) -> vec4f {
    return vec4f(
        dot(position, view.right),
        dot(position, view.up),
        view.near,
        dot(position, view.forward),
    );
}
