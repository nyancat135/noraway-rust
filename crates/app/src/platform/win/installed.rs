//! Read-only installed-game scan for the optimizer.
//!
//! It reads:
//! * the Steam library folders (the `libraryfolders.vdf` list and each
//!   `appmanifest_*.acf` name and install folder),
//! * the Epic Games Launcher manifests (`*.item` JSON: display name and
//!   install folder),
//! * a few fixed game folders (Roblox, Minecraft, Riot Games),
//! * the Windows "installed apps" list (DisplayName and InstallLocation) so
//!   standalone games that are in the built-in catalog are found too.
//!
//! Nothing is written, changed or deleted. Only names, folders and JSON/VDF
//! text of launcher manifests are read. Game files are never opened.

use std::fs;
use std::path::{Path, PathBuf};

use noraway_core::games::InstalledGame;

/// Scan this PC for installed games. Safe to call at any time (read-only).
pub fn scan() -> Vec<InstalledGame> {
    let mut all: Vec<InstalledGame> = Vec::new();
    all.extend(steam_games());
    all.extend(epic_games());
    all.extend(known_games());
    all.extend(registry_games());
    // Keep the first entry for each name: Steam and Epic win over the app list.
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<InstalledGame> = Vec::new();
    for g in all {
        let key = noraway_core::games::normalize_title(&g.name);
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push(g);
    }
    out
}

// ---------- Steam ----------

fn steam_games() -> Vec<InstalledGame> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for path in [
        reg::read_hkcu(r"Software\Valve\Steam", "SteamPath"),
        reg::read_hklm(r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        reg::read_hklm(r"SOFTWARE\Valve\Steam", "InstallPath"),
    ]
    .into_iter()
    .flatten()
    {
        push_unique(&mut roots, PathBuf::from(path.replace('/', "\\")));
    }
    push_unique(&mut roots, PathBuf::from(r"C:\Program Files (x86)\Steam"));

    let mut libraries: Vec<PathBuf> = Vec::new();
    for root in &roots {
        push_unique(&mut libraries, root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        let Ok(text) = fs::read_to_string(&vdf) else { continue };
        if text.len() > 2_000_000 {
            continue;
        }
        for path in vdf_values(&text, "path") {
            push_unique(&mut libraries, PathBuf::from(path.replace('/', "\\")));
        }
    }

    let mut out = Vec::new();
    let mut manifests: Vec<PathBuf> = Vec::new();
    for lib in &libraries {
        let steamapps = lib.join("steamapps");
        let Ok(rd) = fs::read_dir(&steamapps) else { continue };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("appmanifest_") && name.ends_with(".acf") {
                manifests.push(entry.path());
            }
        }
    }
    for manifest in manifests {
        let Ok(meta) = fs::metadata(&manifest) else { continue };
        if meta.len() > 2_000_000 {
            continue;
        }
        let Ok(text) = fs::read_to_string(&manifest) else { continue };
        let Some(name) = vdf_values(&text, "name").into_iter().next() else { continue };
        let Some(installdir) = vdf_values(&text, "installdir").into_iter().next() else { continue };
        let lower = name.to_lowercase();
        if lower.contains("redistributable")
            || lower.contains("steamworks")
            || lower.contains("proton")
            || lower.contains("steam linux runtime")
            || lower.contains("steamvr")
        {
            continue;
        }
        let Some(steamapps) = manifest.parent() else { continue };
        let folder = steamapps.join("common").join(&installdir);
        if !folder.is_dir() {
            continue;
        }
        out.push(InstalledGame {
            name: name.trim().to_string(),
            folder: folder.display().to_string(),
            source: "Steam".to_string(),
            library: true,
        });
    }
    out
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    let key = path.display().to_string().to_lowercase();
    if !key.is_empty() && !list.iter().any(|p| p.display().to_string().to_lowercase() == key) {
        list.push(path);
    }
}

/// All values of a key in a Valve data file (one per line: `"key" "value"`).
fn vdf_values(text: &str, want: &str) -> Vec<String> {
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

// ---------- Epic Games ----------

fn epic_games() -> Vec<InstalledGame> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        dirs.push(
            PathBuf::from(pd)
                .join("Epic")
                .join("EpicGamesLauncher")
                .join("Data")
                .join("Manifests"),
        );
    }
    let fallback = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if !dirs.iter().any(|d| d.display().to_string().eq_ignore_ascii_case(&fallback.display().to_string())) {
        dirs.push(fallback);
    }
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("item") {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else { continue };
            if meta.len() > 2_000_000 {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
            let name = value.get("DisplayName").and_then(|v| v.as_str()).unwrap_or("").trim();
            let location = value.get("InstallLocation").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() || location.is_empty() {
                continue;
            }
            let lower = name.to_lowercase();
            if lower.contains("unreal engine") || lower.starts_with("ue_") {
                continue;
            }
            if !Path::new(location).is_dir() {
                continue;
            }
            out.push(InstalledGame {
                name: name.to_string(),
                folder: location.to_string(),
                source: "Epic Games".to_string(),
                library: true,
            });
        }
    }
    out
}

// ---------- fixed game folders ----------

