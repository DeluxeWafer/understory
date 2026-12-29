// How much of the sun reaches a place. The world has been drawn from the sun's side
// into several square maps around the camera, each larger and coarser than the one
// before. Every pixel of a map says how far the sun's light gets there.
// shared.wgsl goes before this file. Must match shadows.rs, and `MAX_MAPS` in view.rs.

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
    light: array<vec4f, 5>,
    // What to multiply metres with, and what to add across, up and to the height, to get
    // places in `overhead`.
    above: vec4f,
    // How much darker it gets below things, from 0 to 1, and how many looks that takes. Then
    // how much light leaves scatter, and how much goes through them. 1 for normal.
    near: vec4f,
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
// How high the highest thing on the ground is, seen from above: see overhead.rs.
@group(2) @binding(6) var overhead: texture_depth_2d;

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
        // As wide as for something 8 m above, or higher with a larger sun. The next frames look at other spots.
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

// The light that sunlit leaves send down to where crowns hide all of the sky. Green, and warm
// like the sun, because that is where it comes from. Must match sky.rs.
const LEAVES = vec3f(0.058, 0.07, 0.033);

// How much sun and sky get through the crowns to a place, from 0 to 1.
struct Crowns {
    sun: f32,
    sky: f32,
    // From which side more of the sky comes, along x and z: 0 for none, 1 for everything from
    // there.
    side: vec2f,
    // How much light there is from leaves instead, from 0 to 1.
    leaves: f32,
}

fn through_crowns(position: vec3f) -> Crowns {
    let open = Crowns(1.0, 1.0, vec2f(), 0.0);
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
    let sun = exp2(mix(light.x, light.y, up)) * light.a;
    let part = min(1.0 - smoothstep(0.42, 0.5, edge), shadows.crowns.w);
    // Crowns in the shade of a hill only have the sky's light to pass on: a fifth.
    let leaves = (1.0 - sky) * mix(0.2, 1.0, light.a);
    return Crowns(mix(1.0, sun, part), mix(1.0, sky, part), trees.zw * (1.0 - up) * part,
        leaves * part);
}

// Along the ground to below the sun, 1 long.
const SUNWARD = vec2f(0.7557, 0.6549);

// What the sky, and the ground below it, give to a surface that faces `normal`. Where that is
// `soft`, some of the light on its other side comes through: see `lit`.
fn sky_light(position: vec3f, normal: vec3f, soft: f32) -> vec3f {
    return sky_towards(normal, soft, through_crowns(position));
}

// `crowns` is what `through_crowns` says about the place.
fn sky_towards(normal: vec3f, soft: f32, crowns: Crowns) -> vec3f {
    let parts = shadows.light;
    // The same for both sides, and what one side has more than the other.
    let sunward = dot(normal.xz, SUNWARD);
    let even = parts[0].rgb + (parts[2].rgb * normal.y + parts[4].rgb * sunward) * normal.y;
    let turned = parts[1].rgb * normal.y + parts[3].rgb * sunward;
    let light = even * (1.0 + soft) + turned * (1.0 - soft);
    // Light that is stronger from one side adds twice its share to what faces that way.
    let aside = 2.0 * dot(normal.xz, crowns.side) * (1.0 - soft) / (1.0 + soft);
    let from_sky = max(light * (1.0 + aside), vec3f()) * shadows.sky * crowns.sky;
    // Leaves are all around, but more of them above.
    let from_leaves = LEAVES * shadows.near.z * crowns.leaves
        * (0.7 * (1.0 + soft) + 0.3 * normal.y * (1.0 - soft));
    return from_sky + from_leaves;
}

// How much light surfaces reflect: about 4% head-on, and more at a slant. This is Brian
// Karis's formula for phones ("Physically Based Shading on Mobile", 2014), with everything
// worked out that only depends on how rough they are, which saves time. `reflects` in
// shadows.rs does that, for a roughness of 0.4 and 0.65: guesses for slightly damp forest.
const LEAF_REFLECTS = vec3f(0.36000, 0.59904, 0.03270);
// A leaf that shines as much as it can: perfectly smooth. Others are between this and the first.
const SMOOTH_REFLECTS = vec3f(1.00000, 0.99840, 0.04403);
const WOOD_REFLECTS = vec3f(0.12250, 0.34944, 0.02561);
// The same for needles. There are many, and each lies another way, so this is the average over
// all ways to lie, for a roughness of 0.5.
const NEEDLES_REFLECT = 0.05;

