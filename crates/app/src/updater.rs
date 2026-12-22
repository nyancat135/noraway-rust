//! In-app update check, download and restart for the PC build.
//!
//! The GitHub release check and the file download run on a background thread.
//! They use the system `curl` (Windows 10/11 and most Linux desktops include
//! it; Linux also falls back to `wget`). The UI receives small events on a
//! channel and shows the real state: checking, update available, up to date, or
//! could not check.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::thread;

use noraway_core::update::{RELEASES_API, ReleaseAsset, UpdateInfo, UpdatePlatform, assess_release};

/// Version stamped at build time by `build.rs`.
pub fn app_version() -> &'static str {
    env!("NORAWAY_APP_VERSION")
}

pub fn current_platform() -> UpdatePlatform {
    if cfg!(windows) {
        UpdatePlatform::Windows
    } else {
        UpdatePlatform::Linux
    }
}

#[derive(Clone, Debug)]
pub enum UpdaterEvent {
    /// Result of a release check. `Err` means the check failed, not "up to date".
    Checked(Result<UpdateInfo, String>),
    /// Download progress in bytes.
    Progress { done: u64, total: u64 },
    /// The new version is downloaded and in place. The UI restarts into it.
    Ready { path: PathBuf },
    /// Download or unpack failed.
    Failed(String),
}

fn command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn user_agent() -> String {
    format!("Noraway/{}", app_version())
}

fn clean_stderr(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes).trim().to_string();
    let line = text.lines().last().unwrap_or("").trim().to_string();
    if line.len() > 220 {
        format!("{}…", &line[..220])
    } else {
        line
    }
}

/// Turn a failed HTTP program result into a plain message.
fn http_error(stderr: &[u8], fallback: &str) -> String {
    let text = clean_stderr(stderr).to_ascii_lowercase();
    if text.contains("403") || text.contains("429") || text.contains("rate limit") || text.contains("too many requests") {
        "GitHub refused the update check for now (rate limit). Try again later.".to_string()
    } else if text.contains("resolve host") || text.contains("could not resolve") || text.contains("name or service not known") || text.contains("temporary failure") {
        "Could not reach GitHub. Check the internet connection.".to_string()
    } else if text.is_empty() {
        fallback.to_string()
    } else {
        format!("{fallback} ({})", clean_stderr(stderr))
    }
}

fn curl_args(url: &str) -> Vec<String> {
    vec![
        "-fsSL".to_string(),
        "--max-time".to_string(),
        "25".to_string(),
        "-A".to_string(),
        user_agent(),
        url.to_string(),
    ]
}

/// GET a URL with the system curl (or wget on Linux). Returns the body bytes.
fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let curl = command("curl").args(curl_args(url)).output();
    match curl {
        Ok(out) if out.status.success() => return Ok(out.stdout),
        Ok(out) => return Err(http_error(&out.stderr, "GitHub did not answer the update check.")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Could not start curl for the update check ({e}).")),
    }
    #[cfg(target_os = "linux")]
    {
        let out = command("wget")
            .args(["-q", "-O", "-", "--timeout=25", &format!("--user-agent={}", user_agent()), url])
            .output()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    "Neither curl nor wget is installed, so Noraway cannot check for updates.".to_string()
                } else {
                    format!("Could not start wget for the update check ({e}).")
                }
            })?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(http_error(&out.stderr, "GitHub did not answer the update check."))
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("curl.exe is needed for the update check. Windows 10 and 11 include it.".to_string())
    }
}

pub fn fetch_latest_info(current: &str, platform: UpdatePlatform) -> Result<UpdateInfo, String> {
    let body = http_get(RELEASES_API)?;
    let text = String::from_utf8(body).map_err(|_| "GitHub sent an answer Noraway could not read.".to_string())?;
    assess_release(&text, current, platform)
}

/// Fetch the latest release and send `UpdaterEvent::Checked`.
pub fn spawn_check(current: String, tx: Sender<UpdaterEvent>) {
    let _ = thread::Builder::new().name("noraway-update-check".to_string()).spawn(move || {
        let result = fetch_latest_info(&current, current_platform());
        let _ = tx.send(UpdaterEvent::Checked(result));
    });
}

fn update_dir() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("Noraway").join("update");
    fs::create_dir_all(&dir).map_err(|e| format!("Could not make the update folder ({e})."))?;
    Ok(dir)
}

fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "noraway-update".to_string()
    } else {
        cleaned
    }
}

