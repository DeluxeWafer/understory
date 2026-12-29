// Whether something is behind what has been drawn already. shared.wgsl, tree_data.wgsl and
// furthest_data.wgsl go before this file.

@group(1) @binding(0) var<uniform> furthest_size: FurthestSize;
@group(1) @binding(1) var furthest: texture_2d<u32>;

// For a box around it: its middle, seen from the camera, and how far it reaches along x, y and z.
// It says no if there is any doubt.
fn is_hidden(middle: vec3f, reach: vec3f) -> bool {
    let center = to_clip(middle, view);
    // How far the box reaches in the picture, before dividing by the distance.
    let aside = vec2f(dot(abs(view.right), reach), dot(abs(view.up), reach));
    let ahead = dot(abs(view.forward), reach);
    let near = center.w - ahead;
    let far = center.w + ahead;
    if near < 0.5 {
        return false;
    }
    let low = center.xy - aside;
    let high = center.xy + aside;
    let least = select(low / far, low / near, low < vec2f(0.0));
    let most = select(high / far, high / near, high > vec2f(0.0));
    let pixels = vec2f(furthest_size.pixels);
    // Up in the world is towards the first row.
    let begin = vec2f(least.x * 0.5 + 0.5, 0.5 - most.y * 0.5) * pixels;
    let end = vec2f(most.x * 0.5 + 0.5, 0.5 - least.y * 0.5) * pixels;
    var first = vec2u(clamp(begin, vec2f(0.0), pixels - 1.0)) / TEXEL;
    var last = vec2u(clamp(end, vec2f(0.0), pixels - 1.0)) / TEXEL;
    // The finest level where four texels are enough.
    var level = 0u;
    while any(last - first > vec2u(1u)) {
        if level == COARSEST {
            return false;
        }
        level++;
        first /= 2u;
        last /= 2u;
    }
    let texels = vec4f(
        bitcast<f32>(textureLoad(furthest, first, level).x),
        bitcast<f32>(textureLoad(furthest, vec2u(last.x, first.y), level).x),
        bitcast<f32>(textureLoad(furthest, vec2u(first.x, last.y), level).x),
        bitcast<f32>(textureLoad(furthest, last, level).x),
    );
    let nearest = (center.z + dot(abs(view.deep), reach)) / near;
    return nearest < min(min(texels.x, texels.y), min(texels.z, texels.w));
}

// Everything closer has been drawn already.
fn has_turn(away: f32) -> bool {
    return away >= NEAR_END;
}

// For many things between two distances.
fn may_have_turn(nearest: f32, furthest: f32) -> bool {
    return furthest >= NEAR_END;
}
