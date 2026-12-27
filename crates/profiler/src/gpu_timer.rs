//! Times GPU work with timestamp queries.
//!
//! The GPU runs behind the CPU, so a frame's timings can't be read while that
//! frame is being made: waiting for them would stall everything. Instead each
//! frame's timings go into one of a few buffers, which is read some frames
//! later, once the GPU has said it is finished with it.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use crate::budget::{BUDGETS, Stage};

/// Frames that can be waiting for their timings at the same time.
const SLOTS: usize = 4;
/// Render passes that can be timed in one frame.
const MAX_PASSES: usize = 32;
/// Each timestamp is a 64-bit number, and each pass has a start and an end.
const BUFFER_BYTES: u64 = MAX_PASSES as u64 * 2 * 8;
/// Unused space after the timestamps. See `end_frame`.
const PADDING_BYTES: u64 = 8;

/// Free to use for a new frame.
const IDLE: u8 = 0;
/// Waiting for the GPU.
const PENDING: u8 = 1;
/// The timings can be read.
const READY: u8 = 2;
/// The GPU could not deliver the timings.
const FAILED: u8 = 3;

struct Slot {
    buffer: wgpu::Buffer,
    /// Shared with the callback that wgpu runs when the buffer is readable.
    state: Arc<AtomicU8>,
    frame: u64,
    passes: Passes,
}

/// Which stage each timed pass belongs to, in the order they were recorded.
#[derive(Clone, Copy)]
struct Passes {
    stages: [Stage; MAX_PASSES],
    count: usize,
}

impl Passes {
    const NONE: Self = Self {
        stages: [Stage::Ui; MAX_PASSES],
        count: 0,
    };
}

/// The measured GPU times of one frame.
pub struct GpuFrame {
    pub frame: u64,
    /// From the start of the first pass to the end of the last.
    pub total_ms: f32,
    /// In the order of `BUDGETS`. `None` for a stage that had no passes.
    stage_ms: [Option<f32>; BUDGETS.len()],
}

impl GpuFrame {
    /// Each stage that was timed. If it had several passes, their sum.
    pub fn stages(&self) -> impl Iterator<Item = (Stage, f32)> {
        BUDGETS
            .iter()
            .filter_map(|budget| Some((budget.stage, self.stage_ms[budget.stage as usize]?)))
    }
}

pub struct GpuTimer {
    queries: wgpu::QuerySet,
    /// Timestamps go here first: a buffer the CPU can read isn't allowed to
    /// receive them directly.
    resolved: wgpu::Buffer,
    slots: [Slot; SLOTS],
    /// The slot for the frame being recorded. `None` if all are still waiting,
    /// in which case the frame goes untimed.
    recording: Option<usize>,
    ns_per_tick: f32,
}

impl GpuTimer {
    /// Returns `None` if this GPU can't time its work.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("GPU timer"),
                ty: wgpu::QueryType::Timestamp,
                count: MAX_PASSES as u32 * 2,
            }),
            resolved: buffer(
                "GPU timer, resolved",
                BUFFER_BYTES + PADDING_BYTES,
                wgpu::BufferUsages::QUERY_RESOLVE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
            ),
            slots: std::array::from_fn(|_| Slot {
                buffer: buffer(
                    "GPU timer, readable",
                    BUFFER_BYTES,
                    wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                ),
                state: Arc::new(AtomicU8::new(IDLE)),
                frame: 0,
                passes: Passes::NONE,
            }),
            recording: None,
            ns_per_tick: queue.get_timestamp_period(),
        })
    }

    /// The timings of a finished frame, if any have arrived. Never waits. Call
    /// it until it returns `None`.
    pub fn collect(&mut self) -> Option<GpuFrame> {
        for slot in &mut self.slots {
            match slot.state.load(Ordering::Acquire) {
                READY => {
                    let result =
                        slot.buffer.get_mapped_range(..).ok().map(|bytes| {
                            measure(slot.frame, &slot.passes, &bytes, self.ns_per_tick)
                        });
                    slot.buffer.unmap();
                    slot.state.store(IDLE, Ordering::Release);
                    if result.is_some() {
                        return result;
                    }
                }
                FAILED => slot.state.store(IDLE, Ordering::Release),
                _ => {}
            }
        }
        None
    }

    pub fn begin_frame(&mut self, frame: u64) {
        self.recording = self
            .slots
            .iter()
            .position(|slot| slot.state.load(Ordering::Acquire) == IDLE);
        if let Some(index) = self.recording {
            self.slots[index].frame = frame;
            self.slots[index].passes = Passes::NONE;
        }
    }

    /// What to put in a render pass's `timestamp_writes` to have it timed.
    pub fn time_pass(&mut self, stage: Stage) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let start = self.first_query(stage)?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(start),
            end_of_pass_write_index: Some(start + 1),
        })
    }

    /// The same for a compute pass.
    pub fn time_compute_pass(
        &mut self,
        stage: Stage,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let start = self.first_query(stage)?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(start),
            end_of_pass_write_index: Some(start + 1),
        })
    }

    /// Notes another pass, and returns the number of its first timestamp.
    fn first_query(&mut self, stage: Stage) -> Option<u32> {
        let passes = &mut self.slots[self.recording?].passes;
        if passes.count == MAX_PASSES {
            return None;
        }
        let start = passes.count as u32 * 2;
        passes.stages[passes.count] = stage;
        passes.count += 1;
        Some(start)
    }

    /// Has the GPU hand over this frame's timestamps when it is done. Call it
    /// after the last timed pass.
    pub fn end_frame(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(index) = self.recording.take() else {
            return;
        };
        let slot = &self.slots[index];
        if slot.passes.count == 0 {
            return;
        }
        let queries = slot.passes.count as u32 * 2;
        encoder.resolve_query_set(&self.queries, 0..queries, &self.resolved, 0);
        // Works around a bug in wgpu 31.0.1 on Vulkan: it doesn't make the copy
        // below wait for the timestamps to arrive, so the copy could pick up an
        // earlier frame's, or zeros. wgpu does wait for ordinary writes, and
        // that covers everything written before them. So write something to
        // the padding. The cause is `map_buffer_usage_to_barrier` in wgpu-hal,
        // which has no case for QUERY_RESOLVE.
        encoder.clear_buffer(&self.resolved, BUFFER_BYTES, Some(PADDING_BYTES));
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &slot.buffer, 0, BUFFER_BYTES);
        slot.state.store(PENDING, Ordering::Release);
        let state = slot.state.clone();
        encoder.map_buffer_on_submit(&slot.buffer, wgpu::MapMode::Read, .., move |result| {
            let new = if result.is_ok() { READY } else { FAILED };
            state.store(new, Ordering::Release);
        });
    }
}

