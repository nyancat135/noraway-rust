//! Stamp the app version into the binary.
//!
//! CI sets `NORAWAY_VERSION` to the release tag version (`0.2.<run number>`).
//! Local builds default to the next release version below.

fn main() {
    println!("cargo:rerun-if-env-changed=NORAWAY_VERSION");
    let version = std::env::var("NORAWAY_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "0.2.38".to_string());
    println!("cargo:rustc-env=NORAWAY_APP_VERSION={}", version.trim());
}
