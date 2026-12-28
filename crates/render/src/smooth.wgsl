// Smooths edges by blending every picture with the ones before it.

struct Motion {
    // From the camera to 1 m in front of it, and from there to the right and upper edge of
    // the picture.
    forward: vec3f,
    // How much of the new picture to take. 1 if there is none before it.
    share: f32,
    right: vec3f,
    near: f32,
    up: vec3f,
    // What the picture's light will be multiplied with at the end.
    bright: f32,
    // How far the camera has moved since the picture before.
    moved: vec3f,
    unused_too: f32,
    // Where that was, as in `View`.
    last_right: vec3f,
    unused_3: f32,
    last_up: vec3f,
    unused_4: f32,
    last_forward: vec3f,
    unused_5: f32,
}

@group(0) @binding(0) var<uniform> motion: Motion;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var depths: texture_depth_2d;
@group(0) @binding(3) var history: texture_2d<f32>;
@group(0) @binding(4) var history_sampler: sampler;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // One triangle that covers the screen: see upscale.wgsl.
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

// Brightness, and two numbers for the colour. Eyes and errors care most about the first.
fn split(color: vec3f) -> vec3f {
    return vec3f(dot(color, vec3f(0.25, 0.5, 0.25)), dot(color, vec3f(0.5, 0.0, -0.5)),
        dot(color, vec3f(-0.25, 0.5, -0.25)));
}

fn joined(parts: vec3f) -> vec3f {
    let rest = parts.x - parts.z;
    return vec3f(rest + parts.y, parts.x + parts.z, rest - parts.y);
}

// Must match trees.wgsl.
const MOST_RISEN = 0.03;

// How far the wind has moved something up since the picture before, for each metre between it
// and the camera. See `with_risen` in trees.wgsl.
fn risen(stored: f32) -> f32 {
    let step = (stored * 255.0 - 127.0) / 126.0;
    return select(step * abs(step) * MOST_RISEN, 0.0, stored > 0.995);
}

// Where on the picture before this one the same thing was, from 0 to 1. Must match `before`
// in smooth.rs.
fn before(uv: vec2f, depth: f32, risen: f32) -> vec2f {
    let at = vec2f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    // The sky is as far away as it gets.
    let far = motion.near / max(depth, 1e-7);
    let towards = motion.forward + motion.right * at.x + motion.up * at.y;
    let place = (towards - vec3f(0.0, risen, 0.0)) * far + motion.moved;
    let ahead = max(dot(place, motion.last_forward), 1e-4);
    let last = vec2f(dot(place, motion.last_right), dot(place, motion.last_up)) / ahead;
    return vec2f(last.x + 1.0, 1.0 - last.y) * 0.5;
}

// Blending again and again would blur the picture if it only mixed the four nearest pixels.
// This weighs 4 x 4 of them ("Catmull-Rom"), without the corners, in five looks.
fn sharp_history(uv: vec2f, size: vec2f) -> vec3f {
    let place = uv * size;
    let middle = floor(place - 0.5) + 0.5;
    let f = place - middle;
    let first = f * (-0.5 + f * (1.0 - 0.5 * f));
    let second = 1.0 + f * f * (-2.5 + 1.5 * f);
    let third = f * (0.5 + f * (2.0 - 1.5 * f));
    let fourth = f * f * (-0.5 + 0.5 * f);
    let inner = second + third;
    let a = (middle - 1.0) / size;
    let b = (middle + third / inner) / size;
    let c = (middle + 2.0) / size;
    let looks = array(vec3f(b.x, a.y, inner.x * first.y), vec3f(a.x, b.y, first.x * inner.y),
        vec3f(b.x, b.y, inner.x * inner.y), vec3f(c.x, b.y, fourth.x * inner.y),
        vec3f(b.x, c.y, inner.x * fourth.y));
    var sum = vec4f();
    for (var number = 0; number < 5; number++) {
        let look = looks[number];
        sum += vec4f(textureSampleLevel(history, history_sampler, look.xy, 0.0).rgb, 1.0) * look.z;
    }
    return max(sum.rgb / sum.w, vec3f());
}

// How much of the new picture to take where things move by a pixel or more in each frame.
// There, every look at the history falls between its pixels and blurs it a little. With 0.1,
// about ten such looks add up. With this it is five, and walking keeps more detail. With 0.3
// even more, but then the dots of trees that fade show.
const MOVING_SHARE = 0.2;
// How many times the usual spread of colours an old one may be off, where things stand still
// and where they move. Still pictures can trust the past more.
const STILL_ROOM = 2.0;
const MOVING_ROOM = 1.4;

@fragment
fn blend(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(position.xy);
    let size = vec2i(textureDimensions(scene));
    let now = split(textureLoad(scene, pixel, 0).rgb);
    if motion.share >= 1.0 {
        return vec4f(joined(now), 1.0);
    }
    var sum = vec3f();
    var squares = vec3f();
    var nearest = 0.0;
    var stored = 1.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let place = clamp(pixel + vec2i(x, y), vec2i(), size - 1);
            let texel = textureLoad(scene, place, 0);
            let color = split(texel.rgb);
            sum += color;
            squares += color * color;
            // Edges move with what is in front.
            let depth = textureLoad(depths, place, 0);
            if depth > nearest {
                nearest = depth;
                stored = texel.a;
            }
        }
    }
    let uv = position.xy / vec2f(size);
    let last_uv = before(uv, nearest, risen(stored));
    if any(last_uv < vec2f()) || any(last_uv > vec2f(1.0)) {
        return vec4f(joined(now), 1.0);
    }
    // 1 from one pixel per frame on.
    let moving = saturate(length((last_uv - uv) * vec2f(size)));
    // What was there before may be hidden now, or have other light. So its colour must be one
    // that the pixels around here have as well, or nearly.
    let middle = sum / 9.0;
    let room = mix(STILL_ROOM, MOVING_ROOM, moving);
    let spread = sqrt(max(squares / 9.0 - middle * middle, vec3f())) * room + 0.002 / motion.bright;
    let old = split(sharp_history(last_uv, vec2f(size))) - middle;
    let past = max(max(abs(old.x) / spread.x, abs(old.y) / spread.y), abs(old.z) / spread.z);
    let kept = middle + old / max(past, 1.0);
    // Single bright pixels between leaves count less, or they would flicker.
    let share = mix(motion.share, MOVING_SHARE, moving);
    let new_weight = share / (1.0 + now.x * motion.bright);
    let old_weight = (1.0 - share) / (1.0 + kept.x * motion.bright);
    let color = (now * new_weight + kept * old_weight) / (new_weight + old_weight);
    return vec4f(max(joined(color), vec3f()), 1.0);
}
