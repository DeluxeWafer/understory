//! Work on several processor cores at once.
//!
//! A [`Pool`] is a group of threads that wait for work. Starting a thread takes
//! time, so they are started once and used again and again. rayon shares the
//! work out: a thread that runs out of work takes some from another.

use std::{
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::{
        OnceLock,
        mpsc::{Receiver, channel},
    },
    thread,
};

use rayon::prelude::*;

/// The most cores that background work may use. See the budgets in CLAUDE.md.
const BACKGROUND_THREADS: usize = 2;

/// A group of threads.
pub struct Pool(rayon::ThreadPool);

impl Pool {
    /// `name` shows up in debuggers and Tracy.
    pub fn new(name: &'static str, threads: usize) -> Self {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .thread_name(move |index| format!("{name} {index}"))
            .build();
        Self(pool.expect("the system refused to start threads"))
    }

    pub fn threads(&self) -> usize {
        self.0.current_num_threads()
    }

    /// Splits `values` into chunks of `size` and calls `work` for each, with the
    /// chunk's number. Chunks are done in any order, several at a time, so the
    /// result must not depend on the order. Returns when all are done.
    pub fn for_each_chunk<T: Send>(
        &self,
        values: &mut [T],
        size: usize,
        work: impl Fn(usize, &mut [T]) + Sync,
    ) {
        self.0.install(|| {
            let chunks = values.par_chunks_mut(size).enumerate();
            chunks.for_each(|(index, chunk)| work(index, chunk));
        });
    }

    /// Starts `work` and returns straight away.
    pub fn start<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
        let (sender, receiver) = channel();
        self.0.spawn(move || {
            // Nobody is listening any more if the task was dropped.
            let _ = sender.send(catch_unwind(AssertUnwindSafe(work)));
        });
        Task(receiver)
    }
}

/// Work that was started with [`Pool::start`].
pub struct Task<T>(Receiver<thread::Result<T>>);

impl<T> Task<T> {
    /// The result, once, when it is ready. Never waits. Panics if the work did.
    pub fn take(&mut self) -> Option<T> {
        let result = self.0.try_recv().ok()?;
        Some(result.unwrap_or_else(|panic| resume_unwind(panic)))
    }
}

/// For work that takes longer than a frame, such as making the world.
pub fn background() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| Pool::new("background", BACKGROUND_THREADS))
}

#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::{Duration, Instant},
    };

    use super::*;

    #[test]
    fn every_chunk_is_done_once_whatever_the_threads() {
        for threads in [1, 2, 7] {
            let mut values = vec![0; 1003];
            Pool::new("test", threads).for_each_chunk(&mut values, 10, |index, chunk| {
                for (offset, value) in chunk.iter_mut().enumerate() {
                    *value += index * 10 + offset;
                }
            });
            assert!(values.iter().enumerate().all(|(i, value)| i == *value));
        }
    }

    /// Waits for a task, but not forever.
    fn wait<T>(task: &mut Task<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(result) = task.take() {
                return result;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "never finished");
            thread::yield_now();
        }
    }

    #[test]
    fn a_task_gives_its_result_once() {
        let mut task = background().start(|| 6 * 7);
        assert_eq!(wait(&mut task), 42);
        assert_eq!(task.take(), None);
    }

    #[test]
    #[should_panic(expected = "went wrong")]
    fn a_panic_in_a_task_reaches_whoever_takes_the_result() {
        wait(&mut background().start(|| panic!("went wrong")));
    }

    #[test]
    fn background_work_uses_at_most_two_cores() {
        static RUNNING: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        // A task that splits its own work up, like making the world does.
        let mut task = background().start(|| {
            background().for_each_chunk(&mut [0; 40], 1, |_, _| {
                MOST.fetch_max(RUNNING.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(1));
                RUNNING.fetch_sub(1, Ordering::SeqCst);
            });
        });
        wait(&mut task);
        assert!((1..=2).contains(&MOST.load(Ordering::SeqCst)));
    }
}
