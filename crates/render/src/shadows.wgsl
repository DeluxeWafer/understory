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
    // What to multiply metres with to get places in `crown_light`, and what to add along x
    // and z. The last number is how much crowns shade, and 0 if that isn't known.
    crowns: vec4f,
    // How high the camera is above the height that others count from, and how much of the
    // sun a full shadow takes away. Then how strongly things reflect the sky, compared to
    // normal, and nothing.
    crowns_height: vec4f,
    // The light of the sky: see `parts` in sky.rs.
    light: array<vec4f, 4>,
}

@group(2) @binding(0) var<uniform> shadows: Shadows;
@group(2) @binding(1) var shadow_maps: texture_depth_2d_array;
// Says which part of the four nearest pixels let light through.
@group(2) @binding(2) var shadow_sampler: sampler_comparison;
@group(2) @binding(3) var depth_sampler: sampler;
// From canopy.wgsl, for every 4 m. First: the logarithms of how much sun gets to the ground
// and to the tops of the trees and how much sky to the ground, and whether hills let the sun
// through. Second: the height of the ground, how tall the trees are, and towards which side
// along x and z the crowns are more open.
@group(2) @binding(4) var crown_light: texture_2d_array<f32>;
@group(2) @binding(5) var crown_sampler: sampler;

const SHARP = 0u;
const SOFT = 1u;
const REAL_SUN = 2u;
const BLENDED = 3u;

