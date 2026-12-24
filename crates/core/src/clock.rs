//! Small clock helper for live monitors and timers.

use std::time::Instant;

/// Source of milliseconds for live monitors.
pub trait Clock {
    /// Milliseconds since an arbitrary start point.
    fn now_ms(&self) -> f64;
}

/// Monotonic clock backed by [`Instant`].
pub struct RealClock {
    start: Instant,
}

impl RealClock {
    pub fn new() -> Self {
        Self { start: Instant::now() }
    }
}

impl Default for RealClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for RealClock {
    fn now_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
}
