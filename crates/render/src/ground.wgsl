// What the ground looks like: plain soil and rock, and the pictures of the ground lab on the
// blanket of litter. For the terrain, and for things that are made of the same. shared.wgsl goes before this file.

// Linear light, not sRGB. The ground has no picture of its own: whatever isn't covered by
// something else is plain brown, or grey where it is too steep for soil.
const SOIL = vec3f(0.105, 0.077, 0.0525);
const ROCK = vec3f(0.215, 0.212, 0.205);

// A number from 0 to 1 for every square, the same every time. ("PCG")
fn luck(square: vec2i) -> f32 {
    let mixed = (u32(square.x) * 1664525u + u32(square.y)) * 747796405u + 2891336453u;
    let word = ((mixed >> ((mixed >> 28u) + 4u)) ^ mixed) * 277803737u;
    return f32((word >> 22u) ^ word) / 4294967295.0;
}

// The noise repeats after this many metres. A power of two, like all of `squares`.
const REPEAT = 1024.0;

// Smooth bumps with a number of squares per metre: the height from 0 to 1, and how
// steeply that rises along x and z.
fn bumps(place: vec2f, squares: f32) -> vec3f {
    let at = place * squares;
    let square = floor(at);
    let part = at - square;
    let last = i32(REPEAT * squares) - 1;
    let first = vec2i(square) & vec2i(last);
    let next = (first + 1) & vec2i(last);
    let a = luck(first);
    let b = luck(vec2i(next.x, first.y));
    let c = luck(vec2i(first.x, next.y));
    let d = luck(next);
    let blend = part * part * (3.0 - 2.0 * part);
    let slope = 6.0 * part * (1.0 - part) * squares;
    let k = a - b - c + d;
    return vec3f(
        a + (b - a) * blend.x + (c - a) * blend.y + k * blend.x * blend.y,
        slope.x * (b - a + k * blend.y),
        slope.y * (c - a + k * blend.x),
    );
}

struct Floor {
    color: vec3f,
    // How high it is in its picture, from 0 to 1, and 0.5 on average.
    height: f32,
    // How steeply its small bumps rise along x and z.
    slope: vec2f,
}

// Where a place is on the pattern of the ground, given where it is from the camera.
fn on_floor(position: vec3f) -> vec2f {
    // Whole numbers first: those are exact.
    let steps = view.camera_index % vec2i(i32(REPEAT / view.spacing));
    return vec2f(steps) * view.spacing + view.camera_past + position.xz;
}

@group(3) @binding(2) var ground_sampler: sampler;
// Must match mosaic.rs: the steepest slope that a picture can hold.
const STEEPEST = 2.0;

// What a picture shows.
struct Detail {
    color: vec3f,
    // From 0 to 1, and 0.5 on average.
    height: f32,
    slope: vec2f,
}

// Which of two things that lie over each other is on top, given how much of the second there
// should be and how high both are. It is 0 or 1 where that share is, whatever the heights.
fn on_top(share: f32, first: f32, second: f32) -> f32 {
    let higher = clamp((second - first) * 1.5, -1.0, 1.0);
    // 0.5 where the second just comes through, and then a soft edge.
    return smoothstep(0.0, 1.0, (share * 3.0 - 1.5 + higher) * 1.5 + 0.5);
}

// The blanket is a mosaic of pictures: see mosaic.rs. Its cells are whole metres of the pattern of
// the ground, and all textures are tiny if there is none. Colours are square roots of linear
// light, with the height in the last part.
@group(3) @binding(0) var mosaic_colors: texture_2d_array<f32>;
@group(3) @binding(1) var mosaic_slopes: texture_2d_array<f32>;
// See `cell` in mosaic.rs.
@group(3) @binding(3) var mosaic_cells: texture_2d<u32>;

