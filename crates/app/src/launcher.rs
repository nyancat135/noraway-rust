//! Games started through the store that owns them.
//!
//! The Tools tab Quick launch list calls `launch` on a worker thread (never on
//! the window thread). Steam, Epic Games, EA and Ubisoft games are started
//! with the store's own link, so Windows starts the store when it is closed.
//! GOG games start through GOG Galaxy when it is installed (GOG has no start
//! link that works on every PC), else from the game exe. Games added by hand
//! start from their exe file, like a double click.
//!
//! The manifest parsers in this module are pure text functions so their tests
//! run on every system.

use std::path::Path;
use std::process::Command;

use noraway_core::types::{GameInfo, GameLauncher, LauncherKind};

// ---------- manifest parsers ----------

/// The fields Quick launch needs from one Steam `appmanifest_*.acf` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteamManifest {
    pub app_id: String,
    pub name: String,
    pub install_dir: String,
}

/// All values of a key in a Valve data file (one per line: `"key" "value"`).
pub fn vdf_values(text: &str, want: &str) -> Vec<String> {
    let prefix = format!("\"{want}\"");
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix(&prefix) else { continue };
        let rest = rest.trim_start();
        let Some(v) = rest.strip_prefix('"') else { continue };
        let Some(end) = v.find('"') else { continue };
        let raw = &v[..end];
        let val = raw.replace("\\\\", "\\").trim().to_string();
        if !val.is_empty() {
            out.push(val);
        }
    }
    out
}

/// Read the app id, name and install folder from a Steam app manifest.
/// None when the manifest has no name or install folder.
pub fn steam_manifest(text: &str) -> Option<SteamManifest> {
    let name = vdf_values(text, "name").into_iter().next()?;
    let install_dir = vdf_values(text, "installdir").into_iter().next()?;
    let app_id = vdf_values(text, "appid").into_iter().next().unwrap_or_default();
    Some(SteamManifest { app_id, name, install_dir })
}

/// Steam app id from the manifest file name (`appmanifest_730.acf` -> `730`).
pub fn steam_app_id_from_file_name(file_name: &str) -> Option<String> {
    let lower = file_name.to_ascii_lowercase();
    let rest = lower.strip_prefix("appmanifest_")?.strip_suffix(".acf")?;
    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
        Some(rest.to_string())
    } else {
        None
    }
}

/// The fields Quick launch needs from one Epic Games `.item` manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpicManifest {
    pub app_name: String,
    pub display_name: String,
    pub install_location: String,
}

/// Read an Epic Games `.item` manifest (JSON). None when the JSON is bad or
/// has no display name or install folder.
pub fn epic_manifest(text: &str) -> Option<EpicManifest> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let get = |key: &str| value.get(key).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let display_name = get("DisplayName");
    let install_location = get("InstallLocation");
    if display_name.is_empty() || install_location.is_empty() {
        return None;
    }
    Some(EpicManifest { app_name: get("AppName"), display_name, install_location })
}

/// Every `<contentID>` value in an EA `installerdata.xml` file, in file order,
/// without duplicates. EA app uses these ids in its start link.
pub fn ea_content_ids(xml: &str) -> Vec<String> {
    const OPEN: &str = "<contentID>";
    const CLOSE: &str = "</contentID>";
    let mut out: Vec<String> = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let Some(end) = after.find(CLOSE) else { break };
        let id = after[..end].trim();
        let ok = !id.is_empty()
            && id.len() <= 64
            && !id.chars().any(|c| c.is_whitespace())
            && !out.iter().any(|o| o == id);
        if ok {
            out.push(id.to_string());
        }
        rest = &after[end + CLOSE.len()..];
    }
    out
}

// ---------- launching ----------

/// Start one game the way its store does. Returns the store name when a store
/// link was used (`None` for a direct exe start). `Err` text is ready for the
/// toast and names the game and the store when a store link failed.
///
/// Call this on a worker thread, not on the window thread.
pub fn launch(game: &GameInfo) -> Result<Option<&'static str>, String> {
    if let Some(launcher) = &game.launcher {
        let store = launcher.kind.name();
        match launcher.kind {
            // GOG has no start link that works on every PC: start through GOG
            // Galaxy when it is installed, else start the game exe (GOG games
            // have no launcher check).
            LauncherKind::Gog => {
                if let Some(result) = launch_gog(launcher) {
                    return result
                        .map(|()| Some(store))
                        .map_err(|e| format!("Could not start {} through {}: {e}", game.name, store));
                }
            }
            _ => {
                let Some(uri) = launcher.launch_uri() else {
                    return Err(format!(
                        "Could not start {} through {}: the store id is missing. Press Scan again on the Optimizer tab.",
                        game.name, store
                    ));
                };
                return open_uri(&uri)
                    .map(|()| Some(store))
                    .map_err(|e| format!("Could not start {} through {}: {e}", game.name, store));
            }
        }
    }
    launch_exe(game).map(|()| None)
}