// The same crowns for light from one direction instead of from the whole sky. `up` is the
// height of that direction. Light from low down has a longer way through them, so between
// trees hardly any of the horizon is left. Leaves are there instead.
fn crowns_towards(crowns: Crowns, up: f32) -> Crowns {
    let sky = pow(crowns.sky, 1.0 / (0.33 + 0.92 * max(up, 0.0)));
    let leaves = crowns.leaves * (1.0 - sky) / max(1.0 - crowns.sky, 0.001);
    return Crowns(crowns.sun, sky, crowns.side, leaves);
}

// How far along a mirrored direction to look for things that hide the sky, in metres.
const AHEAD = array(0.1, 0.3, 0.9);
// How bright plants are where they hide it, compared to the sky. A guess.
const PLANTS_MIRRORED = 0.12;

// How much of what a surface mirrors is still there behind the plants, wood and stones close
// by, from 0 to 1. `way` is the mirrored direction. It uses the same map as `open_above`.
fn open_towards(position: vec3f, way: vec3f, pixel: vec2f) -> f32 {
    let clip = position.zx * shadows.above.x + shadows.above.yz;
    let edge = max(abs(clip.x), abs(clip.y));
    if shadows.near.x == 0.0 || shadows.above.x == 0.0 || edge >= 0.94 {
        return 1.0;
    }
    let height = position.y / HIGH + shadows.above.w;
    let size = vec2f(textureDimensions(overhead));
    let luck = 0.75 + 0.5 * shadow_noise(pixel);
    var past = AHEAD;
    var hidden = 0.0;
    for (var number = 0; number < 3; number++) {
        let far = past[number] * luck;
        let at = (clip + way.zx * far * shadows.above.x) * vec2f(0.5, -0.5) + 0.5;
        let above = (textureLoad(overhead, vec2i(at * size), 0) - height) * HIGH;
        // Rough surfaces mirror a cone, so things hide more of it the further they reach in.
        // The first centimetres are the leaf itself.
        let into = above - way.y * far - 0.02;
        // Below something tall there is light from the sides: see `open_above`.
        let most = mix(1.0, 0.5, smoothstep(1.0, 6.0, above));
        hidden = max(hidden, most * smoothstep(-0.3 * far, 0.3 * far, into));
    }
    let shade = min(shadows.near.x, 1.0) * (1.0 - smoothstep(0.72, 0.94, edge));
    return 1.0 - shade * hidden * (1.0 - PLANTS_MIRRORED);
}

// What a surface reflects of the sky, towards the camera. `normal` is how it really lies:
// leaves have another one for their light. `reflects` is one of the constants above, and
// `crowns` is what `through_crowns` says.
fn sky_shine(
    position: vec3f,
    normal: vec3f,
    reflects: vec3f,
    crowns: Crowns,
    view: View,
    pixel: vec2f,
) -> vec3f {
    let eye = to_eye(position, view);
    let way = reflect(-eye, normal);
    // Rough surfaces reflect a wide part of the sky, so its blurred light will do.
    let mirrored = sky_towards(way, 0.0, crowns_towards(crowns, way.y))
        * open_towards(position, way, pixel);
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
            return mix(light, through_crowns(position).sun, smoothstep(0.75, 0.97, out));
        }
    }
    return through_crowns(position).sun;
}

// The ground is one even surface, where noise would show. Leaves hide it.
const LOOKS_GROUND = 8.0;
const LOOKS_LEAVES = 3.0;
// What `overhead` can tell apart, in metres from the lowest to the highest.
const HIGH = 100.0;
// How far to the side to look for things that hide the sky, in metres.
const BESIDE = 0.5;
// How far below something a place has to be, for every metre to its side, to be in its shade.
const SLANT = 0.8;

// Eight directions, each a golden angle further than the last, so that any first few of them
// are spread evenly.
const AROUND = array(
    vec2f(1.0000, 0.0000), vec2f(-0.7374, 0.6755), vec2f(0.0874, -0.9962),
    vec2f(0.6084, 0.7936), vec2f(-0.9847, -0.1742), vec2f(0.8438, -0.5367),
    vec2f(-0.2597, 0.9657), vec2f(-0.4609, -0.8875),
);

