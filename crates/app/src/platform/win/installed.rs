//! Read-only installed-game scan for the optimizer.
//!
//! It reads:
//! * the Steam library folders (`libraryfolders.vdf` and each
//!   `appmanifest_*.acf`: app id, name and install folder),
//! * the Epic Games Launcher manifests (`*.item` JSON: AppName, display name
//!   and install folder),
//! * the GOG, EA app and Ubisoft Connect install data in the registry
//!   (game name, folder and the id the store link needs),
//! * a few fixed game folders (Roblox, Minecraft, Riot Games),
//! * the Windows "installed apps" list (DisplayName and InstallLocation) so
//!   standalone games that are in the built-in catalog are found too.
//!
//! Nothing is written, changed or deleted. Only names, folders and JSON/VDF/
//! XML text of launcher manifests are read. Game files are never opened.

use std::fs;
use std::path::{Path, PathBuf};

use noraway_core::games::InstalledGame;
use noraway_core::types::{GameLauncher, LauncherKind};

use crate::launcher::{ea_content_ids, epic_manifest, steam_app_id_from_file_name, steam_manifest, vdf_values};

/// Scan this PC for installed games. Safe to call at any time (read-only).
pub fn scan() -> Vec<InstalledGame> {
    let mut all: Vec<InstalledGame> = Vec::new();
    all.extend(steam_games());
    all.extend(epic_games());
    all.extend(gog_games());
    all.extend(ea_games());
    all.extend(ubisoft_games());
    all.extend(known_games());
    all.extend(registry_games());
    // Keep the first entry for each name: store libraries win over the app list.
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
        let Some(meta) = steam_manifest(&text) else { continue };
        let name = meta.name;
        let installdir = meta.install_dir;
        // The app id in the manifest starts the game through Steam. Fall back
        // to the number in the file name when the field is missing.
        let manifest_id = meta.app_id.trim().to_string();
        let app_id = if !manifest_id.is_empty() && manifest_id.bytes().all(|b| b.is_ascii_digit()) {
            manifest_id
        } else {
            let file_name = manifest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            steam_app_id_from_file_name(&file_name).unwrap_or_default()
        };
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
        let folder_text = folder.display().to_string();
        let launcher = if app_id.is_empty() {
            None
        } else {
            Some(GameLauncher {
                kind: LauncherKind::Steam,
                id: app_id,
                folder: folder_text.clone(),
            })
        };
        out.push(InstalledGame {
            name: name.trim().to_string(),
            folder: folder_text,
            source: "Steam".to_string(),
            library: true,
            launcher,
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
            let Some(meta) = epic_manifest(&text) else { continue };
            let name = meta.display_name;
            let location = meta.install_location;
            let lower = name.to_lowercase();
            if lower.contains("unreal engine") || lower.starts_with("ue_") {
                continue;
            }
            if !Path::new(&location).is_dir() {
                continue;
            }
            let app_name = meta.app_name;
            let launcher = if app_name.trim().is_empty() {
                None
            } else {
                Some(GameLauncher {
                    kind: LauncherKind::Epic,
                    id: app_name,
                    folder: location.clone(),
                })
            };
            out.push(InstalledGame {
                name: name.trim().to_string(),
                folder: location,
                source: "Epic Games".to_string(),
                library: true,
                launcher,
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
                launcher: None,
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
                launcher: None,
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
                launcher: None,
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
                launcher: None,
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
                launcher: None,
            });
        }
    }
    out
}

// ---------- GOG, EA app and Ubisoft Connect (registry, read-only) ----------

fn gog_games() -> Vec<InstalledGame> {
    let mut out = Vec::new();
    for root in [r"SOFTWARE\WOW6432Node\GOG.com\Games", r"SOFTWARE\GOG.com\Games"] {
        for sub in reg::hklm_subkeys(root) {
            let full = format!("{root}\\{sub}");
            let Some(name) = reg::read_hklm(&full, "gameName") else { continue };
            let Some(folder) = reg::read_hklm(&full, "path") else { continue };
            let folder = folder.trim().trim_end_matches(['\\', '/']).to_string();
            let id = reg::read_hklm(&full, "gameID").unwrap_or_else(|| sub.clone());
            let dlc = reg::read_hklm(&full, "dependsOn").unwrap_or_default();
            if !dlc.trim().is_empty() {
                continue; // DLC entry: the base game is listed on its own
            }
            if name.trim().is_empty() || !Path::new(&folder).is_dir() {
                continue;
            }
            let id = id.trim().to_string();
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            out.push(InstalledGame {
                name: name.trim().to_string(),
                folder: folder.clone(),
                source: "GOG".to_string(),
                library: true,
                launcher: Some(GameLauncher { kind: LauncherKind::Gog, id, folder }),
            });
        }
    }
    out
}

