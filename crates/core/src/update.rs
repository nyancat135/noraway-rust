//! Release and update rules shared by the desktop and phone apps.
//!
//! The network call happens outside this crate. Here we only parse the GitHub
//! release JSON, compare versions and pick the right download for the system.

use serde_json::Value;

use crate::types::UpdateCheckMode;

pub const REPO: &str = "nyancat135/noraway-rust";
pub const RELEASES_API: &str = "https://api.github.com/repos/nyancat135/noraway-rust/releases/latest";
pub const RELEASES_PAGE: &str = "https://github.com/nyancat135/noraway-rust/releases";

/// Which file to pick from a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatePlatform {
    Windows,
    Linux,
    Android,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Version without the leading `v`, for example `0.2.24`.
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub notes: String,
    pub assets: Vec<ReleaseAsset>,
}

/// Result of comparing the running version with the latest release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub tag: String,
    pub html_url: String,
    pub notes: String,
    pub asset: Option<ReleaseAsset>,
}

/// Parse `v0.2.24`, `0.2.24` or `0.2.24-beta` into three numbers.
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let t = text.trim();
    let t = t.strip_prefix('v').or_else(|| t.strip_prefix('V')).unwrap_or(t);
    let core = t.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Seven days (seconds) between automatic weekly update checks.
pub const WEEK_SECONDS: u64 = 7 * 24 * 60 * 60;

/// True when the saved schedule wants an automatic check now.
/// `last_unix` is the time of the last finished check (0 = never).
pub fn should_auto_check(mode: UpdateCheckMode, last_unix: u64, now_unix: u64) -> bool {
    match mode {
        UpdateCheckMode::Launch => true,
        UpdateCheckMode::Weekly => last_unix == 0 || now_unix.saturating_sub(last_unix) >= WEEK_SECONDS,
        UpdateCheckMode::Off => false,
    }
}

/// True only when `latest` is a higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Parse the answer of `GET /repos/<repo>/releases/latest`.
pub fn parse_release(json: &str) -> Result<ReleaseInfo, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| format!("GitHub sent a response Noraway could not read ({e})."))?;
    let tag = value
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() {
        return Err("GitHub sent a release without a usable version.".to_string());
    }
    let html_url = value
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or(RELEASES_PAGE)
        .to_string();
    let notes = value.get("body").and_then(Value::as_str).unwrap_or("").to_string();
    let mut assets = Vec::new();
    if let Some(list) = value.get("assets").and_then(Value::as_array) {
        for a in list {
            let (Some(name), Some(url)) = (
                a.get("name").and_then(Value::as_str),
                a.get("browser_download_url").and_then(Value::as_str),
            ) else {
                continue;
            };
            assets.push(ReleaseAsset {
                name: name.to_string(),
                url: url.to_string(),
                size: a.get("size").and_then(Value::as_u64).unwrap_or(0),
            });
        }
    }
    Ok(ReleaseInfo { version, tag, html_url, notes, assets })
}

/// Pick the file for this platform. The Windows zip is skipped: the single exe
/// is the file that can start again by itself.
pub fn pick_asset(release: &ReleaseInfo, platform: UpdatePlatform) -> Option<ReleaseAsset> {
    release
        .assets
        .iter()
        .find(|a| match platform {
            UpdatePlatform::Windows => a.name.to_ascii_lowercase().ends_with("-win-x64.exe"),
            UpdatePlatform::Linux => a.name.to_ascii_lowercase().ends_with("-linux-x64.tar.gz"),
            UpdatePlatform::Android => a.name.to_ascii_lowercase().ends_with(".apk"),
        })
        .cloned()
}