// These two must match mosaic.rs.
const MOSAIC_PICTURE = 2.0;
const MOSAIC_LAST = 127;
const SOIL_PICTURE = 15;
const DEBRIS_PICTURE = 16;
const LOOSE_PICTURE = 18;
const MOSS_PICTURE = 21;
const LOOSE_COVERS = vec3f(0.862, 0.298, 0.121);
// The blanket shows nothing but soil where it is this thin, in metres, and none from the second on.
const THIN = vec2f(0.012, 0.055);
// How wide the strip is where two cells lie over each other, in metres.
const MOSAIC_EDGE = 0.34;

struct Tile {
    // Its square metre, and its middle from the place that is looked at.
    square: vec2i,
    middle: vec2f,
    look: vec4u,
    away: f32,
}

// What moss there is at a place, over whatever the cells show.
struct Moss {
    // How much of it is moss, from 0 to 1.
    share: f32,
    // As in the picture. It has its own shade, so its slopes aren't worth another look: that would
    // take 0.03 ms.
    color: vec3f,
}

// `much` is how much of the ground there is below moss. Always the same way round, so that patches
// go on from cell to cell, and one look is enough for all of them.
fn moss_at(place: vec2f, right: vec2f, down: vec2f, much: f32) -> Moss {
    if much < 0.01 {
        return Moss(0.0, vec3f());
    }
    let there = place / MOSAIC_PICTURE;
    let x = right / MOSAIC_PICTURE;
    let y = down / MOSAIC_PICTURE;
    let steps = vec2f(length(x), length(y)) * f32(textureDimensions(mosaic_colors).x);
    let wide = max(steps.x, steps.y);
    if wide > 6.0 {
        // Too far away for single stems: an even part of the ground, and one quick look.
        let level = 0.5 * log2(max(steps.x * steps.y, 1.0));
        let green = textureSampleLevel(mosaic_colors, ground_sampler, there, MOSS_PICTURE, level);
        return Moss(much, green.rgb);
    }
    let green = textureSampleGrad(mosaic_colors, ground_sampler, there, MOSS_PICTURE, x, y);
    // The highest cushions show first: by their rank, exactly as much as there should be.
    let least = 1.0 - 0.9 * much;
    let close = smoothstep(least - 0.03, least + 0.03, green.a);
    let share = mix(close, much, smoothstep(1.5, 6.0, wide));
    return Moss(share, green.rgb);
}

// A picture as a cell shows it: turned until its lower side points downhill, and at another
// place in every cell. `others` is how much of it lies below fine debris, and how much of all litter
// is missing so that soil shows, from 0 to 1: what lies highest in the picture goes last.
fn tile_detail(tile: Tile, right: vec2f, down: vec2f, others: vec2f, moss: Moss) -> Detail {
    let angle = f32(tile.look.y) / 256.0 * 6.2831853;
    let downhill = vec2f(cos(angle), -sin(angle));
    let across = vec2f(downhill.y, -downhill.x);
    // What is along both in the picture.
    let turn = transpose(mat2x2f(across, downhill)) * (1.0 / MOSAIC_PICTURE);
    let other = vec2f(luck(tile.square), luck(tile.square + vec2i(0, 4096)));
    let at = turn * -tile.middle + other;
    let picture = i32(tile.look.x);
    let along_right = turn * right;
    let along_down = turn * down;
    var color = textureSampleGrad(mosaic_colors, ground_sampler, at, picture, along_right, along_down);
    var slope = textureSampleGrad(mosaic_slopes, ground_sampler, at, picture, along_right, along_down).xy;
    for (var index = 0; index < 2; index++) {
        let share = others[index];
        if share <= 0.0 {
            continue;
        }
        let picture = select(SOIL_PICTURE, DEBRIS_PICTURE, index == 0);
        let crumbs = textureSampleGrad(mosaic_colors, ground_sampler, at, picture, along_right, along_down);
        let rough = textureSampleGrad(mosaic_slopes, ground_sampler, at, picture, along_right, along_down).xy;
        let top = on_top(share, color.a, crumbs.a);
        color = mix(color, crumbs, top);
        slope = mix(slope, rough, top);
    }
    if moss.share > 0.0 {
        color = mix(color, vec4f(moss.color, max(color.a, 0.6)), moss.share);
        slope = mix(slope, vec2f(128.0 / 255.0), moss.share);
    }
    // Leaves, bark or cones lie on all that, but fewer where litter is thin.
    let many = f32(tile.look.w >> 8u) / 255.0 * (1.0 - 0.6 * others.y);
    if many > 0.0 {
        let kind = i32(tile.look.w & 255u);
        // Not where the same picture lies below others.
        let there = at + vec2f(0.37, 0.61);
        let pieces = textureSampleGrad(mosaic_colors, ground_sampler, there, LOOSE_PICTURE + kind, along_right, along_down);
        let rough = textureSampleGrad(mosaic_slopes, ground_sampler, there, LOOSE_PICTURE + kind, along_right, along_down).xy;
        // Up close whole pieces are there or not, by their number. Further away they are smaller than a
        // pixel, and it is a matter of how much they cover together.
        let least = 1.0 - 0.9 * many;
        let close = smoothstep(least - 0.05, least + 0.02, pieces.a);
        let covered = 1.0 - pow(1.0 - LOOSE_COVERS[kind], many);
        let wide = max(length(along_right), length(along_down)) * f32(textureDimensions(mosaic_colors).x);
        let top = mix(close, covered, smoothstep(1.5, 4.0, wide));
        color = mix(color, vec4f(pieces.rgb, max(color.a, 0.7)), top);
        slope = mix(slope, rough, top);
    }
    let rise = (slope * 255.0 - 128.0) / 127.0 * STEEPEST;
    return Detail(color.rgb * color.rgb, color.a, across * rise.x + downhill * rise.y);
}

