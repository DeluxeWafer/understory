// Haze and mist, with the shadows in them: where the sun gets through gaps between crowns,
// lit mist stands beside dark mist. That is all that shafts of light are.
//
// Every bit of mist along the way to a pixel sends some light to the camera. How much light
// all of it scatters follows from the distance alone. So the slow part, done for every
// second pixel each way, only finds which share of that light was really there. The second
// part puts it into the picture. Without any shadow the share is 1, and what is left is the
// same haze as in `lit`, which leaves it out meanwhile.
// shared.wgsl and shadows.wgsl go before this file. Must match mist.rs.

struct Mist {
    // From the camera to 1 m in front of it, and from there to the right and upper edge of
    // the picture.
    forward: vec3f,
    near: f32,
    right: vec3f,
    // How much light the mist takes away per metre, at the height of the camera.
    density: f32,
    up: vec3f,
    // Going up so many metres leaves 37% of the mist.
    thins_out: f32,
    // The colour of haze that all of the sun and sky reaches.
    haze: vec3f,
    unused: f32,
    // The light of the sky on something without sides.
    sky: vec3f,
    unused_too: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> mist: Mist;
@group(0) @binding(2) var depths: texture_depth_2d;
// What `gather` found: the shares of sun and sky, how much of the light comes from mist and
// not from haze, and how far ahead it looked.
@group(1) @binding(0) var gathered: texture_2d<f32>;

// Which part of the light goes on nearly straight: 0 for none, 1 for all. Haze has 0.7 to
// 0.8, and mist 0.8 to 0.85: see LIGHT.md.
const FORWARD = 0.75;
// Steps near the camera, which look at the shadow maps, and further away.
const STEPS = 8;
const FAR_STEPS = 2;
// How far the near steps go at most, in metres. The light below crowns is known up to 1 km.
const NEAR_END = 1000.0;
// The sky is this far away: nearly all of its colour is haze then.
const SKY_AWAY = 40000.0;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // One triangle that covers the screen: see upscale.wgsl.
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return vec4f(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

// How many times more light goes this way than if it went everywhere evenly.
// ("Henyey-Greenstein phase function")
fn scattered(cosine: f32) -> f32 {
    let g = FORWARD;
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cosine, 1.5);
}

// How much mist (x), and mist and haze (y), is in the way up to a distance. `rise` is how
// much the way goes up per metre. Light falls to 37% for every 1 of it.
fn in_the_way(away: f32, rise: f32) -> vec2f {
    let up = max(away * rise / mist.thins_out, -50.0);
    // Mist gets thinner evenly on the way up, so its sum has a formula.
    var average = 1.0 - up * (0.5 - up / 6.0);
    if abs(up) > 0.02 {
        // Too imprecise for nearly level ways, and 0 / 0 for level ones.
        average = (1.0 - exp(-up)) / up;
    }
    let all = min(mist.density * away * average, 1e6);
    return vec2f(all, all + away / HAZE_DISTANCE);
}

// How much sun (x) and sky (y) gets to a place in the air, as far as crowns and hills are
// in the way. As `through_crowns`, but places above the trees get out of their shade.
fn crowns_in_air(position: vec3f) -> vec2f {
    let uv = position.xz * shadows.crowns.x + shadows.crowns.yz;
    let edge = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
    if shadows.crowns.w == 0.0 || edge >= 0.5 {
        return vec2f(1.0);
    }
    let light = textureSampleLevel(crown_light, crown_sampler, uv, 0, 0.0);
    let trees = textureSampleLevel(crown_light, crown_sampler, uv, 1, 0.0).xy;
    let above = position.y + shadows.crowns_height.x - trees.x;
    let up = saturate(above / trees.y);
    // Guesses: taller neighbours end half a tree higher, and shade from hills 300 m up.
    let past_trees = saturate(above / trees.y * 2.0 - 2.0);
    let past_hills = saturate(above / 300.0);
    let sun = exp2(mix(light.x, light.y, up) * (1.0 - past_trees));
    let sky = mix(SCATTERED, 1.0, exp2(light.z * (1.0 - up)));
    let share = vec2f(sun * mix(light.a, 1.0, past_hills), sky);
    return mix(share, vec2f(1.0), max(smoothstep(0.42, 0.5, edge), 1.0 - shadows.crowns.w));
}

// The same, but from the shadow maps where there are any. Air has no surface that could
// throw a shadow on itself, and many places are blended, so one look is enough.
fn light_in_air(position: vec3f, below_crowns: vec2f, luck: f32) -> vec2f {
    var share = below_crowns;
    let at = vec2f(dot(position, shadows.right), dot(position, shadows.up));
    // The nearest map is finer than half a picture can show, and skipping it is faster.
    for (var number = select(0u, 1u, shadows.count > 2u); number < shadows.count; number++) {
        let map = shadows.maps[number];
        let clip = at * map.x + map.yz;
        let out = max(abs(clip.x), abs(clip.y));
        let is_last = number + 1 == shadows.count;
        if out < 0.97 - select(0.1 * luck, 0.0, is_last) {
            let depth = dot(position, TO_SUN) / shadows.depth + map.w;
            let light = light_at(number, clip * vec2f(0.5, -0.5) + 0.5, depth);
            share.x = mix(light, share.x, select(0.0, smoothstep(0.75, 0.97, out), is_last));
            break;
        }
    }
    return share;
}

// From the camera towards a place in the picture, from 0 to 1. 1 m along `forward`.
fn towards(uv: vec2f) -> vec3f {
    return mist.forward + mist.right * (uv.x * 2.0 - 1.0) + mist.up * (1.0 - uv.y * 2.0);
}

// How far ahead a pixel is. Not along its way, but along `forward`.
fn ahead(pixel: vec2i) -> f32 {
    return min(mist.near / max(textureLoad(depths, pixel, 0), 1e-9), SKY_AWAY);
}

struct Sums {
    sun: f32,
    sun_all: f32,
    sky: f32,
    mist: f32,
    all: f32,
}

@fragment
fn gather(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(depths));
    // Another one of the four pixels in every frame.
    let turn = i32(view.moment);
    let pixel = min(vec2i(position.xy) * 2 + vec2i(turn & 1, (turn >> 1u) & 1), size - 1);
    let far = ahead(pixel);
    let way = towards((vec2f(pixel) + 0.5) / vec2f(size));
    let stretch = length(way);
    let direction = way / stretch;
    let away = far * stretch;
    // Four neighbours look at evenly spread places, and `around` blends exactly those. Noise
    // only fills the gaps between them.
    let corner = vec2i(position.xy) & vec2i(1);
    let luck = (f32((corner.x ^ corner.y) + 2 * corner.y) + shadow_noise(position.xy)) / 4.0;
    let strength = scattered(dot(direction, TO_SUN));
    // Behind that much mist, one can't see shafts.
    let near_end = min(min(away, NEAR_END), 3.0 / (mist.density + 1.0 / HAZE_DISTANCE));
    var sums = Sums();
    var from_here = 0.0;
    var before = vec2f();
    var below_crowns = vec2f();
    for (var number = 0; number < STEPS + FAR_STEPS; number++) {
        let is_near = number < STEPS;
        var to_here = 0.0;
        if is_near {
            // Shorter steps near the camera, where shafts are narrow in the shadow maps.
            let part = f32(number + 1) / f32(STEPS);
            to_here = near_end * part * part;
        } else {
            let part = f32(number + 1 - STEPS) / f32(FAR_STEPS);
            to_here = near_end * pow(away / near_end, part);
        }
        let place = direction * mix(from_here, to_here, luck);
        // Light below crowns changes slowly, so near steps take turns with it.
        if !is_near || number % 2 == 0 {
            below_crowns = crowns_in_air(place);
        }
        var share = below_crowns;
        if is_near {
            share = light_in_air(place, below_crowns, luck);
        }
        let after = in_the_way(to_here, direction.y);
        // How much light this step scatters towards the camera, and gets there.
        let light = exp(-before.y) - exp(-after.y);
        // In a step of almost no length, rounding mistakes could be larger than both numbers.
        let from_mist = saturate((after.x - before.x) / max(after.y - before.y, 1e-9));
        let sun = light * mix(1.0, strength, from_mist);
        sums.sun += sun * share.x;
        sums.sun_all += sun;
        sums.sky += light * share.y;
        sums.mist += light * from_mist;
        sums.all += light;
        from_here = to_here;
        before = after;
    }
    let all = max(sums.all, 1e-9);
    return vec4f(sums.sun / max(sums.sun_all, 1e-9), sums.sky / all, sums.mist / all, far);
}