fn download_file(url: &str, dest: &Path, tx: &Sender<UpdaterEvent>) -> Result<u64, String> {
    let _ = tx.send(UpdaterEvent::Progress { done: 0, total: 0 });
    let curl = command("curl")
        .args(["-fsSL", "--max-time", "600", "-A", &user_agent(), "-o"])
        .arg(dest)
        .arg(url)
        .output();
    let ok = match curl {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            let _ = fs::remove_file(dest);
            return Err(http_error(&out.stderr, "The update download failed."));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Could not start curl for the update download ({e}).")),
    };
    if !ok {
        #[cfg(target_os = "linux")]
        {
            let out = command("wget")
                .args(["-q", "-O"])
                .arg(dest)
                .args(["--timeout=60", &format!("--user-agent={}", user_agent()), url])
                .output()
                .map_err(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        "Neither curl nor wget is installed, so Noraway cannot download updates.".to_string()
                    } else {
                        format!("Could not start wget for the update download ({e}).")
                    }
                })?;
            if !out.status.success() {
                let _ = fs::remove_file(dest);
                return Err(http_error(&out.stderr, "The update download failed."));
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            return Err("curl.exe is needed to download updates. Windows 10 and 11 include it.".to_string());
        }
    }
    let done = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    if done == 0 {
        let _ = fs::remove_file(dest);
        return Err("The downloaded update file is empty.".to_string());
    }
    let _ = tx.send(UpdaterEvent::Progress { done, total: done });
    Ok(done)
}

/// Find the `noraway` binary inside the unpacked Linux release.
fn find_binary(dir: &Path, depth: u32) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
        } else if path.file_name().and_then(|n| n.to_str()) == Some("noraway") {
            return Some(path);
        }
    }
    for sub in subdirs {
        if let Some(hit) = find_binary(&sub, depth + 1) {
            return Some(hit);
        }
    }
    None
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|e| format!("Could not read the new program ({e})."))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).map_err(|e| format!("Could not mark the new program as runnable ({e})."))
}

/// Download the release file. On Linux it is unpacked and installed before
/// `UpdaterEvent::Ready` is sent, so the UI only has to quit and start it.
pub fn spawn_download(asset: ReleaseAsset, tx: Sender<UpdaterEvent>) {
    let _ = thread::Builder::new().name("noraway-update-download".to_string()).spawn(move || {
        let result = download_and_prepare(asset, &tx);
        match result {
            Ok(path) => {
                let _ = tx.send(UpdaterEvent::Ready { path });
            }
            Err(e) => {
                let _ = tx.send(UpdaterEvent::Failed(e));
            }
        }
    });
}

fn download_and_prepare(asset: ReleaseAsset, tx: &Sender<UpdaterEvent>) -> Result<PathBuf, String> {
    let dir = update_dir()?;
    let file = dir.join(safe_name(&asset.name));
    download_file(&asset.url, &file, tx)?;

    if cfg!(windows) {
        // The single exe is portable. It runs from the update folder and keeps
        // the same saved settings in %APPDATA%\Noraway.
        return Ok(file);
    }

    #[cfg(target_os = "linux")]
    {
        let extract = dir.join("unpacked");
        let _ = fs::remove_dir_all(&extract);
        fs::create_dir_all(&extract).map_err(|e| format!("Could not make the unpack folder ({e})."))?;
        let status = Command::new("tar")
            .arg("-xzf")
            .arg(&file)
            .arg("-C")
            .arg(&extract)
            .status()
            .map_err(|e| format!("Could not start tar to unpack the update ({e})."))?;
        if !status.success() {
            return Err("The downloaded Linux update could not be unpacked.".to_string());
        }
        let new_bin = find_binary(&extract, 0).ok_or_else(|| "The Linux update file has no noraway program inside.".to_string())?;
        make_executable(&new_bin)?;

        // Try to replace the program that is running now (works when Noraway
        // was unpacked in the home folder). If that folder is read-only (for
        // example /usr/bin from the .deb), install for this user instead.
        if let Ok(current) = std::env::current_exe() {
            let tmp = current.with_file_name(format!(".{}.new", current.file_name().and_then(|n| n.to_str()).unwrap_or("noraway")));
            let copied = fs::copy(&new_bin, &tmp).is_ok();
            if copied && make_executable(&tmp).is_ok() {
                if fs::rename(&tmp, &current).is_ok() {
                    return Ok(current);
                }
            }
            let _ = fs::remove_file(&tmp);
        }

        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| "The HOME folder is not set, so the update cannot be installed.".to_string())?;
        let bin_dir = home.join(".local").join("bin");
        fs::create_dir_all(&bin_dir).map_err(|e| format!("Could not make ~/.local/bin ({e})."))?;
        let dest = bin_dir.join("noraway");
        fs::copy(&new_bin, &dest).map_err(|e| format!("Could not install the new program ({e})."))?;
        make_executable(&dest)?;
        Ok(dest)
    }

    #[cfg(not(target_os = "linux"))]
    {
        Err("Updates are not supported on this system.".to_string())
    }
}

/// Start the downloaded program. The caller quits Noraway after this succeeds.
pub fn launch_restarted(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("The downloaded update file is missing.".to_string());
    }
    Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("The update downloaded, but the system could not start it ({e})."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_version_is_not_empty() {
        assert!(noraway_core::update::parse_version(app_version()).is_some(), "bad version {}", app_version());
    }

    /// Real network check, not run by default. Run with `--ignored`.
    #[test]
    #[ignore]
    fn live_check_reaches_github() {
        let info = fetch_latest_info("0.0.1", current_platform()).expect("GitHub check failed");
        assert!(info.available);
        assert!(info.asset.is_some(), "no asset for this platform");
    }
}