/// Start a GOG game through GOG Galaxy. None when Galaxy is not installed, so
/// the caller starts the game exe instead.
#[cfg(windows)]
fn launch_gog(launcher: &GameLauncher) -> Option<Result<(), String>> {
    use std::os::windows::process::CommandExt;

    let id = launcher.id.trim();
    let folder = launcher.folder.trim();
    if id.is_empty() || folder.is_empty() {
        return Some(Err("the GOG game id or install folder is missing.".to_string()));
    }
    let exe = crate::platform::win::installed::galaxy_client_exe()?;
    let mut cmd = Command::new(exe);
    cmd.arg("/command=runGame").arg(format!("/gameId={id}"));
    if folder.contains(' ') {
        cmd.raw_arg(format!("/path=\"{folder}\""));
    } else {
        cmd.arg(format!("/path={folder}"));
    }
    Some(
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("GOG Galaxy did not start the game ({e}).")),
    )
}

#[cfg(not(windows))]
fn launch_gog(_launcher: &GameLauncher) -> Option<Result<(), String>> {
    None
}

/// Start a game from its own exe file, like a double click.
fn launch_exe(game: &GameInfo) -> Result<(), String> {
    let Some(path) = game.launch.as_deref().map(str::trim).filter(|p| !p.is_empty()) else {
        return Err(format!(
            "{} has no known store link or exe file. Press Scan again on the Optimizer tab.",
            game.name
        ));
    };
    let exe = Path::new(path);
    if !exe.is_file() {
        return Err(format!("Could not start {}: the exe file is no longer there.", game.name));
    }
    let mut cmd = Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start {}: {e}.", game.name))
}

/// Open a store link with the Windows shell. The store app starts by itself
/// when it is closed. `NO_UI` stops the shell from showing its own error box
/// over the app (the toast shows the failure); `NOASYNC` makes the call finish
/// before the worker thread exits. Returns a short reason on failure.
#[cfg(windows)]
fn open_uri(uri: &str) -> Result<(), String> {
    use std::mem::size_of;

    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let wide: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();

    // A worker thread has no COM apartment yet. The shell wants an STA thread;
    // a "already initialized" answer is harmless.
    let com_ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = w!("open");
    info.lpFile = PCWSTR(wide.as_ptr());
    info.lpParameters = PCWSTR::null();
    info.lpDirectory = PCWSTR::null();
    info.nShow = SW_SHOWNORMAL.0;

    let ok = unsafe { ShellExecuteExW(&mut info) }.is_ok();
    let last_error = if ok { 0 } else { unsafe { GetLastError().0 } };
    if com_ok {
        unsafe {
            CoUninitialize();
        }
    }
    if ok {
        Ok(())
    } else if last_error == 2 || last_error == 1155 {
        // 2 = not found, 1155 = no app is set up for this kind of link.
        Err(format!(
            "Windows did not find the store link (error {last_error}). Start the store once, then try again."
        ))
    } else {
        Err(format!("Windows could not open the store link (error {last_error})."))
    }
}

#[cfg(not(windows))]
fn open_uri(_uri: &str) -> Result<(), String> {
    Err("store links work on Windows only.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_manifest_reads_app_id_name_and_folder() {
        let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Dota 2\"\n\t\"installdir\"\t\t\"dota 2 beta\"\n}\n";
        let m = steam_manifest(text).expect("manifest");
        assert_eq!(m.app_id, "570");
        assert_eq!(m.name, "Dota 2");
        assert_eq!(m.install_dir, "dota 2 beta");
        assert_eq!(steam_app_id_from_file_name("appmanifest_730.acf").as_deref(), Some("730"));
        assert_eq!(steam_app_id_from_file_name("appmanifest_bad.acf"), None);
        assert_eq!(steam_app_id_from_file_name("appmanifest_.acf"), None);
        assert_eq!(steam_manifest("\"AppState\"\n{\n\t\"name\"\t\t\"No Folder\"\n}\n"), None);
    }

    #[test]
    fn vdf_values_reads_every_matching_value_and_unescapes() {
        let text = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(
            vdf_values(text, "path"),
            vec![r"C:\Program Files (x86)\Steam".to_string(), r"D:\SteamLibrary".to_string()]
        );
        assert!(vdf_values(text, "name").is_empty());
    }

    #[test]
    fn epic_manifest_reads_app_name_and_install_location() {
        let text = r#"{"FormatVersion":0,"AppName":"Fortnite","DisplayName":"Fortnite","InstallLocation":"C:\\Program Files\\Epic Games\\Fortnite","LaunchExecutable":"FortniteLauncher.exe"}"#;
        let m = epic_manifest(text).expect("manifest");
        assert_eq!(m.app_name, "Fortnite");
        assert_eq!(m.display_name, "Fortnite");
        assert_eq!(m.install_location, r"C:\Program Files\Epic Games\Fortnite");
        // A manifest with no AppName still lists the game; the caller then has no store link.
        let no_app = epic_manifest(r#"{"DisplayName":"Some Game","InstallLocation":"D:\\Epic\\Some Game"}"#).unwrap();
        assert_eq!(no_app.app_name, "");
        assert!(epic_manifest("{not json").is_none());
        assert!(epic_manifest(r#"{"AppName":"X"}"#).is_none());
    }

    #[test]
    fn ea_content_ids_are_unique_and_in_order() {
        let xml = "<game>\n<contentIDs>\n<contentID>16425845</contentID>\n<contentID>16425845_oa</contentID>\n<contentID>16425845</contentID>\n</contentIDs>\n<contentID>  </contentID>\n</game>";
        assert_eq!(ea_content_ids(xml), vec!["16425845".to_string(), "16425845_oa".to_string()]);
        assert!(ea_content_ids("<game></game>").is_empty());
        assert!(ea_content_ids("<game><contentID>unclosed</game>").is_empty());
    }
}
