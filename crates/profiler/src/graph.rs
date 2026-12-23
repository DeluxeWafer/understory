//! The on-screen panel: a table of timings above a graph of recent frames.
//! `Canvas` turns it into rectangles, and `GraphRenderer` draws those in one go.

use std::fmt::{self, Write};

use platform::Frame;

use crate::{
    font,
    history::{FRAMES, History, Reading},
};

/// Colours as red, green, blue and opacity, in sRGB like a colour picker.
type Color = [u8; 4];
const BACKGROUND: Color = [0x19, 0x19, 0x19, 0xe6];
const TEXT: Color = [0xef, 0xef, 0xef, 0xff];
const FAINT_TEXT: Color = [0x9c, 0x9c, 0x9c, 0xff];
const BAR: Color = [0x47, 0x47, 0x47, 0xff];
const OVER_BUDGET: Color = [0xdc, 0x3c, 0x3d, 0xff];
const CPU: Color = [0x33, 0x8c, 0xed, 0xff];
const GPU: Color = [0x00, 0xa8, 0x88, 0xff];

// Sizes in physical pixels.
const PADDING: f32 = 8.0;
const FONT_SCALE: f32 = 2.0;
const CHARACTER_STEP: f32 = 12.0;
const LINE_STEP: f32 = 18.0;
/// The length of a line of the table: see `Row::draw`.
const LINE_CHARACTERS: f32 = 35.0;
const FRAME_WIDTH: f32 = 2.0;
const PLOT_WIDTH: f32 = FRAMES as f32 * FRAME_WIDTH;
const PLOT_HEIGHT: f32 = 100.0;
const PANEL_WIDTH: f32 = LINE_CHARACTERS * CHARACTER_STEP + 2.0 * PADDING;

/// Rectangles that fit in the GPU buffer. A full panel uses about 1000.
const MAX_RECTANGLES: usize = 2048;
/// Four f32 edges, a colour and two u32 of pattern. Must match graph.wgsl.
const RECTANGLE_BYTES: usize = 4 * 4 + 4 + 2 * 4;
const ALL_LIT: [u32; 2] = [u32::MAX; 2];

/// Collects rectangles, already in the byte layout the GPU reads.
struct Canvas {
    bytes: Vec<u8>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn clear(&mut self, width: u32, height: u32) {
        self.bytes.clear();
        self.width = width as f32;
        self.height = height as f32;
    }

    fn count(&self) -> usize {
        self.bytes.len() / RECTANGLE_BYTES
    }

    fn rectangle(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        self.pattern(x, y, width, height, color, ALL_LIT);
    }

    fn pattern(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, pattern: [u32; 2]) {
        if self.count() == MAX_RECTANGLES {
            return;
        }
        // Pixels count from the top left. The GPU counts from -1 to 1, with 1
        // at the top.
        let across = |x: f32| x / self.width * 2.0 - 1.0;
        let down = |y: f32| 1.0 - y / self.height * 2.0;
        for edge in [across(x), down(y), across(x + w), down(y + h)] {
            self.bytes.extend_from_slice(&edge.to_le_bytes());
        }
        self.bytes.extend_from_slice(&color);
        for word in pattern {
            self.bytes.extend_from_slice(&word.to_le_bytes());
        }
    }

    fn text(&mut self, x: f32, y: f32, color: Color, text: fmt::Arguments) {
        let mut writer = TextWriter {
            canvas: self,
            x,
            y,
            color,
        };
        // Our `write_str` never fails.
        let _ = writer.write_fmt(text);
    }
}

/// Lets Rust's text formatting draw straight onto the canvas, without building
/// a `String` first. That would allocate memory every frame.
struct TextWriter<'a> {
    canvas: &'a mut Canvas,
    x: f32,
    y: f32,
    color: Color,
}

impl fmt::Write for TextWriter<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let width = font::WIDTH as f32 * FONT_SCALE;
        let height = font::HEIGHT as f32 * FONT_SCALE;
        for character in text.chars() {
            if character != ' ' {
                let glyph = font::glyph(character);
                self.canvas
                    .pattern(self.x, self.y, width, height, self.color, glyph);
            }
            self.x += CHARACTER_STEP;
        }
        Ok(())
    }
}

/// How a row is marked in the graph below the table.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    None,
    Frame,
    Cpu,
    Gpu,
}

/// One line of the table.
#[derive(Clone, Copy)]
pub struct Row {
    /// "CPU " or "GPU ", or empty.
    pub prefix: &'static str,
    pub name: &'static str,
    pub reading: Reading,
    pub budget_ms: Option<f32>,
    /// The worst time that is still acceptable.
    pub limit_ms: Option<f32>,
    pub mark: Mark,
}

