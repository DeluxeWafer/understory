//! Filling the whole screen with one colour.

use platform::Frame;
use profiler::{Profiler, Stage};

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

/// Fills the whole frame with `color`. Counted as sky, because the sky is what
/// will fill the background later.
pub fn clear_screen(frame: &mut Frame, color: LinearColor, profiler: &mut Profiler) {
    let _zone = profiler::zone!("clear screen");
    // The clear happens as the pass begins, so the pass needs no draw calls.
    // It ends when the returned value is dropped, which is straight away here.
    frame
        .encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear screen"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &frame.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: color.r,
                        g: color.g,
                        b: color.b,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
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
