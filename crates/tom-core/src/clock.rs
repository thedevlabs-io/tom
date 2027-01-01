//! A clock that goes on while the computer sleeps. That of the standard library stops on macOS and Linux.

use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct ContinuousInstant(Time);

#[cfg(windows)]
type Time = std::time::Instant;
/// Since the computer was started.
#[cfg(unix)]
type Time = Duration;

impl ContinuousInstant {
    pub fn now() -> Self {
        Self(now())
    }

    pub fn elapsed(self) -> Duration {
        #[cfg(windows)]
        return self.0.elapsed();
        #[cfg(unix)]
        now().saturating_sub(self.0)
    }
}

#[cfg(unix)]
fn now() -> Time {
    #[cfg(target_os = "macos")]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC_RAW;
    #[cfg(not(target_os = "macos"))]
    const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the pointer is valid, and both systems have had these clocks for many years.
    unsafe { libc::clock_gettime(CLOCK, &raw mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(windows)]
fn now() -> Time {
    std::time::Instant::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_on_like_any_other_clock() {
        let start = ContinuousInstant::now();
        std::thread::sleep(Duration::from_millis(20));
        assert!((Duration::from_millis(20)..Duration::from_secs(20)).contains(&start.elapsed()));
    }
}