/// Compare a release with the running version and pick the download.
pub fn assess_release(json: &str, current: &str, platform: UpdatePlatform) -> Result<UpdateInfo, String> {
    if parse_version(current).is_none() {
        return Err(format!("The running version \"{current}\" is not valid."));
    }
    let release = parse_release(json)?;
    let asset = pick_asset(&release, platform);
    Ok(UpdateInfo {
        current: current.trim_start_matches(['v', 'V']).to_string(),
        available: is_newer(&release.version, current),
        latest: release.version,
        tag: release.tag,
        html_url: release.html_url,
        notes: release.notes,
        asset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        serde_json::json!({
            "tag_name": "v0.2.24",
            "html_url": "https://github.com/nyancat135/noraway-rust/releases/tag/v0.2.24",
            "body": "Windows, Linux and Android build.",
            "assets": [
                {"name": "Noraway-24-linux-x64.tar.gz", "browser_download_url": "https://example.test/linux.tar.gz", "size": 100},
                {"name": "Noraway-24-win-x64.exe", "browser_download_url": "https://example.test/win.exe", "size": 200},
                {"name": "Noraway-24-win-x64.zip", "browser_download_url": "https://example.test/win.zip", "size": 300},
                {"name": "Noraway-android-debug.apk", "browser_download_url": "https://example.test/app.apk", "size": 400},
                {"name": "noraway_0.2.24_amd64.deb", "browser_download_url": "https://example.test/app.deb", "size": 500}
            ]
        })
        .to_string()
    }

    #[test]
    fn versions_compare_in_order() {
        assert!(is_newer("v0.2.24", "0.2.23"));
        assert!(is_newer("0.3.0", "0.2.99"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.2.23", "0.2.23"));
        assert!(!is_newer("0.2.22", "0.2.23"));
        assert!(!is_newer("not-a-version", "0.2.23"));
        assert_eq!(parse_version("v0.2.24-beta"), Some((0, 2, 24)));
    }

    #[test]
    fn picks_the_file_for_each_platform() {
        let release = parse_release(&sample()).unwrap();
        assert_eq!(release.version, "0.2.24");
        assert_eq!(pick_asset(&release, UpdatePlatform::Windows).unwrap().name, "Noraway-24-win-x64.exe");
        assert_eq!(pick_asset(&release, UpdatePlatform::Linux).unwrap().name, "Noraway-24-linux-x64.tar.gz");
        assert_eq!(pick_asset(&release, UpdatePlatform::Android).unwrap().name, "Noraway-android-debug.apk");
    }

    #[test]
    fn assesses_newer_and_same_version() {
        let json = sample();
        let newer = assess_release(&json, "0.2.23", UpdatePlatform::Windows).unwrap();
        assert!(newer.available);
        assert_eq!(newer.latest, "0.2.24");
        assert!(newer.asset.is_some());
        let same = assess_release(&json, "v0.2.24", UpdatePlatform::Android).unwrap();
        assert!(!same.available);
        assert_eq!(same.current, "0.2.24");
    }

    #[test]
    fn bad_answer_is_an_error_not_up_to_date() {
        assert!(parse_release("{ not json").is_err());
        assert!(parse_release(r#"{"tag_name":"nightly"}"#).is_err());
        assert!(assess_release(r#"{"tag_name":"v0.2.24","assets":[]}"#, "bad", UpdatePlatform::Linux).is_err());
    }

    #[test]
    fn missing_file_for_this_platform_leaves_asset_empty() {
        let json = serde_json::json!({
            "tag_name": "v0.2.25",
            "assets": [
                {"name": "Noraway-25-win-x64.zip", "browser_download_url": "https://example.test/win.zip", "size": 1}
            ]
        })
        .to_string();
        let win = assess_release(&json, "0.2.24", UpdatePlatform::Windows).unwrap();
        assert!(win.available);
        assert!(win.asset.is_none(), "the zip must not be picked for the exe updater");
        let linux = assess_release(&json, "0.2.24", UpdatePlatform::Linux).unwrap();
        assert!(linux.asset.is_none());
        let android = assess_release(&json, "0.2.24", UpdatePlatform::Android).unwrap();
        assert!(android.asset.is_none());
    }

    #[test]
    fn asset_names_match_without_regard_to_case() {
        let json = serde_json::json!({
            "tag_name": "v0.2.25",
            "assets": [
                {"name": "Noraway-ANDROID-debug.APK", "browser_download_url": "https://example.test/app.apk", "size": 5}
            ]
        })
        .to_string();
        let info = assess_release(&json, "0.2.24", UpdatePlatform::Android).unwrap();
        assert_eq!(info.asset.unwrap().name, "Noraway-ANDROID-debug.APK");
    }

    #[test]
    fn update_schedule_decides_when_to_check() {
        let now = 1_800_000_000u64;
        assert!(should_auto_check(UpdateCheckMode::Launch, 0, now));
        assert!(should_auto_check(UpdateCheckMode::Launch, now - 10, now));
        assert!(!should_auto_check(UpdateCheckMode::Off, 0, now));
        assert!(!should_auto_check(UpdateCheckMode::Off, now - WEEK_SECONDS * 2, now));
        assert!(should_auto_check(UpdateCheckMode::Weekly, 0, now));
        assert!(should_auto_check(UpdateCheckMode::Weekly, now - WEEK_SECONDS, now));
        assert!(!should_auto_check(UpdateCheckMode::Weekly, now - WEEK_SECONDS + 1, now));
        // A clock that went backwards must not block the weekly check.
        assert!(!should_auto_check(UpdateCheckMode::Weekly, now + 100, now));
    }

    #[test]
    fn update_check_mode_ids_round_trip() {
        for mode in UpdateCheckMode::ALL {
            assert_eq!(UpdateCheckMode::from_id(mode.id()), Some(mode));
        }
        assert_eq!(UpdateCheckMode::from_id("sometimes"), None);
    }

    #[test]
    fn capital_v_tag_and_spaces_compare_against_the_running_version() {
        assert!(is_newer(" V0.2.25 ", "0.2.24"));
        assert!(!is_newer("v0.2.24", "0.2.24"));
        assert!(!is_newer("v0.1.90", "0.2.24"), "an old 0.1 tag must not look newer");
    }
}
