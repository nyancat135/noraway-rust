//! Text helpers shared by the UI: labels and number formats.

use crate::types::{PadButton, RateStat};

pub fn pad_label(button: PadButton) -> &'static str {
    match button {
        PadButton::A => "A",
        PadButton::B => "B",
        PadButton::X => "X",
        PadButton::Y => "Y",
        PadButton::Lb => "LB",
        PadButton::Rb => "RB",
        PadButton::Lt => "LT",
        PadButton::Rt => "RT",
        PadButton::Back => "Back",
        PadButton::Start => "Start",
        PadButton::Ls => "LS",
        PadButton::Rs => "RS",
        PadButton::Up => "D-pad up",
        PadButton::Down => "D-pad down",
        PadButton::Left => "D-pad left",
        PadButton::Right => "D-pad right",
    }
}

pub fn format_int<T: Into<f64>>(n: T) -> String {
    let v = n.into().round() as i64;
    let neg = v < 0;
    let digits = v.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

pub fn format_rate<T: Into<f64>>(n: T) -> String {
    format!("{} Hz", format_int(n))
}

pub fn format_gap(ms: Option<f64>) -> String {
    match ms {
        Some(v) if v.is_finite() => {
            if v < 10.0 {
                format!("{v:.2} ms")
            } else {
                format!("{v:.1} ms")
            }
        }
        _ => "—".to_string(),
    }
}

pub fn format_fixed(v: Option<f64>, digits: usize) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.digits$}"),
        _ => "—".to_string(),
    }
}

pub fn empty_stat() -> RateStat {
    RateStat::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers() {
        assert_eq!(format_int(1234567.0), "1,234,567");
        assert_eq!(format_int(999.0), "999");
        assert_eq!(format_rate(1000.0), "1,000 Hz");
        assert_eq!(format_gap(Some(1.234)), "1.23 ms");
        assert_eq!(format_gap(Some(12.34)), "12.3 ms");
        assert_eq!(format_gap(None), "—");
    }

    #[test]
    fn pad_labels_are_readable() {
        assert_eq!(pad_label(PadButton::A), "A");
        assert_eq!(pad_label(PadButton::Up), "D-pad up");
    }
}
