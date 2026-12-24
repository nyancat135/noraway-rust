//! Device tests for the Mouse screen: a polling rate check from the gaps
//! between mouse reports, and a double-click test that looks for switch
//! chatter (two presses with a release in between, very close together).
//!
//! Both are plain probes fed with arrival times. No device setting is changed.

/// Common USB report rates. The measured rate snaps to one of these when it
/// is within 12 % of it.
pub const COMMON_POLLING_RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// Gaps in the probe ring buffer (the newest ones are kept).
pub const POLL_GAPS: usize = 64;
/// How many gaps are needed before a rate is shown.
pub const POLL_MIN_GAPS: usize = 24;
/// A release-to-press gap no longer than this (ms) with a short first press
/// counts as one physical click that arrived twice.
pub const CHATTER_MAX_GAP_MS: f64 = 40.0;
/// The first press must also be short to count as chatter.
pub const CHATTER_MAX_PRESS_MS: f64 = 80.0;

// ---------- polling rate ----------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PollingProbe {
    gaps: Vec<f64>,
    last_ms: Option<f64>,
    samples: u64,
}

impl PollingProbe {
    /// Note one raw mouse report. Gaps longer than 30 ms are left out (the
    /// mouse was not moving), and so are gaps under 0.05 ms.
    pub fn note(&mut self, now_ms: f64) {
        if !now_ms.is_finite() {
            return;
        }
        if let Some(prev) = self.last_ms {
            let gap = now_ms - prev;
            if (0.05..=30.0).contains(&gap) {
                self.gaps.push(gap);
                if self.gaps.len() > POLL_GAPS {
                    self.gaps.remove(0);
                }
                self.samples += 1;
            }
        }
        self.last_ms = Some(now_ms);
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Report gaps used so far (the newest 64 are kept).
    pub fn samples(&self) -> u64 {
        self.samples
    }

    pub fn ready(&self) -> bool {
        self.gaps.len() >= POLL_MIN_GAPS
    }

    /// Median gap -> rate in Hz. `None` until enough reports arrived.
    pub fn measured_hz(&self) -> Option<f32> {
        if !self.ready() {
            return None;
        }
        let mut g = self.gaps.clone();
        g.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median = g[g.len() / 2];
        if median > 0.0 {
            Some((1000.0 / median) as f32)
        } else {
            None
        }
    }
}

/// The nearest common report rate when the measured value is within 12 %.
pub fn snap_polling_rate(hz: f32) -> Option<u32> {
    if !hz.is_finite() || hz <= 0.0 {
        return None;
    }
    COMMON_POLLING_RATES
        .iter()
        .copied()
        .find(|r| (hz - *r as f32).abs() / *r as f32 <= 0.12)
}

/// Plain text for the polling card.
pub fn polling_rate_text(hz: Option<f32>, samples: u64) -> String {
    match hz {
        None if samples == 0 => "Move the mouse in circles for a second.".to_string(),
        None => format!("Measuring… {samples} report gaps so far. Keep moving the mouse."),
        Some(h) => match snap_polling_rate(h) {
            Some(rate) => format!("About {rate} Hz (measured {:.0} Hz)", h.round()),
            None => format!("About {:.0} Hz", (h / 10.0).round() * 10.0),
        },
    }
}

/// One line that compares the measured rate with the saved rate goal.
pub fn polling_rate_goal_line(measured: Option<f32>, goal_hz: u32) -> String {
    let Some(hz) = measured else {
        return format!("Saved rate goal: {goal_hz} Hz.");
    };
    match snap_polling_rate(hz) {
        Some(rate) if rate == goal_hz => format!("Your saved rate goal is {goal_hz} Hz — it matches."),
        Some(rate) => format!("Your saved rate goal is {goal_hz} Hz. The mouse reports at about {rate} Hz."),
        None => format!("Your saved rate goal is {goal_hz} Hz."),
    }
}

// ---------- double-click test ----------

/// Numbers the Mouse screen shows for the double-click test.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClickTest {
    /// Left button presses counted since the last reset.
    pub presses: u32,
    /// Presses that arrived right after a short press and a very short release
    /// gap (looks like one click sent twice).
    pub double_hits: u32,
    /// Shortest release-to-press gap seen (at most 500 ms).
    pub shortest_gap_ms: Option<f64>,
    /// Shortest press length seen.
    pub shortest_press_ms: Option<f64>,
    /// Release-to-press gap of the newest press, when it came within 500 ms.
    pub last_gap_ms: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct ClickProbe {
    last_down: Option<f64>,
    last_up: Option<f64>,
    last_dur: Option<f64>,
    presses: u32,
    double_hits: u32,
    shortest_gap: Option<f64>,
    shortest_press: Option<f64>,
    last_gap: Option<f64>,
}

impl ClickProbe {
    /// Note a left button event at `now_ms`.
    pub fn note(&mut self, down: bool, now_ms: f64) {
        if !now_ms.is_finite() {
            return;
        }
        if down {
            if let (Some(up), Some(dur)) = (self.last_up, self.last_dur) {
                let gap = now_ms - up;
                if (0.0..=500.0).contains(&gap) {
                    self.last_gap = Some(gap);
                    if self.shortest_gap.map(|m| gap < m).unwrap_or(true) {
                        self.shortest_gap = Some(gap);
                    }
                    if gap <= CHATTER_MAX_GAP_MS && dur <= CHATTER_MAX_PRESS_MS {
                        self.double_hits += 1;
                    }
                } else {
                    self.last_gap = None;
                }
            }
            self.presses += 1;
            self.last_down = Some(now_ms);
        } else if let Some(down) = self.last_down.take() {
            let dur = now_ms - down;
            if (0.0..=60_000.0).contains(&dur) {
                self.last_dur = Some(dur);
                if self.shortest_press.map(|m| dur < m).unwrap_or(true) {
                    self.shortest_press = Some(dur);
                }
            }
            self.last_up = Some(now_ms);
        }
    }

