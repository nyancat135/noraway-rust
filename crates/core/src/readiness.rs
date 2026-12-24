//! PC readiness check: reads a few Windows settings that affect game FPS and
//! input latency and says, in plain text, what each one is now. Read only:
//! nothing is changed. The Windows calls live in the app crate; this module is
//! the decision and text table.

use crate::optimizer::{POWER_PLAN_HIGH_PERFORMANCE, POWER_PLAN_ULTIMATE, normalize_plan_guid, power_plan_name};

/// Raw values the platform layer reads. `None` means "could not read".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadinessInput {
    pub supported: bool,
    /// Active Windows power plan GUID (hex or dashed text).
    pub power_plan: Option<String>,
    /// Windows Game Mode switch.
    pub game_mode: Option<bool>,
    /// Hardware-accelerated GPU scheduling.
    pub hw_gpu_scheduling: Option<bool>,
    /// Core isolation / Memory Integrity.
    pub memory_integrity: Option<bool>,
    /// Virtualization-based security.
    pub vbs: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadinessTone {
    Good,
    Warn,
    Info,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReadinessRow {
    pub name: String,
    pub value: String,
    pub tone: ReadinessTone,
    pub hint: String,
    pub fix: String,
}

fn switch(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "On",
        Some(false) => "Off",
        None => "Not set",
    }
}

