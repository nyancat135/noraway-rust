//! In-app update check, download and restart for the PC build.
//!
//! The GitHub release check and the file download run on a background thread.
//! They use the system `curl` (Windows 10/11 and most Linux desktops include
//! it; Linux also falls back to `wget`). The UI receives small events on a
//! channel and shows the real state: checking, update available, up to date, or
//! could not check.
//!
//! On Windows the downloaded exe cannot overwrite the running exe. A small
//! PowerShell helper waits for the old process to exit, copies the new exe over
//! the installed exe and starts it. If the install folder is read-only (for
//! example Program Files), the helper asks Windows for administrator rights.
//! The helper writes `update.log` in the update folder so a failed swap can be
//! read later.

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
    /// The new version is downloaded and ready. The UI starts it and quits.
    Ready { path: PathBuf },
    /// Download, unpack or install failed.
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

/// Last line of a program error, cut to 220 characters. The cut is done on a
/// character boundary so text with non-ASCII letters cannot panic.
fn clean_stderr(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes).trim().to_string();
    let line = text.lines().last().unwrap_or("").trim().to_string();
    if line.chars().count() > 220 {
        let cut: String = line.chars().take(220).collect();
        format!("{cut}…")
    } else {
        line
    }
}

/// Turn a failed HTTP program result into a plain message.
fn http_error(stderr: &[u8], fallback: &str) -> String {
    let raw = clean_stderr(stderr);
    let text = raw.to_ascii_lowercase();
    if text.contains("403") || text.contains("429") || text.contains("rate limit") || text.contains("too many requests") {
        "GitHub refused the request for now (rate limit). Try again later.".to_string()
    } else if text.contains("resolve host")
        || text.contains("could not resolve")
        || text.contains("name or service not known")
        || text.contains("temporary failure")
    {
        "Could not reach GitHub. Check the internet connection.".to_string()
    } else if text.contains("proxy") {
        format!("Could not reach GitHub through the proxy or firewall. ({raw})")
    } else if text.contains("timed out") || text.contains("timeout") {
        "GitHub did not answer in time. Check the internet connection and try again.".to_string()
    } else if text.contains("connection refused") || text.contains("failed to connect") || text.contains("couldn't connect") {
        "Could not connect to GitHub. Check the internet connection or firewall.".to_string()
    } else if text.is_empty() {
        fallback.to_string()
    } else {
        format!("{fallback} ({raw})")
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

/// True when the file starts with the given bytes.
fn file_starts_with(path: &Path, magic: &[u8]) -> bool {
    use std::io::Read;
    let mut head = vec![0u8; magic.len()];
    match fs::File::open(path).and_then(|mut file| file.read_exact(&mut head)) {
        Ok(()) => head == magic,
        Err(_) => false,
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
    let _ = fs::remove_file(&file);
    download_file(&asset.url, &file, tx)?;

    if cfg!(windows) {
        // Check that GitHub really sent a Windows program and not a web page
        // or an empty file with an error message.
        if !file_starts_with(&file, b"MZ") {
            let _ = fs::remove_file(&file);
            return Err("The downloaded file is not a Windows program. Try again, or download the update from GitHub Releases.".to_string());
        }
        // The single exe is portable. It keeps the same saved settings in
        // %APPDATA%\Noraway. `launch_restarted` swaps it in for the old exe.
        return Ok(file);
    }

    #[cfg(target_os = "linux")]
    {
        if !file_starts_with(&file, &[0x1f, 0x8b]) {
            let _ = fs::remove_file(&file);
            return Err("The downloaded file is not a valid Linux update (tar.gz). Try again, or download the update from GitHub Releases.".to_string());
        }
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

/// Quote a value for a PowerShell single-quoted string.
#[cfg_attr(not(windows), allow(dead_code))]
fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// PowerShell helper that waits for the old Noraway process to exit, copies
/// the downloaded exe over the installed exe and starts it. If the copy or
/// start fails, it writes the reason in the log file and tries the downloaded
/// exe directly.
#[cfg_attr(not(windows), allow(dead_code))]
fn build_swap_script(old_pid: u32, new_exe: &Path, target: &Path, log: &Path) -> String {
    let new_exe = ps_quote(&new_exe.to_string_lossy());
    let target = ps_quote(&target.to_string_lossy());
    let log = ps_quote(&log.to_string_lossy());
    [
        "$ErrorActionPreference = 'Stop'".to_string(),
        format!("$oldPid = {old_pid}"),
        format!("$newExe = {new_exe}"),
        format!("$target = {target}"),
        format!("$log = {log}"),
        "function Write-Note([string]$text) {".to_string(),
        "  try { Add-Content -LiteralPath $log -Value ((Get-Date).ToString('s') + ' ' + $text) } catch {}".to_string(),
        "}".to_string(),
        "try {".to_string(),
        "  Write-Note ('Update started. Old process ' + $oldPid + '. New file ' + $newExe + '. Target ' + $target)".to_string(),
        "  $deadline = (Get-Date).AddSeconds(30)".to_string(),
        "  while ((Get-Date) -lt $deadline) {".to_string(),
        "    if (-not (Get-Process -Id $oldPid -ErrorAction SilentlyContinue)) { break }".to_string(),
        "    Start-Sleep -Milliseconds 200".to_string(),
        "  }".to_string(),
        "  $copied = $false".to_string(),
        "  for ($i = 0; $i -lt 40; $i++) {".to_string(),
        "    try {".to_string(),
        "      Copy-Item -LiteralPath $newExe -Destination $target -Force -ErrorAction Stop".to_string(),
        "      $copied = $true".to_string(),
        "      break".to_string(),
        "    } catch {".to_string(),
        "      Start-Sleep -Milliseconds 250".to_string(),
        "    }".to_string(),
        "  }".to_string(),
        "  if (-not $copied) { throw ('Could not replace ' + $target + ' with the downloaded update.') }".to_string(),
        "  Write-Note 'Copied the new program over the old one.'".to_string(),
        "  try { Remove-Item -LiteralPath $newExe -Force -ErrorAction SilentlyContinue } catch {}".to_string(),
        "  Start-Process -FilePath $target".to_string(),
        "  Write-Note 'Started the new version.'".to_string(),
        "} catch {".to_string(),
        "  Write-Note ('Update failed: ' + $_.Exception.Message)".to_string(),
        "  if (Test-Path -LiteralPath $newExe) {".to_string(),
        "    try { Start-Process -FilePath $newExe; Write-Note 'Started the downloaded file instead.' } catch { Write-Note ('Could not start the downloaded file either: ' + $_.Exception.Message) }".to_string(),
        "  }".to_string(),
        "}".to_string(),
    ]
    .join("\n")
}

/// True when this user can create a file in the folder of the installed exe.
#[cfg(windows)]
fn folder_writable(current: &Path) -> bool {
    let Some(dir) = current.parent() else {
        return false;
    };
    let probe = dir.join(".noraway-update-write-test");
    match fs::OpenOptions::new().write(true).create(true).truncate(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Write the swap helper and start it. Writable folders run the helper as the
/// current user. Read-only folders (Program Files) ask for administrator
/// rights through the normal Windows UAC prompt.
#[cfg(windows)]
fn windows_swap_and_restart(new_exe: &Path) -> Result<(), String> {
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    const ERROR_CANCELLED: u32 = 1223;

    let current = std::env::current_exe().map_err(|e| format!("Could not find the running Noraway program ({e})."))?;
    let dir = update_dir()?;
    let script = dir.join("swap.ps1");
    let log = dir.join("update.log");
    let script_text = build_swap_script(std::process::id(), new_exe, &current, &log);
    fs::write(&script, script_text).map_err(|e| format!("Could not write the update helper ({e})."))?;

    if folder_writable(&current) {
        let child = command("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
            .arg(&script)
            .spawn();
        match child {
            Ok(_) => Ok(()),
            Err(e) => Err(format!(
                "Windows could not start the update helper ({e}). The new version is saved at {}. Log: {}.",
                new_exe.display(),
                log.display()
            )),
        }
    } else {
        let folder = current.parent().map(|p| p.display().to_string()).unwrap_or_default();
        let args = format!(
            "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
            script.display()
        );
        let program = wide("powershell.exe");
        let params = wide(&args);
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("runas"),
                PCWSTR(program.as_ptr()),
                PCWSTR(params.as_ptr()),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as isize > 32 {
            Ok(())
        } else {
            let code = unsafe { GetLastError().0 };
            if code == ERROR_CANCELLED {
                Err(format!(
                    "Noraway needs administrator rights to replace the program in {folder}. You cancelled the Windows prompt. The new version is still saved at {}. Press Update now to try again.",
                    new_exe.display()
                ))
            } else {
                Err(format!(
                    "Windows could not open the administrator prompt to replace the program (error {code}). The new version is saved at {}. Log: {}.",
                    new_exe.display(),
                    log.display()
                ))
            }
        }
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Start the downloaded update. On Windows this starts the swap helper, which
/// waits for this process to exit, replaces the installed exe and starts it.
/// The caller quits Noraway only after this succeeds.
pub fn launch_restarted(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("The downloaded update file is missing. Press Update now to download it again.".to_string());
    }
    #[cfg(windows)]
    {
        windows_swap_and_restart(path)
    }
    #[cfg(not(windows))]
    {
        Command::new(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("The update downloaded, but the system could not start it ({e})."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_version_is_not_empty() {
        assert!(noraway_core::update::parse_version(app_version()).is_some(), "bad version {}", app_version());
    }

    #[test]
    fn swap_script_quotes_paths_with_spaces_and_apostrophes() {
        let new_exe = Path::new(r"C:\Users\John O'Brien\AppData\Local\Temp\Noraway\update\Noraway-25-win-x64.exe");
        let target = Path::new(r"C:\Program Files\Noraway\noraway.exe");
        let log = Path::new(r"C:\Users\John O'Brien\AppData\Local\Temp\Noraway\update\update.log");
        let script = build_swap_script(4321, new_exe, target, log);
        assert!(script.contains("$oldPid = 4321"));
        assert!(script.contains(r"$newExe = 'C:\Users\John O''Brien\AppData\Local\Temp\Noraway\update\Noraway-25-win-x64.exe'"));
        assert!(script.contains(r"$target = 'C:\Program Files\Noraway\noraway.exe'"));
        assert!(script.contains("Copy-Item -LiteralPath $newExe -Destination $target -Force"));
        assert!(script.contains("Start-Process -FilePath $target"));
        assert!(script.contains("Get-Process -Id $oldPid"));
        assert!(script.contains("Update failed: "));
    }

    #[test]
    fn http_errors_are_plain_and_name_the_reason() {
        let rate = http_error(b"curl: (22) The requested URL returned error: 403", "fallback");
        assert!(rate.contains("rate limit"), "{rate}");
        let dns = http_error(b"curl: (6) Could not resolve host: api.github.com", "fallback");
        assert!(dns.contains("internet"), "{dns}");
        let proxy = http_error(b"curl: (56) CONNECT tunnel failed, response 407 via proxy", "fallback");
        assert!(proxy.contains("proxy"), "{proxy}");
        let timeout = http_error(b"curl: (28) Operation timed out after 25000 milliseconds", "fallback");
        assert!(timeout.contains("in time"), "{timeout}");
        assert_eq!(http_error(b"", "The update download failed."), "The update download failed.");
        assert!(!rate.to_ascii_lowercase().contains("up to date"));
    }

    #[test]
    fn long_non_ascii_stderr_does_not_panic() {
        let mut bytes = Vec::new();
        for _ in 0..300 {
            bytes.extend_from_slice("é".as_bytes());
        }
        let text = clean_stderr(&bytes);
        assert!(text.ends_with('…'));
        assert!(text.chars().count() <= 221);
    }

    #[test]
    fn magic_check_rejects_wrong_files() {
        let dir = std::env::temp_dir().join(format!("noraway-magic-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("update.exe");
        fs::write(&file, b"<html>rate limit</html>").unwrap();
        assert!(!file_starts_with(&file, b"MZ"));
        fs::write(&file, b"MZ" ).unwrap();
        assert!(file_starts_with(&file, b"MZ"));
        let gz = dir.join("update.tar.gz");
        fs::write(&gz, [0x1f, 0x8b, 0x08, 0x00]).unwrap();
        assert!(file_starts_with(&gz, &[0x1f, 0x8b]));
        let _ = fs::remove_dir_all(&dir);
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
