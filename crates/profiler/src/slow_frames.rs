//! Remembers the few slowest frames in detail: when they were, what they spent
//! their time on, and whether our thread was working or waiting. An average
//! hides such frames, and a maximum doesn't say where the time went.

use std::time::Instant;

use platform::{FramePhase, ThreadWork};

use crate::ms_between;

/// The parts of a frame that are timed, in order.
const PHASES: [(FramePhase, &str); 6] = [
    (FramePhase::WaitForScreen, "wait"),
    (FramePhase::Update, "logic"),
    (FramePhase::Record, "record"),
    (FramePhase::Encode, "encode"),
    (FramePhase::Submit, "submit"),
    (FramePhase::Present, "present"),
];

/// How many frames to remember of each kind.
const KEPT: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlowFrame {
    /// Seconds since the recording began.
    pub at: f32,
    /// From the end of the frame before to the end of this one, in milliseconds.
    pub total: f32,
    /// Milliseconds per part of the frame, in the order of [`SlowFrame::parts`].
    pub phases: [f32; PHASES.len()],
    /// The share of game logic and render prep in which our thread was running
    /// on a core, from 0 to 1. The rest of the time it waited, or another
    /// program had the core. `None` where the system can't tell.
    pub working: Option<f32>,
}

impl SlowFrame {
    /// The parts of the frame and how long each took. "other" is what happened
    /// between two frames, such as handling window events.
    pub fn parts(&self) -> impl Iterator<Item = (&'static str, f32)> {
        let other = (self.total - self.phases.iter().sum::<f32>()).max(0.0);
        PHASES
            .iter()
            .zip(self.phases)
            .map(|((_, name), ms)| (*name, ms))
            .chain([("other", other)])
    }

    /// Everything but waiting for the screen and showing the picture.
    fn cpu(&self) -> f32 {
        self.phases[1..5].iter().sum()
    }
}

/// Times the parts of the frame in progress.
#[derive(Default)]
pub struct FrameParts {
    phases: [f32; PHASES.len()],
    current: Option<(usize, Instant)>,
    work_start: Option<ThreadWork>,
    working: Option<f32>,
}

impl FrameParts {
    pub fn phase(&mut self, phase: FramePhase, now: Instant) {
        if let Some((index, start)) = self.current.take() {
            self.phases[index] = ms_between(start, now);
        }
        match phase {
            FramePhase::WaitForScreen => *self = Self::default(),
            FramePhase::Update => self.work_start = ThreadWork::now(),
            FramePhase::Present => {
                self.working = self
                    .work_start
                    .take()
                    .zip(ThreadWork::now())
                    .and_then(|(start, end)| end.share_since(start));
            }
            _ => {}
        }
        self.current = PHASES
            .iter()
            .position(|(timed, _)| *timed == phase)
            .map(|index| (index, now));
    }

    /// Call when the frame has ended.
    pub fn frame(&self, at: f32, total: f32) -> SlowFrame {
        SlowFrame {
            at,
            total,
            phases: self.phases,
            working: self.working,
        }
    }
}

/// The slowest frames of a recording. Has a fixed size, so adding a frame needs
/// no new memory.
#[derive(Default)]
pub struct SlowFrames {
    /// By total time, slowest first.
    longest: [SlowFrame; KEPT],
    /// By the CPU's work, most first. When the GPU has much to do, the total
    /// says little about the CPU.
    busiest: [SlowFrame; KEPT],
}

impl SlowFrames {
    pub fn add(&mut self, frame: SlowFrame) {
        insert(&mut self.longest, frame, |frame| frame.total);
        insert(&mut self.busiest, frame, SlowFrame::cpu);
    }

    /// The frames of both kinds, each only once, in the order they happened.
    pub fn list(&self) -> Vec<SlowFrame> {
        let mut frames: Vec<_> = self.longest.iter().chain(&self.busiest).copied().collect();
        frames.retain(|frame| frame.total > 0.0);
        frames.sort_by(|a, b| a.at.total_cmp(&b.at));
        frames.dedup();
        frames
    }
}

fn insert(kept: &mut [SlowFrame; KEPT], frame: SlowFrame, slowness: fn(&SlowFrame) -> f32) {
    let faster = kept
        .iter()
        .position(|other| slowness(other) < slowness(&frame));
    if let Some(place) = faster {
        // Moves the fastest one to `place`, to be replaced.
        kept[place..].rotate_right(1);
        kept[place] = frame;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn frame(at: f32, total: f32, submit: f32) -> SlowFrame {
        SlowFrame {
            at,
            total,
            phases: [0.0, 0.0, 0.0, 0.0, submit, 0.0],
            working: None,
        }
    }

    #[test]
    fn slowest_frames_of_both_kinds_are_kept_once_and_in_order() {
        let mut slow = SlowFrames::default();
        for i in 0..100 {
            slow.add(frame(i as f32, 1.0 + (i * 37 % 100) as f32 * 0.001, 0.1));
        }
        slow.add(frame(200.0, 9.0, 0.1));
        slow.add(frame(300.0, 1.0, 0.8));
        slow.add(frame(400.0, 5.0, 4.0));
        let found = slow.list();
        let at = |wanted| found.iter().filter(|frame| frame.at == wanted).count();
        assert_eq!([at(200.0), at(300.0), at(400.0)], [1; 3]);
        assert!(found.len() <= 2 * KEPT);
        assert!(found.is_sorted_by(|a, b| a.at < b.at));
        assert_eq!(slow.longest.map(|frame| frame.total), [9.0, 5.0, 1.099]);
        assert_eq!(SlowFrames::default().list(), []);
    }

    #[test]
    fn every_part_of_a_frame_is_timed() {
        let start = Instant::now();
        let mut parts = FrameParts::default();
        // The parts last 1, 2, 3, 4, 5 and 6 ms.
        let mut at = 0;
        for (i, (phase, _)) in PHASES.into_iter().enumerate() {
            parts.phase(phase, start + Duration::from_millis(at));
            at += i as u64 + 1;
        }
        parts.phase(FramePhase::Finished, start + Duration::from_millis(at));
        let frame = parts.frame(0.0, 23.0);
        let times: Vec<_> = frame.parts().map(|(_, ms)| ms.round()).collect();
        assert_eq!(times, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 2.0]);
        assert_eq!(frame.cpu().round(), 14.0);
    }
}
