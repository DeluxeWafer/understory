// Stretches the scene over the whole window.

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
// What to multiply all light with, and three numbers for the curve. The second is 0 for a
// picture as it is. See exposure.rs.
@group(0) @binding(2) var<uniform> tone: vec4f;

// How bright something looks on the picture. Real light has no upper end, but a screen has. So
// medium light changes most, and what is very bright comes closer and closer to white.
fn toned(light: vec3f) -> vec3f {
    if tone.y == 0.0 {
        return min(light, vec3f(1.0));
    }
    let part = pow(max(light, vec3f()) * tone.x, vec3f(tone.y));
    return min(part / (part * tone.z + tone.w), vec3f(1.0));
}

// Screens have 256 steps, which would show in a smooth sky. Noise of less than a step hides them.
fn with_grain(color: vec3f, pixel: vec2f) -> vec3f {
    let noise = fract(52.9829189 * fract(dot(floor(pixel), vec2f(0.06711056, 0.00583715))));
    return max(color + (noise - 0.5) * sqrt(color) * 2.2 / 255.0, vec3f());
}

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) texture_position: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    // One triangle, twice as wide and high as the screen, so that it covers it.
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return Corner(vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0), corner);
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4f {
    let color = toned(textureSample(scene, scene_sampler, corner.texture_position).rgb);
    return vec4f(with_grain(color, corner.position.xy), 1.0);
}

// How much to sharpen: 0 for not at all.
const SHARPER = 0.35;

// The same for a picture that is a little blurred. Every pixel gets further away from the
// average of its four neighbours, but never brighter or darker than all of them.
@fragment
fn sharpened(corner: Corner) -> @location(0) vec4f {
    let step = 1.0 / vec2f(textureDimensions(scene));
    let middle = toned(textureSample(scene, scene_sampler, corner.texture_position).rgb);
    let sides = array(vec2f(step.x, 0.0), vec2f(-step.x, 0.0), vec2f(0.0, step.y),
        vec2f(0.0, -step.y));
    var sum = vec3f();
    var low = middle;
    var high = middle;
    for (var number = 0; number < 4; number++) {
        let place = corner.texture_position + sides[number];
        let side = toned(textureSample(scene, scene_sampler, place).rgb);
        sum += side;
        low = min(low, side);
        high = max(high, side);
    }
    let sharp = middle + (middle - sum / 4.0) * SHARPER;
    return vec4f(with_grain(clamp(sharp, low, high), corner.position.xy), 1.0);
}
