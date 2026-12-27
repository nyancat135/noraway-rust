//! Character look art: the built-in pictures and the user's own pictures.
//!
//! Each character look can use its own picture. The chosen file is copied to
//! `<state folder>/character-art/<look-id>.<ext>` (`png`, `jpg` or `webp`) and
//! used from that folder on every screen. Reset removes the copied file, so
//! the built-in art comes back. The file stays after a restart.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Image, ImageFormat};
use noraway_core::theme::ThemeStyle;

pub const DIR_NAME: &str = "character-art";
/// Largest picture the app copies (32 MB).
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const EXTS: [&str; 3] = ["png", "jpg", "webp"];

/// Folder with the user's own character pictures, next to the state file.
pub fn dir() -> PathBuf {
    noraway_core::state::state_dir().join(DIR_NAME)
}

/// Read the picture type from the first bytes. Only PNG, JPG and WebP work.
pub fn sniff(bytes: &[u8]) -> Option<(&'static str, ImageFormat)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some(("png", ImageFormat::Png));
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(("jpg", ImageFormat::Jpeg));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("webp", ImageFormat::Webp));
    }
    None
}

fn path_for(dir: &Path, style: ThemeStyle) -> Option<PathBuf> {
    if !style.is_character_look() {
        return None;
    }
    for ext in EXTS {
        let path = dir.join(format!("{}.{ext}", style.id()));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn read_art(dir: &Path, style: ThemeStyle) -> Option<Arc<Image>> {
    let path = path_for(dir, style)?;
    let bytes = fs::read(path).ok()?;
    let (_, format) = sniff(&bytes)?;
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

fn load_all_in(dir: &Path) -> HashMap<&'static str, Arc<Image>> {
    let mut map = HashMap::new();
    for style in ThemeStyle::ALL.into_iter().filter(|s| s.is_character_look()) {
        if let Some(image) = read_art(dir, style) {
            map.insert(style.id(), image);
        }
    }
    map
}

/// Load every saved user picture once at startup.
pub fn load_all() -> HashMap<&'static str, Arc<Image>> {
    load_all_in(&dir())
}

fn remove_existing(dir: &Path, style: ThemeStyle) -> bool {
    let mut removed = false;
    for ext in ["png", "jpg", "jpeg", "webp"] {
        let path = dir.join(format!("{}.{ext}", style.id()));
        if fs::remove_file(path).is_ok() {
            removed = true;
        }
    }
    removed
}

fn adopt_in(dir: &Path, style: ThemeStyle, source: &Path) -> Result<Arc<Image>, String> {
    if !style.is_character_look() {
        return Err("This style has no character picture.".to_string());
    }
    let meta = fs::metadata(source).map_err(|_| "Could not open that picture.".to_string())?;
    if !meta.is_file() {
        return Err("Choose a picture file.".to_string());
    }
    if meta.len() == 0 {
        return Err("That picture file is empty.".to_string());
    }
    if meta.len() > MAX_BYTES {
        return Err("That picture is too large. Choose one under 32 MB.".to_string());
    }
    let bytes = fs::read(source).map_err(|_| "Could not read that picture.".to_string())?;
    let (ext, format) = sniff(&bytes).ok_or_else(|| "Choose a PNG, JPG or WebP picture.".to_string())?;
    fs::create_dir_all(dir).map_err(|_| "Could not make the picture folder.".to_string())?;
    remove_existing(dir, style);
    let target = dir.join(format!("{}.{ext}", style.id()));
    fs::write(&target, &bytes).map_err(|_| "Could not save that picture.".to_string())?;
    Ok(Arc::new(Image::from_bytes(format, bytes)))
}

/// Copy a chosen picture into the app folder for this look.
pub fn adopt(style: ThemeStyle, source: &Path) -> Result<Arc<Image>, String> {
    adopt_in(&dir(), style, source)
}

fn reset_in(dir: &Path, style: ThemeStyle) -> Result<bool, String> {
    if !style.is_character_look() {
        return Err("This style has no character picture.".to_string());
    }
    Ok(remove_existing(dir, style))
}

/// Remove the user's picture for this look; the built-in art comes back.
pub fn reset(style: ThemeStyle) -> Result<bool, String> {
    reset_in(&dir(), style)
}

/// Windows file dialog with a PNG, JPG and WebP filter.
#[cfg(windows)]
pub fn pick_picture(owner: Option<isize>) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter: Vec<u16> = "Pictures\0*.png;*.jpg;*.jpeg;*.webp\0PNG image\0*.png\0JPEG image\0*.jpg;*.jpeg\0WebP image\0*.webp\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Choose character picture\0".encode_utf16().collect();
    let mut file_buf = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: HWND(owner.unwrap_or(0) as *mut core::ffi::c_void),
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    let picked = unsafe { GetOpenFileNameW(&mut dialog).as_bool() };
    if !picked {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(&file_buf[..len])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("noraway-art-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn sniff_reads_png_jpg_and_webp_only() {
        assert_eq!(sniff(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0]).unwrap().0, "png");
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]).unwrap().0, "jpg");
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBP").unwrap().0, "webp");
        assert!(sniff(b"GIF89a").is_none());
        assert!(sniff(b"not an image").is_none());
        assert!(sniff(&[]).is_none());
    }

    #[test]
    fn adopt_saves_picture_and_reset_removes_it() {
        let dir = temp_dir("adopt");
        let src = dir.join("pick.png");
        let bytes = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
        fs::write(&src, bytes).unwrap();
        let img = adopt_in(&dir, ThemeStyle::OnyxBlade, &src).unwrap();
        assert!(img.bytes.len() == bytes.len());
        assert!(dir.join("onyx-blade.png").is_file());
        assert!(load_all_in(&dir).contains_key("onyx-blade"));
        // A new picture with another format replaces the old file.
        let src2 = dir.join("pick.webp");
        fs::write(&src2, b"RIFF\0\0\0\0WEBPxx").unwrap();
        adopt_in(&dir, ThemeStyle::OnyxBlade, &src2).unwrap();
        assert!(!dir.join("onyx-blade.png").is_file());
        assert!(dir.join("onyx-blade.webp").is_file());
        assert!(reset_in(&dir, ThemeStyle::OnyxBlade).unwrap());
        assert!(!dir.join("onyx-blade.webp").is_file());
        assert!(!load_all_in(&dir).contains_key("onyx-blade"));
        assert!(!reset_in(&dir, ThemeStyle::OnyxBlade).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn adopt_refuses_bad_files_and_plain_styles() {
        let dir = temp_dir("bad");
        let src = dir.join("bad.txt");
        fs::write(&src, b"hello").unwrap();
        let err = adopt_in(&dir, ThemeStyle::PearlBlade, &src).unwrap_err();
        assert!(err.contains("PNG, JPG or WebP"), "{err}");
        let err = adopt_in(&dir, ThemeStyle::Dark, &src).unwrap_err();
        assert!(err.contains("no character picture"), "{err}");
        assert!(reset_in(&dir, ThemeStyle::Dark).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