impl Row {
    pub fn is_over_budget(&self) -> bool {
        self.limit_ms
            .is_some_and(|limit| self.reading.worst > limit)
    }

    fn draw(&self, canvas: &mut Canvas, x: f32, y: f32) {
        let over = self.is_over_budget();
        let color = if over { OVER_BUDGET } else { TEXT };
        let Reading { average, worst } = self.reading;
        let name_length = self.prefix.len() + self.name.len();
        let gap = 15usize.saturating_sub(name_length);
        canvas.text(
            x,
            y,
            color,
            format_args!(
                "{}{}{:gap$}{average:>6.2}{worst:>6.2}",
                self.prefix, self.name, ""
            ),
        );
        let x_budget = x + 27.0 * CHARACTER_STEP;
        if let Some(budget) = self.budget_ms {
            canvas.text(x_budget, y, color, format_args!("{budget:>7.1}"));
        }
        if over {
            // So that the alarm doesn't rely on telling red from white.
            canvas.text(x + 34.0 * CHARACTER_STEP, y, color, format_args!("!"));
        }
        let swatch = match self.mark {
            Mark::None => return,
            Mark::Frame => BAR,
            Mark::Cpu => CPU,
            Mark::Gpu => GPU,
        };
        let x_swatch = x + (name_length as f32 + 1.0) * CHARACTER_STEP;
        canvas.rectangle(x_swatch, y + 2.0, 10.0, 10.0, swatch);
    }
}

/// Lays out the whole panel in the top-left corner. Returns its height.
fn draw_panel(
    canvas: &mut Canvas,
    rows: impl Iterator<Item = Row> + Clone,
    history: &History,
    frame_budget_ms: f32,
    missed_ms: f32,
) -> f32 {
    let lines = 1 + rows.clone().count();
    let table_height = lines as f32 * LINE_STEP;
    let panel_height = table_height + PLOT_HEIGHT + 3.0 * PADDING;
    canvas.rectangle(0.0, 0.0, PANEL_WIDTH, panel_height, BACKGROUND);

    let mut y = PADDING;
    canvas.text(
        PADDING,
        y,
        FAINT_TEXT,
        format_args!("{:<15}{:>6}{:>6}{:>7}", "MS", "AVG", "MAX", "BUDGET"),
    );
    for row in rows {
        y += LINE_STEP;
        row.draw(canvas, PADDING, y);
    }

    // The top of the graph is twice the budget. Longer frames are cut off.
    let bottom = table_height + 2.0 * PADDING + PLOT_HEIGHT;
    let height = |ms: f32| (ms / (2.0 * frame_budget_ms)).clamp(0.0, 1.0) * PLOT_HEIGHT;
    let x_of = |index: usize| PADDING + index as f32 * FRAME_WIDTH;
    for (index, times) in history.oldest_first().enumerate() {
        if let Some(ms) = times.interval {
            let color = if ms > missed_ms { OVER_BUDGET } else { BAR };
            let height = height(ms);
            canvas.rectangle(x_of(index), bottom - height, FRAME_WIDTH, height, color);
        }
    }
    let budget_line = bottom - height(frame_budget_ms);
    canvas.rectangle(PADDING, budget_line, PLOT_WIDTH, 1.0, FAINT_TEXT);
    canvas.text(
        PADDING,
        budget_line - LINE_STEP + 1.0,
        FAINT_TEXT,
        format_args!("{frame_budget_ms:.1}"),
    );
    // The CPU and GPU lines go on top of everything else.
    let line_y = |ms: f32| (bottom - height(ms)).min(bottom - 2.0);
    for (index, times) in history.oldest_first().enumerate() {
        let cpu_y = times.cpu.map(line_y);
        let gpu_y = times.gpu.map(line_y);
        if let Some(y) = cpu_y {
            canvas.rectangle(x_of(index), y, FRAME_WIDTH, 2.0, CPU);
        }
        if let Some(y) = gpu_y {
            // Where the lines meet, the GPU gets half the width, so that it
            // doesn't hide the CPU line.
            let covers_cpu = cpu_y.is_some_and(|cpu_y| (cpu_y - y).abs() < 2.0);
            let width = if covers_cpu { 1.0 } else { FRAME_WIDTH };
            canvas.rectangle(x_of(index), y, width, 2.0, GPU);
        }
    }
    panel_height
}

