// The map that furthest.wgsl makes and hidden.wgsl looks at. Must match furthest.rs.

struct FurthestSize {
    // Of the picture, in pixels.
    pixels: vec2u,
}

// One texel of the finest level is so many pixels wide.
const TEXEL = 4u;
const COARSEST = 6u;
// Trees whose trunks are closer than so many metres are drawn first, and the map is made of
// them, the ground and what lies on it.
const NEAR_END = 30.0;
