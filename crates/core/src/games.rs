//! Built-in game catalog for the optimizer, common games first, plus the
//! matching rules for running processes and installed-game names.
//!
//! Everything here is data and pure logic. The Windows layer reads installed
//! game lists (Steam, Epic Games and common folders) and passes the names in;
//! this module decides which catalog game they belong to and which process
//! names to watch. No game file is written, and no game process is opened for
//! memory.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use crate::games_catalog::CATALOG;
use crate::types::GameInfo;

/// One installed game as the read-only scan on this PC found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledGame {
    /// Name from the launcher manifest or the Windows app list.
    pub name: String,
    /// Install folder (empty when the source did not give one).
    pub folder: String,
    /// Where it was found: "Steam", "Epic Games", "This PC" or "Installed on this PC".
    pub source: String,
    /// True for a real game library (Steam, Epic): games that are not in the
    /// catalog can be added from here by watching their install folder.
    pub library: bool,
}

/// One game the user added by hand when the scan missed it. The exe is a file
/// name only (lowercase) and the folder is optional. No game file is written;
/// these values only feed the process matching rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ManualGame {
    pub key: String,
    pub name: String,
    pub exe: String,
    pub folder: String,
}

/// One game the optimizer watches: key, name, process names and path rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameRule {
    pub key: String,
    pub name: String,
    pub processes: Vec<String>,
    pub path_hints: Vec<String>,
}

/// One running process as the watcher sees it. `path` is filled in only when
/// a rule needs it (shared exe names such as javaw.exe, or folder rules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
}

/// One known game: its stable key, display name and how to find it.
pub struct GameSpec {
    /// Stable key in the state file (for example "fortnite").
    pub key: &'static str,
    pub name: &'static str,
    /// Process exe names, lowercase, best match first.
    pub processes: &'static [&'static str],
    /// Optional lowercase path fragments. When set, the process path must
    /// contain one of them. Use this when the exe name is shared with other
    /// programs (javaw.exe, hl2.exe).
    pub path_hints: &'static [&'static str],
    /// Lowercase name fragments used to match installed-game names.
    pub aliases: &'static [&'static str],
    /// Common games are shown first on the Optimizer screen.
    pub common: bool,
}

/// Find a catalog game by its key.
pub fn find(key: &str) -> Option<&'static GameSpec> {
    CATALOG.iter().find(|g| g.key == key)
}

/// Display name for a game key. Unknown keys are made readable ("my-game" -> "My Game").
pub fn name_for(key: &str) -> String {
    if let Some(spec) = find(key) {
        return spec.name.to_string();
    }
    let words: Vec<String> = key
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        "Game".to_string()
    } else {
        words.join(" ")
    }
}

/// True for keys that can be stored in the state file.
pub fn valid_key(key: &str) -> bool {
    let k = key.trim();
    !k.is_empty()
        && k.len() <= 64
        && k == key
        && k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && k.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false)
        && k.chars().last().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false)
}

/// Key from a game name: "My Game! 2" -> "my-game-2".
pub fn slug(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 40 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "game".to_string()
    } else {
        out
    }
}

