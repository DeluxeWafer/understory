// The blanket of dead twigs and branches: a surface a little above the ground, around the
// camera. Its looks come from ground.wgsl. terrain.wgsl goes before this file.

struct Corner {
    @builtin(position) clip: vec4f,
    @location(0) position: vec3f,
    // How steeply the blanket itself rises along x and z.
    @location(1) slope: vec2f,
    // How much of the sky its own mounds leave, from 0 to 1.
    @location(2) open: f32,
    // In metres, before it sinks at its end.
    @location(3) thickness: f32,
    // How much of it is fine debris, from 0 to 1.
    @location(4) debris: f32,
    // How much of it is below moss, from 0 to 1.
    @location(5) moss: f32,
    // How damp the ground is, from 0 to 1.
    @location(6) damp: f32,
}

// Must match blanket.rs.
const BLANKET_CORNERS = 33u;
// It lies this far below its own height, so that it is hidden where there is none.
const HIDDEN = 0.01;

// How thick it is at a point in metres, how much of it is fine debris and below moss, and how
// damp the ground is.
fn blanket_at(index: vec2i) -> vec4f {
    let inside = clamp(index, vec2i(0), vec2i(textureDimensions(blanket_map)) - 1);
    return textureLoad(blanket_map, inside, 0) * vec4f(THICKEST, 1.0, 1.0, 1.0);
}

fn thickness(index: vec2i) -> f32 {
    return blanket_at(index).x;
}

// The ground below a point. The same triangles as those of the terrain near the camera, or the
// ground would come through.
fn ground_below(first: vec2i, point: vec2i) -> f32 {
    let steps = i32(view.spacing / POINTS);
    // Never below 0, because the blanket is only made inside of the map.
    let all = first * i32(1.0 / POINTS) + point;
    let square = all / steps;
    let part = vec2f(all % steps) / f32(steps);
    let near = height(square, 0u);
    let far = height(square + 1, 0u);
    if part.x > part.y {
        let side = height(square + vec2i(1, 0), 0u);
        return near + (side - near) * part.x + (far - side) * part.y;
    }
    let side = height(square + vec2i(0, 1), 0u);
    return near + (side - near) * part.y + (far - side) * part.x;
}

// Where a point is, relative to the camera, before it sinks at the blanket's end.
struct Point {
    // Its height is that of the ground.
    position: vec3f,
    thickness: f32,
    slope: vec2f,
    hidden: f32,
    debris: f32,
    moss: f32,
    damp: f32,
}

fn place_of(point: vec2i) -> vec2f {
    // Whole metres first: those are exact.
    let metres = blanket.first - view.camera_index * i32(view.spacing);
    return vec2f(metres) + vec2f(point) * POINTS - view.camera_past;
}

fn blanket_point(point: vec2i) -> Point {
    let sides = vec4f(
        thickness(point + vec2i(1, 0)), thickness(point - vec2i(1, 0)),
        thickness(point + vec2i(0, 1)), thickness(point - vec2i(0, 1)),
    );
    let further = vec4f(
        thickness(point + vec2i(3, 0)), thickness(point - vec2i(3, 0)),
        thickness(point + vec2i(0, 3)), thickness(point - vec2i(0, 3)),
    );
    let place = place_of(point);
    var result: Point;
    result.position = vec3f(place.x, ground_below(blanket.first, point) - view.camera_height,
        place.y);
    let here = blanket_at(point);
    result.thickness = here.x;
    result.debris = here.y;
    result.moss = here.z;
    result.damp = here.w;
    result.slope = (sides.xz - sides.yw) / (2.0 * POINTS);
    // Hollows between mounds see less of the sky.
    result.hidden = max(dot(further, vec4f(0.25)) - result.thickness, 0.0);
    return result;
}

// Between these distances in metres, squares of 25 cm turn into some of 50 cm, and those into
// some of 1 m. Tiny triangles cost far more than they show.
const MERGE = array(vec2f(9.0, 12.0), vec2f(18.0, 22.0));

@vertex
fn blanket_vertex(@builtin(vertex_index) number: u32, @location(0) origin: vec2i) -> Corner {
    let point = origin + vec2i(vec2u(number % BLANKET_CORNERS, number / BLANKET_CORNERS));
    // As on the terrain, points slide onto the one before them. How far only depends on where
    // they are, so there are no gaps.
    let away = length(place_of(point));
    let is_far = away > MERGE[0].y;
    let ends = select(MERGE[0], MERGE[1], is_far);
    let fine = select(point, point & vec2i(~1), is_far);
    let coarse = point & vec2i(select(~1, ~3, is_far));
    let share = smoothstep(ends.x, ends.y, away);
    var here = blanket_point(fine);
    if share > 0.0 && any(coarse != fine) {
        let there = blanket_point(coarse);
        here.position = mix(here.position, there.position, share);
        here.thickness = mix(here.thickness, there.thickness, share);
        here.slope = mix(here.slope, there.slope, share);
        here.hidden = mix(here.hidden, there.hidden, share);
        here.debris = mix(here.debris, there.debris, share);
        here.moss = mix(here.moss, there.moss, share);
        here.damp = mix(here.damp, there.damp, share);
    }
    let left = 1.0 - blanket_ends(here.position.xz);
    var corner: Corner;
    corner.position = here.position + vec3f(0.0, here.thickness * left - HIDDEN, 0.0);
    corner.clip = to_clip(corner.position, view);
    corner.slope = here.slope * left;
    corner.thickness = here.thickness;
    corner.debris = here.debris;
    corner.moss = here.moss;
    corner.damp = here.damp;
    corner.open = 1.0 - min(here.hidden * 2.5, 0.45) * left;
    return corner;
}

@fragment
fn blanket_fragment(corner: Corner) -> @location(0) vec4f {
    let wide_normal = normal_at(corner.position.xz);
    let ground = blanket_floor(on_floor(corner.position), dpdx(corner.position.xz),
        dpdy(corner.position.xz), corner.thickness, corner.debris, corner.moss);
    let slope = ground.slope + corner.slope;
    let normal = normalize(wide_normal - vec3f(slope.x, 0.0, slope.y));
    let sun = sun_share(corner.position, wide_normal, 0.0, SMOOTH, corner.clip.xy);
    let open = min(corner.open, open_above(corner.position, wide_normal, corner.clip.xy, LOOKS_GROUND));
    let crowns = through_crowns(corner.position);
    let sky = sky_towards(normal, 0.0, crowns);
    // Water stands between what lies there: the highest parts are always dry.
    let logged = waterlogged(corner.damp, wide_normal) * (1.0 - blanket_ends(corner.position.xz));
    let wet = logged * (1.0 - smoothstep(0.55 * logged - 0.2, 0.55 * logged + 0.05, ground.height));
    let water = water_at(corner.position, wide_normal, wet, sun, crowns);
    return vec4f(lit(ground.color * mix(1.0, BELOW_WATER, wet), normal, open, 0.0, corner.position,
        view.haze, sun, sky, water.shine, water.glint), 1.0);
}