const SEARCHES = 6;
const LOOKS = 12;
const LEAF_LOOKS = 3;
// Edges get no wider for things that are more than this many metres above their shadow.
const HIGHEST = 35.0;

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
    if shadows.edges == BLENDED {
        // As wide as for something 8 m above. The next frames look at other spots.
        let radius = max(shadows.blur * 8.0, texel * 0.9);
        let angle = luck * 6.2831853;
        let away = sqrt(fract(luck * 37.0)) * radius;
        return light_at(number, uv + vec2f(cos(angle), sin(angle)) * away * map.x * 0.5, depth);
    }
    if shadows.edges == SHARP || (surface != SMOOTH && shadows.edges == SOFT) {
        return light_at(number, uv, depth);
    }
    // On coarse maps, the real sun's edges are hardly ever wider than a pixel and a half.
    // There, looking for the right width only costs time and adds noise.
    let is_coarse = shadows.blur * HIGHEST <= texel * 1.5;
    if shadows.edges == SOFT || (surface == SMOOTH && is_coarse) {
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
    let widest = clamp(shadows.blur * HIGHEST, texel * 1.5, 1.2);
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

// Leaves pass light on to each other and to the ground, and eyes get used to the dark. So
// this much of the sky's light is left below the densest crowns.
const SCATTERED = 0.4;

// How much sun (x) and sky (y) get through the crowns to a place, from 0 to 1. And from
// which side more of the sky comes, along x and z: 0 for none, 1 for everything from there.
fn through_crowns(position: vec3f) -> vec4f {
    let open = vec4f(1.0, 1.0, 0.0, 0.0);
    if shadows.crowns.w == 0.0 {
        return open;
    }
    let uv = position.xz * shadows.crowns.x + shadows.crowns.yz;
    let edge = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
    if edge >= 0.5 {
        return open;
    }
    let light = textureSampleLevel(crown_light, crown_sampler, uv, 0, 0.0);
    let trees = textureSampleLevel(crown_light, crown_sampler, uv, 1, 0.0);
    // From 0 on the ground to 1 at the top.
    let up = saturate((position.y + shadows.crowns_height.x - trees.x) / trees.y);
    let sky = exp2(light.z * (1.0 - up));
    let all_sky = mix(SCATTERED, 1.0, sky);
    // What leaves scatter comes from all sides.
    let side = trees.zw * (1.0 - up) * sky / all_sky;
    let share = vec4f(exp2(mix(light.x, light.y, up)) * light.a, all_sky, side);
    return mix(share, open, max(smoothstep(0.42, 0.5, edge), 1.0 - shadows.crowns.w));
}

// Along the ground to below the sun, 1 long.
const SUNWARD = vec2f(0.7557, 0.6549);

// What the sky, and the ground below it, give to a surface that faces `normal`. Where that is
// `soft`, some of the light on its other side comes through: see `lit`.
fn sky_light(position: vec3f, normal: vec3f, soft: f32) -> vec3f {
    return sky_towards(normal, soft, through_crowns(position));
}

// `crowns` is what `through_crowns` says about the place.
fn sky_towards(normal: vec3f, soft: f32, crowns: vec4f) -> vec3f {
    let parts = shadows.light;
    // The same for both sides, and what one side has more than the other.
    let even = parts[0].rgb + parts[2].rgb * normal.y * normal.y;
    let turned = parts[1].rgb * normal.y + parts[3].rgb * dot(normal.xz, SUNWARD);
    let light = even * (1.0 + soft) + turned * (1.0 - soft);
    // Light that is stronger from one side adds twice its share to what faces that way.
    let aside = 2.0 * dot(normal.xz, crowns.zw) * (1.0 - soft) / (1.0 + soft);
    return max(light * (1.0 + aside), vec3f()) * shadows.sky * crowns.y;
}

// How much light surfaces reflect: about 4% head-on, and more at a slant. This is Brian
// Karis's formula for phones ("Physically Based Shading on Mobile", 2014), with everything
// worked out that only depends on how rough they are, which saves time. `reflects` in
// shadows.rs does that, for a roughness of 0.4 and 0.65: guesses for slightly damp forest.
const LEAF_REFLECTS = vec3f(0.36000, 0.59904, 0.03270);
const WOOD_REFLECTS = vec3f(0.12250, 0.34944, 0.02561);
// The same for needles. There are many, and each lies another way, so this is the average over
// all ways to lie, for a roughness of 0.5.
const NEEDLES_REFLECT = 0.05;

// What a surface reflects of the sky, towards the camera. `normal` is how it really lies:
// leaves have another one for their light. `reflects` is one of the constants above, and
// `crowns` is what `through_crowns` says.
fn sky_shine(position: vec3f, normal: vec3f, reflects: vec3f, crowns: vec4f, view: View) -> vec3f {
    let eye = to_eye(position, view);
    // Rough surfaces reflect a wide part of the sky, so its blurred light will do.
    let mirrored = sky_towards(reflect(-eye, normal), 0.0, crowns);
    // 1 if one looks straight at it.
    let facing = abs(dot(eye, normal));
    let share = min(reflects.x, exp2(-9.28 * facing)) * reflects.y + reflects.z;
    return mirrored * share * shadows.crowns_height.z;
}

// The same for needles and the wood of trees, from wherever one looks. This costs far less, and
// trees are most of the picture. Far trees have it too, so nothing changes as one gets closer.
// `light` is what `sky_light` says for the same `soft`.
fn needles_shine(light: vec3f, soft: f32) -> vec3f {
    return light * (NEEDLES_REFLECT / (1.0 + soft) * shadows.crowns_height.z);
}

// How much of the sun reaches a place, from 0 to 1. Never nothing: some of its light gets
// into every shadow, from everything around that it shines on.
fn sun_share(position: vec3f, normal: vec3f, lift: f32, surface: u32, pixel: vec2f) -> f32 {
    let direct = direct_sun(position, normal, lift, surface, pixel);
    return mix(1.0, direct, shadows.crowns_height.y);
}

fn direct_sun(position: vec3f, normal: vec3f, lift: f32, surface: u32, pixel: vec2f) -> f32 {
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
            if !is_last || out < 0.75 {
                return light;
            }
            return mix(light, through_crowns(position).x, smoothstep(0.75, 0.97, out));
        }
    }
    return through_crowns(position).x;
}
