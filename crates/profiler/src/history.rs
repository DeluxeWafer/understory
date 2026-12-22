//! Remembers recent timings: one entry per frame for the graph, and averages
//! for the table.

/// How many frames the graph shows: 3.3 seconds at 60 frames per second.
pub const FRAMES: usize = 200;

/// The timings of one frame in milliseconds. `None` means not measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameTimes {
    /// From the end of the previous frame to the end of this one.
    pub interval: Option<f32>,
    /// CPU work, leaving out time spent waiting for the screen.
    pub cpu: Option<f32>,
    /// GPU work. Arrives a few frames later than the others.
    pub gpu: Option<f32>,
}

/// A ring buffer: a fixed block of memory where the newest frame overwrites
/// the oldest, so nothing is allocated while the game runs.
pub struct History {
    frames: [FrameTimes; FRAMES],
    /// The number of the frame being recorded, counting from 0 at startup.
    current: u64,
}

impl History {
    pub fn new() -> Self {
        Self {
            frames: [FrameTimes::default(); FRAMES],
            current: 0,
        }
    }

    pub fn current(&self) -> u64 {
        self.current
    }

    pub fn current_mut(&mut self) -> &mut FrameTimes {
        &mut self.frames[Self::slot(self.current)]
    }

    /// Moves on to the next frame, forgetting the oldest one.
    pub fn advance(&mut self) {
        self.current += 1;
        *self.current_mut() = FrameTimes::default();
    }

    /// Fills in the GPU time of an earlier frame, if it is still remembered.
    pub fn set_gpu(&mut self, frame: u64, ms: f32) {
        if frame <= self.current && self.current - frame < FRAMES as u64 {
            self.frames[Self::slot(frame)].gpu = Some(ms);
        }
    }

    /// All remembered frames, oldest first. The last is the current one.
    pub fn oldest_first(&self) -> impl Iterator<Item = &FrameTimes> {
        let oldest = Self::slot(self.current + 1);
        self.frames[oldest..].iter().chain(&self.frames[..oldest])
    }

    fn slot(frame: u64) -> usize {
        (frame % FRAMES as u64) as usize
    }
}

/// The average and the worst of one timing over a stretch of frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub average: f32,
    pub worst: f32,
}

/// Collects one timing over many frames, because numbers that change 60 times
/// a second can't be read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Meter {
    sum: f32,
    worst: f32,
    count: u32,
    reading: Option<Reading>,
}

impl Meter {
    pub fn add(&mut self, ms: f32) {
        self.sum += ms;
        self.worst = self.worst.max(ms);
        self.count += 1;
    }

    /// Turns what was collected into the new reading and starts again. The
    /// reading is `None` if there was nothing to collect.
    pub fn publish(&mut self) {
        let reading = (self.count > 0).then(|| Reading {
            average: self.sum / self.count as f32,
            worst: self.worst,
        });
        *self = Self {
            reading,
            ..Self::default()
        };
    }

    pub fn reading(&self) -> Option<Reading> {
        self.reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_the_newest_frames_in_order() {
        let mut history = History::new();
        for frame in 0..FRAMES + 10 {
            history.current_mut().cpu = Some(frame as f32);
            history.advance();
        }
        let seen: Vec<_> = history.oldest_first().map(|times| times.cpu).collect();
        assert_eq!(seen.len(), FRAMES);
        assert_eq!(seen[0], Some(11.0));
        assert_eq!(seen[FRAMES - 2], Some((FRAMES + 9) as f32));
        assert_eq!(seen[FRAMES - 1], None, "the current frame is still empty");
    }

    #[test]
    fn late_gpu_time_lands_on_its_own_frame() {
        let mut history = History::new();
        for _ in 0..5 {
            history.advance();
        }
        history.set_gpu(3, 1.5);
        let from_newest: Vec<_> = history.oldest_first().map(|times| times.gpu).collect();
        assert_eq!(from_newest[FRAMES - 3], Some(1.5));
        assert_eq!(from_newest.iter().flatten().count(), 1);
    }

    #[test]
    fn gpu_time_of_a_forgotten_frame_is_ignored() {
        let mut history = History::new();
        for _ in 0..FRAMES {
            history.advance();
        }
        history.set_gpu(0, 1.5);
        assert!(history.oldest_first().all(|times| times.gpu.is_none()));
    }

    #[test]
    fn meter_reports_average_and_worst_then_starts_again() {
        let mut meter = Meter::default();
        assert_eq!(meter.reading(), None);
        meter.add(1.0);
        meter.add(3.0);
        meter.publish();
        let expected = Reading {
            average: 2.0,
            worst: 3.0,
        };
        assert_eq!(meter.reading(), Some(expected));
        meter.publish();
        assert_eq!(meter.reading(), None);
    }
}
