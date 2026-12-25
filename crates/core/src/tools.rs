//! Local game tools: play-time tracking, a break reminder setting, an aim
//! (eDPI / cm/360) converter and system performance helpers.
//!
//! Everything here is pure data and math with no platform calls, so every
//! part can be unit tested on any system. Nothing in this module reads or
//! writes game files or sends anything over the network.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BREAK_CHOICES: [u32; 5] = [0, 30, 45, 60, 90];
pub const AIM_DPI_MIN: u32 = 100;
pub const AIM_DPI_MAX: u32 = 32000;
pub const AIM_SENS_MIN: f32 = 0.01;
pub const AIM_SENS_MAX: f32 = 100.0;
/// Hard cap for one day of play time (seconds in 24 hours).
pub const DAY_CAP_SECONDS: f64 = 86400.0;

// ---------- aim converter ----------

/// One game in the aim converter: name and yaw (degrees the view turns per
/// mouse count at sensitivity 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimGame {
    pub key: &'static str,
    pub name: &'static str,
    pub yaw: f32,
    /// True when the game shows sensitivity as a percent (Fortnite X-axis slider).
    pub percent: bool,
}

/// Games with a well-known yaw value. CS2, Apex Legends and Team Fortress 2
/// share 0.022; Valorant uses 0.07; Overwatch 2 and Call of Duty use 0.0066;
/// Fortnite uses 0.005555 per 1 % of the X-axis slider.
pub static AIM_GAMES: [AimGame; 6] = [
    AimGame { key: "cs2", name: "Counter-Strike 2", yaw: 0.022, percent: false },
    AimGame { key: "valorant", name: "Valorant", yaw: 0.07, percent: false },
    AimGame { key: "apex", name: "Apex Legends", yaw: 0.022, percent: false },
    AimGame { key: "overwatch-2", name: "Overwatch 2", yaw: 0.0066, percent: false },
    AimGame { key: "call-of-duty", name: "Call of Duty", yaw: 0.0066, percent: false },
    AimGame { key: "fortnite", name: "Fortnite", yaw: 0.005555, percent: true },
];

/// The aim game with this key, or Counter-Strike 2 for an unknown key.
pub fn aim_game(key: &str) -> AimGame {
    AIM_GAMES
        .iter()
        .copied()
        .find(|g| g.key == key)
        .unwrap_or(AIM_GAMES[0])
}

/// Effective DPI: mouse DPI times in-game sensitivity.
pub fn edpi(dpi: u32, sens: f32) -> Option<f32> {
    if dpi == 0 || !sens.is_finite() || sens <= 0.0 {
        return None;
    }
    Some(dpi as f32 * sens)
}

/// Mouse travel in centimetres for one full 360-degree turn:
/// 360 / (DPI * sensitivity * yaw) * 2.54.
pub fn cm_per_360(dpi: u32, sens: f32, yaw: f32) -> Option<f32> {
    if dpi == 0 || !sens.is_finite() || sens <= 0.0 || !yaw.is_finite() || yaw <= 0.0 {
        return None;
    }
    let cm = 360.0 * 2.54 / (dpi as f32 * sens * yaw);
    if cm.is_finite() && cm > 0.0 {
        Some(cm)
    } else {
        None
    }
}

/// In-game sensitivity that gives this cm/360 at the given DPI and yaw.
pub fn sens_for_cm360(cm360: f32, dpi: u32, yaw: f32) -> Option<f32> {
    if dpi == 0 || !cm360.is_finite() || cm360 <= 0.0 || !yaw.is_finite() || yaw <= 0.0 {
        return None;
    }
    let sens = 360.0 * 2.54 / (cm360 * dpi as f32 * yaw);
    if sens.is_finite() && sens > 0.0 {
        Some(sens)
    } else {
        None
    }
}

/// eDPI as text: "800" or "812.5".
pub fn format_edpi(value: f32) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "—".to_string();
    }
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 0.05 {
        format!("{:.0}", rounded.round())
    } else {
        format!("{rounded:.1}")
    }
}

/// Sensitivity as text: "0.4", "0.3143", "6.34 %". Keeps two to four
/// decimals, depends on how large the number is.
pub fn format_sens(value: f32, percent: bool) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "—".to_string();
    }
    let body = if value >= 100.0 {
        format!("{value:.1}")
    } else if value >= 10.0 {
        format!("{value:.2}")
    } else {
        let mut s = format!("{value:.4}");
        while s.ends_with('0') && s.split('.').nth(1).map(|d| d.len() > 2).unwrap_or(false) {
            s.pop();
        }
        s
    };
    if percent {
        format!("{body} %")
    } else {
        body
    }
}

