//! Corners and triangles of trees and of things on the ground, and how the GPU gets them.

/// A corner of a triangle. Metres, for a tree of size 1 that stands at 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeVertex {
    pub position: [f32; 3],
    /// Which way it faces, for its light. Leaves face away from the crown's
    /// middle, whichever way they really lie.
    pub normal: [f32; 3],
    /// How much of the sky's light reaches this place, from 0 to 1.
    pub open_sky: f32,
    /// The square root of the colour, which is close to what a colour picker
    /// shows.
    pub color: [u8; 3],
    /// Its number in [`crate::Materials::images`], or from [`crate::GROWN_BARK`] on
    /// in [`crate::Materials::barks`]. The colour is multiplied with that.
    pub material: u8,
    /// The place in that image, which repeats after 1. From 0 to [`REPEATS`].
    pub uv: [f32; 2],
    /// How many metres out along its branch this is, at most [`LONGEST_BRANCH`].
    /// The wind moves it up and down by a part of that. 0 for a trunk, which
    /// only sways as a whole.
    pub along_branch: f32,
    /// At which moment that branch moves, from 0 to 1. The same for all of a
    /// branch, or its bark would ripple. Trunks don't need it, so those with grown
    /// bark say here which one they have: see [`crate::BARK_STEPS`].
    pub moment: f32,
}

pub(crate) const VERTEX_BYTES: usize = 28;

/// Metres. Must match trees.wgsl.
pub const LONGEST_BRANCH: f32 = 32.0;

/// How often a material can repeat along one mesh. Must match trees.wgsl.
pub const REPEATS: f32 = 64.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeMesh {
    pub vertices: Vec<TreeVertex>,
    /// Three for every triangle.
    pub indices: Vec<u32>,
}

pub(crate) fn vertex_bytes(vertex: &TreeVertex) -> [u8; VERTEX_BYTES] {
    let mut bytes = [0; VERTEX_BYTES];
    for (axis, number) in vertex.position.iter().enumerate() {
        bytes[axis * 4..][..4].copy_from_slice(&number.to_le_bytes());
    }
    let [x, y, z] = vertex.normal;
    for (index, part) in [x, y, z, vertex.open_sky].into_iter().enumerate() {
        bytes[12 + index] = ((part * 127.0).round() as i8).to_le_bytes()[0];
    }
    bytes[16..19].copy_from_slice(&vertex.color);
    bytes[19] = vertex.material;
    for (axis, part) in vertex.uv.iter().enumerate() {
        let part = (part / REPEATS * 65535.0).round() as u16;
        bytes[20 + axis * 2..][..2].copy_from_slice(&part.to_le_bytes());
    }
    let swing = [vertex.along_branch / LONGEST_BRANCH, vertex.moment];
    for (index, part) in swing.into_iter().enumerate() {
        let part = (part * 65535.0).round() as u16;
        bytes[24 + index * 2..][..2].copy_from_slice(&part.to_le_bytes());
    }
    bytes
}