/// Lowercase title with punctuation turned into single spaces.
pub fn normalize_title(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn contains_phrase(hay: &str, needle: &str) -> bool {
    if hay == needle {
        return true;
    }
    hay.starts_with(&format!("{needle} "))
        || hay.ends_with(&format!(" {needle}"))
        || hay.contains(&format!(" {needle} "))
}

fn install_score(spec: &GameSpec, hay: &str) -> u32 {
    let mut best = 0;
    let mut check = |name: &str, base: u32| {
        let n = normalize_title(name);
        if n.is_empty() {
            return;
        }
        let len = n.chars().count() as u32;
        let score = if hay == n {
            base * 2 + len
        } else if len >= 3 && contains_phrase(hay, &n) {
            base + len
        } else {
            0
        };
        if score > best {
            best = score;
        }
    };
    check(spec.name, 1000);
    for alias in spec.aliases {
        check(alias, 1000);
    }
    best
}

/// Match an installed game name (Steam, Epic or Windows app list) to a catalog
/// game. Exact names win over partial names; display names win over folder names.
pub fn match_catalog_install(display_name: &str, folder_name: &str) -> Option<&'static GameSpec> {
    let display = normalize_title(display_name);
    let folder = normalize_title(folder_name);
    let mut best: Option<(u32, &'static GameSpec)> = None;
    for spec in CATALOG {
        let sd = if display.is_empty() { 0 } else { install_score(spec, &display) * 2 };
        let sf = if folder.is_empty() { 0 } else { install_score(spec, &folder) };
        let score = sd.max(sf);
        if score == 0 {
            continue;
        }
        match best {
            Some((b, _)) if score <= b => {}
            _ => best = Some((score, spec)),
        }
    }
    best.map(|(_, s)| s)
}

/// Clean what the user typed for a hand-added game. Returns the name, the
/// lowercase exe name and the folder, or a short error for the screen.
/// A full exe path is split into the file name and (when the folder is empty)
/// its parent folder. "MyGame" becomes "mygame.exe".
pub fn clean_manual_input(name: &str, exe: &str, folder: &str) -> Result<(String, String, String), String> {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let name: String = name.chars().take(48).collect();
    if name.is_empty() {
        return Err("Type the game name first.".to_string());
    }
    let mut exe_in = exe.trim().trim_matches('"').trim().to_string();
    let mut folder_in = folder.trim().trim_matches('"').trim().to_string();
    if let Some(pos) = exe_in.rfind(['\\', '/']) {
        let parent = exe_in[..pos].trim().to_string();
        let base = exe_in[pos + 1..].trim().to_string();
        if folder_in.is_empty() && !parent.is_empty() {
            folder_in = parent;
        }
        exe_in = base;
    }
    let mut exe = exe_in.to_lowercase();
    if exe.is_empty() {
        return Err("Type the game exe name (for example MyGame.exe).".to_string());
    }
    if !exe.ends_with(".exe") {
        if exe.contains('.') {
            return Err("The exe name must end with .exe.".to_string());
        }
        exe.push_str(".exe");
    }
    if exe == ".exe"
        || exe.chars().count() > 100
        || exe
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/' | '\\'))
    {
        return Err("The exe name has characters Windows does not allow.".to_string());
    }
    let folder: String = folder_in
        .replace('/', "\\")
        .trim_end_matches(['\\', '/'])
        .chars()
        .filter(|c| !c.is_control())
        .take(260)
        .collect();
    if folder.ends_with(':') {
        return Err("Type a folder after the drive letter.".to_string());
    }
    Ok((name, exe, folder))
}

/// Key for a hand-added game, unique against `taken`.
pub fn manual_key(name: &str, taken: &[String]) -> String {
    let base = slug(name);
    if !taken.iter().any(|k| k == &base) {
        return base;
    }
    let mut n = 2;
    loop {
        let key = format!("{base}-{n}");
        if !taken.iter().any(|k| k == &key) {
            return key;
        }
        n += 1;
    }
}

/// Clean one hand-added game from the state file. Returns None when the entry
/// is empty or bad. The key is kept when it is valid and still free.
pub fn normalize_manual_game(name: &str, exe: &str, folder: &str, key_hint: &str, taken: &[String]) -> Option<ManualGame> {
    let (name, exe, folder) = clean_manual_input(name, exe, folder).ok()?;
    let key = if valid_key(key_hint) && !taken.iter().any(|k| k == key_hint) {
        key_hint.to_string()
    } else {
        manual_key(&name, taken)
    };
    Some(ManualGame { key, name, exe, folder })
}

/// Catalog game whose name or alias is exactly the given name (ignoring case
/// and punctuation). Used to stop a hand-added copy of a built-in game.
pub fn catalog_has_name(name: &str) -> Option<&'static GameSpec> {
    let want = normalize_title(name);
    if want.is_empty() {
        return None;
    }
    CATALOG
        .iter()
        .find(|g| normalize_title(g.name) == want || g.aliases.iter().any(|a| normalize_title(a) == want))
}

/// The default library: every catalog game, none marked installed.
pub fn catalog_game_infos() -> Vec<GameInfo> {
    CATALOG
        .iter()
        .map(|g| GameInfo {
            key: g.key.to_string(),
            name: g.name.to_string(),
            common: g.common,
            builtin: true,
            manual: false,
            installed: None,
            launch: None,
        })
        .collect()
}

/// Merge the catalog with installed games and games added by hand. Catalog
/// games keep their built-in process rules and get `installed` set when found.
/// Hand-added games come next, with the typed exe and folder as their rule,
/// even when they are not in the catalog and the scan does not find them.
/// Games from a game library (Steam or Epic) that are not in the catalog
/// become extra rules that watch the game folder. Returns the UI list and the
/// watcher rules in the same order.
pub fn build_library(installed: &[InstalledGame], manual: &[ManualGame]) -> (Vec<GameInfo>, Vec<GameRule>) {
    let mut infos: Vec<GameInfo> = catalog_game_infos();
    let mut rules: Vec<GameRule> = CATALOG
        .iter()
        .map(|s| GameRule {
            key: s.key.to_string(),
            name: s.name.to_string(),
            processes: s.processes.iter().map(|p| p.to_string()).collect(),
            path_hints: s.path_hints.iter().map(|h| h.to_string()).collect(),
        })
        .collect();
    let mut used: HashSet<String> = CATALOG.iter().map(|s| s.key.to_string()).collect();
    // Games added by hand always get a card and a rule, scan or no scan.
    for m in manual {
        let name: String = m.name.trim().chars().take(48).collect();
        let exe = m.exe.trim().to_lowercase();
        let folder_raw = m.folder.trim().trim_end_matches(['\\', '/']).to_string();
        let folder = folder_raw.to_lowercase();
        if name.is_empty() || (exe.is_empty() && folder.is_empty()) {
            continue;
        }
        let mut key = if valid_key(&m.key) && !used.contains(&m.key) {
            m.key.clone()
        } else {
            slug(&name)
        };
        if used.contains(&key) {
            let mut n = 2;
            while used.contains(&format!("{key}-{n}")) {
                n += 1;
            }
            key = format!("{key}-{n}");
        }
        used.insert(key.clone());
        infos.push(GameInfo {
            key: key.clone(),
            name: name.clone(),
            common: false,
            builtin: false,
            manual: true,
            installed: None,
            launch: manual_launch(&exe, &folder_raw),
        });
        rules.push(GameRule {
            key,
            name,
            processes: if exe.is_empty() { Vec::new() } else { vec![exe] },
            path_hints: if folder.is_empty() { Vec::new() } else { vec![folder] },
        });
    }
    let mut extras: Vec<(GameInfo, GameRule)> = Vec::new();
    for ig in installed {
        let folder_name = Path::new(ig.folder.trim())
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if let Some(spec) = match_catalog_install(&ig.name, &folder_name) {
            if let Some(info) = infos.iter_mut().find(|i| i.key == spec.key) {
                if info.installed.is_none() {
                    info.installed = Some(ig.source.clone());
                }
                // Find the game exe inside this install folder (read-only) so
                // the Tools tab can start the game with one click.
                if info.launch.is_none() {
                    info.launch = catalog_launch(spec, &ig.folder);
                }
            }
            continue;
        }
        if !ig.library || ig.name.trim().is_empty() {
            continue;
        }
        let folder = ig.folder.trim().trim_end_matches(['\\', '/']);
        if folder.is_empty() || !Path::new(folder).is_dir() {
            continue;
        }
        let mut key = slug(&ig.name);
        if used.contains(&key) {
            let mut n = 2;
            while used.contains(&format!("{key}-{n}")) {
                n += 1;
            }
            key = format!("{key}-{n}");
        }
        used.insert(key.clone());
        let processes = discover_exes(folder);
        let path_hints = vec![folder.to_lowercase()];
        let name: String = ig.name.trim().chars().take(48).collect();
        extras.push((
            GameInfo {
                key: key.clone(),
                name: name.clone(),
                common: false,
                builtin: false,
                manual: false,
                installed: Some(ig.source.clone()),
                launch: discover_launch(folder),
            },
            GameRule {
                key,
                name,
                processes,
                path_hints,
            },
        ));
    }
    extras.sort_by(|a, b| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()));
    for (info, rule) in extras {
        infos.push(info);
        rules.push(rule);
    }
    (infos, rules)
}

