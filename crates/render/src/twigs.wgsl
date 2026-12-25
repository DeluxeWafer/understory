// Leaves as flat cards of two sizes: many small ones close to the camera, and large
// ones with a picture of several of them further away. shared.wgsl, tree_data.wgsl
// and trees.wgsl go before this file.

struct TwigCorner {
    @builtin(position) @invariant clip: vec4f,
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    // The colour, and how much sky reaches this place.
    @location(2) color: vec4f,
    @location(3) uv: vec2f,
    @location(4) @interpolate(flat) material: u32,
    @location(5) @interpolate(flat) share: vec2f,
    @location(6) bark: f32,
    // The place in the tree without wind, so that noise can stick to a card.
    @location(7) still: vec3f,
    // How strong a small card's change from dark to light is, on top of what is in
    // its picture. Without that, dark middles form a line.
    @location(8) uneven: f32,
}

fn is_small(material: u32) -> bool {
    return material >= u32(forest.cards.x) && material < u32(forest.cards.y);
}

fn is_large(material: u32) -> bool {
    return material >= u32(forest.cards.y) && material < GROWN_BARK;
}

@vertex
fn twig_vertex(
    @location(0) entry: u32,
    @location(1) position: vec3f,
    @location(2) normal: vec4f,
    // For small cards: how bright, and how uneven. For others the same as in
    // `mesh_vertex`.
    @location(3) color: vec4f,
    @location(4) uv: vec2f,
    @location(5) branch: vec2f,
) -> TwigCorner {
    let small = is_small(u32(color.a * 255.0 + 0.5));
    let shade = select(color, vec4f(color.rrr, color.a), small);
    let corner = mesh_corner(entry, position, normal, shade, uv, branch);
    var clip = corner.clip;
    // Small cards that nothing is left of, so that no pixel has to find that out. No
    // card is this much longer than its corner is far away.
    if small && length(corner.position) > forest.cards.w + 0.3 {
        clip = vec4f(2.0, 2.0, 2.0, 1.0);
    }
    return TwigCorner(clip, corner.position, corner.normal, corner.color, corner.uv, corner.material,
        corner.share, corner.bark, position, select(0.0, color.g * 2.0 - 1.0, small));
}

fn twig_corner(corner: TwigCorner) -> Corner {
    return Corner(corner.clip, corner.position, corner.normal, corner.color, corner.uv,
        corner.material, corner.share, vec3f(1.0), corner.bark);
}

fn twig_material(corner: TwigCorner) -> vec4f {
    let material = material(twig_corner(corner));
    let across = abs(corner.uv.x - 0.5) * 3.2 - 0.8;
    return vec4f(max(material.rgb * (1.0 + corner.uneven * across), vec3f(0.0)), material.a);
}

// A number from 0 to 1 for a place.
fn speckle(place: vec3f) -> f32 {
    var p = fract(place * vec3f(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.x + p.y) * p.z);
}

// Must match `CARD_NOISE` in impostor.rs.
const SMALL_NOISE = vec2f(2.5, 5.0);
const LARGE_NOISE = vec2f(0.3, 2.5);

// How solid a pixel of a card has to be to get drawn. `x` and `y` are how many pixels
// of the picture there are from one pixel on the screen to the next, and `places` how
// far it is on the tree.
//
// Close up, the most solid pixels are drawn. Far away needles are thinner than a
// pixel, so none is solid. There a third of the pixels is drawn where needles cover a
// third. Which ones is noise that sticks to the card.
fn least_solid(x: vec2f, y: vec2f, still: vec3f, places: vec3f, range: vec2f) -> f32 {
    // Which size of the picture the sampler reads. It reads twice at a slant.
    let long = max(dot(x, x), dot(y, y));
    let short = min(dot(x, x), dot(y, y));
    let level = 0.5 * log2(max(max(long * 0.25, short), 1e-8));
    let cell = exp2(floor(log2(max(length(places), 1e-6))));
    let luck = 0.02 + 0.98 * speckle(floor(still / cell) + 500.0);
    return mix(0.5, luck, smoothstep(range.x, range.y, level));
}

fn is_no_twig(corner: TwigCorner, alpha: f32) -> bool {
    // These have to be known before an "if".
    let side = f32(textureDimensions(materials).x);
    let x = dpdx(corner.uv) * side;
    let y = dpdy(corner.uv) * side;
    let places = max(abs(dpdx(corner.still)), abs(dpdy(corner.still)));
    // Which part of the tree this level of detail draws.
    let noise = noise(corner.clip.xy);
    if noise < corner.share.x || noise >= corner.share.y {
        return true;
    }
    let small = is_small(corner.material);
    if !small && !is_large(corner.material) {
        return alpha < 0.5;
    }
    // Small cards change to large ones pixel by pixel.
    let shown = 1.0 - smoothstep(forest.cards.z, forest.cards.w, length(corner.position));
    if (noise < shown) != small {
        return true;
    }
    let range = select(LARGE_NOISE, SMALL_NOISE, small);
    return alpha < least_solid(x, y, corner.still, places, range);
}

@fragment
fn twig_fragment(corner: TwigCorner) -> @location(0) vec4f {
    let material = twig_material(corner);
    let color = mesh_light(twig_corner(corner), material);
    if is_no_twig(corner, material.a) {
        discard;
    }
    return color;
}

@fragment
fn twig_after_depth(corner: TwigCorner) -> @location(0) vec4f {
    return mesh_light(twig_corner(corner), twig_material(corner));
}

@fragment
fn twig_depth(corner: TwigCorner) {
    if is_no_twig(corner, material(twig_corner(corner)).a) {
        discard;
    }
}
