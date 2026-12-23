//! How much of the time a thread was really running. A thread also stands still
//! when it waits for something, or when another program has the core.

/// A moment, and how much the calling thread had run until then. Two of them
/// tell what share of the time in between it was running. That is what the system
/// believes: if something beneath it, such as a hypervisor or the firmware, stops
/// the core for a moment, that counts as running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadWork {
    /// Both in the same unit, which depends on the system.
    ran: u64,
    clock: u64,
}

impl ThreadWork {
    /// The share of the time since `earlier`, from 0 to 1. Both have to come
    /// from the same thread.
    pub fn share_since(self, earlier: Self) -> Option<f32> {
        let ran = self.ran.checked_sub(earlier.ran)?;
        let passed = self.clock.checked_sub(earlier.clock)?;
        (passed > 0).then(|| (ran as f32 / passed as f32).min(1.0))
    }

    /// Windows counts a thread's processor cycles. The processor's own counter
    /// runs at the same pace, and doesn't stop.
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub fn now() -> Option<Self> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
        }
        let mut ran = 0;
        // SAFETY: both functions are declared as Windows documents them.
        // GetCurrentThread returns a constant that needs no closing, and the
        // pointer is to a live local variable that Windows doesn't keep.
        let succeeded = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut ran) } != 0;
        // SAFETY: every x86_64 processor has this instruction, and it only reads
        // a counter.
        let clock = unsafe { std::arch::x86_64::_rdtsc() };
        succeeded.then_some(Self { ran, clock })
    }

    /// Linux and Android have a clock per thread, in nanoseconds.
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        target_pointer_width = "64"
    ))]
    pub fn now() -> Option<Self> {
        /// `struct timespec` on 64-bit systems.
        #[repr(C)]
        #[derive(Default)]
        struct Time {
            seconds: i64,
            nanoseconds: i64,
        }
        unsafe extern "C" {
            fn clock_gettime(clock: i32, time: *mut Time) -> i32;
        }
        const MONOTONIC: i32 = 1;
        const THIS_THREAD: i32 = 3;
        let read = |clock| {
            let mut time = Time::default();
            // SAFETY: the function is declared as in the system's C library,
            // `Time` has the documented fields, and the pointer is to a live
            // local variable that the function doesn't keep.
            let succeeded = unsafe { clock_gettime(clock, &mut time) } == 0;
            succeeded.then(|| (time.seconds * 1_000_000_000 + time.nanoseconds) as u64)
        };
        Some(Self {
            ran: read(THIS_THREAD)?,
            clock: read(MONOTONIC)?,
        })
    }

    #[cfg(not(any(
        all(windows, target_arch = "x86_64"),
        all(
            any(target_os = "linux", target_os = "android"),
            target_pointer_width = "64"
        )
    )))]
    pub fn now() -> Option<Self> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn working_and_sleeping_are_told_apart() {
        let Some(start) = ThreadWork::now() else {
            return;
        };
        std::thread::sleep(Duration::from_millis(50));
        let slept = ThreadWork::now().unwrap();
        let sleeping = slept.share_since(start).unwrap();
        // Another program can take the core for a while, so the best of a few.
        let working = (0..20)
            .map(|_| {
                let (start, clock) = (ThreadWork::now().unwrap(), Instant::now());
                while clock.elapsed() < Duration::from_millis(5) {
                    std::hint::spin_loop();
                }
                ThreadWork::now().unwrap().share_since(start).unwrap()
            })
            .fold(0.0, f32::max);
        assert!(sleeping < 0.2, "{sleeping}");
        assert!(working > 0.8, "{working}");
    }
}