/// Build the read-only rows for the Optimizer screen.
pub fn build_readiness(input: &ReadinessInput) -> Vec<ReadinessRow> {
    let mut rows = Vec::new();

    // Power plan
    let plan_hex = input
        .power_plan
        .as_deref()
        .map(normalize_plan_guid)
        .unwrap_or_default();
    let plan_value = power_plan_name(input.power_plan.as_deref());
    let plan_tone = match plan_hex.as_str() {
        POWER_PLAN_HIGH_PERFORMANCE | POWER_PLAN_ULTIMATE => ReadinessTone::Good,
        "" => ReadinessTone::Unknown,
        _ if plan_value == "Balanced" || plan_value == "Power saver" => ReadinessTone::Warn,
        _ => ReadinessTone::Info,
    };
    rows.push(ReadinessRow {
        name: "Windows power plan".to_string(),
        value: plan_value.to_string(),
        tone: plan_tone,
        hint: "The active power plan. High performance or Ultimate Performance can keep clocks up while you play."
            .to_string(),
        fix: "Windows Settings → System → Power & battery, or Control Panel → Power Options → High performance. The game optimizer card can switch the plan while a game runs."
            .to_string(),
    });

    // Game Mode
    rows.push(ReadinessRow {
        name: "Game Mode".to_string(),
        value: switch(input.game_mode).to_string(),
        tone: match input.game_mode {
            Some(true) => ReadinessTone::Good,
            Some(false) => ReadinessTone::Warn,
            None => ReadinessTone::Info,
        },
        hint: "Windows Gaming mode gives the game a little more CPU and GPU attention while it runs.".to_string(),
        fix: "Windows Settings → Gaming → Game Mode → On.".to_string(),
    });

    // Hardware GPU scheduling
    rows.push(ReadinessRow {
        name: "Hardware GPU scheduling".to_string(),
        value: switch(input.hw_gpu_scheduling).to_string(),
        tone: match input.hw_gpu_scheduling {
            Some(true) => ReadinessTone::Good,
            Some(false) => ReadinessTone::Info,
            None => ReadinessTone::Info,
        },
        hint: "Lets the GPU manage its own memory and can lower input latency on many systems. Some older GPUs do better with it off."
            .to_string(),
        fix: "Windows Settings → System → Display → Graphics → Change default graphics settings → Hardware-accelerated GPU scheduling."
            .to_string(),
    });

    // Memory integrity
    rows.push(ReadinessRow {
        name: "Memory Integrity (VBS)".to_string(),
        value: switch(input.memory_integrity).to_string(),
        tone: match input.memory_integrity {
            Some(true) => ReadinessTone::Warn,
            Some(false) => ReadinessTone::Good,
            None => ReadinessTone::Unknown,
        },
        hint: "A Windows security feature. On some PCs it lowers game FPS by a few percent.".to_string(),
        fix: "Windows Security → Device security → Core isolation → Memory integrity. Turn it off only if you accept the lower security."
            .to_string(),
    });

    // VBS
    rows.push(ReadinessRow {
        name: "Virtualization-based security".to_string(),
        value: switch(input.vbs).to_string(),
        tone: match input.vbs {
            Some(true) => ReadinessTone::Warn,
            Some(false) => ReadinessTone::Good,
            None => ReadinessTone::Unknown,
        },
        hint: "A Windows security layer that can cost some game FPS on some PCs.".to_string(),
        fix: "Check it in msinfo32 (System summary → Virtualization-based security). Noraway only reads this value."
            .to_string(),
    });

    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::optimizer::{POWER_PLAN_BALANCED, POWER_PLAN_POWER_SAVER};

    fn all_off() -> ReadinessInput {
        ReadinessInput {
            supported: true,
            power_plan: Some(POWER_PLAN_BALANCED.to_string()),
            game_mode: Some(false),
            hw_gpu_scheduling: Some(false),
            memory_integrity: Some(false),
            vbs: Some(false),
        }
    }

    #[test]
    fn high_performance_and_good_switches_are_marked_good() {
        let input = ReadinessInput {
            supported: true,
            power_plan: Some("{8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c}".to_string()),
            game_mode: Some(true),
            hw_gpu_scheduling: Some(true),
            memory_integrity: Some(false),
            vbs: Some(false),
        };
        let rows = build_readiness(&input);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].value, "High performance");
        assert_eq!(rows[0].tone, ReadinessTone::Good);
        assert_eq!(rows[1].value, "On");
        assert_eq!(rows[1].tone, ReadinessTone::Good);
        assert_eq!(rows[2].tone, ReadinessTone::Good);
        assert_eq!(rows[3].tone, ReadinessTone::Good);
        assert_eq!(rows[4].tone, ReadinessTone::Good);
    }

    #[test]
    fn balanced_game_mode_off_and_security_on_are_warnings() {
        let mut input = all_off();
        input.memory_integrity = Some(true);
        input.vbs = Some(true);
        let rows = build_readiness(&input);
        assert_eq!(rows[0].value, "Balanced");
        assert_eq!(rows[0].tone, ReadinessTone::Warn);
        assert_eq!(rows[1].value, "Off");
        assert_eq!(rows[1].tone, ReadinessTone::Warn);
        assert_eq!(rows[2].tone, ReadinessTone::Info);
        assert_eq!(rows[3].tone, ReadinessTone::Warn);
        assert_eq!(rows[4].tone, ReadinessTone::Warn);
        assert!(rows[3].hint.contains("security"));
        assert!(rows[4].fix.contains("msinfo32"));

        input.power_plan = Some(POWER_PLAN_POWER_SAVER.to_string());
        assert_eq!(build_readiness(&input)[0].tone, ReadinessTone::Warn);
    }

    #[test]
    fn values_that_could_not_be_read_say_so() {
        let rows = build_readiness(&ReadinessInput::default());
        assert_eq!(rows[0].value, "Not read");
        assert_eq!(rows[0].tone, ReadinessTone::Unknown);
        assert_eq!(rows[1].value, "Not set");
        assert_eq!(rows[3].value, "Not set");
        assert_eq!(rows[4].tone, ReadinessTone::Unknown);
        // Ultimate Performance and custom plans.
        let mut input = all_off();
        input.power_plan = Some(POWER_PLAN_ULTIMATE.to_string());
        assert_eq!(build_readiness(&input)[0].tone, ReadinessTone::Good);
        input.power_plan = Some("11111111222233334444555555555555".to_string());
        let rows = build_readiness(&input);
        assert_eq!(rows[0].value, "Custom plan");
        assert_eq!(rows[0].tone, ReadinessTone::Info);
    }
}