// ---------- play time ----------

fn clean_day(day: &str) -> String {
    let bytes = day.as_bytes();
    if bytes.len() != 10 {
        return String::new();
    }
    for (i, b) in bytes.iter().enumerate() {
        if i == 4 || i == 7 {
            if *b != b'-' {
                return String::new();
            }
        } else if !b.is_ascii_digit() {
            return String::new();
        }
    }
    day.to_string()
}

/// UTC day text ("2026-12-25") for a Unix time in seconds.
pub fn utc_day(unix_secs: u64) -> String {
    let z = (unix_secs / 86400) as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Current UTC day text.
pub fn utc_today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    utc_day(secs)
}

/// Play time saved in the state file: today's seconds and the break reminder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaytimeState {
    /// Day the numbers belong to ("YYYY-MM-DD"). Empty = no day yet.
    pub day: String,
    /// Play seconds logged today (while a tracked game ran and Noraway was open).
    pub today_seconds: f64,
    /// Minutes of play before a break reminder; 0 = off.
    pub break_minutes: u32,
}

impl Default for PlaytimeState {
    fn default() -> Self {
        Self {
            day: String::new(),
            today_seconds: 0.0,
            break_minutes: 0,
        }
    }
}

impl PlaytimeState {
    /// Drop bad values and unknown break settings.
    pub fn normalize(mut self) -> Self {
        self.day = clean_day(&self.day);
        self.today_seconds = if self.today_seconds.is_finite() && self.today_seconds > 0.0 {
            self.today_seconds.min(DAY_CAP_SECONDS)
        } else {
            0.0
        };
        if !BREAK_CHOICES.contains(&self.break_minutes) {
            self.break_minutes = 0;
        }
        self
    }

    /// Move to a new day. Today's seconds go back to zero when the day
    /// changed. Returns true when anything changed.
    pub fn roll(&mut self, day: &str) -> bool {
        let day = clean_day(day);
        if day.is_empty() || self.day == day {
            return false;
        }
        self.day = day;
        self.today_seconds = 0.0;
        true
    }

    /// Roll the day and add play seconds (capped at 24 hours).
    pub fn add(&mut self, day: &str, seconds: f64) {
        self.roll(day);
        if seconds.is_finite() && seconds > 0.0 {
            self.today_seconds = (self.today_seconds + seconds).clamp(0.0, DAY_CAP_SECONDS);
        }
    }
}

/// Live clock text: "0:05:09", "1:02:33".
pub fn format_clock(seconds: f64) -> String {
    let total = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    format!("{}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

/// Settings and saved numbers of the Tools tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolsState {
    pub playtime: PlaytimeState,
    /// Aim converter: game key, mouse DPI and in-game sensitivity.
    pub aim_game: String,
    pub aim_dpi: u32,
    pub aim_sens: f32,
}

impl Default for ToolsState {
    fn default() -> Self {
        Self {
            playtime: PlaytimeState::default(),
            aim_game: "cs2".to_string(),
            aim_dpi: 800,
            aim_sens: 1.0,
        }
    }
}

impl ToolsState {
    /// Clean every value so a hand-edited or old state file cannot break the page.
    pub fn normalize(mut self) -> Self {
        self.playtime = self.playtime.normalize();
        if !AIM_GAMES.iter().any(|g| g.key == self.aim_game) {
            self.aim_game = "cs2".to_string();
        }
        self.aim_dpi = if (AIM_DPI_MIN..=AIM_DPI_MAX).contains(&self.aim_dpi) {
            self.aim_dpi
        } else {
            800
        };
        self.aim_sens = if self.aim_sens.is_finite() && self.aim_sens >= AIM_SENS_MIN && self.aim_sens <= AIM_SENS_MAX {
            self.aim_sens
        } else {
            1.0
        };
        self
    }
}

/// Read the saved Tools settings. Missing or bad data gives the defaults.
pub fn normalize_tools(raw: Option<&Value>) -> ToolsState {
    match raw {
        Some(v) => serde_json::from_value::<ToolsState>(v.clone())
            .unwrap_or_default()
            .normalize(),
        None => ToolsState::default(),
    }
}

// ---------- system snapshot ----------

/// Raw CPU counters: total jiffies and idle jiffies since start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    pub total: u64,
}

