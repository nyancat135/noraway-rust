# Noraway — Rust + GPUI edition

A dark, minimal game macro, input-speed, crosshair and game-priority tool for Windows PC players, plus a Linux desktop build and an Android phone app. Free, offline, no license key, no account.

This is the second edition of Noraway. The first edition is Electron + TypeScript: https://github.com/nyancat135/near-input-app (release v1.0.71). This edition keeps the same look, screens and behaviour, and is written in Rust with [GPUI](https://gpui.rs) (the UI framework from Zed). It is one exe and has no helper process.

- **Downloads:** see [Releases](https://github.com/nyancat135/noraway-rust/releases).
  - Windows: `Noraway-<run>-win-x64.exe` (portable single exe) and `Noraway-<run>-win-x64.zip`.
  - Linux: `Noraway-<run>-linux-x64.tar.gz` and `noraway_0.2.<run>_amd64.deb`.
  - Android: `Noraway-android-debug.apk` (Android 8.0 or newer, debug-signed).
- **Source:** https://github.com/nyancat135/noraway-rust

| Platform | State |
| --- | --- |
| Windows 10/11 x64 | Full build. All features. |
| Linux x64 (Wayland or X11) | Full desktop build. Macros work through a uinput virtual keyboard/mouse. Crosshair overlay is preview-only on Linux. Optimizer changes only Noraway's own process priority. |
| Android 8.0+ | Phone app. Crosshair presets, custom editor and overlay over other apps are real. Macros are PC only (an Android app cannot send keys to other apps). |

---

## Safety notes — read first

- **Macros in online games can break game rules.** Fortnite and other online games may treat macros as cheating or automation. **Use Noraway at your own risk.** You are responsible for what you do with it.
- **No cheat features.** Noraway does not read game memory, does not inject code or DLLs, does not automate aiming, and does not hide anything from anti-cheat. It only sends keyboard and mouse input with the normal Windows `SendInput` API and reads input with Raw Input.
- **Emergency stop:** press **F10** at any time. It stops every running macro and releases any key or mouse button that is still held. It works even while you are choosing a new trigger key.
- **Master switch:** macros start disabled. Press **Enable macros** on Bindings, Input settings or Mouse. The state is always shown on screen ("Macros disabled" / "Macros enabled").
- **Elevated games and optimizer:** Windows blocks `SendInput` from a normal app to an app running as administrator, and can refuse priority changes without admin rights. Use **Allow admin** in Noraway; it opens the normal Windows UAC question and restarts Noraway with admin rights. If you cancel, Noraway keeps running normally and the Optimizer screen says that changes need admin rights.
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
| Crosshair | 70 ready-made presets, a full custom editor with a live preview (Game scene / Dark / Bright), a real overlay window and a share code that works on the PC and the phone. |
| Optimizer | Fortnite, Rocket League, Valorant, CS2 and Apex Legends cards with their own switch and saved settings. Priority-only: process priority, Noraway's own priority and (Rocket League, optional) the Windows power plan. No game files, config or registry are touched. |
| UI style | 15 built-in colour styles plus Custom (six colour values), on the Theme tab (phone: Settings → UI colour style). Saved in the state file. |
| Animations | Page slide and fade, logo entrance, switch slide and toast pill. A switch on the Theme tab turns them off; GPUI also respects reduced motion. |
| In-app updates | Checks GitHub Releases (`nyancat135/noraway-rust`) by the saved schedule (**Automatic update checks: On launch / Weekly / Off**, default On launch); Check for updates runs it at any time. A newer release shows an update banner, a header button, and an update panel on the start screen and Theme tab. **Update now** downloads the file for the system, checks it is the right file type, replaces the installed program and starts the new version. On Windows a small PowerShell helper waits for the old copy to exit, copies the new exe over the installed exe and starts it; a read-only folder such as Program Files opens the normal Windows admin question. Errors stay visible in the app and the helper writes `%TEMP%\Noraway\update\update.log`. On Linux the tar.gz is unpacked and replaces the running program, or installs to `~/.local/bin/noraway` if the folder is read-only. A failed check says it could not check and shows the reason; it never says "up to date". Phone: downloads the APK, checks it is an APK, and opens Android's install screen; the versionCode goes up with every release so Android accepts the update. |
| Profiles | Theme tab → **Profiles**: save the current macros, controller bindings, crosshair and optimizer switches under a name (for example Fortnite or Rocket League), then press **Load** to switch that whole setup with one click. Saving with an existing name replaces that profile. Delete removes one profile. Saved in the state file. |
| Backup file | Theme tab → **Backup file**: **Export backup** writes macros, sequences, controller bindings, crosshair, UI colour style and optimizer settings to one `.json` file through the normal save window. **Import backup** reads that file back through the normal open window. A failed import says why and leaves your settings alone. The player name, profiles and tray settings do not change. |
| Tray and start-up (Windows) | A Noraway icon sits in the tray area next to the clock while the app runs. Left click opens the window; right click gives **Open Noraway** and **Exit Noraway**. Theme tab switches: **Close to tray** (the close button hides the window and macros keep running), **Start minimized**, and **Start with Windows** (adds or removes one `Noraway` value in `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`; no game files or game settings are touched). |
| Administrator question (Windows) | When Noraway is not elevated, the header shows ALLOW ADMIN and the start screen, Optimizer tab and Theme tab show **Allow admin (Windows prompt)** / **Cancel**. Allow opens the normal UAC prompt; after approval Noraway restarts elevated and shows ADMIN. Cancel, or cancelling UAC, keeps the normal app running and says plainly that optimizer changes need admin rights. |
| Custom toggle key | Bindings → **Toggle macros key**: choose F1–F9, F11 or F12 (or Off). One press turns macros on and off. **F10 always stops all macros** and stays the emergency stop. The chosen key does not run a macro trigger. Saved in the state file. |
| Macro recorder | Bindings → **Record macro** writes down your key and mouse button presses (and wheel turns) with the real gaps between them. No random or "human-like" delays. Stop with the Record button, F10 or the 6-second limit (80 steps max); Esc cancels. The result becomes a new **Recorded macro** preset with an editable sequence; choose its trigger with Set trigger. |
| First-run tour | On the first start after Unlock & start, a four-step card shows: turn macros on, set a trigger, choose a crosshair, allow admin rights (Windows, optional). **Skip tour** hides it. It comes back only when the state file is new. |
| Diagnostics | Theme tab → **Diagnostics**: a plain-text report with version, system, admin state, macros on/off, toggle key, input source, devices, last update check and state file path. **Copy report** puts it on the clipboard. No player name and no game data. |
| Speed graph | Speed and Mouse screens show the live rate as a bar graph of the last 60 seconds (240 samples, one every 240 ms, mouse + keyboard) with the current value, peak and average in that window. Reset stats clears the graph. |
| Update schedule | The App update panel has **Automatic update checks: On launch / Weekly / Off**. On launch checks when the app starts; Weekly checks when 7 days passed since the last check; Off checks only when you press Check for updates. Check for updates always works by hand. The last check time is saved. |
| Crosshair share code | Crosshair → **Share code**: **Copy code** makes a short `NAW1-…` text from the current crosshair (the same format as the phone app; no server, no account). Paste it on the phone or on another PC and press **Apply code**; with the box empty, Apply code reads the clipboard. Bad codes say why. Values are clamped to the safe limits. |
| State | Saved to `%APPDATA%\Noraway\noraway-state.json`. If that file does not exist, the old Electron file `%APPDATA%\NEAR\near-state.json` is read once and then saved under the new name. |

### UI colour styles and animations

The PC build has a **Theme** tab; the phone app has the same styles in **Settings → UI colour style**. Both use the list from the Rust core (`crates/core/src/theme.rs`), so the names and colours are the same everywhere. The PC Theme tab also holds the **Profiles**, **Backup file**, **Tray and start-up**, update and admin cards.

- **15 built-in styles:** Noraway dark (the default), Midnight blue, Neon purple, Cyber teal, Crimson, Emerald, Amber, Pink magenta, Ice white, Light mode, Ocean, Sunset, Purple gold, Carbon black, Miku teal pink. Every style sets background, card, accent, accent 2, text, muted text, borders and glow.
- **Custom (the 16th):** the user picks six colours — background, card, accent, accent 2, text and border. Non-picked values (muted text, glow, borders and ink on buttons) are derived from them. The phone shows a live preview and a Reset custom colours button; the PC build shows a preview and the same reset button. On the PC build the six colours are hex text fields (GPUI has no colour picker widget).
- **Saved:** the style, the custom colours and the animation switch live in the state file (`%APPDATA%\Noraway\noraway-state.json` on Windows, `~/.config/Noraway/` on Linux, SharedPreferences on the phone) and come back after a restart. Old state files without a theme get the dark default.
- **Desktop (GPUI) limits:** the palette is applied through `c()` / `ca()` in `crates/app/src/ui/theme.rs`, so every card, label, button, slider, sparkline and preview frame follows the style. A few colours are drawn from fixed values on purpose: the GAME / DARK / BRIGHT crosshair preview backgrounds, the status colours (good, warn, danger) and the Windows close-button hover. Button press-scale and per-card stagger are phone-only because GPUI 0.3 has no press state for non-interactive elements; the desktop has page slide/fade, logo entrance, switch knob slide and toast entrance, and GPUI turns them off automatically when the OS asks for reduced motion.
- **Animations:** phone: page slide and fade, cards ease in with a small stagger, buttons scale on press, toggles slide, the active tab and live meters pulse softly, the crosshair preview eases toward new slider values, and the logo plays an entrance on launch. They use opacity and transform only, `prefers-reduced-motion` turns them off, and the **UI animations** switch turns them off by hand. The crosshair overlay itself never moves: it is a still picture in its own window.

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

---

## Linux desktop build

Download `Noraway-<run>-linux-x64.tar.gz` or `noraway_0.2.<run>_amd64.deb` from the release.

```bash
# tar.gz
tar -xzf Noraway-<run>-linux-x64.tar.gz
cd Noraway-<run>-linux-x64
./noraway

# .deb (Debian / Ubuntu)
sudo apt install ./noraway_0.2.<run>_amd64.deb
noraway
```

Requirements: a Wayland or X11 desktop with xkbcommon, OpenGL and fontconfig. The .deb lists the runtime packages; the binary loads the window system libraries at runtime, so the same file runs on both Wayland and X11.

To allow macro playback (uinput), run once:

```bash
sudo modprobe uinput
sudo usermod -aG input $USER   # then log out and back in
```

or start Noraway as root. The app shows this hint when `/dev/uinput` is not writable.

What is real on Linux (`crates/app/src/platform/linux/`):

| Feature | Linux behaviour |
| --- | --- |
| Macro playback (keys, mouse buttons, wheel, relative moves, pad buttons, Drag edit hold) | Real. Sent through a uinput virtual device (`Noraway Virtual Input`) at `/dev/uinput`. The hold preset keeps the keys down while the trigger is held and releases them on release. F10 stops and releases held keys. |
| Input tester, triggers, device names, live rate | Real. Reads `/dev/input/event*` (mice, keyboards, gamepads), classifies them by capability, and counts reports per device with the live rate, average gap, peak and total. The user must be in the `input` group or run as root. |
| Gamepads | Buttons and hats from `/dev/input` feed the tester and the pad bindings. There is no XInput on Linux. |
| Crosshair presets, custom editor, live preview | Real. Same code as Windows. |
| Crosshair overlay over other apps | Preview only. A click-through overlay over other windows is Windows-only for now. The screen shows a "Linux: preview only" badge and the toggle refuses with a clear message. |
| Optimizer | Priority-only: Optimize sets the Noraway process to High (nice -10) and Revert puts it back (nice 0, no root needed). Raising game priority, timer resolution and the power plan are Windows-only and show a clear note. |
| Input priority (Noraway speed) | Real (`setpriority` / `getpriority` on the Noraway process). |

---

## Android phone app

The APK is `Noraway-android-debug.apk` in the release. It is built from the same repository: the phone screens are a local web UI in a WebView (`android/app/src/main/assets/`) and the presets, sequences and 70 crosshair presets come from the same Rust core (`cargo run -p noraway-core --example export_phone_state` writes `data.js`). Five small Java classes add the Android side: `MainActivity` (WebView, saved state, overlay permission, bridge, background GitHub update check and APK download), `CrosshairOverlayService` (the overlay window and its per-orientation size), `Perf` (the phone optimizer: read-only phone state, own-cache clear, settings shortcuts), `ApkProvider` (shares only the downloaded APK with Android's package installer) and `QsTileService` (the Android 13+ Quick Settings tile that turns the overlay on and off).

Install:

1. Copy the APK to the phone (or download it on the phone).
2. Allow "Install unknown apps" for the file manager or browser when Android asks.
3. Tap the APK and install it. The APK is debug-signed, so Android shows the usual unknown-developer warning; choose to install anyway.
4. Open Noraway. For the overlay, tap **Allow "Display over other apps"** and turn on Noraway in system settings.

**App icon.** The phone app uses the same icon artwork as the Noraway PC edition (`assets/icon.svg` in the Electron edition, copied to `android/icon.svg`): a white "N" on a dark rounded square with a thin grey border. One image is the source for everything:

- Legacy launcher icons `res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png` (48 – 192 px), with the rounded and transparent corners of the artwork.
- Adaptive icon `res/mipmap-anydpi-v26/ic_launcher.xml` (and `ic_launcher_round.xml`): the white "N" as the foreground (`mipmap-*/ic_launcher_foreground.png`, centred and kept inside the 66 dp safe zone, nothing stretched), the artwork's own dark gradient as the background (`drawable/ic_launcher_background.xml`, `#1e1f25 → #111216 → #08080a`), and a monochrome "N" (`drawable/ic_launcher_monochrome.xml`) for the Android 13+ themed icons.

The PNGs are not stored in the repository. `android/build-apk.sh` runs `android/make_icons.py` (Python standard library only) before every build. That script draws the same shapes, colours and gradients as `android/icon.svg` and writes the five legacy icons, the five foreground PNGs and `assets/icon.png` (192 px).
- In-app header logo and page icon: `assets/icon.png` (192 px, shown at 28 dp in the top bar).
- Overlay notification icon: `drawable/ic_stat_noraway.xml`, a white "N" vector used by the small ongoing "Crosshair overlay is on" notification of `CrosshairOverlayService`. On Android 13+ that notification shows only if the user allows notifications; the overlay works the same without it.

The desktop Rust build does not embed an icon resource in its binary or window yet; the icon files in the repository are the PC edition's artwork (`assets/icon.svg`, `assets/icon.png`, `assets/icon.ico` in the Electron edition).

What is real on the phone:

| Area | Phone behaviour |
| --- | --- |
| Crosshair | 70 presets in a gallery with search, shape filter chips, colour filter chips, a live count ("12 of 70 presets") and larger preview tiles; tap a tile to apply it. Plus a custom editor (shape, colour, dot, outline, all arm lengths, thickness, gap, opacity, rotation, scale), a **Share code** box (Copy code / Apply code, same `NAW1-…` format as the PC build), two overlay size sliders (**Portrait overlay size** and **Landscape overlay size**, 0.5× – 2×) and live preview on Game / Dark / Bright scenes. |
| Overlay over other apps | Real. A small transparent, touch-through, not-focusable system window in the centre of the screen (`TYPE_APPLICATION_OVERLAY`), drawn from the same values as the PC overlay. It needs only the "Display over other apps" permission, which the user turns on by hand. Android does not let an app see which game is in front, so the overlay uses the portrait size in portrait and the landscape size in landscape; it changes by itself when the phone turns. |
| Quick Settings tile (Android 13+) | Noraway has a Quick Settings tile. After adding it to the Quick Settings panel, one tap turns the crosshair overlay on or off without opening the app. The tile shows the overlay state, and the in-app switch follows when the app is opened again. On older Android versions the tile is not shown; the in-app switch works as before. |
| Macros / Fortnite tab | Read-only. The presets and sequences from the PC build are shown with their keys, but they cannot run. A normal Android app cannot send keys or mouse clicks to other apps, and Noraway does not use accessibility or other risky permissions to fake it. The tab says this clearly. |
| Optimizer | Real phone state: RAM free/total, battery level and charging, battery saver, refresh rate (now and max), CPU cores, temperature (Android thermal status and CPU/battery temperature when the phone lets apps read it). **Optimize** runs a short in-app boost: it clears Noraway's own cache, lowers the overlay update rate (250 ms → 1000 ms) and pauses live preview redraws, then shows a Before / After readout. **Optimize while gaming** starts the boost when the overlay is on or Noraway goes to the background, and restores everything when done. Shortcut buttons open the battery, display, Do Not Disturb, game mode and developer options screens (or show the path in words). Honest limits: Android does not let an app see which other app is in front, raise a game's priority or free other apps' memory, so the app changes only its own work and claims no FPS gains. No root. |
| Tester | Touch pad with live event count, rate per second and finger count; connected controllers via `navigator.getGamepads()`; the pointer type shows a mouse as "mouse". Raw mouse/keyboard reports are not available to normal Android apps. |
| Settings | Profile name, UI colour style (15 built-in styles plus Custom with six colour pickers, live preview and Reset custom colours), UI animations switch, UI scaling (85 % – 130 %), App update (current release, check, Update now), reset. Saved on the phone and comes back after a restart. |
| In-app updates | Checks GitHub Releases at most once a day (stored in the phone settings) and on first start. A newer release shows an update bar above every tab and an App update card in Settings. **Update now** downloads the APK into the app cache, checks that the file is a ZIP/APK, then opens Android's own install screen. Android 8+ asks once to allow "Install unknown apps" for Noraway; Noraway opens that settings page and installs when you come back. The app version name and versionCode are stamped from the release (`0.2.38` → versionCode `2038`), so Android accepts each new release. A failed check says it could not check with the reason, never "up to date". |
| Credits | Licences and safety notes, app version and release version. |
| Permissions | `SYSTEM_ALERT_WINDOW` for the crosshair overlay, `INTERNET` only for GitHub update checks and APK downloads, and `REQUEST_INSTALL_PACKAGES` for the update install prompt. No storage, no accessibility. No notification permission is requested. |

It does not work on the phone: macro playback to other apps, global triggers, F10 stop, and the PC game optimizer (game priority, power plan). These are PC features. The phone Optimizer tab does only what Android allows an app to do (see the row above).

---

## Source layout of the platform layers

- `crates/app/src/platform/win/` — Windows (raw input, SendInput, overlay, optimizer, XInput).
- `crates/app/src/platform/linux/` — Linux (uinput input, evdev monitor and gamepads, priority, no-op overlay).
- `android/` — Android app (Java + assets + `build-apk.sh`).
- `crates/app/src/platform/mod.rs` picks the layer with `cfg`.

---

## Building

Requirements on Windows: Rust stable (MSVC toolchain, Visual Studio Build Tools with the Windows SDK).

```bat
cargo test -p noraway-core
cargo build --release -p noraway
target\release\noraway.exe
```

On Linux (full desktop build; needs `build-essential` and `pkg-config`):

```bash
cargo test -p noraway-core
cargo test -p noraway --bin noraway
cargo build --release -p noraway
target/release/noraway
```

Android APK (needs JDK 17, the Android SDK with build-tools and a platform, `python3` for the icons, and `zip`; no Gradle):

```bash
(printf 'window.NORAWAY_DATA = '; cargo run -q -p noraway-core --example export_phone_state; printf ';\n') > android/app/src/main/assets/data.js
ANDROID_HOME=/path/to/android-sdk JAVA_HOME=/path/to/jdk17 bash android/build-apk.sh
# -> android/build/Noraway-android-debug.apk
```

The GitHub Actions workflow [`.github/workflows/build-all.yml`](.github/workflows/build-all.yml) runs on every push to `main` and on manual dispatch. It has four jobs: `windows` (builds `Noraway-<run>-win-x64.exe` and `.zip`, then runs `scripts/windows-smoke.ps1`, which starts the exe with `--smoke-check` and checks the report and version), `linux` (runs the core and Linux backend tests, builds the release binary, packs `Noraway-<run>-linux-x64.tar.gz` and `noraway_0.2.<run>_amd64.deb`), `android` (exports the phone data from the core, builds and signs `Noraway-android-debug.apk`), and `release` (waits for all three and publishes one GitHub Release `v0.2.<run number>` with every file).

The build is not code-signed. Windows SmartScreen may show a warning the first time you run it: choose **More info → Run anyway**.

---

## What was checked, and what was not

Checked:

- On Linux: `cargo test -p noraway-core` — unit tests for the data model, macro engine and scheduling, triggers, key map, formatting, crosshair presets/prims/rasteriser, optimizer rules and status builder, state migration, the old NEAR file fallback, theme storage, profiles, backup export/import and the release/update rules (version comparison, tag with capital V, asset choice for Windows/Linux/Android, a missing platform file, names in any letter case, newer vs same version, an old 0.1 tag not seen as newer, broken answers are errors). 107 unit tests and 3 theme storage tests pass. The new tests cover the 5-game optimizer cards and saved per-game settings, crosshair share codes (round trip for every ready preset, bad prefix/base64/JSON, clamping of wild values), toggle key choices (never F10), the macro recorder builder (delays, releases for held keys, step cap), the update schedule (launch/weekly/off), diagnostics report text and the 60-second rate history.
- On Linux: `cargo test -p noraway --bin noraway` (uinput key maps, evdev device classification, button maps, rate window, plus updater tests for the Windows swap helper script text and quoting of paths with spaces and apostrophes, HTTP error messages for rate limit / DNS / proxy / timeout, safe cutting of long non-ASCII error text, and the exe/gzip file checks) — 13 tests pass, 1 ignored (the live GitHub check). The Android page was checked with `node --check app.js` and with the real page files in jsdom (canvas stub): 71 gallery tiles (70 presets plus custom), shape and colour filter chips, search, combined filters, no-match message, clear filters, applying a preset under a filter, and no script errors.
- On Linux: the updater's real GitHub request was run once with `cargo test -p noraway --bin noraway updater::tests -- --ignored`; it reached the GitHub API over TLS and picked the Linux file. The Android Java code compiled with `javac` against android-34 inside `android/build-apk.sh`, and the APK was signed and verified.
- In GitHub Actions on a Windows runner: `cargo build --release -p noraway` compiles and links the whole Windows app, including every Win32 call, into `target\release\noraway.exe` (about 16 MB), and the exe and zip are packed and published. The Linux machine used for this work did not run a Windows-target cross-check: it was too slow there, so the Windows compile result comes from the Windows runner only.
- On Linux: `cargo test -p noraway --bin noraway` (uinput key maps, evdev device classification, button maps, rate window) and `cargo build --release -p noraway` — the whole Linux app compiles and links, including the theme mapping, the Theme screen and the GPUI animations. The `.tar.gz` and `.deb` packaging steps were run locally and produce a valid package (`dpkg-deb -I` reads the control data).
- On Linux: the Android APK was built locally with JDK 17 and the Android SDK (build-tools 34.0.0, android-34) with `android/build-apk.sh`; `apksigner verify` reports a valid v2/v3 signature and the APK holds `classes.dex` and the `assets/` files. The workflow runs the same script on Ubuntu. The Optimizer tab, the update bridge, the crosshair gallery, share codes, the per-orientation overlay size and the Quick Settings tile (`Perf.java`, `ApkProvider.java`, `QsTileService.java`, bridge methods in `MainActivity`, JS/UI in `app.js` and `update.js`) are part of the same APK build; `app.js` and `update.js` pass `node --check`. The APK reports versionName `0.2.36` and versionCode `2036` (both stamped by `android/build-apk.sh` from `NORAWAY_VERSION` / `android/version.txt`, so each release gets a higher versionCode). The launcher icons are made from `android/icon.svg` (the PC edition's `assets/icon.svg`) by `android/make_icons.py` inside `android/build-apk.sh`, then `aapt2` packs the mipmaps, the adaptive icon XML, the two vector drawables and `assets/icon.png` into the same APK (about 100 KB). The build prints every icon size it writes. The foreground PNG's opaque area was compared with the artwork: it is centred and its height is about 46 % of the canvas, inside the 66 dp safe zone.

Not checked without a real Android phone or emulator:

- Installing the APK and starting it; the look of the phone screens on a real screen, including the theme switch on every tab, the colour pickers, the animations and the reduced-motion behaviour. (The phone page was loaded in a headless browser and checked there: no script errors, all 16 styles apply, Custom colours and Reset work, the animation switch toggles the no-anim class, and the style survives a reload.)
- The overlay window over other apps with the permission on: position, touch pass-through, updates when the crosshair changes, and Android's behaviour when the permission is taken away.
- Touch tester rates, controller reporting through `navigator.getGamepads()` on real phones, and the UI scale on different screens.
- The Optimizer tab on a real phone: real RAM, battery, refresh rate, thermal status and CPU/battery temperature values; that clearing the cache frees bytes and the overlay still updates at the lower rate during a boost; that "Optimize while gaming" starts and stops with the overlay and with background/foreground switches; and that each settings shortcut opens the right screen on that phone brand (else the path text shows).
- The in-app update on a real phone: the update bar and Settings card, the APK download into the app cache, Android's "Install unknown apps" settings page, the install prompt through `ApkProvider`, and the app being replaced by the new release (versionName 0.2.38, versionCode 2038). Android must accept the install over an installed older APK; the Java code compiles into the APK, but the native bridge could not be run without Android.
- The phone crosshair gallery on a real screen: the search box, shape and colour filter chips, column count at different widths, the larger tiles and the tap-to-apply feel. The logic was checked in jsdom only.
- The icon on a real phone: the "N" icon in the launcher, app list and task switcher under the phone's icon shape (circle, squircle, rounded square) and themed icons on Android 13+, the logo in the in-app top bar, and the "N" in the status bar while the overlay is on (when notifications are allowed).

Not checked without a Linux desktop:

- The GPUI window on Wayland and on X11 (fonts, layout, input).
- Real uinput playback into a focused editor or game, the Drag edit hold, and F10 stop.
- The evdev monitor with real `/dev/input` devices (rates, gaps, device names) and gamepad buttons.
- `setpriority` going to nice -10 and back.

Not checked without a Windows machine:

- Real `SendInput` playback into a focused game or text editor.
- The Raw Input monitor with physical mice and keyboards (real report rates, gaps, peak values), the active-device marking and the SetupAPI device names.
- Timer resolution and process priority changes taking effect.
- XInput controller detection and the controller bindings with a physical pad.
- The crosshair overlay over a real game: click-through, no focus loss, no taskbar button, staying on top, and screen-capture exclusion (`WDA_EXCLUDEFROMCAPTURE` / `WDA_MONITOR`).
- The Fortnite and Rocket League optimizers on real game processes: priority, threads, I/O and memory priority, the High performance power plan switch and restore, the access-denied path without administrator rights, and crash recovery on the next start.
- The Windows administrator question on a real PC: the UAC prompt, the elevated restart and ADMIN badge, the Cancel path, and that optimizer changes then work.
- The Windows in-app update on a real PC: downloading the new exe, the PowerShell helper waiting for the old copy to exit, replacing the installed exe in a normal folder and in Program Files (UAC prompt), the new version starting, the `update.log` file, and the "could not check" message with no network. The helper script text and quoting are unit tested on Linux; the PowerShell helper itself was not run on Windows.
- The Windows tray icon on a real PC: the icon and tooltip, left click showing the window, the right-click Open/Exit menu, Close to tray hiding the window while macros keep running, Start minimized, and Exit from the tray putting priorities back before the app quits. The tray and Start with Windows modules compile for Windows (checked against the `windows` crate in a standalone check) but were not run on Windows.
- The Start with Windows switch on a real PC: that it writes the `Noraway` value under the user's Run key, that Windows starts the app at sign-in, that turning it off removes the value, and that nothing else in the registry changes.
- The Profiles and Backup file cards on a real screen: typing a profile name, Save, Load, Delete, the save and open windows on Windows and Linux, and that an exported file imports on another PC. The core logic is unit tested and the code compiles, but the GPUI cards and the file dialogs were not viewed.
- The same Profiles and Backup cards on Linux: the tray and Start with Windows card shows a Windows-only note there, and profiles and backup use the Linux file-picker portal (needs `xdg-desktop-portal`).
- The new PC features on a real screen: the macro recorder (record, Stop, F10/Esc, new Recorded macro preset and its sequence editor), the toggle key chips (F9 default; check that the chosen key toggles and F10 still stops), the four-step first-run tour, the Diagnostics Copy report button and clipboard, the 60-second speed graph, the update schedule seg control (On launch / Weekly / Off), the share-code Copy/Apply buttons and clipboard, the Optimizer cards for Valorant, CS2 and Apex Legends (priority-only), and `--version` / `--smoke-check` on a real Windows exe. `scripts/windows-smoke.ps1` runs in the Windows job of the workflow and was not run on this Linux machine.
- The Android Quick Settings tile on a real phone: adding the tile, toggling the overlay from Quick Settings, the tile state updating, and the app switch following.
- The Android share code round trip between a real phone and a real PC clipboard, and the overlay changing size when the phone turns between portrait and landscape.
- The Android build now reports versionCode 2038 and versionName 0.2.38 in the local APK check (`aapt2 dump badging`), and the Android Java classes (including `QsTileService`) compile inside the APK build.
- The top-bar click fix on a real Windows PC: clicking each tab, the logo, the update/admin chip and the minimise, maximise and close buttons. The cause was found in the GPUI Windows hit test (the whole header was a `WindowControlArea::Drag` region, which answers `HTCAPTION`, so Windows treated every header click as a title-bar click). The drag area is now only the empty spacer between the tabs and the right-hand buttons. The code compiles on Windows in CI, but the clicks were not tried on a real Windows screen here.
- The window size and screen layout fix on a real Windows PC: the window opens at 1360x880 on a large screen and fits the desktop work area with a small margin on a small or scaled screen (for example a 1366x768 laptop or 125 % / 150 % scaling); the top bar and screens look as before 0.2.27; screens stay at their design width and are centred when the window is wider (maximised), so cards do not stretch. The size is computed from `App::primary_display().visible_bounds()` and the GPUI layout code compiles on Windows in CI, but the window was not viewed on a real Windows screen here.
- The `Noraway speed` page fix on a real Windows PC: the gauge arc, ticks, live rate, table and cards show at once, the page animates in like the other tabs, moving the mouse changes the rate and the arc, Optimize and Revert work, and the other tabs and top bar are unchanged. In 0.2.36 the gauge drew with GPU path strokes (`PathBuilder` / `paint_path`); the page laid out and drew in a headless GPUI test here, but the Windows Direct3D path renderer could not be run on this machine, so the exact Windows failure was not seen. The gauge now uses the same plain rectangles as the activity sparkline. The Crosshair previews still use GPU paths.
- The 0.2.38 macro fixes on a real Windows PC: a Tap, Test preset or Start selected run that ends with a key or mouse button pressed and no release now lets go of it when the run ends; a Tap preset with Run count N runs N times with the Repeat gap between runs; triggers and key steps saved in lower case work; a Repeat gap of 0 ms on a looping macro no longer freezes the macro engine. The core logic is unit tested here; the Windows SendInput and Raw Input path was not run.
- The Optimizer "Reset defaults" button on each game card on a real screen: it puts that card's switches back to their defaults and stops any boost for that game.
- The look of the GPUI screens on Windows (fonts, layout, the Theme screen and the animations) — the window was not run here. On Linux the code compiles, but no desktop session was available to look at the window either.
- The exe itself: the release build is made by GitHub Actions on a Windows runner.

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
