// How much of the sun reaches a place. The world has been drawn from the sun's side
// into several square maps around the camera, each larger and coarser than the one
// before. Every pixel of a map says how far the sun's light gets there.
// shared.wgsl goes before this file. Must match shadows.rs.

struct Shadows {
    // Across and up on the maps, 1 long.
    right: vec3f,
    count: u32,
    up: vec3f,
    // Which of the ways below to look at the maps.
    edges: u32,
    // How many pixels a map has along each side.
    size: f32,
    // How wide an edge gets for each metre between a thing and its shadow, in metres.
    blur: f32,
    // Metres from the lowest to the highest depth.
    depth: f32,
    // How bright the sky is, compared to normal: what lights the shade.
    sky: f32,
    // What to multiply metres with, and what to add, along x, y and depth.
    maps: array<vec4f, 4>,
}

@group(2) @binding(0) var<uniform> shadows: Shadows;
@group(2) @binding(1) var shadow_maps: texture_depth_2d_array;
// Says which part of the four nearest pixels let light through.
@group(2) @binding(2) var shadow_sampler: sampler_comparison;
@group(2) @binding(3) var depth_sampler: sampler;

const SHARP = 0u;
const SOFT = 1u;
const REAL_SUN = 2u;

const SEARCHES = 6;
const LOOKS = 12;
const LEAF_LOOKS = 3;

// From 0 to 1 for every pixel of the picture. The same as `noise` in trees.wgsl, but at
// another place, or both would choose the same pixels.
fn shadow_noise(pixel: vec2f) -> f32 {
    let place = floor(pixel) + vec2f(23.0, 71.0) + view.moment * 5.588238;
    return fract(52.9829189 * fract(dot(place, vec2f(0.06711056, 0.00583715))));
}

// Places spread evenly over a disc with a radius of 1. ("Vogel spiral")
fn on_disc(number: i32, all: i32, start: f32) -> vec2f {
    let angle = (f32(number) * 2.3999632) + start * 6.2831853;
    return sqrt((f32(number) + 0.5) / f32(all)) * vec2f(cos(angle), sin(angle));
}

fn light_at(map: u32, uv: vec2f, depth: f32) -> f32 {
    return textureSampleCompareLevel(shadow_maps, shadow_sampler, uv, map, depth);
}

// What a shadow falls on. Nobody sees whether edges are perfect on needles, or on leaves
// that are far away, so those take fewer looks.
const SMOOTH = 0u;
const LARGE_LEAF = 1u;
const NEEDLES = 2u;

// `lift` is how many metres to look closer to the sun than the place itself. `pixel`
// is the place in the picture. `surface` is one of the numbers above.
fn light_on_map(
    number: u32,
    position: vec3f,
    normal: vec3f,
    lift: f32,
    surface: u32,
    luck: f32,
) -> f32 {
    let map = shadows.maps[number];
    // One pixel of the map in metres. Without a distance about as large, surfaces
    // would throw shadows on themselves.
    let texel = 2.0 / (map.x * shadows.size);
    let place = position + normal * texel * 1.2 + TO_SUN * (lift + 0.015 + texel * 0.6);
    let clip = vec2f(dot(place, shadows.right), dot(place, shadows.up)) * map.x + map.yz;
    let uv = clip * vec2f(0.5, -0.5) + 0.5;
    let depth = dot(place, TO_SUN) / shadows.depth + map.w;
    let step = 1.0 / shadows.size;
    if shadows.edges == SHARP || (surface != SMOOTH && shadows.edges == SOFT) {
        return light_at(number, uv, depth);
    }
    if shadows.edges == SOFT {
        // Nine looks, with the middle ones counting more: no noise, but always the
        // same width.
        var sum = 0.0;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let weight = f32((2 - abs(x)) * (2 - abs(y)));
                sum += weight * light_at(number, uv + vec2f(f32(x), f32(y)) * step * 1.1, depth);
            }
        }
        return sum / 16.0;
    }
    // The sun isn't a point, so an edge gets wider with the distance to what throws it.
    // First find that distance, on average. ("Percentage-closer soft shadows")
    let per_metre = map.x * 0.5;
    if surface == NEEDLES || (surface == LARGE_LEAF && number > 0) {
        // As wide as for something 12 m above.
        let radius = max(shadows.blur * 12.0, texel * 0.7);
        var sum = 0.0;
        for (var i = 0; i < LEAF_LOOKS; i++) {
            sum += light_at(number, uv + on_disc(i, LEAF_LOOKS, luck) * radius * per_metre, depth);
        }
        return sum / f32(LEAF_LOOKS);
    }
    let facing = max(dot(normal, TO_SUN), 0.25);
    // How much depth changes along the surface.
    let slant = sqrt(1.0 - facing * facing) / facing;
    let widest = clamp(shadows.blur * 35.0, texel * 1.5, 1.2);
    var blockers = 0.0;
    var found = 0.0;
    for (var i = 0; i < SEARCHES; i++) {
        let offset = on_disc(i, SEARCHES, luck) * widest;
        let free = depth + length(offset) * slant / shadows.depth;
        let around = textureGather(shadow_maps, depth_sampler, uv + offset * per_metre, number);
        let blocks = select(vec4f(0.0), vec4f(1.0), around > vec4f(free));
        found += dot(blocks, vec4f(1.0));
        blockers += dot(blocks, around);
    }
    if found == 0.0 {
        return 1.0;
    }
    let away = max(blockers / found - depth, 0.0) * shadows.depth;
    let radius = clamp(away * shadows.blur, texel * 0.8, widest);
    var sum = 0.0;
    for (var i = 0; i < LOOKS; i++) {
        let offset = on_disc(i, LOOKS, luck) * radius;
        let free = depth + length(offset) * slant / shadows.depth;
        sum += light_at(number, uv + offset * per_metre, free);
    }
    return sum / f32(LOOKS);
}

// How much of the sun reaches a place, from 0 to 1.
fn sun_share(position: vec3f, normal: vec3f, lift: f32, surface: u32, pixel: vec2f) -> f32 {
    let at = vec2f(dot(position, shadows.right), dot(position, shadows.up));
    let luck = shadow_noise(pixel);
    for (var number = 0u; number < shadows.count; number++) {
        let map = shadows.maps[number];
        let clip = abs(at * map.x + map.yz);
        let out = max(clip.x, clip.y);
        let is_last = number + 1 == shadows.count;
        // One map ends in the next one's pixels, so that there is no line.
        if out < 0.97 - select(0.1 * luck, 0.0, is_last) {
            let light = light_on_map(number, position, normal, lift, surface, luck);
            return select(light, mix(light, 1.0, smoothstep(0.75, 0.97, out)), is_last);
        }
    }
    return 1.0;
}
