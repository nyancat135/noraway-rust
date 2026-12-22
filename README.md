# Noraway — Rust + GPUI edition

A dark, minimal game macro, input-speed, crosshair and game-priority tool for Windows PC players. Free, offline, no license key, no account.

This is the second edition of Noraway. The first edition is Electron + TypeScript: https://github.com/nyancat135/near-input-app (release v1.0.71). This edition keeps the same look, screens and behaviour, and is written in Rust with [GPUI](https://gpui.rs) (the UI framework from Zed). It is one exe and has no helper process.

- **Windows downloads:** see [Releases](https://github.com/nyancat135/noraway-rust/releases) — `Noraway-<run>-win-x64.exe` (portable single exe) and `Noraway-<run>-win-x64.zip`.
- **Source:** https://github.com/nyancat135/noraway-rust

---

## Safety notes — read first

- **Macros in online games can break game rules.** Fortnite and other online games may treat macros as cheating or automation. **Use Noraway at your own risk.** You are responsible for what you do with it.
- **No cheat features.** Noraway does not read game memory, does not inject code or DLLs, does not automate aiming, and does not hide anything from anti-cheat. It only sends keyboard and mouse input with the normal Windows `SendInput` API and reads input with Raw Input.
- **Emergency stop:** press **F10** at any time. It stops every running macro and releases any key or mouse button that is still held. It works even while you are choosing a new trigger key.
- **Master switch:** macros start disabled. Press **Enable macros** on Bindings, Input settings or Mouse. The state is always shown on screen ("Macros disabled" / "Macros enabled").
- **Elevated games:** Windows blocks `SendInput` from a normal app to an app running as administrator. If your game runs as administrator, start Noraway as administrator too.
- **Fortnite optimizer — priority only:** the Optimizer tab changes Windows process priority only. While Fortnite runs it raises the priority of the Fortnite game process and lowers Noraway's own priority, then puts every value back. **Only process priority and Noraway's own priority change. No Fortnite files, config or registry are touched.** Noraway never edits, deletes, moves or adds a file in the Fortnite folder, never changes a Fortnite or Epic config or registry key, and never injects code, hooks the game or reads or writes game memory. Without administrator rights Windows can refuse to raise the priority of the game; the screen then says so plainly. Raising priority can give only a small FPS change and does not fix CPU or GPU limits.
- **Rocket League optimizer — priority and power plan only:** the same Optimizer tab has a second, independent switch for Rocket League. **Only process priority, Noraway's own priority and (if enabled) the Windows power plan change. No Rocket League files, config or registry are touched.** The optional power plan switch is a Windows system power setting: it selects the built-in High performance plan while the game runs and puts your old plan back after. Noraway never edits, deletes, moves or adds a file in the Rocket League folder, never changes a Rocket League, Epic or Steam config or registry key, and never injects code, hooks the game or reads or writes game memory. It does not change any game setting: the Tips card only tells you how to tune Game Mode, V-Sync, FPS cap and display settings yourself. Raising priority can give only a small improvement.
- **Crosshair overlay — ban risk:** a crosshair overlay can break the rules of competitive games and can lead to a ban. Noraway does not promise that the overlay is undetectable, and anti-cheat software may still detect or block it. Noraway only draws a picture in its own transparent window above the screen; it does not touch the game, read memory, hook the game or hide itself from anti-cheat. **Use it at your own risk.**

---

## What Noraway does

| Area | What Noraway does |
| --- | --- |
| Macro engine | Plays sequences of **key press**, **key release**, **mouse button** (left, right, middle, Mouse 4, Mouse 5, wheel up/down), **mouse move**, **pad button** and **delay (ms)**. Every step is scheduled against one start time, so delays do not drift. |
| Real input output | The app calls the Windows **`SendInput`** API (scan-code key events, mouse buttons, wheel, relative moves) to the focused window. |
| Millisecond timing | `timeBeginPeriod(1)` raises the Windows timer period while the Optimize profile is on. |
| Raw Input monitor | A message-only window listens for `WM_INPUT`. It counts one report per device event and shows the live rate, average gap, peak and per-device activity for mouse and keyboard. Injected events from Noraway's own `SendInput` calls are ignored. |
| Device names | Mouse and keyboard names come from the HID device path through SetupAPI / Configuration Manager (`SPDRP_FRIENDLY_NAME`, device description). The active-device list marks the device that sent the last report. |
| Triggers | A preset starts from a keyboard key or a mouse button (left, right, middle, Mouse 4, Mouse 5, wheel up/down). Triggers are global: they work while another window has focus. |
| Playback modes | **Tap** (one run per press), **Hold** (runs while the trigger is held), **Toggle** (press to start, press again to stop). **F10** stops everything and releases held keys. |
| Controller | Xbox / PlayStation / Switch pictures with clickable buttons. Each pad button can map to a keyboard fallback key. The controller binding runs its sequence when the pad button is pressed (XInput pads). |
| Mouse | Mouse picture with assignable buttons, live activity and the detected mouse name. |
| Crosshair | 70 ready-made presets, a full custom editor with a live preview (Game scene / Dark / Bright) and a real overlay window. |
| Optimizer | Fortnite and Rocket League cards with their own switch and saved settings. |
| State | Saved to `%APPDATA%\Noraway\noraway-state.json`. If that file does not exist, the old Electron file `%APPDATA%\NEAR\near-state.json` is read once and then saved under the new name. |

### Noraway speed — what is real and what is a guide

| Setting | Saved | Optimized | Kind | What it means |
| --- | --- | --- | --- | --- |
| Timer resolution | Windows default | 0.5 ms ticks (1 ms period) | APPLIED | `timeBeginPeriod(1)` while Optimize is on. The tick value is read back from `NtQueryTimerResolution`. |
| Input priority | Normal | High | APPLIED | `SetPriorityClass(High)` on the Noraway process. |
| Input filter | 12 ms | 0 ms | APPLIED | The trigger debounce drops a second down event of the same key/button inside this window. |
| Sampling target | requested rate (e.g. 1,000 Hz) | 2,000 Hz | GUIDE | Gauge goal only. No hardware change. |
| Trigger travel | 30 % | 8 % | DEVICE | Mouse firmware setting. Change it in your mouse software. |

**Measured numbers** (not simulated):

- `LIVE/s` — raw input reports in the last 100 ms window, scaled to one second. One report = one device event (mouse reports arrive at the mouse's real report rate while it moves).
- `AVG. GAP` — average time between two consecutive reports, in milliseconds.
- `PEAK/s` — the highest number of reports in any rolling one-second window since start or **Reset stats**.
- `AVG. CHECK INTERVAL` — the last measured average gap between mouse reports.
- `PREVIOUS RATE` — the live rate captured just before you pressed Optimize.
- Xbox and PlayStation rows: Xbox-compatible pads are counted through XInput. PlayStation and Switch pads are not reported as their own family by XInput, so the PlayStation row shows **Offline** unless a tool exposes the pad as an Xbox controller.

### The crosshair overlay is a raw Win32 window

GPUI cannot make a transparent, click-through, no-focus window on Windows. The main window and every screen are GPUI. **Only the crosshair overlay is a small raw Win32 layered window on its own thread** (`crates/app/src/platform/win/overlay.rs`):

- `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST`, no frame, no taskbar button, `SW_SHOWNOACTIVATE`.
- Pixels come from a pure Rust anti-aliased rasteriser (`crates/core/src/crosshair_raster.rs`) and are pushed with `UpdateLayeredWindow`.
- Excluded from screen capture with `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`; falls back to `WDA_MONITOR` (a black box in captures) when Windows refuses.
- Centered on the primary screen. Exclusive fullscreen games can still cover it; use windowed or borderless fullscreen.

### Native Windows code (no helper exe)

All of it is in `crates/app/src/platform/win/` and uses the `windows` crate:

- `rawin.rs` — Raw Input monitor, device list, SetupAPI names.
- `input.rs` — `SendInput` playback.
- `speed.rs` — timer resolution, process priority.
- `overlay.rs` — the crosshair overlay window.
- `optimize.rs` — the game optimizer (priority, threads, I/O and memory priority, power plan, restore, crash recovery).
- `gamepad.rs` — XInput polling (`xinput1_4` → `xinput1_3` → `xinput9_1_0`).

On other operating systems the app compiles with a stub layer that does nothing, so the core logic can be tested on Linux.

---

## Building

Requirements on Windows: Rust stable (MSVC toolchain, Visual Studio Build Tools with the Windows SDK).

```bat
cargo test -p noraway-core
cargo build --release -p noraway
target\release\noraway.exe
```

On Linux (core logic tests only):

```bash
cargo test -p noraway-core
```

The Windows build needs the MSVC toolchain and the Windows SDK; on Linux it runs in GitHub Actions: the workflow [`.github/workflows/build-windows.yml`](.github/workflows/build-windows.yml) runs on every push to `main` and on manual dispatch: sets up Rust stable, runs `cargo test -p noraway-core`, builds `noraway.exe` in release mode, packs `Noraway-<run>-win-x64.exe` and `Noraway-<run>-win-x64.zip`, uploads them as workflow artifacts and publishes a GitHub Release `v0.1.<run number>`.

The build is not code-signed. Windows SmartScreen may show a warning the first time you run it: choose **More info → Run anyway**.

---

## What was checked, and what was not

Checked:

- On Linux: `cargo test -p noraway-core` — unit tests for the data model, macro engine and scheduling, triggers, key map, formatting, crosshair presets/prims/rasteriser, optimizer rules and status builder, state migration and the old NEAR file fallback. All tests pass.
- In GitHub Actions on a Windows runner: `cargo build --release -p noraway` compiles and links the whole Windows app, including every Win32 call, into `noraway.exe` (about 16 MB), and the exe and zip are packed and published. The Linux machine used for this work did not run a Windows-target cross-check: it was too slow there, so the Windows compile result comes from the Windows runner only.

Not checked without a Windows machine:

- Real `SendInput` playback into a focused game or text editor.
- The Raw Input monitor with physical mice and keyboards (real report rates, gaps, peak values), the active-device marking and the SetupAPI device names.
- Timer resolution and process priority changes taking effect.
- XInput controller detection and the controller bindings with a physical pad.
- The crosshair overlay over a real game: click-through, no focus loss, no taskbar button, staying on top, and screen-capture exclusion (`WDA_EXCLUDEFROMCAPTURE` / `WDA_MONITOR`).
- The Fortnite and Rocket League optimizers on real game processes: priority, threads, I/O and memory priority, the High performance power plan switch and restore, the access-denied path without administrator rights, and crash recovery on the next start.
- The look of the GPUI screens on Windows (fonts, layout, animations) — the window was not run here.
- The exe itself: the release build is made by GitHub Actions on a Windows runner, and no one has started it yet.

The release notes list exactly what to check on a Windows PC.

---

## Credits and licences

- **Code, UI and the Rust overlay rasteriser:** made for Noraway (nyancat135), MIT licence. Ported from the Electron edition (https://github.com/nyancat135/near-input-app), which is the reference for the look, the texts and the behaviour.
- **Crosshair presets, custom editor and overlay:** original Noraway work (nyancat135), MIT licence.
- **Controller pictures** (`crates/app/assets/pads/pad-xbox.webp`, `pad-playstation.webp`, `pad-switch.webp`): original illustrations made for Noraway, copied unchanged from `src/assets/` of the Electron edition. They are not third-party photos, and no brand asset or logo file is included.
- **Macro engine, optimizer rules and state format:** ported from the Electron edition's `src/shared/` and `native/noraway-optimizer.c`.
- **Fonts:** the UI uses the system font stack; no font files are bundled.
- **Libraries:** GPUI and gpui_platform (0.3.0), the `windows` crate (0.62), serde, serde_json — each under its own open-source licence, see `Cargo.toml` and `Cargo.lock`.

## License

MIT — see [LICENSE](LICENSE).
