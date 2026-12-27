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
        InstalledGame { name: "Fortnite".into(), folder: r"C:\Epic\Fortnite".into(), source: "Epic Games".into(), library: true, launcher: None },
        InstalledGame { name: "Counter-Strike 2".into(), folder: r"C:\Steam\Counter-Strike 2".into(), source: "Steam".into(), library: true, launcher: None },
        InstalledGame { name: "My Indie Game".into(), folder: game_dir.display().to_string(), source: "Steam".into(), library: true, launcher: None },
        InstalledGame { name: "Some Tool".into(), folder: r"C:\Tools".into(), source: "Installed on this PC".into(), library: false, launcher: None },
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
fn build_library_keeps_the_store_owner_for_catalog_and_extra_games() {
    use crate::types::LauncherKind;

    let dir = std::env::temp_dir().join(format!("noraway-launcher-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let game_dir = dir.join("Store Game");
    fs::create_dir_all(&game_dir).unwrap();
    fs::write(game_dir.join("StoreGame.exe"), vec![0u8; 300_000]).unwrap();
    let manual_dir = dir.join("My Game");
    fs::create_dir_all(&manual_dir).unwrap();
    fs::write(manual_dir.join("MyGame.exe"), vec![0u8; 300_000]).unwrap();
    let installed = vec![
        InstalledGame {
            name: "Fortnite".into(),
            folder: r"C:\Epic\Fortnite".into(),
            source: "Epic Games".into(),
            library: true,
            launcher: Some(GameLauncher {
                kind: LauncherKind::Epic,
                id: "Fortnite".into(),
                folder: r"C:\Epic\Fortnite".into(),
            }),
        },
        InstalledGame {
            name: "Counter-Strike 2".into(),
            folder: r"C:\Steam\Counter-Strike 2".into(),
            source: "Steam".into(),
            library: true,
            launcher: Some(GameLauncher { kind: LauncherKind::Steam, id: "730".into(), folder: String::new() }),
        },
        InstalledGame {
            name: "Store Game".into(),
            folder: game_dir.display().to_string(),
            source: "GOG".into(),
            library: true,
            launcher: Some(GameLauncher { kind: LauncherKind::Gog, id: "123456".into(), folder: String::new() }),
        },
    ];
    let manual = vec![ManualGame {
        key: "my-game".into(),
        name: "My Game".into(),
        exe: "mygame.exe".into(),
        folder: manual_dir.display().to_string(),
    }];
    let (infos, _) = build_library(&installed, &manual);
    let fort = infos.iter().find(|i| i.key == "fortnite").unwrap();
    assert_eq!(fort.launcher.as_ref().unwrap().kind, LauncherKind::Epic);
    assert_eq!(fort.launcher.as_ref().unwrap().id, "Fortnite");
    assert_eq!(fort.launcher.as_ref().unwrap().folder, r"C:\Epic\Fortnite");
    let cs = infos.iter().find(|i| i.key == "cs2").unwrap();
    assert_eq!(cs.launcher.as_ref().unwrap().kind, LauncherKind::Steam);
    assert_eq!(cs.launcher.as_ref().unwrap().id, "730");
    // An empty install folder in the scan is filled from the game folder.
    assert_eq!(cs.launcher.as_ref().unwrap().folder, r"C:\Steam\Counter-Strike 2");
    let extra = infos.iter().find(|i| i.key == "store-game").unwrap();
    assert_eq!(extra.launcher.as_ref().unwrap().kind, LauncherKind::Gog);
    assert_eq!(extra.launcher.as_ref().unwrap().folder, game_dir.display().to_string());
    // Hand-added games keep their exe path and have no store link.
    let my = infos.iter().find(|i| i.key == "my-game").unwrap();
    assert!(my.launcher.is_none());
    assert!(my.launch.is_some());
    // Catalog games that were not found have no store owner.
    assert!(infos.iter().find(|i| i.key == "roblox").unwrap().launcher.is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn store_links_use_each_store_format() {
    use crate::types::LauncherKind;

    let launcher = |kind: LauncherKind, id: &str| GameLauncher { kind, id: id.into(), folder: String::new() };
    assert_eq!(launcher(LauncherKind::Steam, "730").launch_uri().as_deref(), Some("steam://rungameid/730"));
    assert_eq!(
        launcher(LauncherKind::Epic, "Fortnite").launch_uri().as_deref(),
        Some("com.epicgames.launcher://apps/Fortnite?action=launch&silent=true")
    );
    assert_eq!(
        launcher(LauncherKind::Ea, "16425845,16425845_oa").launch_uri().as_deref(),
        Some("origin2://game/launch?offerIds=16425845,16425845_oa")
    );
    assert_eq!(launcher(LauncherKind::Ubisoft, "635").launch_uri().as_deref(), Some("uplay://launch/635/0"));
    // GOG Galaxy has no start link; the launcher starts it with arguments.
    assert_eq!(launcher(LauncherKind::Gog, "123456").launch_uri(), None);
    // Bad or empty ids give no link, so the toast can name the store.
    assert_eq!(launcher(LauncherKind::Steam, "abc").launch_uri(), None);
    assert_eq!(launcher(LauncherKind::Steam, "").launch_uri(), None);
    assert_eq!(launcher(LauncherKind::Ubisoft, "63 5").launch_uri(), None);
    assert_eq!(launcher(LauncherKind::Ea, "12, ").launch_uri().as_deref(), Some("origin2://game/launch?offerIds=12"));
    assert_eq!(launcher(LauncherKind::Ea, "12;bad").launch_uri(), None);
    assert_eq!(
        launcher(LauncherKind::Epic, "My Game").launch_uri().as_deref(),
        Some("com.epicgames.launcher://apps/My%20Game?action=launch&silent=true")
    );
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
        launcher: None,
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
        launcher: None,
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
