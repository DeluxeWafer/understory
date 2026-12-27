// What the ground and the trees have in common. Put in front of their shaders.

struct View {
    // For each clip space axis: the direction it measures along.
    right: vec3f,
    camera_height: f32,
    up: vec3f,
    // 1 if everything is seen from the direction of the sun, 0 if from the camera.
    parallel: f32,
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
    // The colour far away things fade to. Below 0 if mist.wgsl adds the haze later.
    haze: vec3f,
    // The coarsest level of detail.
    last_level: u32,
    // What depth measures along, and what to add to all four: see `to_clip`.
    deep: vec3f,
    // Which frame this is, from 0 to 63, to have other noise in each. Always 0 if frames
    // aren't blended.
    moment: f32,
    shift: vec4f,
}

// Towards the sun, 1 long. Low enough for hills to have a shaded side.
const TO_SUN = vec3f(0.6396, 0.5330, 0.5543);
const SUNLIGHT = vec3f(2.0, 1.85, 1.55);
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
    // How much of the sun nothing else hides: see shadows.wgsl.
    sun_share: f32,
    // What the sky gives: `sky_light` in shadows.wgsl, for the same `normal` and `soft`.
    sky: vec3f,
    // What the surface reflects, whatever its own colour is: see `sky_shine` in shadows.wgsl.
    shine: vec3f,
) -> vec3f {
    let sun = sun_share * SUNLIGHT * saturate((dot(normal, TO_SUN) + soft) / (1.0 + soft));
    let clear = select(exp(-length(position) / HAZE_DISTANCE), 1.0, haze.r < 0.0);
    return mix(haze, (color * (sun + sky) + shine) * open_sky, clear);
}

// Where something is in the picture, given its place relative to the camera.
fn to_clip(position: vec3f, view: View) -> vec4f {
    return vec4f(
        dot(position, view.right),
        dot(position, view.up),
        dot(position, view.deep),
        dot(position, view.forward),
    ) + view.shift;
}

// Which way it is to whoever looks, 1 long.
fn to_eye(position: vec3f, view: View) -> vec3f {
    return normalize(select(-position, TO_SUN, view.parallel > 0.0));
}