// How much of the sky plants, wood and stones close by leave to a place, from 0 to 1. Crowns
// are too far up for this: see `through_crowns`. `most` is how many looks to take at most.
fn open_above(position: vec3f, normal: vec3f, pixel: vec2f, most: f32) -> f32 {
    let place = position + normal * 0.02;
    let clip = place.zx * shadows.above.x + shadows.above.yz;
    let edge = max(abs(clip.x), abs(clip.y));
    if shadows.near.x == 0.0 || shadows.above.x == 0.0 || edge >= 0.97 {
        return 1.0;
    }
    let uv = clip * vec2f(0.5, -0.5) + 0.5;
    let height = place.y / HIGH + shadows.above.w;
    let luck = shadow_noise(pixel);
    let looks = min(shadows.near.y, most);
    let turn = vec2f(cos(luck * 6.2831853), sin(luck * 6.2831853)) * BESIDE;
    let step = shadows.above.x * 0.5;
    var past = AROUND;
    let size = vec2f(textureDimensions(overhead));
    var hidden = 0.0;
    for (var number = 0; number < i32(looks); number++) {
        let way = past[number];
        let far = sqrt((f32(number) + 0.5) / looks);
        let offset = vec2f(way.x * turn.x - way.y * turn.y, way.x * turn.y + way.y * turn.x) * far;
        // Straight up things have to be a little higher, or leaves would shade themselves.
        let free = 0.03 + far * BESIDE * SLANT;
        let at = vec2i((uv + offset * step) * size);
        let above = (textureLoad(overhead, at, 0) - height) * HIGH;
        // Only the top of things is known. Below something tall, such as a young tree, there
        // is probably room for light from the sides.
        hidden += select(0.0, mix(1.0, 0.5, smoothstep(1.0, 6.0, above)), above > free);
    }
    let shade = shadows.near.x * (1.0 - smoothstep(0.75, 0.97, edge));
    return 1.0 - shade * hidden / looks;
}

// What comes through a leaf is about as bright as what it reflects, but more yellow.
const THROUGH = vec3f(0.9, 1.0, 0.45);

// The sun's light through a flat leaf, for whoever sees the side that the sun doesn't shine
// on. `normal` is how it really lies, and `color` what it reflects.
fn through_leaf(color: vec3f, normal: vec3f, position: vec3f, sun: f32, view: View) -> vec3f {
    let to_sun = dot(normal, TO_SUN);
    let behind = saturate(-to_sun * sign(dot(normal, to_eye(position, view))));
    return SUNLIGHT * THROUGH * color * (sun * behind * shadows.near.w);
}

// How large and how bright the sun's image on a leaf is. Both as in the plant lab, where Ales
// chooses how much leaves shine.
const GLINT_SIZE = 38.0;
const GLINT = 0.75;

// The sun, mirrored on the upper side of a leaf. The lower side is matt. `shine` is from 0 to 1.
fn sun_glint(normal: vec3f, position: vec3f, shine: f32, view: View) -> vec3f {
    let eye = to_eye(position, view);
    if shine <= 0.0 || dot(normal, eye) <= 0.0 || dot(normal, TO_SUN) <= 0.0 {
        return vec3f();
    }
    let between = saturate(dot(normal, normalize(eye + TO_SUN)));
    return SUNLIGHT * (GLINT * shine * pow(between, GLINT_SIZE));
}

// Light through many needles or small leaves in a picture, which lie in all directions. They
// glow around the sun: light goes on nearly straight between them.
fn through_needles(color: vec3f, position: vec3f, sun: f32, view: View) -> vec3f {
    let towards = saturate(-dot(to_eye(position, view), TO_SUN));
    let squared = towards * towards;
    return SUNLIGHT * THROUGH * color * (sun * squared * squared * 0.8 * shadows.near.w);
}

// The light that comes from something of this colour, through the haze.
// `open` is how much of the sky reaches it, from 0 to 1. `soft` is 0 for
// ground, and more for trees, whose leaves let light through and scatter it:
// then some light also reaches the sides that face away from the sun and sky.
fn lit(
    color: vec3f,
    normal: vec3f,
    open: f32,
    soft: f32,
    position: vec3f,
    haze: vec3f,
    // How much of the sun nothing else hides: `sun_share`.
    sun_share: f32,
    // What the sky gives: `sky_light`, for the same `normal` and `soft`.
    sky: vec3f,
    // What the surface reflects, whatever its own colour is: see `sky_shine`.
    shine: vec3f,
    // The sun's light that comes through leaves from behind: see `through_leaf`.
    glow: vec3f,
) -> vec3f {
    let away = length(position);
    // Twigs and leaves around a place hide the sky from it, but the sun shines through any gap.
    // Shadow maps know about those near the camera. Further away, `open` has to stand for them.
    let inner = mix(1.0, open, smoothstep(10.0, 60.0, away));
    // The part of the sun that is left in every shadow comes from all around, as the sky does.
    let left = 1.0 - shadows.crowns_height.y;
    let direct = max(sun_share - left, 0.0);
    let sun = (direct * inner + left * open) * SUNLIGHT
        * saturate((dot(normal, TO_SUN) + soft) / (1.0 + soft));
    let clear = select(exp(-away / HAZE_DISTANCE), 1.0, haze.r < 0.0);
    return mix(haze, color * sun + (color * sky + shine) * open + glow * inner, clear);
}
