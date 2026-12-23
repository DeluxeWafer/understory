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
