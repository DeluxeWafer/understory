// Turns the depths of a picture into metres, at the size of another picture.

@group(0) @binding(0) var depths: texture_depth_2d;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // One triangle that covers the picture: see upscale.wgsl.
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

// Must match `NEAR` in target.rs, and `SKY` in read_back.rs.
const NEAR = 0.1;
const SKY = 1e6;

override wide: f32;
override tall: f32;

@fragment
fn metres(@builtin(position) position: vec4f) -> @location(0) f32 {
    // The nearest pixel, not a mix: halfway between a leaf and a hill there is nothing.
    let place = position.xy / vec2f(wide, tall) * vec2f(textureDimensions(depths));
    return min(NEAR / max(textureLoad(depths, vec2i(place), 0), 1e-9), SKY);
}
