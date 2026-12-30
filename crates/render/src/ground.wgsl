// What the ground looks like: soil, dead twigs and rock. For the terrain, and for things that are
// made of the same. shared.wgsl goes before this file.

// Linear light, not sRGB.
// Dry ones are nearly white, and wet ones dark.
const TWIGS = vec3f(0.42, 0.40, 0.37);
// As bright as the needles that lay here before. All light was judged with those.
const SOIL = vec3f(0.105, 0.077, 0.0525);
// Dead twigs, bark and branches: rotten and wet, or still dry.
const OLD_WOOD = vec3f(0.058, 0.045, 0.034);
const NEW_WOOD = vec3f(0.200, 0.148, 0.103);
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

// Many of the same thing, lying in any direction: how light it is at a place, from 0 to 1,
// and how much of the ground there is covered. Every layer is a grid of squares with one
// thing in each, and lies at another angle than the last. There are `squares` for each metre, and `half` is half of the length and
// the width of a thing, in squares.
fn strewn(place: vec2f, squares: f32, layers: i32, half: vec2f) -> vec2f {
    // How far things can be from the middle of their square without leaving it.
    let loose = max(1.0 - 2.0 * (half.x + half.y * 1.3), 0.25);
    var light = 0.12;
    var covered = 0.0;
    for (var layer = 0; layer < layers; layer++) {
        let turn = f32(layer) * 0.7;
        let grid = mat2x2f(cos(turn), sin(turn), -sin(turn), cos(turn));
        let at = grid * place * squares + f32(layer) * vec2f(0.37, 0.61);
        let square = vec2i(floor(at)) & vec2i(0xFFFF);
        let first = luck(square + vec2i(layer * 65536, 0));
        // More digits of the same number.
        let second = fract(first * 97.0);
        let third = fract(first * 7919.0);
        let angle = first * 3.1415927;
        let along = vec2f(cos(angle), sin(angle));
        let offset = fract(at) - 0.5 - (vec2f(second, third) - 0.5) * loose;
        let far = max(abs(dot(offset, along)) - half.x, 0.0);
        let beside = dot(offset, vec2f(-along.y, along.x));
        let away = length(vec2f(far, beside));
        let cover = smoothstep(half.y * 1.3, half.y * 0.7, away);
        // One side is in the shade.
        light = mix(light, 0.3 + 0.7 * third - beside * 0.17 / half.y, cover);
        covered = max(covered, cover);
    }
    return vec2f(light, covered);
}

struct Floor {
    color: vec3f,
    // How steeply its small bumps rise along x and z.
    slope: vec2f,
}

// Where a place is on the pattern of the ground, given where it is from the camera.
fn on_floor(position: vec3f) -> vec2f {
    // Whole numbers first: those are exact.
    let steps = view.camera_index % vec2i(i32(REPEAT / view.spacing));
    return vec2f(steps) * view.spacing + view.camera_past + position.xz;
}

// Pictures for close up, made by the game: soil and dead twigs. They only say how a
// place differs from the colours above. So the ground looks the same far away, where they
// aren't looked up any more. Each has a root of its brightness and its height, and then how
// steeply it rises along x and z.
@group(3) @binding(0) var ground_colors: texture_2d_array<f32>;
@group(3) @binding(1) var ground_slopes: texture_2d_array<f32>;
@group(3) @binding(2) var ground_sampler: sampler;

// These three must match ground_pictures.rs. Metres that a picture covers:
const PICTURE = 1.6;
const BRIGHTEST = 4.0;
const STEEPEST = 2.0;
// How many times longer than wide the piece of ground in a pixel can be before it gets
// blurred. Must match the sampler. 4 is what flat ground needs up to 7 m away.
const STRETCHED = 4.0;
// The pictures get blurred faster than pixels grow, once those cover more than this many
// metres of ground: with 1.5, pixels that are 4 times as large see 8 times larger dots.
const BLUR_FROM = 0.002;
const BLUR_FASTER = 1.5;
// Pixels this large, in metres, begin to lose the pictures, and have lost them.
const PICTURES_END = vec2f(0.010, 0.028);

const SOIL_PICTURE = 0;
const WOOD_PICTURE = 1;

// Where to look at a picture. So that nobody sees it repeat, it is moved by another distance
// in every one of many winding patches. Where two of them meet, both are looked up.
struct Look {
    first: vec2f,
    second: vec2f,
    // How much of the second there is, from 0 to 1.
    share: f32,
    // How far the next pixels are, to the right and down.
    right: vec2f,
    down: vec2f,
}

// What a picture shows, compared to its average.
struct Detail {
    color: vec3f,
    // From 0 to 1, and 0.5 on average.
    height: f32,
    slope: vec2f,
}