fn ea_content_ids_for(folder: &str) -> Vec<String> {
    let path = Path::new(folder).join("__Installer").join("installerdata.xml");
    let Ok(meta) = fs::metadata(&path) else { return Vec::new() };
    if meta.len() > 4_000_000 {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(&path) else { return Vec::new() };
    ea_content_ids(&text)
}

fn ea_games() -> Vec<InstalledGame> {
    let mut out = Vec::new();
    for root in [r"SOFTWARE\WOW6432Node\EA Games", r"SOFTWARE\EA Games"] {
        for sub in reg::hklm_subkeys(root) {
            let full = format!("{root}\\{sub}");
            let Some(folder) = reg::read_hklm(&full, "Install Dir") else { continue };
            let folder = folder.trim().trim_end_matches(['\\', '/']).to_string();
            if folder.is_empty() || !Path::new(&folder).is_dir() {
                continue;
            }
            let name = sub.trim().to_string();
            if name.is_empty() {
                continue;
            }
            let lower = name.to_lowercase();
            if lower.contains("shared") || lower.contains("component") {
                continue;
            }
            let ids = ea_content_ids_for(&folder);
            let launcher = if ids.is_empty() {
                None
            } else {
                Some(GameLauncher {
                    kind: LauncherKind::Ea,
                    id: ids.join(","),
                    folder: folder.clone(),
                })
            };
            out.push(InstalledGame {
                name,
                folder,
                source: "EA app".to_string(),
                library: true,
                launcher,
            });
        }
    }
    out
}

fn ubisoft_games() -> Vec<InstalledGame> {
    let mut out = Vec::new();
    for root in [r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs", r"SOFTWARE\Ubisoft\Launcher\Installs"] {
        for sub in reg::hklm_subkeys(root) {
            if sub.is_empty() || !sub.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let full = format!("{root}\\{sub}");
            let Some(folder) = reg::read_hklm(&full, "InstallDir") else { continue };
            let folder = folder.trim().trim_end_matches(['\\', '/']).to_string();
            if folder.is_empty() || !Path::new(&folder).is_dir() {
                continue;
            }
            let uninstall = format!(
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\UPlay Install {sub}"
            );
            let name = reg::read_hklm(&uninstall, "DisplayName")
                .or_else(|| {
                    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\UPlay Install {sub}");
                    reg::read_hklm(&key, "DisplayName")
                })
                .unwrap_or_else(|| {
                    Path::new(&folder)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Ubisoft game")
                        .to_string()
                });
            out.push(InstalledGame {
                name,
                folder: folder.clone(),
                source: "Ubisoft Connect".to_string(),
                library: true,
                launcher: Some(GameLauncher { kind: LauncherKind::Ubisoft, id: sub, folder }),
            });
        }
    }
    out
}

/// Full path of GOG Galaxy's `GalaxyClient.exe` when it is installed.
pub fn galaxy_client_exe() -> Option<String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for key in [r"SOFTWARE\WOW6432Node\GOG.com\GalaxyClient", r"SOFTWARE\GOG.com\GalaxyClient"] {
        let base = reg::read_hklm(key, "path").map(|p| PathBuf::from(p.trim().trim_end_matches(['\\', '/'])));
        if let Some(base) = &base {
            push_unique(&mut candidates, base.join("GalaxyClient.exe"));
            if let Some(exe) = reg::read_hklm(key, "clientExecutable") {
                let p = PathBuf::from(exe.trim());
                push_unique(&mut candidates, if p.is_absolute() { p } else { base.join(p) });
            }
        }
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(root) = std::env::var_os(var) {
            push_unique(&mut candidates, PathBuf::from(root).join("GOG Galaxy").join("GalaxyClient.exe"));
        }
    }
    candidates.into_iter().find(|p| p.is_file()).map(|p| p.display().to_string())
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
    use crate::launcher::{steam_app_id_from_file_name, steam_manifest, vdf_values};

    #[test]
    fn vdf_reads_every_matching_value_and_unescapes() {
        let text = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        let paths = vdf_values(text, "path");
        assert_eq!(paths, vec![r"C:\Program Files (x86)\Steam".to_string(), r"D:\SteamLibrary".to_string()]);
        assert!(vdf_values(text, "name").is_empty());
        let manifest = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Dota 2\"\n\t\"installdir\"\t\t\"dota 2 beta\"\n}\n";
        let meta = steam_manifest(manifest).expect("steam manifest");
        assert_eq!(meta.app_id, "570");
        assert_eq!(meta.name, "Dota 2");
        assert_eq!(meta.install_dir, "dota 2 beta");
        assert_eq!(steam_app_id_from_file_name("appmanifest_730.acf").as_deref(), Some("730"));
    }
}
