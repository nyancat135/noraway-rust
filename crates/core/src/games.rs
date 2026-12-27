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
use crate::types::{GameInfo, GameLauncher};

/// One installed game as the read-only scan on this PC found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledGame {
    /// Name from the launcher manifest or the Windows app list.
    pub name: String,
    /// Install folder (empty when the source did not give one).
    pub folder: String,
    /// Where it was found: "Steam", "Epic Games", "This PC" or "Installed on this PC".
    pub source: String,
    /// True for a real game library (Steam, Epic, GOG, EA, Ubisoft): games
    /// that are not in the catalog can be added from here by watching their
    /// install folder.
    pub library: bool,
    /// Store that owns the game, with its store id. None for standalone games.
    pub launcher: Option<GameLauncher>,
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
            launcher: None,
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
            launcher: None,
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
        // Store owner for the Tools tab Quick launch list. The install folder
        // fills in when the scan did not give one.
        let launcher = ig.launcher.as_ref().map(|l| {
            let mut l = l.clone();
            if l.folder.trim().is_empty() {
                l.folder = ig.folder.clone();
            }
            l
        });
        if let Some(spec) = match_catalog_install(&ig.name, &folder_name) {
            if let Some(info) = infos.iter_mut().find(|i| i.key == spec.key) {
                if info.installed.is_none() {
                    info.installed = Some(ig.source.clone());
                }
                if info.launcher.is_none() {
                    info.launcher = launcher;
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
                launcher,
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
#[path = "games_tests.rs"]
mod tests;