/// A box with a few lines of text, `y` pixels from the top.
fn draw_message(canvas: &mut Canvas, y: f32, message: &str) {
    if message.is_empty() {
        return;
    }
    let lines = message.lines().count();
    let height = lines as f32 * LINE_STEP + 2.0 * PADDING;
    let longest = message.lines().map(str::len).max().unwrap_or(0);
    let width = (longest as f32 * CHARACTER_STEP + 2.0 * PADDING).max(PANEL_WIDTH);
    canvas.rectangle(0.0, y, width, height, BACKGROUND);
    for (index, line) in message.lines().enumerate() {
        let y = y + PADDING + index as f32 * LINE_STEP;
        canvas.text(PADDING, y, TEXT, format_args!("{line}"));
    }
}

/// The GPU side: one pipeline and one buffer, both created once.
pub struct GraphRenderer {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    canvas: Canvas,
}

impl GraphRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("graph.wgsl"));
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Uint32x2];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frame graph"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: RECTANGLE_BYTES as u64,
                    // One entry per rectangle, not one per corner.
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let size = MAX_RECTANGLES * RECTANGLE_BYTES;
        Self {
            pipeline,
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame graph rectangles"),
                size: size as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            canvas: Canvas {
                bytes: Vec::with_capacity(size),
                width: 1.0,
                height: 1.0,
            },
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        frame: &mut Frame,
        rows: impl Iterator<Item = Row> + Clone,
        history: &History,
        frame_budget_ms: f32,
        missed_ms: f32,
        message: &str,
        timestamps: Option<wgpu::RenderPassTimestampWrites>,
    ) {
        self.canvas.clear(frame.width, frame.height);
        let bottom = draw_panel(&mut self.canvas, rows, history, frame_budget_ms, missed_ms);
        draw_message(&mut self.canvas, bottom + PADDING, message);
        frame
            .queue
            .write_buffer(&self.buffer, 0, &self.canvas.bytes);
        let mut pass = frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame graph"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: timestamps,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..self.canvas.count() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas() -> Canvas {
        Canvas {
            bytes: Vec::new(),
            width: 200.0,
            height: 100.0,
        }
    }

    fn row(worst: f32, limit_ms: Option<f32>) -> Row {
        Row {
            prefix: "GPU ",
            name: "UI",
            reading: Reading {
                average: 0.1,
                worst,
            },
            budget_ms: limit_ms,
            limit_ms,
            mark: Mark::None,
        }
    }

    #[test]
    fn pixels_map_to_the_gpu_range() {
        let mut canvas = canvas();
        canvas.rectangle(0.0, 0.0, 200.0, 50.0, TEXT);
        assert_eq!(canvas.count(), 1);
        let edges: Vec<f32> = canvas.bytes[..16]
            .as_chunks()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        assert_eq!(edges, [-1.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn alarm_goes_off_only_above_the_limit() {
        assert!(!row(0.3, Some(0.3)).is_over_budget());
        assert!(row(0.31, Some(0.3)).is_over_budget());
        assert!(!row(99.0, None).is_over_budget());
    }

    #[test]
    fn alarm_turns_the_row_red_and_adds_a_mark() {
        let draw = |worst| {
            let mut canvas = canvas();
            row(worst, Some(0.3)).draw(&mut canvas, 0.0, 0.0);
            let red = canvas
                .bytes
                .as_chunks::<RECTANGLE_BYTES>()
                .0
                .iter()
                .filter(|rectangle| rectangle[16..20] == OVER_BUDGET)
                .count();
            (red, canvas.count())
        };
        let (red, normal_count) = draw(0.1);
        assert_eq!(red, 0);
        let (red, count) = draw(0.5);
        assert_eq!(red, count);
        assert_eq!(count, normal_count + 1);
    }

    #[test]
    fn full_panel_fits_the_buffer() {
        let mut history = History::new();
        for _ in 0..=FRAMES {
            let times = history.current_mut();
            times.interval = Some(16.7);
            times.cpu = Some(1.0);
            times.gpu = Some(1.0);
            history.advance();
        }
        let mut canvas = canvas();
        let rows = std::iter::repeat_n(row(100.0, Some(0.3)), 3 + crate::budget::BUDGETS.len());
        draw_panel(&mut canvas, rows, &history, 16.6, 24.9);
        draw_message(
            &mut canvas,
            0.0,
            &"FOUR LINES OF THIRTY-FIVE LETTERS..\n".repeat(4),
        );
        assert!(canvas.count() < MAX_RECTANGLES, "{}", canvas.count());
    }
}
