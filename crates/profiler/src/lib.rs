//! Tracy zones, budget table, alarms and on-screen graph.
//!
//! The game owns one [`Profiler`], tells it about each [`FramePhase`], and has
//! render passes ask it for timestamps. The results go to two places: the panel
//! on screen, and the Tracy viewer if built with `--features tracy`.

mod budget;
mod font;
mod gpu_timer;
mod graph;
mod history;
mod recording;
mod slow_frames;
mod tracy;

use std::time::Instant;

use platform::{Frame, FramePhase, Setup};

pub use budget::{Stage, Tier};
pub use recording::{Recording, Series, Summary};
pub use slow_frames::SlowFrame;
pub use tracy::Zone;
/// For the `zone!` macro, which other crates use without depending on Tracy.
#[cfg(feature = "tracy")]
#[doc(hidden)]
pub use tracy_client;

use budget::{BUDGETS, Budget, Processor};
use gpu_timer::GpuTimer;
use graph::{GraphRenderer, Mark, Row};
use history::{History, Meter};
use recording::Recorder;
use slow_frames::FrameParts;
use tracy::Tracy;

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// How many frames each number in the table covers.
const FRAMES_PER_READING: u64 = 60;

/// With vsync, frames arrive a refresh apart whatever the workload: 16.67 ms at
/// 60 Hz, a hair over the 16.6 ms budget. So the time *between* frames only
/// counts as a miss beyond 1.5 times the budget, the limit DESIGN.md sets for
/// single frames. CPU and GPU *work* is held to the budget itself.
const MISSED_FRAME_FACTOR: f32 = 1.5;

/// How much longer a Steam Deck's GPU is assumed to take than the reference
/// PC's. On paper it has 1/6.6 of the computing power, and its memory is shared
/// with the CPU, so this rounds up. It hasn't been checked against a real Deck
/// or the test laptop. Deck numbers for exit tests come from the laptop.
pub const DECK_FACTOR: f32 = 8.0;

/// The parts that need the GPU, created by [`Profiler::prepare`].
struct Gpu {
    timer: Option<GpuTimer>,
    graph: GraphRenderer,
}

pub struct Profiler {
    tier: Tier,
    tracy: Tracy,
    /// The Tracy zone of the phase in progress.
    phase_zone: Option<Zone>,
    history: History,
    interval: Meter,
    cpu_total: Meter,
    gpu_total: Meter,
    /// In the order of `BUDGETS`.
    stages: [Meter; BUDGETS.len()],
    update_start: Option<Instant>,
    record_start: Option<Instant>,
    /// CPU work in the current frame so far.
    cpu_ms: f32,
    last_finish: Option<Instant>,
    recorder: Recorder,
    parts: FrameParts,
    gpu: Option<Gpu>,
    /// Whether the table shows estimates for a Steam Deck instead of what was
    /// measured. Logs, recordings and Tracy always get what was measured.
    pub estimate_deck: bool,
}

impl Profiler {
    /// `tier` is used unless the graphics card says otherwise: see
    /// [`Tier::for_gpu`].
    pub fn new(tier: Tier) -> Self {
        Self {
            tier,
            tracy: Tracy::start(),
            phase_zone: None,
            history: History::new(),
            interval: Meter::default(),
            cpu_total: Meter::default(),
            gpu_total: Meter::default(),
            stages: [Meter::default(); BUDGETS.len()],
            update_start: None,
            record_start: None,
            cpu_ms: 0.0,
            last_finish: None,
            recorder: Recorder::default(),
            parts: FrameParts::default(),
            gpu: None,
            estimate_deck: false,
        }
    }

    /// The machine whose budgets are being used.
    pub fn tier(&self) -> Tier {
        self.tier
    }

    /// Starts keeping every timing, from the next frame on.
    pub fn start_recording(&mut self) {
        self.recorder.start(self.history.current() + 1);
    }

    /// Ends the recording and returns what was timed. Takes a moment, so don't
    /// measure the frame that calls this.
    pub fn stop_recording(&mut self) -> Recording {
        self.recorder.stop(self.tier)
    }

    /// Call as each phase of a frame begins.
    pub fn phase(&mut self, phase: FramePhase) {
        self.phase_at(phase, Instant::now());
    }

