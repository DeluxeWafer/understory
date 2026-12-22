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