/// Folders that never hold the game exe itself.
const SKIP_DIRS: [&str; 11] = [
    "_commonredist",
    "redist",
    "redistributable",
    "easyanticheat",
    "battleye",
    "support",
    "directx",
    "dotnet",
    "vcredist",
    "engine",
    "crashreportclient",
];

/// All game exe files inside an install folder (read-only: file names, paths
/// and sizes only), largest first. Helper exes and files below 200 KB are skipped.
fn find_exes(folder: &str) -> Vec<(u64, String, PathBuf)> {
    let root = Path::new(folder);
    if !root.is_dir() {
        return Vec::new();
    }
    let mut found: Vec<(u64, String, PathBuf)> = Vec::new();
    let mut budget = 4000usize;
    walk_exes(root, 0, &mut found, &mut budget);
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found
}

/// Look for the game exe inside an install folder (read-only, file names and
/// sizes only). Returns up to three lowercase exe names, largest first.
/// Helper exes (launchers, crash handlers, anti-cheat) and files below 200 KB
/// are skipped.
pub fn discover_exes(folder: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, name, _) in find_exes(folder) {
        let lower = name.to_lowercase();
        if out.contains(&lower) {
            continue;
        }
        out.push(lower);
        if out.len() >= 3 {
            break;
        }
    }
    out
}

/// Full path of the most likely game exe in an install folder (the largest
/// non-helper exe). None when the folder has no such exe.
pub fn discover_launch(folder: &str) -> Option<String> {
    find_exes(folder).into_iter().next().map(|(_, _, path)| path.display().to_string())
}

fn walk_exes(dir: &Path, depth: u8, found: &mut Vec<(u64, String, PathBuf)>, budget: &mut usize) {
    if depth > 4 || *budget == 0 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        if ft.is_dir() {
            let lower = name.to_lowercase();
            if SKIP_DIRS.contains(&lower.as_str()) {
                continue;
            }
            walk_exes(&entry.path(), depth + 1, found, budget);
        } else if ft.is_file() {
            let lower = name.to_lowercase();
            if !lower.ends_with(".exe") || is_helper_exe(&lower) {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if size < 200_000 {
                continue;
            }
            found.push((size, name, entry.path()));
        }
    }
}

/// Find the game exe of a catalog game inside its install folder. Only the
/// process exe names of that game are matched; nothing is run or changed.
fn catalog_launch(spec: &GameSpec, folder: &str) -> Option<String> {
    let root = Path::new(folder);
    if !root.is_dir() {
        return None;
    }
    // Minecraft runs on javaw.exe from the Java runtime, not from the game
    // folder, so only the Minecraft exe itself counts here.
    let wanted: Vec<String> = spec
        .processes
        .iter()
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty() && p != "javaw.exe")
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let mut best: Option<(usize, PathBuf)> = None;
    let mut budget = 4000usize;
    walk_named_exe(root, &wanted, 0, 5, &mut best, &mut budget);
    best.map(|(_, path)| path.display().to_string())
}