// What the blanket shows at a place on the pattern of the ground: plain soil until its pictures are
// there. `right` and `down` are how far the next pixels are from there.
// `thickness` is that of the blanket in metres, `debris` how much of it is fine debris, and
// `moss` how much of it is below moss.
fn blanket_floor(place: vec2f, right: vec2f, down: vec2f, thickness: f32, debris: f32, moss: f32) -> Floor {
    if textureDimensions(mosaic_cells).x == 1u {
        return Floor(SOIL, 0.5, vec2f());
    }
    // Ragged, or edges would be straight lines.
    let ragged = place + (vec2f(bumps(place, 4.0).x, bumps(place + 17.0, 4.0).x) - 0.5) * 0.35;
    let square = floor(ragged);
    let part = ragged - square;
    var first: Tile;
    var second: Tile;
    first.away = 9.0;
    second.away = 9.0;
    for (var index = 0; index < 9; index++) {
        let beside = vec2i(index % 3, index / 3) - 1;
        var tile: Tile;
        tile.square = (vec2i(square) + beside) & vec2i(1023);
        tile.look = textureLoad(mosaic_cells, tile.square & vec2i(MOSAIC_LAST), 0);
        let middle = vec2f(beside) + (vec2f(vec2u(tile.look.z & 255u, tile.look.z >> 8u)) + 0.5) / 256.0;
        tile.away = length(middle - part);
        // The picture itself isn't ragged.
        tile.middle = middle + square - place;
        if tile.away < first.away {
            second = first;
            first = tile;
        } else if tile.away < second.away {
            second = tile;
        }
    }
    // Fine debris hides most of the soil where litter is thin, as right below trunks on slopes.
    let bare = smoothstep(THIN.y, THIN.x, thickness) * (1.0 - 0.85 * debris);
    let others = vec2f(debris, bare);
    let green = moss_at(place, right, down, moss);
    var seen = tile_detail(first, right, down, others, green);
    // Halfway between two middles, it is a matter of what is higher.
    let share = 0.5 - (second.away - first.away) / MOSAIC_EDGE * 0.5;
    if share > 0.0 {
        let other = tile_detail(second, right, down, others, green);
        let top = on_top(share, seen.height, other.height);
        seen.color = mix(seen.color, other.color, top);
        seen.height = mix(seen.height, other.height, top);
        seen.slope = mix(seen.slope, other.slope, top);
    }
    return Floor(seen.color, seen.height, seen.slope);
}