fn moved(place: vec2f, patch_number: i32) -> vec2f {
    return place / PICTURE + vec2f(luck(vec2i(patch_number, 5)), luck(vec2i(patch_number, 6)));
}

// Which of two things that lie over each other is on top, given how much of the second there
// should be and how high both are. It is 0 or 1 where that share is, whatever the heights.
fn on_top(share: f32, first: f32, second: f32) -> f32 {
    let higher = clamp((second - first) * 1.5, -1.0, 1.0);
    // 0.5 where the second just comes through, and then a soft edge.
    return smoothstep(0.0, 1.0, (share * 3.0 - 1.5 + higher) * 1.5 + 0.5);
}

fn detail(picture: i32, look: Look, seen: f32) -> Detail {
    var color = textureSampleGrad(ground_colors, ground_sampler, look.first, picture,
        look.right, look.down);
    var slope = textureSampleGrad(ground_slopes, ground_sampler, look.first, picture,
        look.right, look.down).xy;
    if look.share > 0.0 {
        let other = textureSampleGrad(ground_colors, ground_sampler, look.second, picture,
            look.right, look.down);
        let other_slope = textureSampleGrad(ground_slopes, ground_sampler, look.second, picture,
            look.right, look.down).xy;
        let share = on_top(look.share, color.a, other.a);
        color = mix(color, other, share);
        slope = mix(slope, other_slope, share);
    }
    var result: Detail;
    result.color = mix(vec3f(1.0), color.rgb * color.rgb * BRIGHTEST, seen);
    result.height = mix(0.5, color.a, seen);
    result.slope = (slope * 255.0 - 128.0) / 127.0 * STEEPEST * seen;
    return result;
}

// A mosaic of pictures instead of the two above, if there is one: see mosaic.rs. Its cells are
// whole metres of the pattern of the ground, and all are 1 x 1 if there is none.
@group(3) @binding(3) var mosaic_colors: texture_2d_array<f32>;
@group(3) @binding(4) var mosaic_slopes: texture_2d_array<f32>;
// For each cell the number of its picture, which way is downhill, and where its middle is.
@group(3) @binding(5) var mosaic_cells: texture_2d<u32>;
// The square root of average colours, for the whole world.
@group(3) @binding(6) var mosaic_far: texture_2d<f32>;

// These three must match mosaic.rs.
const MOSAIC_PICTURE = 2.0;
const MOSAIC_LAST = 127;
// From here on the average colours take over, and here only those are left.
const MOSAIC_ENDS = vec2f(40.0, 54.0);
// How wide the strip is where two cells lie over each other, in metres.
const MOSAIC_EDGE = 0.34;

struct Tile {
    // Its square metre, and its middle from the place that is looked at.
    square: vec2i,
    middle: vec2f,
    look: vec4u,
    away: f32,
}

// A picture as a cell shows it: turned until its lower side points downhill, and at another
// place in every cell.
fn tile_detail(tile: Tile, right: vec2f, down: vec2f) -> Detail {
    let angle = f32(tile.look.y) / 256.0 * 6.2831853;
    let downhill = vec2f(cos(angle), -sin(angle));
    let across = vec2f(downhill.y, -downhill.x);
    // What is along both in the picture.
    let turn = transpose(mat2x2f(across, downhill)) * (1.0 / MOSAIC_PICTURE);
    let other = vec2f(luck(tile.square), luck(tile.square + vec2i(0, 4096)));
    let at = turn * -tile.middle + other;
    let picture = i32(tile.look.x);
    let color = textureSampleGrad(mosaic_colors, ground_sampler, at, picture, turn * right, turn * down);
    let slope = textureSampleGrad(mosaic_slopes, ground_sampler, at, picture, turn * right, turn * down).xy;
    let rise = (slope * 255.0 - 128.0) / 127.0 * STEEPEST;
    return Detail(color.rgb * color.rgb, color.a, across * rise.x + downhill * rise.y);
}