    fn phase_at(&mut self, phase: FramePhase, now: Instant) {
        // End the old zone before starting the new one: Tracy needs zones to
        // be nested or one after the other, never overlapping.
        self.phase_zone = None;
        self.parts.phase(phase, now);
        match phase {
            FramePhase::WaitForScreen => self.phase_zone = Some(zone!("wait for screen")),
            FramePhase::Update => {
                self.phase_zone = Some(zone!("game logic"));
                self.update_start = Some(now);
                self.cpu_ms = 0.0;
            }
            FramePhase::Record => {
                if let Some(start) = self.update_start.take() {
                    self.record_cpu(Stage::GameLogic, ms_between(start, now));
                }
                self.phase_zone = Some(zone!("render prep: record"));
                self.record_start = Some(now);
            }
            FramePhase::Encode => self.phase_zone = Some(zone!("render prep: encode")),
            FramePhase::Submit => self.phase_zone = Some(zone!("render prep: submit")),
            FramePhase::Present => {
                if let Some(start) = self.record_start.take() {
                    self.record_cpu(Stage::RenderPrep, ms_between(start, now));
                    self.cpu_total.add(self.cpu_ms);
                    let frame = self.history.current();
                    self.recorder.add(frame, Series::CpuTotal, self.cpu_ms);
                    self.history.current_mut().cpu = Some(self.cpu_ms);
                }
                self.phase_zone = Some(zone!("present"));
            }
            FramePhase::Finished => self.finish_frame(now),
            FramePhase::Paused => self.last_finish = None,
        }
    }

    fn record_cpu(&mut self, stage: Stage, ms: f32) {
        self.stages[stage as usize].add(ms);
        self.recorder
            .add(self.history.current(), Series::Stage(stage), ms);
        self.tracy.plot_stage(stage, ms);
        self.cpu_ms += ms;
    }

    fn finish_frame(&mut self, now: Instant) {
        if let Some(last) = self.last_finish.replace(now) {
            let ms = ms_between(last, now);
            self.interval.add(ms);
            self.recorder
                .add_frame(self.history.current(), ms, |at| self.parts.frame(at, ms));
            self.history.current_mut().interval = Some(ms);
        }
        self.tracy.end_frame();
        self.history.advance();
        if self.history.current().is_multiple_of(FRAMES_PER_READING) {
            self.publish();
        }
    }

    fn publish(&mut self) {
        let totals = [&mut self.interval, &mut self.cpu_total, &mut self.gpu_total];
        for meter in totals.into_iter().chain(&mut self.stages) {
            meter.publish();
        }
        for row in rows(self) {
            log::debug!(
                "{}{}: average {:.3} ms, worst {:.3} ms, budget {:?} ms{}",
                row.prefix,
                row.name,
                row.reading.average,
                row.reading.worst,
                row.budget_ms,
                if row.is_over_budget() { ", OVER" } else { "" }
            );
        }
    }

    /// Call once, before the first frame. Without it, nothing is timed on the
    /// GPU and no panel is drawn.
    pub fn prepare(&mut self, setup: &Setup) {
        if let Some(tier) = Tier::for_gpu(&setup.gpu.name) {
            self.tier = tier;
        }
        let timer = GpuTimer::new(setup.device, setup.queue);
        if timer.is_none() {
            log::warn!("this GPU can't time its work, so the graph shows CPU times only");
        }
        self.gpu = Some(Gpu {
            timer,
            graph: GraphRenderer::new(setup.device, setup.format),
        });
    }

    /// Call before any drawing. Picks up GPU timings that have arrived from
    /// earlier frames and gets ready to time this one.
    pub fn begin_drawing(&mut self) {
        let Some(timer) = self.gpu.as_mut().and_then(|gpu| gpu.timer.as_mut()) else {
            return;
        };
        while let Some(result) = timer.collect() {
            for (stage, ms) in result.stages() {
                self.stages[stage as usize].add(ms);
                self.recorder.add(result.frame, Series::Stage(stage), ms);
                self.tracy.plot_stage(stage, ms);
            }
            self.recorder
                .add(result.frame, Series::GpuTotal, result.total_ms);
            self.gpu_total.add(result.total_ms);
            self.tracy.plot_gpu_total(result.total_ms);
            self.history.set_gpu(result.frame, result.total_ms);
        }
        timer.begin_frame(self.history.current());
    }