// Ground that nothing covers. `fallen` is how much more has fallen here than elsewhere, from 0 to 1:
// that hides rock.
fn forest_floor(normal: vec3f, fallen: f32) -> Floor {
    let bare = smoothstep(0.62, 0.52, normal.y + 0.3 * fallen);
    return Floor(mix(SOIL, ROCK, bare), 0.5, vec2f());
}

// A layer of litter around the camera: see blanket.wgsl.
struct Blanket {
    // Its first point, in metres from the origin of the world.
    first: vec2i,
    // 1 if there is one, or 0.
    is_there: f32,
    unused: f32,
}
@group(1) @binding(0) var<uniform> blanket: Blanket;
@group(1) @binding(1) var blanket_map: texture_2d<f32>;
// Between these distances in metres it sinks into the ground, which takes over its colours.
// The second must match blanket.rs.
const BLANKET_ENDS = vec2f(25.0, 35.0);

// How much of the blanket has gone at a place, from 0 to 1.
fn blanket_ends(position: vec2f) -> f32 {
    return smoothstep(BLANKET_ENDS.x, BLANKET_ENDS.y, length(position));
}

// Metres between two points of the blanket, and where it is thickest. Must match blanket.rs.
const POINTS = 0.25;
const THICKEST = 0.5;

// What `blanket_at` in blanket.wgsl says, between the points and for any place relative to the
// camera that is closer than its end.
fn blanket_below(position: vec2f) -> vec4f {
    let metres = blanket.first - view.camera_index * i32(view.spacing);
    let point = (position - vec2f(metres) + view.camera_past) / POINTS;
    let place = (point + 0.5) / vec2f(textureDimensions(blanket_map));
    return textureSampleLevel(blanket_map, ground_sampler, place, 0.0)
        * vec4f(THICKEST, 1.0, 1.0, 1.0);
}

// From how damp ground on water begins to stand on it, and where it does everywhere between the
// litter. And how level the ground has to be: water runs off slopes. All are guesses.
const LOGGED = vec2f(0.8, 0.97);
const LEVEL = vec2f(0.93, 0.99);
// How bright ground is below a film of water, compared to dry ground.
const BELOW_WATER = 0.7;
// See `LEAF_REFLECTS` in shadows.wgsl: perfectly smooth, and 2% head-on.
const WATER_REFLECTS = vec3f(1.0, 1.0, 0.02);
// How bright the sun is on it, compared to a shiny leaf. Its real image is tiny and far brighter,
// but that would only flicker below trees.
const WATER_GLINT = 0.12;

// How much of a place stands under water at most, from 0 to 1.
fn waterlogged(damp: f32, normal: vec3f) -> f32 {
    return smoothstep(LOGGED.x, LOGGED.y, damp) * smoothstep(LEVEL.x, LEVEL.y, normal.y);
}

struct Water {
    // For `lit`.
    shine: vec3f,
    glint: vec3f,
}

// What water mirrors that covers `wet` of a place. `crowns` is what `through_crowns` says. Plants
// close by aren't in it: looking for them takes too long for so little water.
fn water_at(position: vec3f, normal: vec3f, wet: f32, sun: f32, crowns: Crowns) -> Water {
    if wet < 0.01 {
        return Water(vec3f(), vec3f());
    }
    // Water is level, and nearly still below trees.
    let surface = normalize(mix(vec3f(0.0, 1.0, 0.0), normal, 0.2));
    let eye = to_eye(position, view);
    let way = reflect(-eye, surface);
    let mirrored = sky_towards(way, 0.0, crowns_towards(crowns, way.y));
    // As in `sky_shine`.
    let share = min(WATER_REFLECTS.x, exp2(-9.28 * abs(dot(eye, surface)))) * WATER_REFLECTS.y
        + WATER_REFLECTS.z;
    return Water(mirrored * (share * wet * shadows.crowns_height.z), sun_glint(surface, position, wet * sun * WATER_GLINT, view));
}