impl CpuTimes {
    /// CPU load in percent between two readings. None when the counters did
    /// not move forward or are not sensible.
    pub fn load_percent(prev: CpuTimes, cur: CpuTimes) -> Option<f32> {
        if cur.total <= prev.total || cur.idle < prev.idle || cur.idle > cur.total {
            return None;
        }
        let total = (cur.total - prev.total) as f64;
        let idle = (cur.idle - prev.idle) as f64;
        if total <= 0.0 || idle > total {
            return None;
        }
        let busy = total - idle;
        Some(((busy / total) * 100.0).clamp(0.0, 100.0) as f32)
    }
}

/// Live system numbers for the Tools tab. Read-only.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SystemSnapshot {
    /// CPU load 0..100; None = not read yet.
    pub cpu_percent: Option<f32>,
    pub cpu_cores: u32,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    /// Noraway's own working set in MB; 0 = not readable.
    pub own_mem_mb: u64,
    pub uptime_secs: u64,
}

/// "812 MB" or "15.9 GB".
pub fn format_mem(mb: u64) -> String {
    if mb >= 1024 {
        format!("{:.1} GB", mb as f64 / 1024.0)
    } else {
        format!("{mb} MB")
    }
}

/// "2 d 03 h", "3 h 12 m", "14 m", "45 s".
pub fn format_uptime(seconds: u64) -> String {
    if seconds >= 86400 {
        format!("{} d {:02} h", seconds / 86400, (seconds % 86400) / 3600)
    } else if seconds >= 3600 {
        format!("{} h {:02} m", seconds / 3600, (seconds % 3600) / 60)
    } else if seconds >= 60 {
        format!("{} m", seconds / 60)
    } else {
        format!("{seconds} s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_math_matches_known_examples() {
        // CS2 at 800 DPI and sensitivity 2: 25.98 cm per full turn.
        let cm = cm_per_360(800, 2.0, 0.022).unwrap();
        assert!((cm - 25.98).abs() < 0.01, "cm={cm}");
        assert!((cm / 2.54 - 10.23).abs() < 0.01);
        assert_eq!(edpi(800, 2.0), Some(1600.0));
        // Valorant at 800 DPI and 0.4: 40.8 cm.
        let val = cm_per_360(800, 0.4, 0.07).unwrap();
        assert!((val - 40.8).abs() < 0.1, "val={val}");
        // Conversion keeps the same turn: CS2 1.0 feels like Valorant 0.3143.
        let cs = cm_per_360(800, 1.0, 0.022).unwrap();
        let vs = sens_for_cm360(cs, 800, 0.07).unwrap();
        assert!((vs - 1.0 * 0.022 / 0.07).abs() < 0.0001);
        assert!((cm_per_360(800, vs, 0.07).unwrap() - cs).abs() < 0.001);
        // Overwatch 2 at 800 DPI and 5: about 34.6 cm.
        let ow = cm_per_360(800, 5.0, 0.0066).unwrap();
        assert!((ow - 34.6).abs() < 0.1, "ow={ow}");
        // Fortnite at 800 DPI and 6.5 %: about 31.7 cm.
        let fnite = cm_per_360(800, 6.5, 0.005555).unwrap();
        assert!((fnite - 31.65).abs() < 0.1, "fortnite={fnite}");
        assert_eq!(aim_game("valorant").name, "Valorant");
        assert_eq!(aim_game("nope").key, "cs2");
        assert!(aim_game("fortnite").percent);
    }

    #[test]
    fn aim_math_rejects_bad_values() {
        assert_eq!(cm_per_360(0, 1.0, 0.022), None);
        assert_eq!(cm_per_360(800, 0.0, 0.022), None);
        assert_eq!(cm_per_360(800, f32::NAN, 0.022), None);
        assert_eq!(cm_per_360(800, 1.0, 0.0), None);
        assert_eq!(sens_for_cm360(-1.0, 800, 0.022), None);
        assert_eq!(edpi(0, 1.0), None);
        assert_eq!(format_edpi(800.0), "800");
        assert_eq!(format_edpi(812.5), "812.5");
        assert_eq!(format_edpi(f32::NAN), "—");
        assert_eq!(format_sens(0.31429, false), "0.3143");
        assert_eq!(format_sens(1.0, false), "1.00");
        assert_eq!(format_sens(6.34, true), "6.34 %");
        assert_eq!(format_sens(12.0, false), "12.00");
        assert_eq!(format_sens(0.0, false), "—");
    }

    #[test]
    fn playtime_rolls_days_and_caps_values() {
        let mut p = PlaytimeState::default();
        assert!(p.roll("2026-12-25"));
        assert_eq!(p.day, "2026-12-25");
        assert!(!p.roll("2026-12-25"));
        p.add("2026-12-25", 30.0);
        p.add("2026-12-25", 12.5);
        assert!((p.today_seconds - 42.5).abs() < 1e-9);
        // Bad values are ignored.
        p.add("2026-12-25", f64::NAN);
        p.add("2026-12-25", -5.0);
        assert!((p.today_seconds - 42.5).abs() < 1e-9);
        // A new day clears today's seconds.
        p.add("2026-12-26", 1.0);
        assert_eq!(p.day, "2026-12-26");
        assert!((p.today_seconds - 1.0).abs() < 1e-9);
        // A bad day text is ignored.
        assert!(!p.roll("yesterday"));
        assert!(!p.roll("2026-13"));
        assert_eq!(p.day, "2026-12-26");
        // The cap keeps one day at 24 hours.
        p.today_seconds = DAY_CAP_SECONDS;
        p.add("2026-12-26", 50.0);
        assert_eq!(p.today_seconds, DAY_CAP_SECONDS);
    }

    #[test]
    fn utc_day_and_clock_text() {
        assert_eq!(utc_day(0), "1970-01-01");
        assert_eq!(utc_day(1_700_000_000), "2023-11-14");
        assert_eq!(utc_day(1_798_156_800), "2026-12-25");
        assert_eq!(format_clock(0.0), "0:00:00");
        assert_eq!(format_clock(309.9), "0:05:09");
        assert_eq!(format_clock(3753.0), "1:02:33");
        assert_eq!(format_clock(-4.0), "0:00:00");
        assert_eq!(format_clock(f64::NAN), "0:00:00");
    }

    #[test]
    fn tools_state_normalizes_bad_values() {
        let bad = serde_json::json!({
            "playtime": { "day": "bad", "todaySeconds": -10.0, "breakMinutes": 17 },
            "aimGame": "nope",
            "aimDpi": 5,
            "aimSens": 9999.0
        });
        let t = normalize_tools(Some(&bad));
        assert_eq!(t.playtime.day, "");
        assert_eq!(t.playtime.today_seconds, 0.0);
        assert_eq!(t.playtime.break_minutes, 0);
        assert_eq!(t.aim_game, "cs2");
        assert_eq!(t.aim_dpi, 800);
        assert_eq!(t.aim_sens, 1.0);
        // Missing or wrong-typed tools give defaults, not a crash.
        assert_eq!(normalize_tools(None), ToolsState::default());
        assert_eq!(normalize_tools(Some(&serde_json::json!({ "aimDpi": "high" }))), ToolsState::default());
        // Good values stay.
        let good = serde_json::json!({
            "playtime": { "day": "2026-12-25", "todaySeconds": 1234.5, "breakMinutes": 45 },
            "aimGame": "valorant",
            "aimDpi": 1600,
            "aimSens": 0.35
        });
        let t = normalize_tools(Some(&good));
        assert_eq!(t.playtime.day, "2026-12-25");
        assert_eq!(t.playtime.today_seconds, 1234.5);
        assert_eq!(t.playtime.break_minutes, 45);
        assert_eq!(t.aim_game, "valorant");
        assert_eq!(t.aim_dpi, 1600);
        assert_eq!(t.aim_sens, 0.35);
        let round = serde_json::to_value(&t).unwrap();
        assert_eq!(normalize_tools(Some(&round)), t);
    }

    #[test]
    fn cpu_load_and_system_text() {
        let p = CpuTimes { idle: 100, total: 200 };
        let c = CpuTimes { idle: 160, total: 300 };
        // 40 of 100 jiffies busy = 40 %.
        assert_eq!(CpuTimes::load_percent(p, c), Some(40.0));
        assert_eq!(CpuTimes::load_percent(p, p), None);
        assert_eq!(CpuTimes::load_percent(c, p), None);
        assert_eq!(CpuTimes::load_percent(CpuTimes { idle: 200, total: 300 }, CpuTimes { idle: 150, total: 400 }), None);
        let full = CpuTimes::load_percent(CpuTimes { idle: 0, total: 0 }, CpuTimes { idle: 0, total: 10 });
        assert_eq!(full, Some(100.0));
        assert_eq!(format_mem(812), "812 MB");
        assert_eq!(format_mem(16282), "15.9 GB");
        assert_eq!(format_uptime(45), "45 s");
        assert_eq!(format_uptime(14 * 60), "14 m");
        assert_eq!(format_uptime(3 * 3600 + 12 * 60), "3 h 12 m");
        assert_eq!(format_uptime(2 * 86400 + 3 * 3600), "2 d 03 h");
    }
}
