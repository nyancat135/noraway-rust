<h1 align="center">Noraway</h1>

<p align="center">Macros, crosshairs, input tests and game priority in one dark desktop app for PC players.</p>

<p align="center">
  <a href="https://github.com/nyancat135/noraway-rust/releases/latest"><img src="https://img.shields.io/github/v/release/nyancat135/noraway-rust?style=for-the-badge&amp;labelColor=18191d&amp;color=f1f2f4&amp;label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20Android-f1f2f4?style=for-the-badge&amp;labelColor=18191d" alt="Windows, Linux and Android">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/nyancat135/noraway-rust?style=for-the-badge&amp;labelColor=18191d&amp;color=f1f2f4&amp;label=licence" alt="Licence: MIT"></a>
</p>

Set a trigger, pick a preset, and your keys and mouse clicks play back with millisecond timing. Flip a switch and the crosshair you built sits in the middle of the screen while you play. Noraway is free, runs offline and needs no account, and macros stay off until you press **Enable macros**. It is written in Rust with [GPUI](https://gpui.rs), the UI framework from Zed, and ships as one executable with no helper process.

## Macros that do the same thing every time

Nine presets are ready from the first start: Double edit, Reset edit, Pick up, Build pullout, Drag edit, Piece pullout, Normal edit, Elevator 90s and Pain mantle. Each one is a sequence of steps: key press, key release, mouse button (left, right, middle, Mouse 4, Mouse 5, wheel up, wheel down), mouse move, pad button and delay in milliseconds. Every step is timed from one start time, so the delays do not drift.

- **Triggers** are global: a keyboard key or a mouse button starts a preset while any window has focus.
- **Playback** is Tap (one run per press), Hold (runs while you hold the trigger) or Toggle (press to start, press again to stop). A Tap preset can run 1 to 50 times per press with a Repeat gap between runs.
- **Record macro** writes down your keys, mouse buttons and wheel turns with the real gaps between them, up to 6 seconds and 80 steps. Stop with the Record macro button, F10 or the limit; Escape drops the recording. The result becomes a Recorded macro preset that you can edit step by step.
- **Enable macros** sits on Bindings, Input settings and Mouse, and the state (Macros disabled or Macros enabled) stays on screen. Macros start off.
- **F10** stops every running macro and releases any key or mouse button that is still held. It works even while you choose a trigger.
- **Toggle macros key**: pick F1 to F9, F11 or F12, or Off. The default is F9. The chosen key does not run a trigger, and F10 stays the stop key.
- **Output**: on Windows, playback uses the normal `SendInput` API. On Linux it uses a uinput virtual keyboard and mouse.

## A crosshair for every game

The Crosshair screen has 70 ready-made presets: 10 shapes (Dot, Plus, Cross, T-shape, Circle, Circle + dot, Chevron, Brackets, Triangle, X) in 7 colours (white, black, green, red, cyan, yellow, pink), in small, medium and large. The gallery has search and shape and colour filters.

- **Custom editor**: shape, colour, centre dot, outline, dot size, four arm lengths, thickness, gap, opacity, rotation and scale, with a live preview on a game scene, a dark background and a bright background. The outline flips to the opposite tone, so the crosshair stays visible on dark and bright areas.
- **Overlay**: the crosshair sits over other windows in the centre of the screen. On Windows it is a transparent, click-through, topmost window with no taskbar button, kept out of screen capture where Windows allows it. Pick the monitor and a Hide / show key in game (F1 to F9, F11, F12 or Off; F8 by default). On Linux the screen shows the preview only.
- **Share code**: Copy code turns the current crosshair into a short `NAW1-...` text. Paste it on the phone or on another PC and press Apply code; with the box empty, Apply code reads the clipboard. No server is used.

## Game priority that leaves your games alone

The Optimizer keeps a built-in list of 64 games, the 21 most common first: Fortnite, Rocket League, Roblox, Minecraft, Valorant, Counter-Strike 2, Apex Legends, League of Legends, Dota 2, Grand Theft Auto V, Overwatch 2, Rainbow Six Siege, PUBG: Battlegrounds, Call of Duty, EA Sports FC, Rust, Destiny 2, Warframe, Genshin Impact, Fall Guys and Among Us. The other 43 follow. Every game in the list has its own card, switch and saved settings, on by default, and Reset defaults returns a card to its defaults.

- **Installed games (Windows)**: Scan again looks for games in Steam and Epic Games library files, common game folders and the Windows program list, and marks matches with a DETECTED badge. The scan is read-only: it reads launcher manifest text, folder names, program names and uninstall-list names only.
- **Add a game by hand**: if the scan misses a game, type its name, exe file name and folder. It gets a card, a switch and the same rules as every other game. Remove takes it out again.
- **What changes while a game runs**: Noraway raises the priority of the game process, raises its thread, I/O and memory priority, lowers Noraway's own priority and, if you turn it on for that game, switches Windows to the High performance power plan. When the game closes, it puts every value back. Only process priority, thread, I/O and memory priority, Noraway's own priority and the optional Windows power plan change. No game file, game config or registry key is written, and Noraway does not read game memory or inject code.
- **Admin rights**: without them Windows can refuse the game priority change. The Optimizer screen says so; Allow admin opens the normal Windows UAC question and restarts Noraway with admin rights. If you cancel, Noraway keeps running and the screen says that changes need admin rights.
- **Session log**: for each game that ran, the time the game process was seen, the optimizer active time, the number of boosts, the peak mouse + keyboard input rate and the power plan used. Reset session log clears every row.
- **PC readiness check**: a read-only view of the active power plan, Game Mode, hardware GPU scheduling, Memory Integrity (VBS) and Virtualization-based security, with the Windows path to change each one yourself. Check again reads the values again.
- **Auto game profiles**: on the Theme tab, Load a game profile when the game starts maps any optimizer game to a saved profile. The profile loads when the game starts, and the earlier profile or live settings come back when the game closes.
- **Linux**: the optimizer changes only Noraway's own priority (nice -10, and back to 0).

## See what your input is doing

Noraway listens to real devices and shows the numbers it measures.

- **Raw Input monitor**: live mouse and keyboard rate, average gap, peak and per-device activity, plus a 60-second activity graph with the current, peak and average rate in that window. Device names come from Windows. Noraway's own injected events are ignored. Reset stats clears the graph.
- **Noraway speed**: Optimize turns on the speed profile: timer resolution to 0.5 ms ticks (1 ms period), Noraway's input priority to High and the trigger input filter from 12 ms to 0 ms. Revert puts them back. The page marks which rows are applied and which are guides for your mouse software.
- **Controller**: Xbox, PlayStation and Switch pictures with clickable buttons. Map each pad button to a keyboard fallback key, and an Xbox-compatible pad press runs its binding. Controller health shows live left and right stick dots, LT and RT bars, the buttons held now and XInput battery text (Windows XInput pads).
- **Mouse tests**: Polling rate check measures the middle gap between raw mouse reports and shows the rate next to the saved rate goal. Double-click test counts left presses, double hits, the shortest gap and the shortest press. Reset tests clears both. No device setting is changed.
- **Mouse screen**: the mouse picture with assignable buttons, live activity and the detected mouse name.

## Themes, profiles and backups

- **15 built-in colour styles plus Custom**: Noraway dark (the default), Midnight blue, Neon purple, Cyber teal, Crimson, Emerald, Amber, Pink magenta, Ice white, Light mode, Ocean, Sunset, Purple gold, Carbon black and Miku teal pink. Custom takes six colours (background, card, accent, accent 2, text, border) and works out the rest. The style is saved and comes back after a restart.
- **Animations**: a switch turns the page slide and fade, logo entrance, switch slide and toast pill off. GPUI also respects reduced motion.
- **Profiles**: Save current as profile stores the current macros, controller bindings, crosshair and optimizer settings under a name. Load switches that whole setup with one click; saving with an existing name replaces that profile, and Delete removes one.
- **Backup file**: Export backup writes macros, sequences, controller bindings, crosshair, colour style, optimizer settings and games added by hand to one `.json` file. Import backup reads it back, and imported hand-added games get their cards and switches at once. An older backup without hand-added games keeps the ones on this PC. Your player name, profiles and tray settings stay as they are. A failed import says why and leaves your settings alone.
- **Tray and start-up (Windows)**: Open Noraway, Exit Noraway, Close to tray, Start minimized and Start with Windows. Start with Windows adds or removes one `Noraway` value in the current user's Run key.
- **Diagnostics**: a plain-text report with the version, system, admin state, macro state, toggle key, input source, devices, last update check and state file path. Copy report puts it on the clipboard. It holds no player name and no game data.
- **In-app updates**: Automatic update checks can run On launch (default), Weekly or Off, and Check for updates works at any time. A newer release shows an update banner and an update panel. Update now downloads the right file for the system, checks it, replaces the installed program and starts the new version. On Windows a small PowerShell helper does the swap; on Linux the tar.gz is unpacked and the program is replaced or installed to `~/.local/bin/noraway`; on the phone the APK opens Android's install screen. A failed check says why, never "up to date".
- **First-run tour**: four steps on the first start after Unlock & start; Skip tour hides it.
- **State**: `%APPDATA%\Noraway\noraway-state.json` on Windows and `~/.config/Noraway/noraway-state.json` on Linux (or under `$XDG_CONFIG_HOME`). If the new file does not exist, the first edition's file `%APPDATA%\NEAR\near-state.json` is read once.

## Runs on Windows, Linux and Android

| Platform | What you get |
| --- | --- |
| Windows 10 and 11 (x64) | The full build: macros, crosshair overlay, input monitor, controller and mouse tests, optimizer with priority and power plan, tray and start-up. |
| Linux (x64, Wayland or X11) | The full desktop build. Macros use a uinput virtual keyboard and mouse. The crosshair overlay is preview only, and the optimizer changes only Noraway's own priority. |
| Android 8.0 or newer | The phone app: crosshair presets, custom editor and overlay over other apps, Quick Settings tile, phone optimizer, tester and colour styles. Macros run on PC only. |

The phone app uses the same presets, sequences and 70 crosshair presets from the same Rust core. A normal Android app cannot send keys or mouse clicks to other apps, so the Macros tab is read-only. The overlay needs the "Display over other apps" permission, and on Android 13 or newer a Quick Settings tile turns it on and off. The phone checks GitHub Releases for a new APK, and Update now opens Android's own install screen.

<table align="center">
  <tr>
    <td align="center"><img src="docs/android-crosshair.webp" width="170" alt="Crosshair tab in the Noraway Android app with a green plus crosshair in a live preview"><br><sub>Live crosshair preview</sub></td>
    <td align="center"><img src="docs/android-gallery.webp" width="170" alt="Presets gallery in the Noraway Android app, filtered to plus shapes, showing 7 of 70 presets"><br><sub>70 presets, search and filters</sub></td>
    <td align="center"><img src="docs/android-editor.webp" width="170" alt="Custom crosshair editor in the Noraway Android app with shape, colour swatches and sliders"><br><sub>Custom editor</sub></td>
    <td align="center"><img src="docs/android-themes.webp" width="170" alt="UI colour style list in the Noraway Android app with 15 styles and Custom"><br><sub>15 colour styles plus Custom</sub></td>
  </tr>
</table>

## Play fair

- Macros in online games can break the game rules and can count as cheating or automation. Use Noraway at your own risk.
- A crosshair overlay can break the rules of competitive games and lead to a ban. Noraway draws a picture in its own window above the screen and does not promise that any overlay is undetectable.
- Noraway has no cheat features: it does not read game memory, inject code or DLLs, automate aiming or hide anything from anti-cheat. It sends keyboard and mouse input through the normal OS input APIs and reads input through Raw Input or `/dev/input`.

## Install

Download the file for your system and run it. Each link always points to the latest release.

### Windows

Open PowerShell and paste:

```powershell
curl.exe -L -o "$env:USERPROFILE\Downloads\Noraway.exe" https://github.com/nyancat135/noraway-rust/releases/latest/download/Noraway-win-x64.exe
Start-Process "$env:USERPROFILE\Downloads\Noraway.exe"
```

Noraway is a single portable exe and needs Windows 10 or 11 on x64. It is not code-signed, so SmartScreen may warn on first start: choose **More info**, then **Run anyway**. For game priority changes, press **Allow admin** in the app and accept the Windows UAC question.

### Linux

Open a terminal and paste:

```bash
curl -L -o Noraway-linux-x64.tar.gz https://github.com/nyancat135/noraway-rust/releases/latest/download/Noraway-linux-x64.tar.gz
tar -xzf Noraway-linux-x64.tar.gz
./Noraway-*-linux-x64/noraway
```

It needs a Wayland or X11 desktop with xkbcommon, OpenGL and fontconfig. For macro playback, allow uinput once:

```bash
sudo modprobe uinput
sudo usermod -aG input $USER
```

Then log out and back in. The same `input` group lets the input tester read your mouse, keyboard and gamepads. The app shows a hint when `/dev/uinput` is not writable.

### Debian and Ubuntu

Open a terminal and paste:

```bash
curl -L -O https://github.com/nyancat135/noraway-rust/releases/latest/download/noraway_amd64.deb
sudo apt install ./noraway_amd64.deb
noraway
```

The package installs to `/usr/bin/noraway` with a desktop entry and lists its runtime packages. The uinput steps above apply here too.

### Android

Download [Noraway-android-debug.apk](https://github.com/nyancat135/noraway-rust/releases/latest/download/Noraway-android-debug.apk) on the phone, or fetch it on a computer and copy it over:

```bash
curl -L -O https://github.com/nyancat135/noraway-rust/releases/latest/download/Noraway-android-debug.apk
```

Allow "Install unknown apps" for the browser or file manager when Android asks, tap the APK and install it. It needs Android 8.0 or newer. For the overlay, tap **Allow "Display over other apps"** and turn on Noraway in system settings. The APK is debug-signed; choose to install anyway if Android warns.

<details>
<summary>Other files in each release</summary>

Each release also keeps the same builds with the run number in the name: `Noraway-<run>-win-x64.exe`, `Noraway-<run>-win-x64.zip` (exe, README and LICENSE), `Noraway-<run>-linux-x64.tar.gz` and `noraway_0.2.<run>_amd64.deb`. See [all releases](https://github.com/nyancat135/noraway-rust/releases).

</details>

<details>
<summary>Build from source</summary>

Windows needs Rust stable with the MSVC toolchain and Visual Studio Build Tools with the Windows SDK. Linux needs `build-essential` and `pkg-config`.

```bash
cargo test -p noraway-core
cargo build --release -p noraway
# Windows: target\release\noraway.exe
# Linux:   target/release/noraway
```

The Android APK needs JDK 17, the Android SDK with build-tools and a platform, `python3` and `zip`:

```bash
(printf 'window.NORAWAY_DATA = '; cargo run -q -p noraway-core --example export_phone_state; printf ';\n') > android/app/src/main/assets/data.js
ANDROID_HOME=/path/to/android-sdk JAVA_HOME=/path/to/jdk17 bash android/build-apk.sh
# -> android/build/Noraway-android-debug.apk
```

The GitHub Actions workflow [`.github/workflows/build-all.yml`](.github/workflows/build-all.yml) builds Windows, Linux and Android on every push to `main` and publishes one release.

</details>

## Licence

MIT. See [LICENSE](LICENSE).

Noraway is made by nyancat135. It is the second edition of Noraway; the first edition was written in Electron and TypeScript. The controller pictures in `crates/app/assets/pads/` are original Noraway illustrations. The UI uses the system fonts and no bundled font files. Libraries: GPUI and gpui_platform 0.3.0, the `windows` crate 0.62, serde and serde_json, each under its own open-source licence; see `Cargo.toml` and `Cargo.lock`.
