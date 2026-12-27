//! Cover art for the Optimizer banner.
//!
//! Lookup order for one game (everything is read-only except Noraway's own
//! covers folder):
//! 1. Noraway's own cache (`<state folder>/covers/<key>.img`), so a cover
//!    loads fast and works offline after the first time.
//! 2. Steam's own image cache on this PC (`appcache/librarycache/<appid>/`
//!    and the user's own grid art in `userdata/<id>/config/grid/`), copied
//!    into Noraway's cache.
//! 3. The public Steam image CDN (tall library cover first, then the wide
//!    header), downloaded into Noraway's cache. When the Steam app id is not
//!    known, the public Steam store search looks it up by name first.
//!
//! The Steam app id comes from the built-in list for catalog games, or from
//! Steam's own `appmanifest_<id>.acf` text (name or install folder) for games
//! the installed-game scan added from a Steam library. No game folder is read
//! or listed. Nothing is written outside Noraway's covers folder. When no
//! cover is found the caller shows a title tile instead.
//!
//! Network calls use the system curl (or wget on Linux), like the updater.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};

use noraway_core::covers;
use noraway_core::types::GameInfo;

/// A cover image saved in Noraway's own cache folder.
#[derive(Clone, Debug, PartialEq)]
pub struct CoverArt {
    pub path: PathBuf,
    /// True for a tall cover (600x900, like the Steam library grid); false
    /// for the wide header art (460x215), which is shown letterboxed.
    pub tall: bool,
}

/// What the Optimizer banner knows about one game's cover right now.
#[derive(Clone, Debug, PartialEq)]
pub enum CoverState {
    /// A background lookup is running.
    Loading,
    /// The cover file is on disk and can be shown.
    Ready(CoverArt),
    /// No cover was found (no local art, no network or no name match).
    Missing,
}

/// Noraway's own cover cache folder: `<state folder>/covers`.
pub fn cache_dir() -> PathBuf {
    noraway_core::state::state_dir().join("covers")
}

/// Cached cover already on disk, if any. No network and no Steam read.
pub fn cached_cover(dir: &Path, game_key: &str) -> Option<CoverArt> {
    let tall_path = covers::cache_file(dir, game_key);
    if valid_cover_file(&tall_path) {
        return Some(CoverArt { path: tall_path, tall: true });
    }
    let wide_path = covers::wide_cache_file(dir, game_key);
    if valid_cover_file(&wide_path) {
        return Some(CoverArt { path: wide_path, tall: false });
    }
    None
}

// ---------- Steam folders and manifests (read-only) ----------

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    let key = path.display().to_string().to_lowercase();
    if !key.is_empty() && !list.iter().any(|p| p.display().to_string().to_lowercase() == key) {
        list.push(path);
    }
}

fn native_path(raw: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(raw.replace('/', "\\"))
    } else {
        PathBuf::from(raw)
    }
}

/// Steam install folders on this PC. Windows reads the same registry values
/// the installed-game scan reads; Linux checks the normal Steam folders under
/// $HOME. Only Steam's own folders are returned; no game folder is included.
#[cfg(windows)]
fn steam_roots() -> Vec<PathBuf> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows::core::PCWSTR;

    fn read_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
        let sub: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let val: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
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

    let mut roots: Vec<PathBuf> = Vec::new();
    for path in [
        read_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        read_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        read_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ]
    .into_iter()
    .flatten()
    {
        push_unique(&mut roots, native_path(&path));
    }
    for default in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        let path = PathBuf::from(default);
        if path.is_dir() {
            push_unique(&mut roots, path);
        }
    }
    roots
}

#[cfg(target_os = "linux")]
fn steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        for rel in [
            ".steam/steam",
            ".steam/root",
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ] {
            let path = home.join(rel);
            if path.is_dir() {
                push_unique(&mut roots, path);
            }
        }
    }
    roots
}

#[cfg(not(any(windows, target_os = "linux")))]
fn steam_roots() -> Vec<PathBuf> {
    Vec::new()
}