    /// What to put in a render pass's `timestamp_writes`, so that its GPU time
    /// counts towards `stage`. Several passes can share a stage.
    pub fn time_pass(&mut self, stage: Stage) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.gpu.as_mut()?.timer.as_mut()?.time_pass(stage)
    }

    /// The same for a compute pass.
    pub fn time_compute_pass(
        &mut self,
        stage: Stage,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        (self.gpu.as_mut()?.timer.as_mut()?).time_compute_pass(stage)
    }

    /// Draws the panel with the table and graph, and `message` below it. An
    /// empty message takes no space.
    pub fn draw_graph(&mut self, frame: &mut Frame, message: &str) {
        let _zone = zone!("frame graph");
        // Taken out while drawing, because `rows` borrows the rest of `self`.
        let Some(mut gpu) = self.gpu.take() else {
            return;
        };
        let timestamps = gpu
            .timer
            .as_mut()
            .and_then(|timer| timer.time_pass(Stage::Ui));
        let budget_ms = self.tier.frame_ms();
        let estimate_deck = self.estimate_deck;
        let message = if estimate_deck {
            "STEAM DECK ESTIMATE - GPU ONLY"
        } else {
            message
        };
        gpu.graph.draw(
            frame,
            rows(self).filter_map(move |row| match estimate_deck {
                true => on_steam_deck(row),
                false => Some(row),
            }),
            &self.history,
            budget_ms,
            budget_ms * MISSED_FRAME_FACTOR,
            message,
            timestamps,
        );
        self.gpu = Some(gpu);
    }

    /// Call after all drawing, so that every pass is included in the timing.
    pub fn end_drawing(&mut self, frame: &mut Frame) {
        if let Some(timer) = self.gpu.as_mut().and_then(|gpu| gpu.timer.as_mut()) {
            timer.end_frame(&mut frame.encoder);
        }
    }
}

impl Series {
    /// For people to read, such as "GPU TERRAIN".
    pub fn name(self) -> String {
        match self {
            Self::Frame => "FRAME".to_owned(),
            Self::CpuTotal => "CPU TOTAL".to_owned(),
            Self::GpuTotal => "GPU TOTAL".to_owned(),
            Self::Stage(stage) => {
                let budget = &BUDGETS[stage as usize];
                format!("{}{}", prefix(budget), budget.name)
            }
        }
    }

    pub fn budget_ms(self, tier: Tier) -> Option<f32> {
        match self {
            Self::Stage(stage) => BUDGETS[stage as usize].ms(tier),
            _ => Some(tier.frame_ms()),
        }
    }

    /// True for work done by the graphics card.
    pub fn is_gpu(self) -> bool {
        match self {
            Self::Frame | Self::CpuTotal => false,
            Self::GpuTotal => true,
            Self::Stage(stage) => BUDGETS[stage as usize].processor == Processor::Gpu,
        }
    }
}

fn prefix(budget: &Budget) -> &'static str {
    match budget.processor {
        Processor::Cpu => "CPU ",
        Processor::Gpu => "GPU ",
    }
}

/// The lines of the table: the totals, then every stage that has been measured.
fn rows(profiler: &Profiler) -> impl Iterator<Item = Row> + Clone {
    let tier = profiler.tier;
    let frame_ms = tier.frame_ms();
    let total = |prefix, name, meter: &Meter, limit_ms, mark| {
        meter.reading().map(|reading| Row {
            prefix,
            name,
            reading,
            budget_ms: Some(frame_ms),
            limit_ms: Some(limit_ms),
            mark,
        })
    };
    let missed_ms = frame_ms * MISSED_FRAME_FACTOR;
    let totals = [
        total("", "FRAME", &profiler.interval, missed_ms, Mark::Frame),
        total("CPU ", "TOTAL", &profiler.cpu_total, frame_ms, Mark::Cpu),
        total("GPU ", "TOTAL", &profiler.gpu_total, frame_ms, Mark::Gpu),
    ];
    let stages = BUDGETS.iter().filter_map(move |budget| {
        Some(Row {
            prefix: prefix(budget),
            name: budget.name,
            reading: profiler.stages[budget.stage as usize].reading()?,
            budget_ms: budget.ms(tier),
            limit_ms: budget.ms(tier),
            mark: Mark::None,
        })
    });
    totals.into_iter().flatten().chain(stages)
}

/// A line of the table as it might be on a Steam Deck. Only for GPU times: the
/// floor has no CPU budgets.
fn on_steam_deck(mut row: Row) -> Option<Row> {
    let budget_ms = if row.mark == Mark::Gpu {
        Tier::Floor.frame_ms()
    } else {
        let budget = BUDGETS.iter().find(|budget| budget.name == row.name)?;
        budget.ms(Tier::Floor)?
    };
    // On every line, because a panel may cover the message below the graph.
    row.prefix = "EST ";
    row.reading.average *= DECK_FACTOR;
    row.reading.worst *= DECK_FACTOR;
    row.budget_ms = Some(budget_ms);
    row.limit_ms = Some(budget_ms);
    Some(row)
}

