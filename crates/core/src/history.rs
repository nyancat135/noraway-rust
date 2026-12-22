//! Short rolling history of the live input rate (last 60 seconds).
//!
//! The Speed screen shows the newest samples on the right, so spikes are easy
//! to see instead of only the current number.

/// Fixed-size ring of rate samples. The oldest sample drops out first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RateHistory {
    cap: usize,
    samples: Vec<f32>,
}

impl RateHistory {
    pub fn new(cap: usize) -> Self {
        Self { cap: cap.max(1), samples: Vec::new() }
    }

    /// Add one sample (negative values count as 0).
    pub fn push(&mut self, value: f32) {
        let v = if value.is_finite() { value.max(0.0) } else { 0.0 };
        self.samples.push(v);
        while self.samples.len() > self.cap {
            self.samples.remove(0);
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    /// Highest sample in the window (0 when empty).
    pub fn peak(&self) -> f32 {
        self.samples.iter().cloned().fold(0.0f32, f32::max)
    }

    /// Average of the samples in the window (0 when empty).
    pub fn average(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        self.samples.iter().sum::<f32>() / self.samples.len() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_newest_samples() {
        let mut h = RateHistory::new(4);
        for v in [1.0, 2.0, 3.0] {
            h.push(v);
        }
        assert_eq!(h.samples(), &[1.0, 2.0, 3.0]);
        h.push(8.0);
        h.push(5.0);
        assert_eq!(h.samples(), &[2.0, 3.0, 8.0, 5.0]);
        assert_eq!(h.peak(), 8.0);
        assert_eq!(h.len(), 4);
    }

    #[test]
    fn sixty_seconds_window_shows_spikes_and_ignores_bad_values() {
        let mut h = RateHistory::new(240);
        for _ in 0..239 {
            h.push(100.0);
        }
        h.push(2500.0);
        assert_eq!(h.len(), 240);
        assert_eq!(h.peak(), 2500.0);
        assert!(h.average() > 100.0);
        h.push(f32::NAN);
        h.push(-50.0);
        assert_eq!(*h.samples().last().unwrap(), 0.0);
        h.clear();
        assert!(h.is_empty());
        assert_eq!(h.peak(), 0.0);
        assert_eq!(h.average(), 0.0);
    }
}