// Blends the nine nearest results, but only those that are about as far ahead. Otherwise the
// light behind a trunk would spill over its edges.
fn around(pixel: vec2f, far: f32) -> vec3f {
    let last = vec2i(textureDimensions(gathered)) - 1;
    let place = pixel * 0.5;
    let middle = floor(place);
    let off = place - middle - 0.5;
    // Two pixels each way count fully, wherever between three of them this one is. So every
    // kind of corner in `gather` counts a quarter.
    let weights = array(0.25 - 0.5 * off, vec2f(0.5), 0.25 + 0.5 * off);
    var sum = vec4f();
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let at = clamp(vec2i(middle) + vec2i(x, y) - 1, vec2i(), last);
            let found = textureLoad(gathered, at, 0);
            let apart = abs(found.w - far) / min(found.w, far);
            let weight = weights[x].x * weights[y].y / (0.01 + apart * apart * 20.0);
            sum += vec4f(found.xyz, 1.0) * weight;
        }
    }
    return sum.xyz / sum.w;
}

// The colour is added to the picture, after that was multiplied with the last number.
@fragment
fn show(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let far = ahead(vec2i(position.xy));
    let way = towards(position.xy / vec2f(textureDimensions(depths)));
    let stretch = length(way);
    let direction = way / stretch;
    // The colour of the sky already is what haze makes of it, so only mist hides it.
    let is_sky = textureLoad(depths, vec2i(position.xy), 0) == 0.0;
    let hidden = in_the_way(far * stretch, direction.y);
    let clear = exp(-select(hidden.y, hidden.x, is_sky));
    let found = around(position.xy, far);
    // On average over all directions, mist scatters a quarter of the sunlight that white
    // ground does, and as much of the sky's light. The haze has a colour of its own: there,
    // the sky's part is what the sun leaves.
    let whole = SUNLIGHT * 0.25;
    let most = min(min(mist.haze.r / whole.r, mist.haze.g / whole.g), mist.haze.b / whole.b);
    let from_sun = whole * min(most, 1.0);
    let from_sky = mix(mist.haze - from_sun, mist.sky, found.z);
    let even = (from_sun * found.x + from_sky * found.y) * (1.0 - clear);
    // More or less of the sun than that, because of the direction.
    let strength = found.z * (scattered(dot(direction, TO_SUN)) - 1.0);
    let more = from_sun * found.x * strength * (1.0 - clear);
    // Eyes and cameras get used to a bright sun. The picture can't yet, so what is brighter
    // comes closer and closer to white, and never gets there at once.
    let room = max(1.0 - even, vec3f(0.001));
    let light = select(more, room * (1.0 - exp(-more / room)), more > vec3f());
    // Less than one step of brightness on a screen, or smooth mist would show its steps.
    let grain = (shadow_noise(position.xy) - 0.5) * sqrt(even + light) * 2.2 / 255.0;
    return vec4f(max(even + light + grain, vec3f()), clear);
}
