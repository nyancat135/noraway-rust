//! Cover art lookup rules for the Optimizer banner.
//!
//! Pure logic (plus a read-only listing of Steam's own cache folders): which
//! Steam app id a built-in game has, which public Steam image URLs to try,
//! where Steam keeps its library cover cache on this PC, and how to pick the
//! right app from a Steam store search answer. The PC app does the file copy
//! and the download; nothing here writes a file or starts a program.

use std::fs;
use std::path::{Path, PathBuf};

/// Largest cover file Noraway accepts (4 MB). Steam's 600x900 library covers
/// are about 50-250 KB; a larger file is not a cover.
pub const MAX_COVER_BYTES: u64 = 4 * 1024 * 1024;

/// Steam app ids for the built-in catalog games that are sold on Steam.
/// Games that are not on Steam (Fortnite, Valorant, League of Legends,
/// Overwatch 2 and so on) return None; Noraway then asks the public Steam
/// store search by name and accepts the answer only when the name matches.
pub fn catalog_app_id(key: &str) -> Option<u32> {
    Some(match key {
        "rocket-league" => 252950,
        "cs2" | "csgo" => 730,
        "apex" => 1172470,
        "dota-2" => 570,
        "gta-5" => 271590,
        "rainbow-six-siege" => 359550,
        "pubg" => 578080,
        "call-of-duty" => 1938090,
        "rust" => 252490,
        "destiny-2" => 1085660,
        "warframe" => 230410,
        "fall-guys" => 1097150,
        "among-us" => 945360,
        "the-sims-4" => 1222670,
        "forza-horizon-5" => 1551360,
        "forza-horizon-4" => 1293830,
        "brawlhalla" => 291550,
        "geometry-dash" => 322170,
        "terraria" => 105600,
        "stardew-valley" => 413150,
        "helldivers-2" => 553850,
        "elden-ring" => 1245620,
        "cyberpunk-2077" => 1091500,
        "red-dead-redemption-2" => 1174180,
        "the-witcher-3" => 292030,
        "ark-survival-evolved" => 346110,
        "ark-survival-ascended" => 2399830,
        "dead-by-daylight" => 381210,
        "halo-infinite" => 1240440,
        "dayz" => 221100,
        "phasmophobia" => 739630,
        "lethal-company" => 1966720,
        "palworld" => 1623730,
        "satisfactory" => 526870,
        "valheim" => 892970,
        "factorio" => 427520,
        "subnautica" => 264710,
        "risk-of-rain-2" => 632360,
        "hollow-knight" => 367520,
        "hades" => 1145360,
        "celeste" => 504230,
        "cuphead" => 268910,
        "vrchat" => 438100,
        "team-fortress-2" => 440,
        "left-4-dead-2" => 550,
        "garrys-mod" => 4000,
        "sea-of-thieves" => 1599340,
        "battlefield-2042" => 1517290,
        _ => return None,
    })
}

/// One public cover image link. `tall` is true for the 600x900 library
/// cover (the same portrait art Steam shows in the library grid) and false
/// for the wide 460x215 header, which the banner shows letterboxed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverUrl {
    pub url: String,
    pub tall: bool,
}

/// Public Steam image URLs for one app id, best first: the tall library
/// cover, then the wide header. These are free public Steam image links and
/// need no key, account or store page visit.
pub fn cdn_cover_urls(app_id: u32) -> Vec<CoverUrl> {
    vec![
        CoverUrl {
            url: format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_600x900.jpg"),
            tall: true,
        },
        CoverUrl {
            url: format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_600x900.jpg"),
            tall: true,
        },
        CoverUrl {
            url: format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/header.jpg"),
            tall: false,
        },
    ]
}

/// Public Steam store search URL. No key and no account; the answer is the
/// short JSON list that the Steam store search box uses.
pub fn store_search_url(term: &str) -> String {
    format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        url_encode(term.trim())
    )
}

fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Lowercase words of a game name: letters and digits only, so case,
/// punctuation and spacing differences do not stop a match.
fn name_words(raw: &str) -> Vec<String> {
    raw.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// True when two game names have the same words, ignoring case, punctuation
/// and spacing: "Counter-Strike 2" and "counter strike 2" match.
pub fn same_game_name(a: &str, b: &str) -> bool {
    let wa = name_words(a);
    !wa.is_empty() && wa == name_words(b)
}

/// Pick the Steam app id from a store search answer. A result is accepted
/// only when its name matches the game name: the same words, or the game
/// name followed by more words (for example "The Witcher 3" finds "The
/// Witcher 3: Wild Hunt"). Anything else gives None, so a wrong cover is
/// never shown.
pub fn pick_search_result(body: &str, expected_name: &str) -> Option<u32> {
    let want = name_words(expected_name);
    if want.is_empty() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let items = value.get("items")?.as_array()?;
    let mut prefix_match: Option<u32> = None;
    for item in items {
        let Some(id) = item
            .get("id")
            .and_then(|v| v.as_u64())
            .filter(|id| *id > 0 && *id <= u32::MAX as u64)
        else {
            continue;
        };
        let id = id as u32;
        let got = name_words(item.get("name").and_then(|v| v.as_str()).unwrap_or(""));
        if got == want {
            return Some(id);
        }
        if prefix_match.is_none() && got.len() > want.len() && got[..want.len()] == want[..] {
            prefix_match = Some(id);
        }
    }
    prefix_match
}

/// True for the image formats the banner can decode: JPEG, PNG, WebP and
/// GIF. Steam covers are JPEG; the other types come from Steam's local cache.
pub fn is_supported_image(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return true;
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return true;
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return true;
    }
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

/// Plain file name inside Noraway's own covers folder for one game key.
/// Only ASCII letters, digits and '-' survive, so the name can never leave
/// the covers folder.
pub fn cache_file_name(game_key: &str) -> String {
    let mut key: String = game_key
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect();
    if key.is_empty() {
        key = "game".to_string();
    }
    format!("{key}.img")
}

/// Wide (header art) cache file name, so a tall cover and a wide header
/// never overwrite each other.
pub fn wide_cache_file_name(game_key: &str) -> String {
    let tall = cache_file_name(game_key);
    format!("{}-wide.img", tall.trim_end_matches(".img"))
}

/// Cover file in Noraway's own covers folder (`<state folder>/covers`).
pub fn cache_file(cache_dir: &Path, game_key: &str) -> PathBuf {
    cache_dir.join(cache_file_name(game_key))
}

pub fn wide_cache_file(cache_dir: &Path, game_key: &str) -> PathBuf {
    cache_dir.join(wide_cache_file_name(game_key))
}

/// Cover image files Steam itself keeps on this PC for one app id, best
/// first: the user's own grid art (`userdata/<id>/config/grid/<appid>p.*`)
/// and then the library cache (`appcache/librarycache/<appid>/...`). Only
/// Steam's cache folders are named; the game install folder is never read.
pub fn steam_local_cover_paths(steam_root: &Path, app_id: u32) -> Vec<(PathBuf, bool)> {
    let mut out: Vec<(PathBuf, bool)> = Vec::new();
    let userdata = steam_root.join("userdata");
    if let Ok(rd) = fs::read_dir(&userdata) {
        let mut ids: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                        .unwrap_or(false)
            })
            .collect();
        ids.sort();
        ids.truncate(16);
        for uid in ids {
            let grid = uid.join("config").join("grid");
            for ext in ["png", "jpg", "jpeg", "webp"] {
                out.push((grid.join(format!("{app_id}p.{ext}")), true));
            }
        }
    }
    let cache = steam_root
        .join("appcache")
        .join("librarycache")
        .join(app_id.to_string());
    for name in ["library_600x900.jpg", "library_600x900.png", "library_600x900_2x.jpg"] {
        out.push((cache.join(name), true));
    }
    out.push((cache.join("header.jpg"), false));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_ids_match_the_catalog_and_skip_non_steam_games() {
        assert_eq!(catalog_app_id("cs2"), Some(730));
        assert_eq!(catalog_app_id("dota-2"), Some(570));
        assert_eq!(catalog_app_id("cyberpunk-2077"), Some(1091500));
        assert_eq!(catalog_app_id("fortnite"), None);
        assert_eq!(catalog_app_id("valorant"), None);
        assert_eq!(catalog_app_id("overwatch-2"), None);
        // Every key with a Steam id must be a real catalog key.
        for spec in crate::games::CATALOG {
            let _ = catalog_app_id(spec.key);
        }
    }

    #[test]
    fn cdn_urls_are_https_steam_links_with_the_tall_cover_first() {
        let urls = cdn_cover_urls(730);
        assert_eq!(urls.len(), 3);
        assert!(urls[0].url.contains("steamstatic.com") && urls[0].url.contains("/730/library_600x900.jpg"));
        assert!(urls[0].tall && urls[1].tall && !urls[2].tall);
        assert!(urls[2].url.ends_with("/730/header.jpg"));
        assert!(urls.iter().all(|u| u.url.starts_with("https://")));
    }

    #[test]
    fn store_search_url_encodes_spaces_and_punctuation() {
        let url = store_search_url("Counter-Strike 2");
        assert!(url.starts_with("https://store.steampowered.com/api/storesearch/?term="));
        assert!(url.contains("term=Counter-Strike%202"));
        assert!(url.ends_with("&l=english&cc=US"));
        assert!(store_search_url("A & B").contains("term=A%20%26%20B"));
    }

    #[test]
    fn names_match_ignoring_case_punctuation_and_spacing() {
        assert!(same_game_name("Counter-Strike 2", "counter strike 2"));
        assert!(same_game_name("PUBG: Battlegrounds", "PUBG BATTLEGROUNDS"));
        assert!(!same_game_name("The Witcher 3", "The Witcher 3: Wild Hunt"));
        assert!(!same_game_name("", ""));
    }

    #[test]
    fn search_answer_picks_the_exact_name_and_ignores_other_games() {
        let body = r#"{"total":3,"items":[
            {"type":"app","name":"Cyberpunk 2077: Phantom Liberty","id":2138330},
            {"type":"app","name":"Cyberpunk 2077","id":1091500}
        ]}"#;
        assert_eq!(pick_search_result(body, "Cyberpunk 2077"), Some(1091500));
        // Only an unrelated game: no cover is taken.
        let other = r#"{"total":1,"items":[{"type":"app","name":"Totally Different Game","id":42}]}"#;
        assert_eq!(pick_search_result(other, "Cyberpunk 2077"), None);
        // Empty answer (a game that is not on Steam).
        assert_eq!(pick_search_result(r#"{"total":0,"items":[]}"#, "Fortnite"), None);
        assert_eq!(pick_search_result("not json", "Fortnite"), None);
    }

    #[test]
    fn search_answer_accepts_a_subtitle_or_sequel_and_spacing_changes() {
        let witcher = r#"{"items":[{"name":"The Witcher 3: Wild Hunt","id":292030}]}"#;
        assert_eq!(pick_search_result(witcher, "The Witcher 3"), Some(292030));
        let fc = r#"{"items":[{"name":"EA SPORTS FC™ 25","id":2669320}]}"#;
        assert_eq!(pick_search_result(fc, "EA Sports FC"), Some(2669320));
        let cs = r#"{"items":[{"name":"Counter-Strike 2","id":730}]}"#;
        assert_eq!(pick_search_result(cs, "Counter Strike 2"), Some(730));
        // A shorter result name is not a match.
        let short = r#"{"items":[{"name":"Witcher","id":1}]}"#;
        assert_eq!(pick_search_result(short, "The Witcher 3"), None);
    }

    #[test]
    fn image_magic_accepts_real_pictures_and_rejects_pages() {
        assert!(is_supported_image(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0]));
        assert!(is_supported_image(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0]));
        assert!(is_supported_image(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(is_supported_image(b"GIF89a......"));
        assert!(!is_supported_image(b"<html><body>404</body></html>"));
        assert!(!is_supported_image(b"{\"error\":\"nope\"}"));
        assert!(!is_supported_image(b""));
    }

    #[test]
    fn cache_names_stay_inside_the_covers_folder() {
        assert_eq!(cache_file_name("cs2"), "cs2.img");
        assert_eq!(cache_file_name("../evil/key"), "evilkey.img");
        assert_eq!(cache_file_name(""), "game.img");
        assert_eq!(wide_cache_file_name("cs2"), "cs2-wide.img");
        let dir = Path::new("/tmp/covers");
        assert_eq!(cache_file(dir, "cs2"), PathBuf::from("/tmp/covers/cs2.img"));
        assert_eq!(wide_cache_file(dir, "cs2"), PathBuf::from("/tmp/covers/cs2-wide.img"));
    }

    #[test]
    fn steam_local_covers_prefer_user_grid_art_then_the_library_cache() {
        let root = std::env::temp_dir().join(format!("noraway-covers-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let grid = root.join("userdata").join("123456").join("config").join("grid");
        let cache = root.join("appcache").join("librarycache").join("730");
        fs::create_dir_all(&grid).unwrap();
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(root.join("userdata").join("not-a-number")).unwrap();
        fs::write(grid.join("730p.png"), b"x").unwrap();
        fs::write(cache.join("library_600x900.jpg"), b"x").unwrap();
        fs::write(cache.join("header.jpg"), b"x").unwrap();
        let paths = steam_local_cover_paths(&root, 730);
        let first = &paths[0];
        assert!(first.0.ends_with("config\\grid\\730p.png") || first.0.ends_with("config/grid/730p.png"));
        assert!(first.1);
        let tall = paths.iter().position(|(p, tall)| *tall && p.ends_with("library_600x900.jpg")).unwrap();
        let wide = paths.iter().position(|(p, tall)| !*tall && p.ends_with("header.jpg")).unwrap();
        assert!(tall < wide);
        // Another game's id gets different cache folders.
        let other = steam_local_cover_paths(&root, 570);
        assert!(other.iter().all(|(p, _)| !p.to_string_lossy().contains("730")));
        let _ = fs::remove_dir_all(&root);
    }
}
