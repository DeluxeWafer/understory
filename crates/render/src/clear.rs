//! Filling the whole image with one colour.

use profiler::{Profiler, Stage};

use crate::scene::Target;

/// A colour in linear light: 0.5 means half as much light as 1.0. Screens and
/// paint programs use sRGB instead, where 0.5 *looks* half as bright, so these
/// numbers are smaller than the ones a colour picker shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl LinearColor {
    /// Converts red, green and blue from 0 to 255, as in a colour picker.
    pub fn from_srgb(srgb: [u8; 3]) -> Self {
        let [r, g, b] = srgb.map(|channel| {
            let channel = f64::from(channel) / 255.0;
            // The official sRGB curve: straight near black, then a power.
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        Self { r, g, b }
    }
}

/// Fills the image with `color`, and empties its depth buffer and its motion. Counted as sky,
/// because the sky is what will fill the background later.
pub(crate) fn clear(
    encoder: &mut wgpu::CommandEncoder,
    target: &Target,
    color: LinearColor,
    profiler: &mut Profiler,
) {
    let _zone = profiler::zone!("clear");
    // The clear happens as the pass begins, so the pass needs no draw calls.
    // It ends when the returned value is dropped, which is straight away here.
    let sky = wgpu::Color {
        r: color.r,
        g: color.g,
        b: color.b,
        a: 1.0,
    };
    let images = [
        (target.color, sky),
        (target.motion, wgpu::Color::TRANSPARENT),
    ];
    let attachments = images.map(|(view, color)| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(color),
                store: wgpu::StoreOp::Store,
            },
        })
    });
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &attachments,
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: target.depth,
            depth_ops: Some(wgpu::Operations {
                // Infinitely far away: see `NEAR`.
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: profiler.time_pass(Stage::LightingSkyFog),
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_converts_to_linear_light() {
        let color = LinearColor::from_srgb([0, 128, 255]);
        assert_eq!((color.r, color.b), (0.0, 1.0));
        // Middle grey looks half as bright as white, but is about a fifth of
        // the light.
        assert!((color.g - 0.2159).abs() < 0.0001, "{}", color.g);
    }
}