/// Turns the raw timestamps in `bytes` into milliseconds.
fn measure(frame: u64, passes: &Passes, bytes: &[u8], ns_per_tick: f32) -> GpuFrame {
    let tick = |index: usize| {
        let start = index * 8;
        u64::from_le_bytes(std::array::from_fn(|byte| bytes[start + byte]))
    };
    // saturating_sub gives 0 instead of a huge number if a driver ever reports
    // an end before its start.
    let ms = |start: u64, end: u64| {
        (end.saturating_sub(start) as f64 * f64::from(ns_per_tick) / 1_000_000.0) as f32
    };
    let mut result = GpuFrame {
        frame,
        total_ms: 0.0,
        stage_ms: [None; BUDGETS.len()],
    };
    let (mut first, mut last) = (u64::MAX, 0);
    for pass in 0..passes.count {
        let (start, end) = (tick(pass * 2), tick(pass * 2 + 1));
        *result.stage_ms[passes.stages[pass] as usize].get_or_insert(0.0) += ms(start, end);
        first = first.min(start);
        last = last.max(end);
    }
    result.total_ms = ms(first, last);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes(stages: &[Stage]) -> Passes {
        let mut passes = Passes::NONE;
        passes.stages[..stages.len()].copy_from_slice(stages);
        passes.count = stages.len();
        passes
    }

    fn bytes(ticks: &[u64]) -> Vec<u8> {
        ticks.iter().flat_map(|tick| tick.to_le_bytes()).collect()
    }

    #[test]
    fn ticks_become_milliseconds() {
        // 10 ns per tick: 100,000 ticks are 1 ms. There is a gap of 0.5 ms
        // between the passes, which counts towards the total only.
        let ticks = bytes(&[1_000_000, 1_100_000, 1_150_000, 1_350_000]);
        let frame = measure(7, &passes(&[Stage::Terrain, Stage::Ui]), &ticks, 10.0);
        assert_eq!(frame.frame, 7);
        let stages: Vec<_> = frame.stages().collect();
        assert_eq!(stages, [(Stage::Terrain, 1.0), (Stage::Ui, 2.0)]);
        assert_eq!(frame.total_ms, 3.5);
    }

    #[test]
    fn passes_of_the_same_stage_are_added_up() {
        let ticks = bytes(&[0, 100_000, 100_000, 300_000]);
        let frame = measure(0, &passes(&[Stage::Ui, Stage::Ui]), &ticks, 10.0);
        assert_eq!(frame.stages().collect::<Vec<_>>(), [(Stage::Ui, 3.0)]);
    }

    #[test]
    fn backwards_timestamps_count_as_zero() {
        let frame = measure(0, &passes(&[Stage::Ui]), &bytes(&[500, 400]), 10.0);
        assert_eq!(frame.stages().collect::<Vec<_>>(), [(Stage::Ui, 0.0)]);
        assert_eq!(frame.total_ms, 0.0);
    }
}
