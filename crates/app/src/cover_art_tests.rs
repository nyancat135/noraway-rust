use super::*;

fn test_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("noraway-cover-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fake_jpeg(len: usize) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0];
    bytes.resize(len, 0x42);
    bytes
}

fn game(key: &str, name: &str, launch: Option<&str>) -> GameInfo {
    GameInfo {
        key: key.into(),
        name: name.into(),
        common: false,
        builtin: false,
        manual: false,
        installed: None,
        launch: launch.map(|s| s.to_string()),
        launcher: None,
    }
}

#[test]
fn cached_cover_is_found_without_network_or_steam() {
    let dir = test_dir("cache");
    let dest = covers::cache_file(&dir, "cs2");
    fs::write(&dest, fake_jpeg(2000)).unwrap();
    let found = cached_cover(&dir, "cs2").expect("cached cover");
    assert_eq!(found.path, dest);
    assert!(found.tall);
    // A wide header is found when no tall cover is cached.
    let wide = covers::wide_cache_file(&dir, "tf2");
    fs::write(&wide, fake_jpeg(2000)).unwrap();
    let found = cached_cover(&dir, "tf2").expect("wide cached cover");
    assert_eq!(found.path, wide);
    assert!(!found.tall);
    // Unknown games and broken files give None.
    assert!(cached_cover(&dir, "fortnite").is_none());
    fs::write(covers::cache_file(&dir, "broken"), b"<html>404</html>").unwrap();
    assert!(cached_cover(&dir, "broken").is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_cache_writes_a_checked_file_and_leaves_no_temp_file() {
    let dir = test_dir("save");
    let dest = covers::cache_file(&dir, "dota-2");
    assert!(save_cache(&fake_jpeg(1200), &dest));
    assert!(dest.is_file());
    assert!(!dest.with_extension("part").exists());
    assert!(cached_cover(&dir, "dota-2").is_some());
    // A non-image file is rejected by the validator used for downloads.
    let bad = dir.join("bad.part");
    fs::write(&bad, b"<html><body>not a cover</body></html>").unwrap();
    assert!(!valid_cover_file(&bad));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn resolve_uses_a_cached_cover_even_when_offline() {
    let dir = test_dir("resolve");
    let dest = covers::cache_file(&dir, "elden-ring");
    fs::write(&dest, fake_jpeg(2000)).unwrap();
    // A cached cover is returned at once, without Steam or network access.
    let found = resolve(&game("elden-ring", "Elden Ring", None), &dir).expect("cached cover");
    assert_eq!(found.path, dest);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn steam_cache_cover_is_copied_and_the_user_grid_art_wins() {
    let steam = test_dir("steam");
    let dir = test_dir("steamcache");
    let grid = steam
        .join("userdata")
        .join("42")
        .join("config")
        .join("grid");
    let cache = steam.join("appcache").join("librarycache").join("730");
    fs::create_dir_all(&grid).unwrap();
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("library_600x900.jpg"), fake_jpeg(3000)).unwrap();
    let found = copy_steam_cache_from(&[steam.clone()], 730, &dir, "cs2").expect("library cache cover");
    assert!(found.tall);
    assert_eq!(found.path, covers::cache_file(&dir, "cs2"));
    assert!(found.path.is_file());
    // The user's own grid art wins over the library cache.
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    png.resize(2000, 7);
    fs::write(grid.join("730p.png"), png).unwrap();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let found = copy_steam_cache_from(&[steam.clone()], 730, &dir, "cs2").expect("grid art cover");
    assert!(found.tall && found.path.is_file());
    // A different app id has nothing to copy, so nothing is written.
    assert!(copy_steam_cache_from(&[steam.clone()], 570, &dir, "dota-2").is_none());
    assert!(!covers::cache_file(&dir, "dota-2").exists());
    let _ = fs::remove_dir_all(&steam);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn steam_manifests_give_the_app_id_by_name_or_install_folder() {
    let steam = test_dir("manifests");
    let steamapps = steam.join("steamapps");
    fs::create_dir_all(&steamapps).unwrap();
    fs::write(
        steamapps.join("appmanifest_424242.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"424242\"\n\t\"name\"\t\t\"My Indie Game\"\n\t\"installdir\"\t\t\"My Indie Game\"\n}\n",
    )
    .unwrap();
    fs::write(steamapps.join("libraryfolders.vdf"), "\"libraryfolders\"\n{\n}\n").unwrap();
    // Point the scanner at the test Steam folder through HOME-independent code:
    // steam_apps() reads steam_roots(), so test the manifest text pieces here.
    let text = fs::read_to_string(steamapps.join("appmanifest_424242.acf")).unwrap();
    assert_eq!(vdf_values(&text, "name"), vec!["My Indie Game".to_string()]);
    assert_eq!(vdf_values(&text, "installdir"), vec!["My Indie Game".to_string()]);
    let app = SteamApp {
        app_id: 424242,
        name: "My Indie Game".into(),
        folder: steamapps.join("common").join("My Indie Game"),
    };
    let by_name = game("my-indie-game", "My Indie Game", None);
    assert_eq!(find_app_id(&by_name, std::slice::from_ref(&app)), Some(424242));
    let folder_launch = steamapps
        .join("common")
        .join("My Indie Game")
        .join("bin")
        .join("MyIndieGame.exe");
    let by_folder = game("renamed-key", "Something Else", Some(&folder_launch.display().to_string()));
    assert_eq!(find_app_id(&by_folder, std::slice::from_ref(&app)), Some(424242));
    // Catalog games use their built-in id and never need a manifest.
    let cs2 = game("cs2", "Counter-Strike 2", None);
    assert_eq!(find_app_id(&cs2, &[]), Some(730));
    // A hand-added game with no manifest match has no app id.
    let unknown = game("my-other-game", "My Other Game", None);
    assert_eq!(find_app_id(&unknown, &[]), None);
    let _ = fs::remove_dir_all(&steam);
}

#[test]
fn banner_restored_state_follows_the_optimizer_phase() {
    let key = "test-restored-game";
    // First draw: watching, never boosted.
    assert!(!note_optimizer(key, true, false, false));
    // Game starts: boosting.
    assert!(!note_optimizer(key, true, true, false));
    // Game closes while the switch is on: restored.
    assert!(note_optimizer(key, true, false, false));
    // Still restored on the next draw.
    assert!(note_optimizer(key, true, false, false));
    // Switch goes off: Off, not restored.
    assert!(!note_optimizer(key, false, false, false));
    // Back on, then active again: boosting, not restored.
    assert!(!note_optimizer(key, true, false, false));
    assert!(!note_optimizer(key, true, true, false));
    // A boost that ends in an error or needs admin is not "Restored".
    assert!(!note_optimizer(key, true, false, true));
}

#[test]
fn queue_loads_visible_covers_before_quiet_ones() {
    let mut q = Queue::default();
    q.push(game("quiet-a", "Quiet A", None), "quiet-a".into(), false);
    q.push(game("quiet-b", "Quiet B", None), "quiet-b".into(), false);
    q.push(game("visible-a", "Visible A", None), "visible-a".into(), true);
    q.push(game("visible-b", "Visible B", None), "visible-b".into(), true);
    assert_eq!(q.pop().unwrap().1, "visible-a");
    assert_eq!(q.pop().unwrap().1, "visible-b");
    assert_eq!(q.pop().unwrap().1, "quiet-a");
    assert_eq!(q.pop().unwrap().1, "quiet-b");
    assert!(q.pop().is_none());
}

/// Live network check (run with `--ignored`): the public Steam CDN and
/// store search answer, and a game that is not on Steam finds nothing.
#[test]
#[ignore]
fn live_cover_lookup_uses_the_steam_cdn_and_store_search() {
    let dir = test_dir("live");
    let cs2 = game("cs2", "Counter-Strike 2", None);
    let found = resolve(&cs2, &dir).expect("CS2 cover from the public Steam CDN");
    assert!(found.tall && found.path.is_file());
    assert_eq!(cached_cover(&dir, "cs2"), Some(found));

    // Unknown app id: the name is looked up in the public Steam store search.
    let cyberpunk = game("cyberpunk-2077", "Cyberpunk 2077", None);
    let found = resolve(&cyberpunk, &dir).expect("Cyberpunk 2077 cover via store search");
    assert!(found.tall && found.path.is_file());

    // A game that is not on Steam gets no cover (the title tile is shown).
    let fortnite = game("fortnite", "Fortnite", None);
    assert!(resolve(&fortnite, &dir).is_none());
    let _ = fs::remove_dir_all(&dir);
}
