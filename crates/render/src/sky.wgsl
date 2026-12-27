// The sky, wherever nothing is in front of it. Must match sky.rs.

struct Sky {
    // From the camera to 1 m in front of it, and from there to the right and upper edge of
    // the picture.
    forward: vec3f,
    unused: f32,
    right: vec3f,
    unused_too: f32,
    up: vec3f,
    unused_3: f32,
    // The colour at the horizon, which is also that of the haze.
    horizon: vec3f,
    unused_4: f32,
}

@group(0) @binding(0) var<uniform> sky: Sky;

const TO_SUN = vec3f(0.6396, 0.5330, 0.5543);
const ZENITH = vec3f(0.13, 0.23, 0.42);
const GLOW = vec3f(0.26, 0.23, 0.17);

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) towards: vec3f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    // One triangle that covers the screen: see upscale.wgsl. A depth of 0 is infinitely far.
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 4.0 - 1.0;
    return Corner(vec4f(corner, 0.0, 1.0), sky.forward + sky.right * corner.x + sky.up * corner.y);
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4f {
    let direction = normalize(corner.towards);
    let low = pow(1.0 - max(direction.y, 0.0), 3.0);
    let glow = pow(max(dot(direction, TO_SUN), 0.0), 8.0) * (1.0 - low);
    let color = mix(ZENITH, sky.horizon, low) + GLOW * glow;
    // Less than one step of brightness on a screen, or the smooth sky would show its steps.
    let place = floor(corner.position.xy) + vec2f(23.0, 71.0);
    let noise = fract(52.9829189 * fract(dot(place, vec2f(0.06711056, 0.00583715))));
    return vec4f(color + (noise - 0.5) * sqrt(color) * 2.2 / 255.0, 1.0);
}
