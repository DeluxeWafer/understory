// Stretches the scene over the whole window.

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;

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
    return textureSample(scene, scene_sampler, corner.texture_position);
}

// How much to sharpen: 0 for not at all.
const SHARPER = 0.35;

// The same for a picture that is a little blurred. Every pixel gets further away from the
// average of its four neighbours, but never brighter or darker than all of them.
@fragment
fn sharpened(corner: Corner) -> @location(0) vec4f {
    let step = 1.0 / vec2f(textureDimensions(scene));
    let middle = textureSample(scene, scene_sampler, corner.texture_position).rgb;
    let sides = array(vec2f(step.x, 0.0), vec2f(-step.x, 0.0), vec2f(0.0, step.y),
        vec2f(0.0, -step.y));
    var sum = vec3f();
    var low = middle;
    var high = middle;
    for (var number = 0; number < 4; number++) {
        let side = textureSample(scene, scene_sampler, corner.texture_position + sides[number]).rgb;
        sum += side;
        low = min(low, side);
        high = max(high, side);
    }
    let sharp = middle + (middle - sum / 4.0) * SHARPER;
    return vec4f(clamp(sharp, low, high), 1.0);
}
