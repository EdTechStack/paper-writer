//! Moving-average download throughput ("About 30 seconds left" in 11D).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Bytes/second over a sliding time window.
#[derive(Debug)]
pub struct Throughput {
    window: Duration,
    samples: VecDeque<(Instant, u64)>,
}

impl Throughput {
    pub fn new(window: Duration) -> Self {
        Self { window, samples: VecDeque::new() }
    }

    /// Record the cumulative byte count at `now`.
    pub fn record(&mut self, now: Instant, total_bytes: u64) {
        self.samples.push_back((now, total_bytes));
        while self.samples.len() > 2 && self.samples.front().is_some_and(|(t, _)| now.duration_since(*t) > self.window)
        {
            self.samples.pop_front();
        }
    }

    /// `None` until there is at least ~100 ms of data.
    pub fn bytes_per_sec(&self) -> Option<u64> {
        let (t0, b0) = *self.samples.front()?;
        let (t1, b1) = *self.samples.back()?;
        let dt = t1.duration_since(t0).as_secs_f64();
        (dt >= 0.1).then(|| (b1.saturating_sub(b0) as f64 / dt) as u64)
    }
}

impl Default for Throughput {
    fn default() -> Self {
        Self::new(Duration::from_secs(3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_average() {
        let start = Instant::now();
        let mut t = Throughput::new(Duration::from_secs(3));
        assert_eq!(t.bytes_per_sec(), None);
        t.record(start, 0);
        t.record(start + Duration::from_millis(50), 10);
        assert_eq!(t.bytes_per_sec(), None, "too little data");
        for s in 1..=10u64 {
            t.record(start + Duration::from_secs(s), s * 1000);
        }
        // Window covers the last ~3 s at 1000 B/s.
        let bps = t.bytes_per_sec().unwrap();
        assert!((990..=1010).contains(&bps), "{bps}");
        // Speed change shows up within the window.
        for s in 11..=14u64 {
            t.record(start + Duration::from_secs(s), 10_000 + (s - 10) * 4000);
        }
        assert!(t.bytes_per_sec().unwrap() > 3000);
    }
}
