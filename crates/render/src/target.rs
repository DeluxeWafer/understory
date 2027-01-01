//! What passes draw to: a picture and its depths, and what every shader for the scene can look
//! at meanwhile.

/// The distance in metres that gets a depth of 1. Anything closer to the camera
/// than this can't be drawn.
///
/// A depth buffer stores a depth for every pixel, so that near things cover far
/// ones. Ours stores `NEAR / distance`: 1 up close, falling towards 0 at an
/// infinite distance. This is called reversed depth, because the usual order is
/// 0 up close and 1 far away. An f32 has its finest steps near 0, and dividing
/// by the distance squeezes far things together. Putting far at 0 makes the two
/// cancel out, so that depth is about equally precise, relative to the
/// distance, from 10 cm to beyond 15 km.
pub(crate) const NEAR: f32 = 0.1;

pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The images a pass draws to.
pub(crate) struct Target<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    /// What to look at while drawing: see shadows.wgsl.
    pub shadows: &'a wgpu::BindGroup,
    /// The pictures in ground.wgsl.
    pub ground: &'a wgpu::BindGroup,
    /// Where the blanket of litter lies, and how damp it is there.
    pub blanket: &'a wgpu::BindGroup,
    /// Whether there is any.
    pub has_blanket: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the shaders write.
    fn depth(distance: f32) -> f32 {
        NEAR / distance
    }

    #[test]
    fn nearer_things_have_a_larger_depth() {
        assert_eq!(depth(NEAR), 1.0);
        assert!(depth(1.0) > depth(2.0));
        assert!(depth(1e7) > 0.0, "still in front of the cleared background");
    }

    #[test]
    fn depth_tells_things_a_centimetre_apart_at_15_km() {
        assert!(depth(15_000.0) > depth(15_000.01));
        // The usual way around, 0 up close and 1 far away, can't tell things
        // ten metres apart.
        let usual = |distance: f32| 1.0 - NEAR / distance;
        assert_eq!(usual(15_000.0), usual(15_010.0));
    }
}
