// Makes a map of how far away the furthest thing is in every part of the picture, from the
// depths of what has been drawn so far. What is further away than that is hidden. Every level
// has half as many texels along each side. furthest_data.wgsl goes before this file.
//
// Near things have large depths, so the furthest one has the least. Numbers are stored as their
// bits: GPUs may refuse to read plain ones without a sampler that blends them.

@group(0) @binding(0) var<uniform> size: FurthestSize;
@group(0) @binding(1) var depths: texture_depth_2d;
@group(0) @binding(2) var finer: texture_2d<u32>;
@group(0) @binding(3) var level_0: texture_storage_2d<r32uint, write>;
@group(0) @binding(4) var level_1: texture_storage_2d<r32uint, write>;
@group(0) @binding(5) var level_2: texture_storage_2d<r32uint, write>;
@group(0) @binding(6) var level_3: texture_storage_2d<r32uint, write>;

const SIDE = 8u;
var<workgroup> tile: array<f32, 64>;

fn at(own: vec2u) -> u32 {
    return own.y * SIDE + own.x;
}

// The furthest of four texels, for the invocation at their first corner.
fn four(own: vec2u, half: u32) -> f32 {
    let ends = vec2f(
        min(tile[at(own)], tile[at(own + vec2u(half, 0u))]),
        min(tile[at(own + vec2u(0u, half))], tile[at(own + half)]),
    );
    return min(ends.x, ends.y);
}

fn bits(depth: f32) -> vec4u {
    return vec4u(bitcast<u32>(depth), 0u, 0u, 0u);
}

@compute @workgroup_size(8, 8)
fn first_levels(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_id) own: vec3u) {
    // The map is a little larger than the picture. Nothing is hidden or seen there.
    var least = 1.0;
    for (var y = 0u; y < TEXEL; y++) {
        for (var x = 0u; x < TEXEL; x++) {
            let pixel = id.xy * TEXEL + vec2u(x, y);
            if all(pixel < size.pixels) {
                least = min(least, textureLoad(depths, pixel, 0));
            }
        }
    }
    textureStore(level_0, id.xy, bits(least));
    tile[at(own.xy)] = least;
    workgroupBarrier();
    if all(own.xy % 2u == vec2u(0u)) {
        let least = four(own.xy, 1u);
        textureStore(level_1, id.xy / 2u, bits(least));
        tile[at(own.xy)] = least;
    }
    workgroupBarrier();
    if all(own.xy % 4u == vec2u(0u)) {
        let least = four(own.xy, 2u);
        textureStore(level_2, id.xy / 4u, bits(least));
        tile[at(own.xy)] = least;
    }
    workgroupBarrier();
    if all(own.xy == vec2u(0u)) {
        textureStore(level_3, id.xy / 8u, bits(four(own.xy, 4u)));
    }
}

// From the fourth level on. `level_0` is the fifth one here, and so on.
@compute @workgroup_size(8, 8)
fn last_levels(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_id) own: vec3u) {
    tile[at(own.xy)] = bitcast<f32>(textureLoad(finer, id.xy, 0).x);
    workgroupBarrier();
    if all(own.xy % 2u == vec2u(0u)) {
        let least = four(own.xy, 1u);
        textureStore(level_0, id.xy / 2u, bits(least));
        tile[at(own.xy)] = least;
    }
    workgroupBarrier();
    if all(own.xy % 4u == vec2u(0u)) {
        let least = four(own.xy, 2u);
        textureStore(level_1, id.xy / 4u, bits(least));
        tile[at(own.xy)] = least;
    }
    workgroupBarrier();
    if all(own.xy == vec2u(0u)) {
        textureStore(level_2, id.xy / 8u, bits(four(own.xy, 4u)));
    }
}
