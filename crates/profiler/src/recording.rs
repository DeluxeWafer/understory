//! Keeps every single timing for a while, for benchmarks. The on-screen table
//! only keeps averages, and those can't tell how often something was slow.

use crate::{
    budget::{BUDGETS, Stage, Tier},
    slow_frames::{SlowFrame, SlowFrames},
};

/// One thing that is timed every frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Series {
    /// The time between frames.
    Frame,
    CpuTotal,
    GpuTotal,
    Stage(Stage),
}

const SERIES: usize = 3 + BUDGETS.len();

impl Series {
    fn index(self) -> usize {
        match self {
            Self::Frame => 0,
            Self::CpuTotal => 1,
            Self::GpuTotal => 2,
            Self::Stage(stage) => 3 + stage as usize,
        }
    }

    fn all() -> impl Iterator<Item = Self> {
        let stages = BUDGETS.iter().map(|budget| Self::Stage(budget.stage));
        [Self::Frame, Self::CpuTotal, Self::GpuTotal]
            .into_iter()
            .chain(stages)
    }
}

/// What a series of timings adds up to, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub average: f32,
    /// 99 of every 100 frames took this long or less.
    pub percentile_99: f32,
    pub worst: f32,
    /// How many frames were timed.
    pub frames: usize,
    /// How many of them took longer than the budget. 0 without a budget.
    pub over_budget: usize,
}

/// Everything that was recorded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub timings: Vec<(Series, Summary)>,
    /// The few slowest frames, in the order they happened.
    pub slowest: Vec<SlowFrame>,
}

/// Room for this many frames per series: 10 seconds at 6000 per second. A
/// recording may be longer, but then more memory is needed along the way.
const EXPECTED_FRAMES: usize = 60_000;

#[derive(Default)]
pub struct Recorder {
    /// Frames before this one aren't recorded. `None` while not recording.
    first_frame: Option<u64>,
    timings: [Vec<f32>; SERIES],
    slow: SlowFrames,
    /// The length of all frames so far, in milliseconds.
    passed: f64,
}

impl Recorder {
    pub fn start(&mut self, first_frame: u64) {
        for timings in &mut self.timings {
            timings.clear();
            timings.reserve(EXPECTED_FRAMES);
        }
        self.slow = SlowFrames::default();
        self.passed = 0.0;
        self.first_frame = Some(first_frame);
    }

    /// Adds a whole frame. `details` is given the time in seconds at which the
    /// frame began, counted from the start of the recording.
    pub fn add_frame(&mut self, frame: u64, ms: f32, details: impl FnOnce(f32) -> SlowFrame) {
        if self.first_frame.is_some_and(|first| frame >= first) {
            self.slow.add(details((self.passed / 1000.0) as f32));
            self.passed += f64::from(ms);
        }
        self.add(frame, Series::Frame, ms);
    }

    /// GPU timings arrive a few frames late, so `frame` says which one a timing
    /// belongs to.
    pub fn add(&mut self, frame: u64, series: Series, ms: f32) {
        if self.first_frame.is_some_and(|first| frame >= first) {
            self.timings[series.index()].push(ms);
        }
    }

    /// Ends the recording. Leaves out everything that was never timed.
    pub fn stop(&mut self, tier: Tier) -> Recording {
        self.first_frame = None;
        let timings = Series::all()
            .filter_map(|series| {
                let timings = &mut self.timings[series.index()];
                Some((series, summarise(timings, series.budget_ms(tier))?))
            })
            .collect();
        Recording {
            timings,
            slowest: self.slow.list(),
        }
    }
}

fn summarise(timings: &mut [f32], budget: Option<f32>) -> Option<Summary> {
    timings.sort_unstable_by(f32::total_cmp);
    let worst = *timings.last()?;
    let frames = timings.len();
    // f64, because adding up many small numbers in f32 loses digits.
    let sum: f64 = timings.iter().copied().map(f64::from).sum();
    Some(Summary {
        average: (sum / frames as f64) as f32,
        percentile_99: timings[(frames * 99).div_ceil(100) - 1],
        worst,
        frames,
        // They are in order, so the slow ones are at the end.
        over_budget: budget.map_or(0, |budget| {
            frames - timings.partition_point(|ms| *ms <= budget)
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_has_the_average_99th_percentile_and_worst() {
        // 1 to 200 ms, not in order.
        let mut timings: Vec<f32> = (0..200).map(|i| (i * 7 % 200 + 1) as f32).collect();
        let summary = summarise(&mut timings, Some(150.0)).unwrap();
        assert_eq!(summary.average, 100.5);
        assert_eq!(summary.percentile_99, 198.0);
        assert_eq!((summary.worst, summary.frames), (200.0, 200));
        assert_eq!(summary.over_budget, 50);
        let single = summarise(&mut [3.0], None).unwrap();
        assert_eq!((single.percentile_99, single.over_budget), (3.0, 0));
        assert_eq!(summarise(&mut [], None), None);
    }

    #[test]
    fn only_frames_since_the_start_count() {
        let mut recorder = Recorder::default();
        recorder.add(1, Series::GpuTotal, 50.0);
        recorder.start(10);
        recorder.add(9, Series::GpuTotal, 50.0);
        recorder.add(10, Series::GpuTotal, 1.0);
        recorder.add(11, Series::Stage(Stage::Audio), 2.0);
        let result = recorder.stop(Tier::Reference).timings;
        recorder.add(12, Series::GpuTotal, 50.0);
        let worst: Vec<_> = result
            .iter()
            .map(|(series, s)| (*series, s.worst))
            .collect();
        let audio = Series::Stage(Stage::Audio);
        assert_eq!(worst, [(Series::GpuTotal, 1.0), (audio, 2.0)]);
        // A new recording doesn't contain the old one.
        recorder.start(20);
        assert_eq!(recorder.stop(Tier::Reference), Recording::default());
    }
}