fn walk_named_exe(
    dir: &Path,
    wanted: &[String],
    depth: u8,
    max_depth: u8,
    best: &mut Option<(usize, PathBuf)>,
    budget: &mut usize,
) {
    if depth > max_depth || *budget == 0 || matches!(best, Some((0, _))) {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        if ft.is_dir() {
            let lower = name.to_lowercase();
            if SKIP_DIRS.contains(&lower.as_str()) {
                continue;
            }
            walk_named_exe(&entry.path(), wanted, depth + 1, max_depth, best, budget);
        } else if ft.is_file() {
            let lower = name.to_lowercase();
            if !lower.ends_with(".exe") || is_helper_exe(&lower) {
                continue;
            }
            if let Some(rank) = wanted.iter().position(|w| *w == lower) {
                let better = match best {
                    Some((r, _)) => rank < *r,
                    None => true,
                };
                if better {
                    *best = Some((rank, entry.path()));
                }
            }
        }
    }
}

/// Exe path of a hand-added game: the typed exe inside the typed folder, or
/// the most likely exe in the folder when only the folder was typed.
fn manual_launch(exe: &str, folder: &str) -> Option<String> {
    if folder.is_empty() || !Path::new(folder).is_dir() {
        return None;
    }
    if !exe.is_empty() {
        // Windows file names are not case sensitive: look for the file in the
        // folder ignoring case, and use the real file name on disk (a typed
        // "mygame.exe" and a saved "MyGame.exe" are the same file).
        if let Ok(rd) = fs::read_dir(folder) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name == exe && entry.path().is_file() {
                    return Some(entry.path().display().to_string());
                }
            }
        }
        let direct = Path::new(folder).join(exe);
        if direct.is_file() {
            return Some(direct.display().to_string());
        }
        return None;
    }
    discover_launch(folder)
}

/// Exe names that are never the game itself when a rule matches a whole folder.
pub fn is_helper_exe(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    const PARTS: [&str; 24] = [
        "launcher",
        "unins",
        "setup",
        "crash",
        "report",
        "eac",
        "easyanticheat",
        "battleye",
        "beservice",
        "redist",
        "vcredist",
        "dxsetup",
        "prereq",
        "install",
        "update",
        "helper",
        "cleanup",
        "touchup",
        "diagnostic",
        "editor",
        "server",
        "dedicated",
        "subprocess",
        "overlay",
    ];
    PARTS.iter().any(|p| n.contains(p))
        || n.starts_with("crash")
        || n.starts_with("unitycrashhandler")
        || n.starts_with("cef")
        || n.ends_with("webengine.exe")
        || n == "steam.exe"
        || n == "steamwebhelper.exe"
        || n == "epicgameslauncher.exe"
        || n.contains("proxy")
}

/// True when a process path is inside (or below) a folder hint.
/// Hints with a path separator are checked at a folder boundary, so
/// "c:\\games\\my game" does not match "c:\\games\\my game 2".
fn path_matches_hint(path_lower: &str, hint: &str) -> bool {
    if hint.contains('\\') || hint.contains('/') {
        let hint = hint.trim_end_matches(['\\', '/']);
        match path_lower.strip_prefix(hint) {
            Some(rest) => rest.is_empty() || rest.starts_with('\\') || rest.starts_with('/'),
            None => false,
        }
    } else {
        path_lower.contains(hint)
    }
}

/// Pick the game process out of a process list for one rule.
/// * `processes`: exe names, best match first. Empty = any process inside the
///   folder in `path_hints` except helper exes.
/// * `path_hints`: optional lowercase path fragments; when set, the process
///   path must contain one of them (shared exe names like javaw.exe).
pub fn match_rule_process(
    processes: &[String],
    path_hints: &[String],
    list: &[ProcessEntry],
) -> Option<ProcessEntry> {
    let names: Vec<String> = processes
        .iter()
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    let hints: Vec<String> = path_hints
        .iter()
        .map(|h| h.trim().to_lowercase())
        .filter(|h| !h.is_empty())
        .collect();
    let mut best: Option<(usize, &ProcessEntry)> = None;
    for p in list {
        let lower = p.name.trim().to_lowercase();
        let rank = if names.is_empty() {
            if hints.is_empty() || is_helper_exe(&lower) {
                continue;
            }
            0
        } else {
            match names.iter().position(|n| *n == lower) {
                Some(r) => r,
                None => continue,
            }
        };
        if !hints.is_empty() {
            let Some(path) = &p.path else { continue };
            let path_lower = path.to_lowercase();
            if !hints.iter().any(|h| path_matches_hint(&path_lower, h)) {
                continue;
            }
        }
        match best {
            Some((best_rank, best_p))
                if rank > best_rank || (rank == best_rank && p.pid >= best_p.pid) => {}
            _ => best = Some((rank, p)),
        }
    }
    best.map(|(_, p)| p.clone())
}

