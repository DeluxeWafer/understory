// How much sun and sky gets through the crowns, for every 4 m of the ground around the
// camera. Each square looks towards the sun and up to the sky, through a coarse map of
// all crowns. Must match canopy.rs.

struct Work {
    // The first square of the result, counted from the corner of the world.
    first: vec2i,
    // Which rows to work out now: the first one, and how many.
    first_row: u32,
    rows: u32,
    // The first square of the map of crowns, and how many there are.
    crowns_first: vec2i,
    crowns_size: vec2i,
    to_sun: vec3f,
    // Metres between neighbouring heights of the ground.
    spacing: f32,
    // The height that others count from.
    base: f32,
    last_index: i32,
    last_level: u32,
    unused: u32,
}

@group(0) @binding(0) var<uniform> work: Work;
@group(0) @binding(1) var heights: texture_2d<f32>;
// How tall the trees are, and how much is in the way per metre: see `Canopy` in canopy.rs.
@group(0) @binding(2) var crowns: texture_2d<f32>;
@group(0) @binding(3) var result: texture_storage_2d_array<rgba16float, write>;

const CELL = 4.0;
const TALLEST = 127.5;
// Crowns begin this far up, as a part of the tree's height.
const CROWN_BASE = 0.35;

fn ground_at(place: vec2f, level: u32) -> f32 {
    let index = clamp(vec2i(round(place / work.spacing)), vec2i(0), vec2i(work.last_index));
    return textureLoad(heights, index >> vec2u(level), level).r;
}

// Height in metres, and how much light is lost per metre inside of crowns.
fn crowns_at(place: vec2f) -> vec2f {
    let cell = vec2i(floor(place / CELL)) - work.crowns_first;
    if any(cell < vec2i(0)) || any(cell >= work.crowns_size) {
        return vec2f();
    }
    let stored = textureLoad(crowns, cell, 0).rg;
    return vec2f(stored.r * TALLEST, stored.g / (1.0 - CROWN_BASE));
}

// Which part of the light from a direction gets through all crowns, for steps of so many
// metres over the ground.
fn through_crowns(start: vec3f, towards: vec3f, step: f32, steps: i32) -> f32 {
    let flat = max(length(towards.xz), 0.01);
    let along = towards.xz / flat;
    let rise = towards.y / flat;
    var lost = 0.0;
    for (var number = 0; number < steps; number++) {
        let away = (f32(number) + 0.5) * step;
        let place = start.xz + along * away;
        let crown = crowns_at(place);
        if crown.x == 0.0 {
            continue;
        }
        let ground = ground_at(place, min(1u, work.last_level));
        // The part of this step between the lowest branches and the top.
        let low = start.y + (away - 0.5 * step) * rise - ground;
        let high = low + step * rise;
        let inside = min(high, crown.x) - max(low, crown.x * CROWN_BASE);
        lost += crown.y * max(inside, 0.0) / towards.y;
    }
    return exp(-lost);
}

// Whether hills let the sun through, with a soft edge.
fn past_hills(start: vec3f) -> f32 {
    let flat = length(work.to_sun.xz);
    let along = work.to_sun.xz / flat;
    let rise = work.to_sun.y / flat;
    var open = 1.0;
    var away = 12.0;
    for (var number = 0; number < 20; number++) {
        let level = min(u32(max(log2(away / 40.0), 0.0)), work.last_level);
        let above = start.y + away * rise - ground_at(start.xz + along * away, level);
        open = min(open, 0.5 + above / (away * 0.04));
        away *= 1.3;
    }
    return saturate(open);
}

// Six directions around, two heights: where most of the light of the sky comes from. First
// how much gets through, and then from which side more of it comes, along x and z.
fn sky_through_crowns(start: vec3f) -> vec3f {
    var sum = 0.0;
    var side = vec2f();
    for (var number = 0; number < 6; number++) {
        let angle = (f32(number) + 0.5) * 1.0471976;
        let around = vec2f(cos(angle), sin(angle));
        let low = vec3f(around.x * 0.766, 0.643, around.y * 0.766);
        let high = vec3f(around.x * 0.342, 0.940, around.y * 0.342);
        let from_low = 0.4 * through_crowns(start, low, 8.0, 9);
        let from_high = 0.6 * through_crowns(start, high, 4.0, 7);
        sum += from_low + from_high;
        side += from_low * low.xz + from_high * high.xz;
    }
    return vec3f(sum / 6.0, side / max(sum, 0.001));
}

@compute @workgroup_size(8, 8)
fn let_light_through(@builtin(global_invocation_id) id: vec3u) {
    if id.y >= work.rows {
        return;
    }
    let pixel = vec2i(vec2u(id.x, id.y + work.first_row));
    let place = (vec2f(work.first + pixel) + 0.5) * CELL;
    let ground = ground_at(place, 0u);
    let top = max(crowns_at(place).x, 1.0);
    let floor_place = vec3f(place.x, ground + 1.0, place.y);
    let top_place = vec3f(place.x, ground + top * 0.9, place.y);
    let sun = through_crowns(floor_place, work.to_sun, 4.0, 44);
    let sun_on_top = through_crowns(top_place, work.to_sun, 4.0, 16);
    let sky = sky_through_crowns(floor_place);
    let hills = past_hills(top_place);
    // As logarithms, so that light gets less evenly on the way down through a crown.
    textureStore(result, pixel, 0, vec4f(log2(max(sun, 0.001)), log2(max(sun_on_top, 0.001)),
        log2(max(sky.x, 0.001)), hills));
    textureStore(result, pixel, 1, vec4f(ground - work.base, top, sky.yz));
}
