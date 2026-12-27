//! Stamp the app version into the binary and embed the Windows icon.
//!
//! CI sets `NORAWAY_VERSION` to the release tag version (`0.3.<run number>`).
//! Local builds default to the next release version below.
//!
//! On Windows, `noraway.rc` adds `assets/noraway.ico` as icon resource ID 1,
//! so Explorer, the taskbar, the Start menu and shortcuts show the Noraway
//! icon. Other targets skip the resource step.

fn main() {
    println!("cargo:rerun-if-env-changed=NORAWAY_VERSION");
    let version = std::env::var("NORAWAY_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "0.3.0".to_string());
    println!("cargo:rustc-env=NORAWAY_APP_VERSION={}", version.trim());

    println!("cargo:rerun-if-changed=noraway.rc");
    println!("cargo:rerun-if-changed=assets/noraway.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let _ = embed_resource::compile("noraway.rc", embed_resource::NONE);
    }
}