// What the mosaic shows at a place on the pattern of the ground.
fn mosaic(place: vec2f, right: vec2f, down: vec2f) -> Floor {
    let position = place - on_floor(vec3f());
    let metres = f32(view.last_index) * view.spacing;
    let at = (vec2f(view.camera_index) * view.spacing + view.camera_past + position) / metres;
    let far = textureSampleLevel(mosaic_far, ground_sampler, at, 0.0).rgb;
    var result = Floor(far * far, vec2f());
    let ends = smoothstep(MOSAIC_ENDS.x, MOSAIC_ENDS.y, length(position));
    if ends >= 1.0 {
        return result;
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
        let middle = vec2f(beside) + (vec2f(tile.look.zw) + 0.5) / 256.0;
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
    var seen = tile_detail(first, right, down);
    // Halfway between two middles, it is a matter of what is higher.
    let share = 0.5 - (second.away - first.away) / MOSAIC_EDGE * 0.5;
    if share > 0.0 {
        let other = tile_detail(second, right, down);
        let top = on_top(share, seen.height, other.height);
        seen.color = mix(seen.color, other.color, top);
        seen.slope = mix(seen.slope, other.slope, top);
    }
    result.color = mix(seen.color, result.color, ends);
    result.slope = seen.slope * (1.0 - ends);
    return result;
}

// Soil. All plants are things of their own. `place` is in metres, and `right` and `down` are
// how far the next pixels are from there: bumps that are too small for them are left out before
// they flicker. `fallen` is how much more has fallen here than elsewhere, from 0 to 1. `wood` is
// how much dead twigs hide the soil, from 0 to 1.
fn forest_floor(place: vec2f, right: vec2f, down: vec2f, normal: vec3f, fallen: f32,
    wood: f32) -> Floor {
    let sides = vec2f(length(right), length(down));
    let pixel = max(sides.x, sides.y);
    let seen_small = 1.0 - smoothstep(0.22, 0.55, pixel * 4.0);
    // How light it is, in patches of 4 m, 1 m and 25 cm.
    let wide = bumps(place, 0.25);
    let middle = bumps(place + 31.0, 1.0);
    var small = vec3f(0.5, 0.0, 0.0);
    if seen_small > 0.0 {
        small = mix(small, bumps(place, 4.0), seen_small);
    }
    let light = 0.85 + 0.32 * small.x;
    // Dead twigs only stay where the ground isn't too steep for them.
    let hidden = wood * smoothstep(0.6, 0.85, normal.y + 0.25 * fallen);
    let age = saturate(small.x * 0.3 + 0.195 + 0.12 * fallen);
    var twigs_and_bark = mix(OLD_WOOD, NEW_WOOD, saturate(age + 0.3 * middle.x - 0.1));
    var soil = SOIL;
    var slope = vec2f(0.0);

    // As the sampler sees it: long pixels are cut into up to 4 pieces.
    let piece = max(min(sides.x, sides.y), pixel / STRETCHED);
    let seen = 1.0 - smoothstep(PICTURES_END.x, PICTURES_END.y, piece);
    let has_mosaic = textureDimensions(mosaic_cells).x > 1u;
    if has_mosaic {
        let shown = mosaic(place, right, down);
        soil = shown.color;
        slope = shown.slope;
    } else if seen > 0.0 {
        let blur = pow(max(piece / BLUR_FROM, 1.0), BLUR_FASTER - 1.0) / PICTURE;
        let patch_at = wide.x * 7.0 + middle.x * 4.0;
        let number = i32(floor(patch_at));
        var look: Look;
        look.first = moved(place, number);
        look.second = moved(place, number + 1);
        look.share = saturate(fract(patch_at) * 4.0 - 3.0);
        look.right = right * blur;
        look.down = down * blur;
        if hidden < 1.0 {
            let crumbs = detail(SOIL_PICTURE, look, seen);
            soil *= crumbs.color;
            slope = crumbs.slope;
        }
        if hidden > 0.0 {
            let dead = detail(WOOD_PICTURE, look, seen);
            twigs_and_bark *= dead.color;
            slope = mix(slope, dead.slope, hidden);
        }
    }
    let ground = select(mix(soil, twigs_and_bark, hidden), soil, has_mosaic);
    // Twigs of 12 to 25 cm lie on everything.
    var twigs = vec2f(0.0);
    // The picture of dead twigs has its own.
    let seen_twigs = (1.0 - smoothstep(0.005, 0.012, pixel)) * (1.0 - wood);
    if seen_twigs > 0.0 && !has_mosaic {
        twigs = strewn(place + 3.0, 4.0, 2, vec2f(0.38, 0.018));
        twigs.y *= seen_twigs;
    }
    let strewn_ground = mix(ground, TWIGS * (0.12 + 0.95 * twigs.x * twigs.x), twigs.y);
    // Solid rock, in layers, where nothing else can stay.
    let bare = smoothstep(0.62, 0.52, normal.y + 0.12 * (middle.x - 0.5) + 0.3 * fallen);
    let rock = ROCK * (0.75 + 0.5 * small.x);
    var result: Floor;
    result.color = mix(strewn_ground * light, rock, bare);
    result.slope = middle.yz * 0.10 + small.yz * 0.035
        + slope * (1.0 - bare) * (1.0 - twigs.y);
    return result;
}