fn ms_between(start: Instant, end: Instant) -> f32 {
    (end - start).as_secs_f32() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "profiler");
    }

    /// Plays one frame that waits, works for `work_ms`, of which 1 ms is game
    /// logic, then waits again, and ends `total_ms` after `start`.
    fn play_frame(profiler: &mut Profiler, start: Instant, work_ms: u64, total_ms: u64) -> Instant {
        let at = |ms| start + Duration::from_millis(ms);
        profiler.phase_at(FramePhase::WaitForScreen, start);
        profiler.phase_at(FramePhase::Update, at(2));
        profiler.phase_at(FramePhase::Record, at(3));
        profiler.phase_at(FramePhase::Submit, at(4));
        profiler.phase_at(FramePhase::Present, at(2 + work_ms));
        profiler.phase_at(FramePhase::Finished, at(total_ms));
        at(total_ms)
    }

    fn find(profiler: &Profiler, prefix: &str, name: &str) -> Row {
        rows(profiler)
            .find(|row| row.prefix == prefix && row.name == name)
            .unwrap()
    }

    #[test]
    fn waiting_is_not_counted_as_cpu_work() {
        let mut profiler = Profiler::new(Tier::Reference);
        let mut now = Instant::now();
        for _ in 0..FRAMES_PER_READING {
            now = play_frame(&mut profiler, now, 5, 17);
        }
        let cpu = find(&profiler, "CPU ", "TOTAL");
        assert!((cpu.reading.average - 5.0).abs() < 0.01);
        assert!(!cpu.is_over_budget());
        let frame = find(&profiler, "", "FRAME");
        assert!((frame.reading.average - 17.0).abs() < 0.01);
        assert!(!frame.is_over_budget(), "vsync at 60 Hz is not a miss");
        let prep = find(&profiler, "CPU ", "RENDER PREP");
        assert!((prep.reading.average - 4.0).abs() < 0.01);
        assert!(prep.is_over_budget(), "4 ms against a budget of 1 ms");
        let logic = find(&profiler, "CPU ", "GAME LOGIC");
        assert!((logic.reading.average - 1.0).abs() < 0.01);
    }

    #[test]
    fn deck_estimate_is_eight_times_as_long_against_the_floor_budget() {
        let mut meter = Meter::default();
        meter.add(0.3);
        meter.publish();
        let measured = Row {
            prefix: "GPU ",
            name: "TERRAIN",
            reading: meter.reading().unwrap(),
            budget_ms: Some(1.0),
            limit_ms: Some(1.0),
            mark: Mark::None,
        };
        assert!(!measured.is_over_budget());
        let estimate = on_steam_deck(measured).unwrap();
        assert!((estimate.reading.average - 2.4).abs() < 0.001);
        assert_eq!(estimate.budget_ms, Some(2.0));
        assert_eq!(estimate.prefix, "EST ");
        assert!(estimate.is_over_budget());

        let total = Row {
            name: "TOTAL",
            mark: Mark::Gpu,
            ..measured
        };
        assert_eq!(on_steam_deck(total).unwrap().budget_ms, Some(33.3));
        let cpu = Row {
            prefix: "CPU ",
            name: "RENDER PREP",
            ..measured
        };
        assert!(on_steam_deck(cpu).is_none());
    }

    #[test]
    fn recording_keeps_the_frames_after_the_one_it_starts_in() {
        let mut profiler = Profiler::new(Tier::Reference);
        let mut now = play_frame(&mut profiler, Instant::now(), 9, 100);
        profiler.start_recording();
        now = play_frame(&mut profiler, now, 9, 100);
        for _ in 0..3 {
            now = play_frame(&mut profiler, now, 5, 17);
        }
        let Recording { timings, slowest } = profiler.stop_recording();
        assert_eq!(slowest.len(), 3);
        assert!((slowest[2].at - 0.034).abs() < 0.0001, "{:?}", slowest[2]);
        let find = |wanted| {
            timings
                .iter()
                .find(|(series, _)| *series == wanted)
                .unwrap()
                .1
        };
        assert_eq!(find(Series::Frame).frames, 3);
        assert!((find(Series::Frame).worst - 17.0).abs() < 0.01);
        assert!((find(Series::CpuTotal).worst - 5.0).abs() < 0.01);
        assert_eq!(Series::Stage(Stage::RenderPrep).name(), "CPU RENDER PREP");
    }

    #[test]
    fn one_missed_refresh_sets_off_the_frame_alarm() {
        let mut profiler = Profiler::new(Tier::Reference);
        let mut now = Instant::now();
        for frame in 0..FRAMES_PER_READING {
            let total_ms = if frame == 30 { 33 } else { 17 };
            now = play_frame(&mut profiler, now, 5, total_ms);
        }
        assert!(find(&profiler, "", "FRAME").is_over_budget());
    }

    #[test]
    fn time_spent_paused_is_not_a_slow_frame() {
        let mut profiler = Profiler::new(Tier::Reference);
        let mut now = Instant::now();
        for frame in 0..FRAMES_PER_READING {
            if frame == 30 {
                profiler.phase_at(FramePhase::Paused, now);
                now += Duration::from_secs(10);
            }
            now = play_frame(&mut profiler, now, 5, 17);
        }
        assert!(!find(&profiler, "", "FRAME").is_over_budget());
    }
}
