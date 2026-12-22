// Draws coloured rectangles. Each one carries a 5 x 7 pattern of pixels: all
// lit for a plain rectangle, or the shape of a letter.

struct Rectangle {
    // Left, top, right and bottom edge, where the screen runs from -1 to 1.
    @location(0) edges: vec4f,
    @location(1) srgb: vec4f,
    @location(2) pattern: vec2u,
}

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) cell: vec2f,
    @location(2) @interpolate(flat) pattern: vec2u,
}

fn to_linear(srgb: vec3f) -> vec3f {
    return select(
        pow((srgb + 0.055) / 1.055, vec3f(2.4)),
        srgb / 12.92,
        srgb <= vec3f(0.04045),
    );
}

// Runs four times per rectangle, once for each corner.
@vertex
fn vertex(@builtin(vertex_index) index: u32, rectangle: Rectangle) -> Corner {
    let side = vec2f(f32(index & 1u), f32(index >> 1u));
    var corner: Corner;
    corner.position = vec4f(mix(rectangle.edges.xy, rectangle.edges.zw, side), 0.0, 1.0);
    corner.color = vec4f(to_linear(rectangle.srgb.rgb), rectangle.srgb.a);
    corner.cell = side * vec2f(5.0, 7.0);
    corner.pattern = rectangle.pattern;
    return corner;
}

// Runs for every pixel the rectangle covers.
@fragment
fn fragment(corner: Corner) -> @location(0) vec4f {
    let cell = min(vec2u(corner.cell), vec2u(4u, 6u));
    let bit = cell.y * 5u + cell.x;
    let word = select(corner.pattern.x, corner.pattern.y, bit >= 32u);
    if ((word >> (bit % 32u)) & 1u) == 0u {
        discard;
    }
    return corner.color;
}