/// Pick the game process for a catalog game (by exe name and path rules only).
pub fn match_game_process(key: &str, list: &[ProcessEntry]) -> Option<ProcessEntry> {
    let spec = find(key)?;
    let processes: Vec<String> = spec.processes.iter().map(|p| p.to_string()).collect();
    let hints: Vec<String> = spec.path_hints.iter().map(|h| h.to_string()).collect();
    match_rule_process(&processes, &hints, list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, name: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            name: name.to_string(),
            path: None,
        }
    }

    fn entry_at(pid: u32, name: &str, path: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            name: name.to_string(),
            path: Some(path.to_string()),
        }
    }

    #[test]
    fn common_games_come_first_and_keys_are_unique() {
        let first: Vec<&str> = CATALOG.iter().filter(|g| g.common).map(|g| g.key).take(7).collect();
        assert_eq!(
            first,
            ["fortnite", "rocket-league", "roblox", "minecraft", "valorant", "cs2", "apex"]
        );
        let mut keys: Vec<&str> = CATALOG.iter().map(|g| g.key).collect();
        keys.sort();
        let before = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), before, "catalog keys must be unique");
        assert!(CATALOG.len() >= 50);
        for g in CATALOG {
            assert!(valid_key(g.key), "bad key {}", g.key);
            assert!(!g.processes.is_empty());
            assert!(!g.name.is_empty());
        }
        // Common games are listed before the other games.
        let last_common = CATALOG.iter().rposition(|g| g.common).unwrap();
        let first_other = CATALOG.iter().position(|g| !g.common).unwrap();
        assert!(last_common < first_other);
    }

    #[test]
    fn finds_the_common_games_by_process_and_path() {
        let list = vec![
            entry(10, "FortniteClient-Win64-Shipping_BE.exe"),
            entry(20, "FortniteClient-Win64-Shipping.exe"),
            entry(30, "FortniteLauncher.exe"),
            entry(40, "EpicGamesLauncher.exe"),
            entry(50, "RobloxPlayerBeta.exe"),
            entry(60, "cs2.exe"),
            entry(70, "RocketLeague.exe"),
            entry(80, "VALORANT-Win64-Shipping.exe"),
            entry(90, "r5apex.exe"),
        ];
        assert_eq!(match_game_process("fortnite", &list).unwrap().pid, 20);
        assert_eq!(match_game_process("rocket-league", &list).unwrap().pid, 70);
        assert_eq!(match_game_process("roblox", &list).unwrap().pid, 50);
        assert_eq!(match_game_process("valorant", &list).unwrap().pid, 80);
        assert_eq!(match_game_process("cs2", &list).unwrap().pid, 60);
        assert_eq!(match_game_process("apex", &list).unwrap().pid, 90);
        // No cross-matching between games.
        assert!(match_game_process("cs2", &[entry(9, "VALORANT.exe")]).is_none());
        assert!(match_game_process("valorant", &[entry(9, "cs2.exe")]).is_none());
        assert!(match_game_process("apex", &[entry(9, "cs2.exe")]).is_none());
        assert!(match_game_process("fortnite", &[entry(9, "r5apex.exe")]).is_none());
    }

    #[test]
    fn minecraft_and_java_only_match_the_right_path() {
        let bedrock = entry_at(1, "Minecraft.Windows.exe", r"C:\Program Files\WindowsApps\Microsoft.MinecraftUWP_1.0\Minecraft.Windows.exe");
        let java = entry_at(2, "javaw.exe", r"C:\Users\Nyan\AppData\Roaming\.minecraft\runtime\bin\javaw.exe");
        let other_java = entry_at(3, "javaw.exe", r"C:\Program Files\OtherApp\javaw.exe");
        assert_eq!(match_game_process("minecraft", &[bedrock.clone()]).unwrap().pid, 1);
        assert_eq!(match_game_process("minecraft", &[java.clone()]).unwrap().pid, 2);
        // Another javaw.exe without a Minecraft folder is not touched.
        assert!(match_game_process("minecraft", &[other_java]).is_none());
        // Without a path, a shared exe name is never guessed.
        assert!(match_game_process("minecraft", &[entry(4, "javaw.exe")]).is_none());
    }

    #[test]
    fn shared_source_engine_name_needs_the_folder() {
        let tf2 = entry_at(1, "hl2.exe", r"C:\Program Files (x86)\Steam\steamapps\common\Team Fortress 2\hl2.exe");
        let other = entry_at(2, "hl2.exe", r"C:\Games\Half-Life 2\hl2.exe");
        assert_eq!(match_game_process("team-fortress-2", &[tf2]).unwrap().pid, 1);
        assert!(match_game_process("team-fortress-2", &[other]).is_none());
    }

    #[test]
    fn a_generic_rule_matches_an_installed_folder_and_skips_helpers() {
        let processes: Vec<String> = Vec::new();
        let hints = vec![r"c:\games\my game".to_string()];
        let list = vec![
            entry_at(1, "MyGameLauncher.exe", r"C:\Games\My Game\MyGameLauncher.exe"),
            entry_at(2, "UnityCrashHandler64.exe", r"C:\Games\My Game\UnityCrashHandler64.exe"),
            entry_at(3, "MyGame.exe", r"C:\Games\My Game\bin\MyGame.exe"),
            entry_at(4, "Other.exe", r"C:\Games\My Game 2\Other.exe"),
        ];
        let hit = match_rule_process(&processes, &hints, &list).unwrap();
        // Helpers are skipped and the folder "My Game 2" is not mistaken for "My Game".
        assert_eq!(hit.pid, 3);
        assert_eq!(hit.name, "MyGame.exe");
        // A process found by folder still matches when the exe is named game.exe.
        let only = vec![entry_at(7, "game.exe", r"C:\Games\My Game\game.exe")];
        assert_eq!(match_rule_process(&processes, &hints, &only).unwrap().pid, 7);
        // A path without the folder is never touched.
        assert!(match_rule_process(&processes, &hints, &[entry_at(8, "MyGame.exe", r"D:\Other\MyGame.exe")]).is_none());
    }

    #[test]
    fn installed_names_match_the_right_catalog_game() {
        let m = |name: &str| match_catalog_install(name, "").map(|s| s.key);
        assert_eq!(m("Fortnite"), Some("fortnite"));
        assert_eq!(m("Rocket League"), Some("rocket-league"));
        assert_eq!(m("Roblox"), Some("roblox"));
        assert_eq!(m("Minecraft"), Some("minecraft"));
        assert_eq!(m("Minecraft Launcher"), Some("minecraft"));
        assert_eq!(m("Minecraft Dungeons"), Some("minecraft-dungeons"));
        assert_eq!(m("VALORANT"), Some("valorant"));
        assert_eq!(m("Counter-Strike 2"), Some("cs2"));
        assert_eq!(m("Counter-Strike: Global Offensive"), Some("csgo"));
        assert_eq!(m("Apex Legends"), Some("apex"));
        assert_eq!(m("Grand Theft Auto V"), Some("gta-5"));
        assert_eq!(m("PUBG: BATTLEGROUNDS"), Some("pubg"));
        assert_eq!(m("EA SPORTS FC™ 25"), Some("ea-sports-fc"));
        assert_eq!(m("The Witcher 3: Wild Hunt"), Some("the-witcher-3"));
        assert_eq!(m("Tom Clancy's Rainbow Six Siege"), Some("rainbow-six-siege"));
        assert_eq!(m("Garry's Mod"), Some("garrys-mod"));
        assert_eq!(m("osu!"), Some("osu"));
        assert_eq!(m("Call of Duty: Modern Warfare II"), Some("call-of-duty"));
        // Folder name works when the display name is generic.
        assert_eq!(match_catalog_install("Game", "Counter-Strike 2").map(|s| s.key), Some("cs2"));
        assert_eq!(m("Totally Unknown Game"), None);
        assert_eq!(m("Trust"), None, "a short alias must not match inside another word");
        assert_eq!(m(""), None);
    }

    #[test]
    fn build_library_marks_installed_games_and_adds_unknown_library_games() {
        let dir = std::env::temp_dir().join(format!("noraway-games-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let game_dir = dir.join("My Indie Game");
        fs::create_dir_all(game_dir.join("bin")).unwrap();
        fs::write(game_dir.join("bin").join("MyIndieGame.exe"), vec![0u8; 300_000]).unwrap();
        fs::write(game_dir.join("MyIndieGameLauncher.exe"), vec![0u8; 400_000]).unwrap();
        fs::write(game_dir.join("UnityCrashHandler64.exe"), vec![0u8; 500_000]).unwrap();
        fs::write(game_dir.join("readme.txt"), b"hi").unwrap();
        let installed = vec![
            InstalledGame { name: "Fortnite".into(), folder: r"C:\Epic\Fortnite".into(), source: "Epic Games".into(), library: true },
            InstalledGame { name: "Counter-Strike 2".into(), folder: r"C:\Steam\Counter-Strike 2".into(), source: "Steam".into(), library: true },
            InstalledGame { name: "My Indie Game".into(), folder: game_dir.display().to_string(), source: "Steam".into(), library: true },
            InstalledGame { name: "Some Tool".into(), folder: r"C:\Tools".into(), source: "Installed on this PC".into(), library: false },
        ];
        let (infos, rules) = build_library(&installed, &[]);
        assert_eq!(infos.len(), CATALOG.len() + 1);
        assert_eq!(rules.len(), infos.len());
        let fort = infos.iter().find(|i| i.key == "fortnite").unwrap();
        assert_eq!(fort.installed.as_deref(), Some("Epic Games"));
        assert!(fort.builtin);
        let cs = infos.iter().find(|i| i.key == "cs2").unwrap();
        assert_eq!(cs.installed.as_deref(), Some("Steam"));
        assert!(infos.iter().find(|i| i.key == "roblox").unwrap().installed.is_none());
        // The unknown Steam game is added with its own key, name and exe.
        let extra = infos.last().unwrap();
        assert_eq!(extra.key, "my-indie-game");
        assert_eq!(extra.name, "My Indie Game");
        assert_eq!(extra.installed.as_deref(), Some("Steam"));
        assert!(!extra.builtin);
        // Its launch path is the largest non-helper exe found in the folder.
        let launch = extra.launch.clone().expect("launch path for the indie game");
        assert!(launch.ends_with("MyIndieGame.exe"), "launch={launch}");
        assert!(!launch.contains("Launcher") && !launch.contains("Crash"));
        // Catalog games with no real folder on this PC have no launch path.
        assert!(infos.iter().find(|i| i.key == "fortnite").unwrap().launch.is_none());
        let rule = rules.iter().find(|r| r.key == "my-indie-game").unwrap();
        assert_eq!(rule.processes[0], "myindiegame.exe");
        assert!(!rule.processes.iter().any(|p| p.contains("launcher") || p.contains("crash")));
        assert_eq!(rule.path_hints, vec![game_dir.display().to_string().to_lowercase()]);
        // A non-library app that is not in the catalog is not added.
        assert!(infos.iter().all(|i| i.name != "Some Tool"));
        // The extra rule finds a running process inside the folder.
        let list = vec![entry_at(5, "MyIndieGame.exe", &format!(r"{}\\bin\\MyIndieGame.exe", game_dir.display()))];
        assert_eq!(match_rule_process(&rule.processes, &rule.path_hints, &list).unwrap().pid, 5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn launch_paths_are_found_for_catalog_and_manual_games() {
        let dir = std::env::temp_dir().join(format!("noraway-launch-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cs = dir.join("Counter-Strike 2");
        fs::create_dir_all(cs.join("game").join("bin").join("win64")).unwrap();
        fs::write(cs.join("game").join("bin").join("win64").join("cs2.exe"), vec![0u8; 400_000]).unwrap();
        fs::write(cs.join("cs2.exe"), vec![0u8; 300_000]).unwrap();
        let manual_dir = dir.join("My Game");
        fs::create_dir_all(&manual_dir).unwrap();
        fs::write(manual_dir.join("MyGame.exe"), vec![0u8; 300_000]).unwrap();
        let folder_only = dir.join("Folder Game");
        fs::create_dir_all(&folder_only).unwrap();
        fs::write(folder_only.join("IndieGame.exe"), vec![0u8; 300_000]).unwrap();
        fs::write(folder_only.join("IndieGameLauncher.exe"), vec![0u8; 500_000]).unwrap();
        let installed = vec![InstalledGame {
            name: "Counter-Strike 2".into(),
            folder: cs.display().to_string(),
            source: "Steam".into(),
            library: true,
        }];
        let manual = vec![
            ManualGame { key: "my-game".into(), name: "My Game".into(), exe: "mygame.exe".into(), folder: manual_dir.display().to_string() },
            ManualGame { key: "folder-game".into(), name: "Folder Game".into(), exe: "".into(), folder: folder_only.display().to_string() },
            ManualGame { key: "gone-game".into(), name: "Gone Game".into(), exe: "gone.exe".into(), folder: dir.join("missing").display().to_string() },
        ];
        let (infos, _) = build_library(&installed, &manual);
        let cs_info = infos.iter().find(|i| i.key == "cs2").unwrap();
        assert_eq!(cs_info.installed.as_deref(), Some("Steam"));
        let cs_launch = cs_info.launch.clone().expect("cs2 launch path");
        assert!(cs_launch.ends_with("cs2.exe"), "cs_launch={cs_launch}");
        assert!(Path::new(&cs_launch).is_file());
        let my = infos.iter().find(|i| i.key == "my-game").unwrap();
        let my_launch = my.launch.clone().expect("manual launch path");
        assert!(my_launch.ends_with("MyGame.exe"), "my_launch={my_launch}");
        let folder = infos.iter().find(|i| i.key == "folder-game").unwrap();
        let folder_launch = folder.launch.clone().expect("folder-only launch path");
        assert!(folder_launch.ends_with("IndieGame.exe"), "folder_launch={folder_launch}");
        let gone = infos.iter().find(|i| i.key == "gone-game").unwrap();
        assert!(gone.launch.is_none());
        // Catalog games with no installed folder have no launch path either.
        assert!(infos.iter().find(|i| i.key == "fortnite").unwrap().launch.is_none());
        assert!(infos.iter().filter(|i| i.key != "cs2").all(|i| i.launch.is_none() || i.manual));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_exes_skips_helpers_and_tiny_files() {
        let dir = std::env::temp_dir().join(format!("noraway-exes-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("game")).unwrap();
        fs::write(dir.join("game").join("BigGame-Win64-Shipping.exe"), vec![0u8; 400_000]).unwrap();
        fs::write(dir.join("game").join("EasyAntiCheat.exe"), vec![0u8; 900_000]).unwrap();
        fs::write(dir.join("game").join("tiny.exe"), vec![0u8; 1000]).unwrap();
        let exes = discover_exes(&dir.display().to_string());
        assert_eq!(exes, vec!["biggame-win64-shipping.exe"]);
        assert!(discover_exes("Z:\\definitely-not-there").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn manual_input_is_cleaned_and_checked() {
        assert_eq!(
            clean_manual_input("  My   Game!  ", "MyGame.exe", " C:/Games/My Game/ ").unwrap(),
            ("My Game!".to_string(), "mygame.exe".to_string(), r"C:\Games\My Game".to_string())
        );
        // A full exe path is split; "MyGame" gets the .exe ending.
        assert_eq!(
            clean_manual_input("My Game", r#""D:\Games\My Game\bin\MyGame""#, "").unwrap(),
            ("My Game".to_string(), "mygame.exe".to_string(), r"D:\Games\My Game\bin".to_string())
        );
        // The folder is optional: the rule then matches by exe name only.
        assert_eq!(
            clean_manual_input("My Game", "MyGame", "").unwrap(),
            ("My Game".to_string(), "mygame.exe".to_string(), "".to_string())
        );
        assert!(clean_manual_input("", "MyGame.exe", "").is_err());
        assert!(clean_manual_input("My Game", "", r"C:\Games").is_err());
        assert!(clean_manual_input("My Game", "MyGame.bin", "").is_err());
        assert!(clean_manual_input("My Game", "bad<name>.exe", "").is_err());
        assert!(clean_manual_input("My Game", "MyGame.exe", r"C:\").is_err());
        assert_eq!(manual_key("My Game", &[]), "my-game");
        assert_eq!(manual_key("My Game", &["my-game".to_string(), "my-game-2".to_string()]), "my-game-3");
        assert_eq!(catalog_has_name("fortnite").map(|g| g.key), Some("fortnite"));
        assert_eq!(catalog_has_name("Counter-Strike 2").map(|g| g.key), Some("cs2"));
        assert!(catalog_has_name("My Indie Game").is_none());
    }

    #[test]
    fn manual_game_gets_a_card_and_a_rule_without_the_scan() {
        let manual = vec![
            ManualGame {
                key: "my-game".into(),
                name: "My Game".into(),
                exe: "MyGame.exe".into(),
                folder: r"C:\Games\My Game".into(),
            },
            // Folder-only rule: no exe typed (for example after a hand edit of the state file).
            ManualGame {
                key: "folder-game".into(),
                name: "Folder Game".into(),
                exe: "".into(),
                folder: r"C:\Games\Folder Game".into(),
            },
            // Empty entry: skipped.
            ManualGame { key: "empty".into(), name: "Empty".into(), exe: "".into(), folder: "".into() },
        ];
        let (infos, rules) = build_library(&[], &manual);
        let auto_profile = vec![InstalledGame {
            name: "Fortnite".into(),
            folder: r"C:\Epic\Fortnite".into(),
            source: "Epic Games".into(),
            library: true,
        }];
        let (infos_with, _) = build_library(&auto_profile, &manual);
        // A manual game never replaces a catalog card.
        assert!(infos_with.iter().any(|i| i.key == "fortnite" && i.builtin));
        assert_eq!(infos.len(), CATALOG.len() + 2);
        assert_eq!(rules.len(), infos.len());
        let info = infos.iter().find(|i| i.key == "my-game").unwrap();
        assert_eq!(info.name, "My Game");
        assert!(!info.builtin && info.manual && info.installed.is_none());
        let rule = rules.iter().find(|r| r.key == "my-game").unwrap();
        assert_eq!(rule.processes, vec!["mygame.exe".to_string()]);
        assert_eq!(rule.path_hints, vec![r"c:\games\my game".to_string()]);
        // The rule finds the process inside the folder only.
        let inside = vec![entry_at(5, "MyGame.exe", r"C:\Games\My Game\bin\MyGame.exe")];
        assert_eq!(match_rule_process(&rule.processes, &rule.path_hints, &inside).unwrap().pid, 5);
        let outside = vec![entry_at(6, "MyGame.exe", r"D:\Other\MyGame.exe")];
        assert!(match_rule_process(&rule.processes, &rule.path_hints, &outside).is_none());
        // A folder-only game matches any real exe inside its folder, not outside.
        let folder_rule = rules.iter().find(|r| r.key == "folder-game").unwrap();
        let list = vec![
            entry_at(7, "Launcher.exe", r"C:\Games\Folder Game\Launcher.exe"),
            entry_at(8, "Game.exe", r"C:\Games\Folder Game\bin\Game.exe"),
            entry_at(9, "Other.exe", r"C:\Games\Folder Game 2\Other.exe"),
        ];
        let hit = match_rule_process(&folder_rule.processes, &folder_rule.path_hints, &list).unwrap();
        assert_eq!(hit.pid, 8);
        // A rule without a folder matches by exe name only.
        let by_name: Vec<String> = Vec::new();
        let hints: Vec<String> = Vec::new();
        let list = vec![entry_at(10, "OtherGame.exe", r"E:\Somewhere\OtherGame.exe")];
        assert_eq!(match_rule_process(&["othergame.exe".to_string()], &hints, &list).unwrap().pid, 10);
        let _ = by_name;
        // A bad stored key is replaced by a free one; keys never collide with the catalog or each other.
        let dupes = vec![
            ManualGame { key: "fortnite".into(), name: "Fortnite".into(), exe: "x.exe".into(), folder: "".into() },
            ManualGame { key: "x".into(), name: "X Game".into(), exe: "x.exe".into(), folder: "".into() },
            ManualGame { key: "x".into(), name: "X Game".into(), exe: "x.exe".into(), folder: "".into() },
        ];
        let (infos, _) = build_library(&[], &dupes);
        let keys: Vec<&str> = infos.iter().map(|i| i.key.as_str()).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len());
        assert!(keys.contains(&"fortnite-2"));
        assert!(keys.contains(&"x"));
        assert!(keys.contains(&"x-game"));
    }

    #[test]
    fn keys_and_names_are_clean() {
        assert!(valid_key("fortnite"));
        assert!(valid_key("my-game-2"));
        assert!(!valid_key(""));
        assert!(!valid_key("Fortnite"));
        assert!(!valid_key("my game"));
        assert!(!valid_key("-bad"));
        assert_eq!(slug("My Game! 2"), "my-game-2");
        assert_eq!(slug("  !!! "), "game");
        assert_eq!(name_for("fortnite"), "Fortnite");
        assert_eq!(name_for("my-cool-game"), "My Cool Game");
        assert!(is_helper_exe("EasyAntiCheat_EOS.exe"));
        assert!(!is_helper_exe("MyGame.exe"));
        assert_eq!(catalog_game_infos().len(), CATALOG.len());
        assert_eq!(catalog_game_infos()[0].key, "fortnite");
    }
}