fn known_games() -> Vec<InstalledGame> {
    let mut out = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        let roblox = local.join("Roblox");
        if roblox.join("Versions").is_dir() {
            out.push(InstalledGame {
                name: "Roblox".to_string(),
                folder: roblox.display().to_string(),
                source: "This PC".to_string(),
                library: false,
            });
        }
        let bedrock = local
            .join("Packages")
            .join("Microsoft.MinecraftUWP_8wekyb3d8bbwe");
        if bedrock.is_dir() {
            out.push(InstalledGame {
                name: "Minecraft".to_string(),
                folder: bedrock.display().to_string(),
                source: "This PC".to_string(),
                library: false,
            });
        }
    }
    if let Some(roaming) = std::env::var_os("APPDATA") {
        let mc = PathBuf::from(roaming).join(".minecraft");
        if mc.is_dir() {
            out.push(InstalledGame {
                name: "Minecraft".to_string(),
                folder: mc.display().to_string(),
                source: "This PC".to_string(),
                library: false,
            });
        }
    }
    for (name, path) in [
        ("VALORANT", r"C:\Riot Games\VALORANT"),
        ("League of Legends", r"C:\Riot Games\League of Legends"),
    ] {
        if Path::new(path).is_dir() {
            out.push(InstalledGame {
                name: name.to_string(),
                folder: path.to_string(),
                source: "This PC".to_string(),
                library: false,
            });
        }
    }
    out
}

// ---------- Windows installed apps list ----------

fn registry_games() -> Vec<InstalledGame> {
    let mut out = Vec::new();
    let paths: [(&str, bool); 3] = [
        (r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", false),
        (r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", false),
        (r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", true),
    ];
    for (path, hkcu) in paths {
        let subs = if hkcu { reg::hkcu_subkeys(path) } else { reg::hklm_subkeys(path) };
        for sub in subs {
            let full = format!("{path}\\{sub}");
            let name = if hkcu {
                reg::read_hkcu(&full, "DisplayName")
            } else {
                reg::read_hklm(&full, "DisplayName")
            };
            let Some(name) = name else { continue };
            let folder = if hkcu {
                reg::read_hkcu(&full, "InstallLocation")
            } else {
                reg::read_hklm(&full, "InstallLocation")
            }
            .unwrap_or_default();
            out.push(InstalledGame {
                name,
                folder,
                source: "Installed on this PC".to_string(),
                library: false,
            });
        }
    }
    out
}

// ---------- registry helpers (read-only) ----------

mod reg {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW,
        RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::{PCWSTR, PWSTR};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
        let sub = wide(subkey);
        let val = wide(value);
        let mut size: u32 = 0;
        let st = unsafe {
            RegGetValueW(
                root,
                PCWSTR(sub.as_ptr()),
                PCWSTR(val.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        if st.0 != 0 || size == 0 || size > 8192 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize / 2) + 1];
        let mut sz = (buf.len() * 2) as u32;
        let st = unsafe {
            RegGetValueW(
                root,
                PCWSTR(sub.as_ptr()),
                PCWSTR(val.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
                Some(&mut sz),
            )
        };
        if st.0 != 0 {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let text = String::from_utf16_lossy(&buf[..n]).trim().to_string();
        // Un-expanded %VARS% are not useful paths.
        if text.is_empty() || text.contains('%') {
            None
        } else {
            Some(text)
        }
    }

    fn subkeys(root: HKEY, path: &str) -> Vec<String> {
        let sub = wide(path);
        let mut hkey = HKEY::default();
        let st = unsafe { RegOpenKeyExW(root, PCWSTR(sub.as_ptr()), None, KEY_READ, &mut hkey) };
        if st.0 != 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut idx = 0u32;
        loop {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let st = unsafe {
                RegEnumKeyExW(
                    hkey,
                    idx,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if st.0 != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
            idx += 1;
            if idx >= 2500 {
                break;
            }
        }
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        out
    }

    pub fn read_hkcu(subkey: &str, value: &str) -> Option<String> {
        read_string(HKEY_CURRENT_USER, subkey, value)
    }

    pub fn read_hklm(subkey: &str, value: &str) -> Option<String> {
        read_string(HKEY_LOCAL_MACHINE, subkey, value)
    }

    pub fn hkcu_subkeys(path: &str) -> Vec<String> {
        subkeys(HKEY_CURRENT_USER, path)
    }

    pub fn hklm_subkeys(path: &str) -> Vec<String> {
        subkeys(HKEY_LOCAL_MACHINE, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vdf_reads_every_matching_value_and_unescapes() {
        let text = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        let paths = vdf_values(text, "path");
        assert_eq!(paths, vec![r"C:\Program Files (x86)\Steam".to_string(), r"D:\SteamLibrary".to_string()]);
        assert!(vdf_values(text, "name").is_empty());
        let manifest = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Dota 2\"\n\t\"installdir\"\t\t\"dota 2 beta\"\n}\n";
        assert_eq!(vdf_values(manifest, "name"), vec!["Dota 2".to_string()]);
        assert_eq!(vdf_values(manifest, "installdir"), vec!["dota 2 beta".to_string()]);
    }
}