    pub fn snapshot(&self) -> ClickTest {
        ClickTest {
            presses: self.presses,
            double_hits: self.double_hits,
            shortest_gap_ms: self.shortest_gap,
            shortest_press_ms: self.shortest_press,
            last_gap_ms: self.last_gap,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Plain text verdict for the double-click test.
pub fn click_test_text(t: &ClickTest) -> String {
    if t.presses < 5 {
        return format!(
            "Press the left mouse button about 10 times at a normal speed. Presses so far: {}.",
            t.presses
        );
    }
    if t.double_hits == 0 {
        "No double hits seen. The button looks fine in this test.".to_string()
    } else {
        format!(
            "{} double hit{}: two presses came under 40 ms apart with a release between. The button may have switch chatter (a worn switch).",
            t.double_hits,
            if t.double_hits == 1 { "" } else { "s" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(probe: &mut PollingProbe, hz: f32, count: usize, start: f64) {
        let step = 1000.0 / hz as f64;
        for i in 0..count {
            probe.note(start + i as f64 * step);
        }
    }

    #[test]
    fn polling_probe_needs_enough_reports_and_finds_the_rate() {
        let mut p = PollingProbe::default();
        assert_eq!(p.measured_hz(), None);
        assert_eq!(polling_rate_text(None, 0), "Move the mouse in circles for a second.");
        feed(&mut p, 1000.0, 10, 0.0);
        assert!(!p.ready());
        assert_eq!(p.measured_hz(), None);
        assert!(polling_rate_text(p.measured_hz(), p.samples()).contains("Measuring"));

        feed(&mut p, 1000.0, 40, 100.0);
        let hz = p.measured_hz().unwrap();
        assert!((hz - 1000.0).abs() < 30.0, "got {hz}");
        assert_eq!(snap_polling_rate(hz), Some(1000));
        assert!(polling_rate_text(Some(hz), p.samples()).contains("1000 Hz"));
        assert!(polling_rate_goal_line(Some(hz), 1000).contains("matches"));
        assert!(polling_rate_goal_line(Some(hz), 500).contains("about 1000 Hz"));
    }

    #[test]
    fn polling_probe_handles_other_rates_idle_gaps_and_reset() {
        for (hz, want) in [(125.0, 125), (500.0, 500), (2000.0, 2000), (8000.0, 8000)] {
            let mut p = PollingProbe::default();
            feed(&mut p, hz, 40, 0.0);
            let got = p.measured_hz().unwrap();
            assert_eq!(snap_polling_rate(got), Some(want), "{hz} gave {got}");
        }
        // Idle gaps are skipped, not counted.
        let mut p = PollingProbe::default();
        p.note(0.0);
        p.note(500.0);
        p.note(501.0);
        assert_eq!(p.samples(), 1);
        p.reset();
        assert_eq!(p.samples(), 0);
        assert_eq!(p.measured_hz(), None);
        // A value far from every common rate prints the rounded number.
        assert_eq!(snap_polling_rate(700.0), None);
        assert!(polling_rate_text(Some(700.0), 100).contains("700 Hz"));
        assert_eq!(snap_polling_rate(f32::NAN), None);
    }

    #[test]
    fn double_click_test_flags_chatter_but_not_normal_clicks() {
        let mut c = ClickProbe::default();
        // Three slow, clean clicks.
        c.note(true, 0.0);
        c.note(false, 90.0);
        c.note(true, 300.0);
        c.note(false, 380.0);
        c.note(true, 700.0);
        c.note(false, 760.0);
        let t = c.snapshot();
        assert_eq!(t.presses, 3);
        assert_eq!(t.double_hits, 0);
        assert_eq!(t.shortest_gap_ms, Some(210.0));
        assert_eq!(t.shortest_press_ms, Some(60.0));
        assert!(click_test_text(&t).contains("about 10 times"));

        // One worn click: down, up after 6 ms, down again 9 ms later.
        c.note(true, 1000.0);
        c.note(false, 1006.0);
        c.note(true, 1015.0);
        c.note(false, 1080.0);
        let t = c.snapshot();
        assert_eq!(t.double_hits, 1);
        assert_eq!(t.shortest_gap_ms, Some(9.0));
        assert!(click_test_text(&t).contains("1 double hit"));
    }

    #[test]
    fn a_fast_human_double_click_is_not_chatter() {
        let mut c = ClickProbe::default();
        for i in 0..6 {
            let t = i as f64 * 400.0;
            c.note(true, t);
            c.note(false, t + 55.0);
        }
        // A quick double click: 110 ms release-to-press gap.
        c.note(true, 4000.0);
        c.note(false, 4055.0);
        c.note(true, 4165.0);
        c.note(false, 4220.0);
        let t = c.snapshot();
        assert_eq!(t.presses, 8);
        assert_eq!(t.double_hits, 0);
        assert!(click_test_text(&t).contains("No double hits"));
    }

    #[test]
    fn long_idle_gaps_are_not_measured_and_reset_clears() {
        let mut c = ClickProbe::default();
        c.note(true, 0.0);
        c.note(false, 50.0);
        c.note(true, 5000.0);
        let t = c.snapshot();
        assert_eq!(t.shortest_gap_ms, None);
        assert_eq!(t.last_gap_ms, None);
        c.reset();
        assert_eq!(c.snapshot(), ClickTest::default());
        assert_eq!(c.snapshot().presses, 0);
    }
}