/// Values of a key in a Valve data file (one per line: `"key" "value"`).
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

/// One Steam library app as its manifest says (read-only text).
struct SteamApp {
    app_id: u32,
    name: String,
    folder: PathBuf,
}

/// Read the Steam `appmanifest_<id>.acf` files from Steam and its library
/// folders: app id, name and install folder only. These are launcher
/// manifest text files; no game folder is listed or read.
fn steam_apps() -> Vec<SteamApp> {
    let mut libraries: Vec<PathBuf> = Vec::new();
    for root in steam_roots() {
        push_unique(&mut libraries, root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        let Ok(meta) = fs::metadata(&vdf) else { continue };
        if meta.len() > 2_000_000 {
            continue;
        }
        let Ok(text) = fs::read_to_string(&vdf) else { continue };
        for path in vdf_values(&text, "path") {
            push_unique(&mut libraries, native_path(&path));
        }
    }
    let mut out = Vec::new();
    for lib in libraries {
        let steamapps = lib.join("steamapps");
        let Ok(rd) = fs::read_dir(&steamapps) else { continue };
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().to_lowercase();
            let Some(app_id) = fname
                .strip_prefix("appmanifest_")
                .and_then(|n| n.strip_suffix(".acf"))
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            let path = entry.path();
            let Ok(meta) = fs::metadata(&path) else { continue };
            if !meta.is_file() || meta.len() > 2_000_000 {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let Some(name) = vdf_values(&text, "name").into_iter().next() else { continue };
            let Some(installdir) = vdf_values(&text, "installdir").into_iter().next() else { continue };
            out.push(SteamApp {
                app_id,
                name,
                folder: steamapps.join("common").join(installdir),
            });
        }
    }
    out
}

/// Steam app id for this game: the built-in id for a catalog game, or the
/// app id from a Steam manifest on this PC whose name or install folder
/// matches a game that was added from the Steam library scan.
fn find_app_id(game: &GameInfo, apps: &[SteamApp]) -> Option<u32> {
    if let Some(id) = covers::catalog_app_id(&game.key) {
        return Some(id);
    }
    let launch = game
        .launch
        .as_deref()
        .map(|p| p.replace('/', "\\").to_lowercase())
        .filter(|p| !p.is_empty());
    for app in apps {
        if covers::same_game_name(&app.name, &game.name) {
            return Some(app.app_id);
        }
        if let Some(launch) = &launch {
            let folder = app.folder.display().to_string().replace('/', "\\").to_lowercase();
            if !folder.is_empty() && launch.starts_with(&folder) {
                return Some(app.app_id);
            }
        }
    }
    None
}

// ---------- lookup ----------

/// Find the cover for one game and keep it in `dir`. Returns None when no
/// cover is found; the caller then shows the title tile. Safe to call from
/// a background thread: it blocks on file and network work only.
pub fn resolve(game: &GameInfo, dir: &Path) -> Option<CoverArt> {
    // 1. Own cache first: fast and offline after the first load.
    if let Some(found) = cached_cover(dir, &game.key) {
        return Some(found);
    }
    if fs::create_dir_all(dir).is_err() {
        return None;
    }

    let apps = steam_apps();
    let mut app_id = find_app_id(game, &apps);

    // 2. Steam's own image cache on this PC.
    if let Some(id) = app_id {
        if let Some(found) = copy_steam_cache(id, dir, &game.key) {
            return Some(found);
        }
    }

    // 3. Public Steam store search by name, only when the app id is unknown.
    //    A game that is not on Steam (Fortnite, Valorant, ...) has no match.
    if app_id.is_none() && game.name.chars().count() >= 2 {
        if let Some(id) = search_app_id(&game.name) {
            app_id = Some(id);
            if let Some(found) = copy_steam_cache(id, dir, &game.key) {
                return Some(found);
            }
        }
    }

    // 4. Public Steam image CDN, tall library cover first, then the header.
    if let Some(id) = app_id {
        for link in covers::cdn_cover_urls(id) {
            if let Some(found) = download_cover(&link.url, link.tall, dir, &game.key) {
                return Some(found);
            }
        }
    }
    None
}

/// Copy a cover Steam already has on this PC into Noraway's cache. Only
/// Steam's cache folders are read (`steam_local_cover_paths`).
fn copy_steam_cache(app_id: u32, dir: &Path, game_key: &str) -> Option<CoverArt> {
    copy_steam_cache_from(&steam_roots(), app_id, dir, game_key)
}

fn copy_steam_cache_from(roots: &[PathBuf], app_id: u32, dir: &Path, game_key: &str) -> Option<CoverArt> {
    for root in roots {
        for (src, tall) in covers::steam_local_cover_paths(root, app_id) {
            let Ok(meta) = fs::metadata(&src) else { continue };
            if !meta.is_file() || meta.len() < 64 || meta.len() > covers::MAX_COVER_BYTES {
                continue;
            }
            let Ok(bytes) = fs::read(&src) else { continue };
            if !covers::is_supported_image(&bytes) {
                continue;
            }
            let dest = cache_dest(dir, game_key, tall);
            if save_cache(&bytes, &dest) {
                return Some(CoverArt { path: dest, tall });
            }
        }
    }
    None
}

fn cache_dest(dir: &Path, game_key: &str, tall: bool) -> PathBuf {
    if tall {
        covers::cache_file(dir, game_key)
    } else {
        covers::wide_cache_file(dir, game_key)
    }
}

/// Write bytes to the cache atomically: temp file first, then rename.
fn save_cache(bytes: &[u8], dest: &Path) -> bool {
    if let Some(parent) = dest.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let tmp = dest.with_extension("part");
    if fs::write(&tmp, bytes).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    if fs::rename(&tmp, dest).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    true
}

/// Download one cover URL into the cache. The file is checked (size and
/// image signature) before it can replace a cached cover.
fn download_cover(url: &str, tall: bool, dir: &Path, game_key: &str) -> Option<CoverArt> {
    let dest = cache_dest(dir, game_key, tall);
    let tmp = dest.with_extension("part");
    let _ = fs::remove_file(&tmp);
    if !fetch_to_file(url, &tmp) {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    if !valid_cover_file(&tmp) {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    if fs::rename(&tmp, &dest).is_err() {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    Some(CoverArt { path: dest, tall })
}

fn user_agent() -> String {
    format!("Noraway/{}", crate::updater::app_version())
}

/// Start curl (or wget) without a console window on Windows.
fn command(program: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

/// Download a URL into `tmp` with the system curl (or wget on Linux), with a
/// short timeout and a size limit. Returns false on any failure.
fn fetch_to_file(url: &str, tmp: &Path) -> bool {
    let ua = user_agent();
    let tmp_arg = tmp.to_string_lossy().to_string();
    let max = covers::MAX_COVER_BYTES.to_string();
    let curl = command("curl")
        .args([
            "-fsSL",
            "--max-time",
            "12",
            "--max-filesize",
            &max,
            "-A",
            &ua,
            "-o",
            &tmp_arg,
            url,
        ])
        .status();
    match curl {
        Ok(status) => return status.success(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return false,
    }
    #[cfg(target_os = "linux")]
    {
        command("wget")
            .args(["-q", "-T", "12", "-O", &tmp_arg, &format!("--user-agent={ua}"), url])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Ask the public Steam store search for the game name and return the app id
/// only when a result name matches. No key and no account.
fn search_app_id(name: &str) -> Option<u32> {
    let body = http_get_text(&covers::store_search_url(name), 8, 400_000)?;
    covers::pick_search_result(&body, name)
}

/// Small text GET with curl (or wget on Linux). None on any failure or when
/// the answer is larger than `max_bytes`.
fn http_get_text(url: &str, timeout_secs: u32, max_bytes: usize) -> Option<String> {
    let ua = user_agent();
    let secs = timeout_secs.to_string();
    let curl = command("curl")
        .args(["-fsSL", "--max-time", &secs, "-A", &ua, url])
        .output();
    match curl {
        Ok(out) => {
            if out.status.success() && out.stdout.len() <= max_bytes {
                return String::from_utf8(out.stdout).ok();
            }
            return None;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return None,
    }
    #[cfg(target_os = "linux")]
    {
        let out = command("wget")
            .args([
                "-q",
                "-O",
                "-",
                &format!("--timeout={timeout_secs}"),
                &format!("--user-agent={ua}"),
                url,
            ])
            .output()
            .ok()?;
        if out.status.success() && out.stdout.len() <= max_bytes {
            return String::from_utf8(out.stdout).ok();
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// True when `path` is a small file that starts like a JPEG, PNG, WebP or
/// GIF picture. A cached HTML error page or an empty file is rejected.
fn valid_cover_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if !meta.is_file() || meta.len() < 64 || meta.len() > covers::MAX_COVER_BYTES {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else { return false };
    let mut head = [0u8; 16];
    let Ok(n) = file.read(&mut head) else { return false };
    covers::is_supported_image(&head[..n])
}

// ---------- state book and lookup queue for covers ----------

/// Most cover lookups that run at the same time. Two workers load the covers
/// on screen first and keep the rest quiet in the background.
const MAX_WORKERS: usize = 2;

/// Waiting cover lookups: games on screen first, then the quiet rest.
#[derive(Default)]
struct Queue {
    high: VecDeque<(GameInfo, String)>,
    low: VecDeque<(GameInfo, String)>,
}

impl Queue {
    fn push(&mut self, game: GameInfo, key: String, visible: bool) {
        if visible {
            self.high.push_back((game, key));
        } else {
            self.low.push_back((game, key));
        }
    }

    /// Visible games always go first; quiet games fill the free slots after.
    fn pop(&mut self) -> Option<(GameInfo, String)> {
        self.high.pop_front().or_else(|| self.low.pop_front())
    }

    fn is_empty(&self) -> bool {
        self.high.is_empty() && self.low.is_empty()
    }
}

struct Book {
    states: BTreeMap<String, CoverState>,
    tx: Sender<(String, Option<CoverArt>)>,
    rx: Receiver<(String, Option<CoverArt>)>,
    queue: Queue,
    queued: BTreeSet<String>,
    workers: usize,
    active_now: BTreeSet<String>,
    restored: BTreeSet<String>,
}

static BOOK: OnceLock<Mutex<Book>> = OnceLock::new();

fn book() -> &'static Mutex<Book> {
    BOOK.get_or_init(|| {
        let (tx, rx) = channel();
        Mutex::new(Book {
            states: BTreeMap::new(),
            tx,
            rx,
            queue: Queue::default(),
            queued: BTreeSet::new(),
            workers: 0,
            active_now: BTreeSet::new(),
            restored: BTreeSet::new(),
        })
    })
}

/// Start workers while there is work and a free slot. Each worker takes the
/// first visible job, else the first quiet job, and exits when the queue is
/// empty so no idle threads stay around.
fn kick(book: &mut Book) {
    while book.workers < MAX_WORKERS && !book.queue.is_empty() {
        let tx = book.tx.clone();
        let spawned = std::thread::Builder::new()
            .name("noraway-cover".to_string())
            .spawn(move || worker_loop(tx))
            .is_ok();
        if !spawned {
            // No worker thread: show title tiles for the waiting games.
            while let Some((_, key)) = book.queue.pop() {
                book.queued.remove(&key);
                book.states.insert(key, CoverState::Missing);
            }
            break;
        }
        book.workers += 1;
    }
}

fn worker_loop(tx: Sender<(String, Option<CoverArt>)>) {
    loop {
        let job = {
            let Ok(mut book) = book().lock() else { break };
            let job = book.queue.pop();
            if job.is_none() {
                book.workers = book.workers.saturating_sub(1);
            }
            job
        };
        let Some((game, key)) = job else { break };
        let found = resolve(&game, &cache_dir());
        let _ = tx.send((key, found));
    }
}

/// Move finished background lookups into the book. True when anything changed.
pub fn drain() -> bool {
    let Ok(mut book) = book().lock() else { return false };
    let mut changed = false;
    while let Ok((key, found)) = book.rx.try_recv() {
        let state = match found {
            Some(art) => CoverState::Ready(art),
            None => CoverState::Missing,
        };
        book.queued.remove(&key);
        book.states.insert(key, state);
        changed = true;
    }
    changed
}

/// Cover state of one game, or None when no lookup was started yet.
pub fn state(state_key: &str) -> Option<CoverState> {
    let book = book().lock().ok()?;
    book.states.get(state_key).cloned()
}

/// Start one background lookup for this game at once (visible priority).
/// True when this call put the game into the queue or marked it loading.
pub fn ensure(game: &GameInfo, state_key: &str) -> bool {
    let Ok(mut book) = book().lock() else { return false };
    if book.states.contains_key(state_key) {
        return false;
    }
    book.states.insert(state_key.to_string(), CoverState::Loading);
    if book.queued.insert(state_key.to_string()) {
        book.queue.push(game.clone(), state_key.to_string(), true);
        kick(&mut book);
    }
    true
}

fn request(game: &GameInfo, state_key: &str, visible: bool) {
    let Ok(mut book) = book().lock() else { return };
    if book.states.contains_key(state_key) || !book.queued.insert(state_key.to_string()) {
        return;
    }
    book.queue.push(game.clone(), state_key.to_string(), visible);
    kick(&mut book);
}

/// Cover state for one tile of the cover grid. A cover already on disk (or
/// already known) is returned at once with no network read. Otherwise the
/// lookup goes into the queue: `visible` tiles (the ones on screen) go first
/// and show "Finding cover…"; the rest wait quietly and return None until
/// the cover is ready.
pub fn grid_state(game: &GameInfo, state_key: &str, visible: bool) -> Option<CoverState> {
    if let Ok(book) = book().lock() {
        if let Some(state) = book.states.get(state_key) {
            return Some(state.clone());
        }
    }
    if let Some(art) = cached_cover(&cache_dir(), state_key) {
        if let Ok(mut book) = book().lock() {
            book.states.insert(state_key.to_string(), CoverState::Ready(art.clone()));
        }
        return Some(CoverState::Ready(art));
    }
    request(game, state_key, visible);
    if visible {
        Some(CoverState::Loading)
    } else {
        None
    }
}

/// True while at least one cover lookup waits in the queue or runs.
pub fn has_pending() -> bool {
    let Ok(book) = book().lock() else { return false };
    !book.queue.is_empty() || book.workers > 0 || !book.queued.is_empty()
}

/// Drop the saved state for one game, so the next lookup starts again.
pub fn forget(state_key: &str) {
    if let Ok(mut book) = book().lock() {
        book.states.remove(state_key);
    }
}

/// Remember the optimizer state of one game as the banner draws it, and say
/// whether the banner should show "Restored": the game was boosting on an
/// earlier draw, its switch is still on, and the boost has ended since.
pub fn note_optimizer(game_key: &str, enabled: bool, active: bool, error: bool) -> bool {
    let Ok(mut book) = book().lock() else { return false };
    let was_active = book.active_now.contains(game_key);
    if active {
        book.active_now.insert(game_key.to_string());
        book.restored.remove(game_key);
    } else {
        book.active_now.remove(game_key);
        if !enabled {
            book.restored.remove(game_key);
        } else if was_active && !error {
            book.restored.insert(game_key.to_string());
        }
    }
    book.restored.contains(game_key)
}

#[cfg(test)]
#[path = "cover_art_tests.rs"]
mod tests;
