// Draws egui's triangles. Each pixel's colour is the triangle's colour times
// the texture, which holds the shapes of the letters.

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) texture_position: vec2f,
    @location(1) srgb: vec4f,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

fn to_linear(srgb: vec3f) -> vec3f {
    return select(
        pow((srgb + 0.055) / 1.055, vec3f(2.4)),
        srgb / 12.92,
        srgb <= vec3f(0.04045),
    );
}

@vertex
fn vertex(
    @location(0) position: vec2f,
    @location(1) texture_position: vec2f,
    @location(2) srgb: vec4f,
) -> Corner {
    return Corner(vec4f(position, 0.0, 1.0), texture_position, srgb);
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4f {
    let srgb = corner.srgb * textureSample(image, image_sampler, corner.texture_position);
    return vec4f(to_linear(srgb.rgb), srgb.a);
}
