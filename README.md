<h1 align="center">Noraway</h1>

<p align="center">Crosshairs, input speed, mouse tests and game priority in one dark desktop app for PC players.</p>

<p align="center">
  <a href="https://github.com/nyancat135/noraway-rust/releases/latest"><img src="https://img.shields.io/github/v/release/nyancat135/noraway-rust?style=for-the-badge&amp;labelColor=18191d&amp;color=f1f2f4&amp;label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20Android-f1f2f4?style=for-the-badge&amp;labelColor=18191d" alt="Windows, Linux and Android">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/nyancat135/noraway-rust?style=for-the-badge&amp;labelColor=18191d&amp;color=f1f2f4&amp;label=licence" alt="Licence: MIT"></a>
</p>

Flip a switch and the crosshair you built sits in the middle of the screen while you play. Noraway also shows the real input rates your mouse and keyboard send, tests your mouse for double-click faults, raises game priority while a game runs, and puts a small Tools tab next to them: one-click game launch, a live system snapshot, play time with a break reminder, a hotkey cheat sheet and an aim converter. Noraway is free, runs offline and needs no account. It does not send keyboard or mouse clicks to other apps. It is written in Rust with [GPUI](https://gpui.rs), the UI framework from Zed, and ships as one executable with no helper process.

## A crosshair for every game

The Crosshair screen has 70 ready-made presets: 10 shapes (Dot, Plus, Cross, T-shape, Circle, Circle + dot, Chevron, Brackets, Triangle, X) in 7 colours (white, black, green, red, cyan, yellow, pink), in small, medium and large. The gallery has search and shape and colour filters.

- **Custom editor**: shape, colour, centre dot, outline, dot size, four arm lengths, thickness, gap, opacity, rotation and scale, with a live preview on a game scene, a dark background and a bright background. The outline flips to the opposite tone, so the crosshair stays visible on dark and bright areas.
- **Overlay**: the crosshair sits over other windows in the centre of the screen. On Windows it is a transparent, click-through, topmost window with no taskbar button, kept out of screen capture where Windows allows it. Pick the monitor and a hide / show key in game (F1 to F9, F11, F12 or Off; F8 by default). On Linux the screen shows the preview only.
- **Share code**: Copy code turns the current crosshair into a short `NAW1-...` text. Paste it on the phone or on another PC and press Apply code; with the box empty, Apply code reads the clipboard. No server is used.

## Game priority that leaves your games alone

The Optimizer keeps a built-in list of 64 games, the 21 most common first: Fortnite, Rocket League, Roblox, Minecraft, Valorant, Counter-Strike 2, Apex Legends, League of Legends, Dota 2, Grand Theft Auto V, Overwatch 2, Rainbow Six Siege, PUBG: Battlegrounds, Call of Duty, EA Sports FC, Rust, Destiny 2, Warframe, Genshin Impact, Fall Guys and Among Us. The other 43 follow. Every game in the list has its own card, switch and saved settings, and Reset defaults returns a card to its defaults. Every optimizer switch starts off when the app starts, and nothing is applied on its own. When a game starts and Noraway sees it, the app shows the game at the top of the Optimizer tab with its name and cover and asks “Do you want to optimize <game>?”. Yes turns the optimizer switches on for that game. No changes nothing and Noraway does not ask again for that game session. The same question shows at the top of the window on the other tabs, so you see it wherever you are.

- **Installed games (Windows)**: Scan again looks for games in Steam and Epic Games library files, common game folders and the Windows program list, and marks matches with a DETECTED badge. The scan is read-only: it reads launcher manifest text, folder names, program names and uninstall-list names only.
- **Cover banner**: the selected game shows as a tall cover banner card above its optimizer card, with the real cover art, the game title and the optimizer state on it: Off, Boosting, Restored, Watching, Needs admin or Error. A cover comes from Steam's own image cache on this PC (the library cover cache and your own grid art) when the game is on Steam, and otherwise from the public Steam image CDN cover links by app id; when the app id is not known, the public Steam store search looks it up by name and is used only when the name matches. Covers are kept in `%APPDATA%\Noraway\covers` (Linux: `~/.config/Noraway/covers`), so they load fast and work offline after the first time. Games without a cover (Fortnite, Valorant and other games that are not on sale on Steam) show a clean title tile with the game's initial, and a Find cover again button tries once more. Read-only for Steam and games: only Steam's cache and user grid folders are read, no game folder is read, and nothing is written outside Noraway's covers folder.
- **Add a game by hand**: if the scan misses a game, type its name, exe file name and folder. It gets a card, a switch and the same rules as every other game. Remove takes it out again.
- **What changes while a game runs (after you press Yes)**: Noraway raises the priority of the game process (High by default, or Above normal), raises its Normal main threads to Above normal, raises its I/O and memory priority (switch on by default), lowers Noraway's own priority, and puts every value back when the game closes, when the switch goes off, when you press Restore everything, or when Noraway closes. The game is found by exe name (and folder for shared names) only. No game file, game config or game registry key is written, and Noraway never injects code, hooks the game, or reads or writes game memory.
- **Extra optimizer switches (all off by default)**: these ideas come from the open-source OpenGameBoost project (MIT license), rewritten in Rust for Noraway. Each switch is per game and reversible:
  - **Suspend helper apps**: freezes the helper apps you tick with `NtSuspendProcess` while the game runs and resumes them with `NtResumeProcess`. The visible tick list covers Windows Explorer (its taskbar and desktop freeze until the game closes), Chrome, Firefox, Edge, Opera, Brave, Steam, Epic Games Launcher, Battle.net, EA app, Ubisoft Connect and GOG Galaxy. Untick any app to keep it open. Only exe names from that list are ever suspended, and anti-cheat services and Windows system processes are never touched. A helper that starts while the game runs is suspended only if it is on the list. When a game closes, the optimizer switch goes off, Restore everything is pressed, or Noraway quits, every suspended helper resumes. After a crash the next start resumes them only if the saved PID still runs the same exe.
  - **Trim unused memory**: one `EmptyWorkingSet` pass when the game starts. The safe pass skips Windows system processes, anti-cheat services, helper apps, the game itself and Noraway. Nothing is trimmed again until the next boost.
  - **High performance power plan**: switches Windows to the built-in High performance plan with `powercfg` while the game runs and puts your original plan back afterwards. Noraway detects laptop or desktop from the battery (`GetSystemPowerStatus`) and shows it; both use High performance and no processor, battery or other power settings are changed. On most PCs this needs administrator rights.
  - **Network latency tweaks, three separate switches**: lower TCP delay (`TcpNoDelay` and `TcpAckFrequency` = 1 on every interface), disable NetBIOS over TCP/IP (`NetbiosOptions` = 2 on every interface), and disable LLMNR (`EnableMulticast` = 0). Each switch saves the old Windows registry value and puts it back afterwards (a value that did not exist is deleted again). These are Windows system settings, not game changes; they need administrator rights on most PCs and are off by default. They may give no gain on your network, and NetBIOS or LLMNR off can stop some local file sharing or device names while a game runs.
- **Active right now and Restore everything**: the top of the Optimizer tab lists every change that is active right now (game priority, suspended helper apps with PIDs, memory trim count, power plan, each network tweak). One **Restore everything** button puts every change back at once and pauses the optimizer until the running game closes or you change a switch.
- **Hard rules**: Noraway never touches a game's files, config or registry, and never suspends, trims or changes anti-cheat services (Easy Anti-Cheat, BattlEye, Riot Vanguard and similar). It only suspends helper apps from the visible tick list, and only user processes are trimmed. There is no silent change and no telemetry.
- **Crash recovery**: active game values are saved in `noraway-state.json`; suspended helper PIDs, the old power plan and the old network values are saved in `optimizer-system-backup.json` in the same Noraway data folder. The next start puts them back. If Windows refuses a restore (for example a helper needs admin rights), the screen says so and the value stays in the backup to retry.
- **Admin rights**: without them Windows can refuse the game priority change, the power plan switch, helper suspend/resume or the network switches. The Optimizer screen says so plainly. Allow admin (the normal Windows UAC question) opens a prompt and restarts Noraway with admin rights only for that run; Noraway never switches Windows to permanent administrator mode. If you cancel, Noraway keeps running and the screen says that changes need admin rights.
- **Honest limit**: these actions can give a small or zero change in FPS or smoothness. They do not remove CPU or GPU bottlenecks. The helper, power plan and network actions have been compiled and unit-checked but still need a real Windows test on your PC (see the test checklist in the release notes).
- **Session log**: for each game that ran, the time the game process was seen, the optimizer active time, the number of boosts, the peak mouse + keyboard input rate and the power plan used. Reset session log clears every row.
- **PC readiness check**: a read-only view of the active power plan, Game Mode, hardware GPU scheduling, Memory Integrity (VBS) and Virtualization-based security, with the Windows path to change each one yourself. Check again reads the values again.
- **Auto game profiles**: on the Theme tab, Load a game profile when the game starts maps any optimizer game to a saved profile. The profile loads when the game starts, and the earlier profile or live settings come back when the game closes. The optimizer switches still start off: the ask question comes first, and nothing is applied until you press Yes.
- **Linux**: the optimizer changes only Noraway's own priority (nice -10, and back to 0).

## See what your input is doing

Noraway listens to real devices and shows the numbers it measures.

- **Raw Input monitor**: live mouse and keyboard rate, average gap, peak and per-device activity, plus a 60-second activity graph with the current, peak and average rate in that window. Device names come from Windows. Only real hardware events are counted. Reset stats clears the graph.
- **Noraway speed**: Optimize turns on the speed profile: timer resolution to 0.5 ms ticks (1 ms period), Noraway's input priority to High and the input filter window from 12 ms to 0 ms. Revert puts them back. The page marks which rows are applied and which are guides for your mouse software.
- **Mouse tests**: Polling rate check measures the middle gap between raw mouse reports and shows the rate next to the saved rate goal. Double-click test counts left presses, double hits, the shortest gap and the shortest press. Reset tests clears both. No device setting is changed.
- **Mouse screen**: the mouse picture, the detected mouse name, the Devices card, the saved report rate goal, and live activity.

## Game tools

The Tools tab holds five small tools for real play. All of them are local: no account, no network, no telemetry, and none of them reads or writes game files or touches anti-cheat.

- **Quick launch**: lists every optimizer game with a known exe file (found by the read-only installed-game scan on Windows, or from your folder and exe for a game added by hand) and starts it with one click, like a double click. On Windows the optimizer watcher then sees the game start and asks “Do you want to optimize <game>?”. Nothing changes until you press Yes. Games that need their store launcher (Steam, Epic Games, Riot Client) start from that launcher instead.
- **System snapshot**: live CPU load, memory used and total, Noraway's own memory and PC uptime, read about once a second from the system counters. Read-only.
- **Play time and break reminder**: a live in-game timer, today's play time (saved in the state file and reset at midnight), a logged total and top game from the session log, and an optional break reminder (Off by default; 30, 45, 60 or 90 minutes of play) that shows a quiet message in Noraway. Game detection is in the Windows build, so the counters stay at zero on Linux.
- **Hotkey cheat sheet**: the Noraway overlay key you picked on the Crosshair screen, and the Windows Game Bar keys (Win+G, Win+Alt+PrtScn, Win+Alt+R, Win+Alt+G) plus Alt+Enter and Alt+Tab. Reference only; Noraway sends no keys to other apps.
- **Aim converter**: type your mouse DPI and in-game sensitivity for Counter-Strike 2, Apex Legends, Valorant, Overwatch 2, Call of Duty or Fortnite (X-axis percent) to see eDPI, cm/360, in/360 and the same-feel sensitivity in the other games. It uses the known yaw values (CS2 and Apex 0.022, Valorant 0.07, Overwatch 2 and Call of Duty 0.0066, Fortnite 0.005555) and does not include aim-down-sights multipliers or acceleration.

## Themes, profiles and backups

- **15 built-in colour styles plus Custom**: Noraway dark (the default), Midnight blue, Neon purple, Cyber teal, Crimson, Emerald, Amber, Pink magenta, Ice white, Light mode, Ocean, Sunset, Purple gold, Carbon black and Miku teal pink. Custom takes six colours (background, card, accent, accent 2, text, border) and works out the rest. The style is saved and comes back after a restart.
- **Two optional character looks**: Midnight blade (black, deep grey and small gold and red accents; a white bob, black blindfold, black dress and katana) and Moonlight blade (white, soft silver and a faint pink accent; white hair, white dress, lace boots and a white katana). Each one sets the colours and accents and adds its character art to the welcome and Hello screen. They sit in the Theme screen next to the normal styles, on the PC and in the Android app. The default stays Noraway dark and every screen works the same without them.
- **Animations**: a switch turns the page slide and fade, logo entrance, switch slide and toast pill off. GPUI also respects reduced motion.
- **Profiles**: Save current as profile stores the current crosshair and optimizer settings under a name. Load switches that whole setup with one click; saving with an existing name replaces that profile, and Delete removes one.
- **Backup file**: Export backup writes your crosshair, colour style, optimizer settings and games added by hand to one `.json` file. Import backup reads it back, and imported hand-added games get their cards and switches at once. An older backup without hand-added games keeps the ones on this PC; older backups that still hold macro data import safely, and the macro part is ignored. Your player name, profiles and tray settings stay as they are. A failed import says why and leaves your settings alone.
- **Tray and start-up (Windows)**: Open Noraway, Exit Noraway, Close to tray, Start minimized and Start with Windows. Start with Windows adds or removes one `Noraway` value in the current user's Run key.
- **Diagnostics**: a plain-text report with the version, system, admin state, overlay state and key, input source, devices, last update check and state file path. Copy report puts it on the clipboard. It holds no player name and no game data.
- **In-app updates**: Automatic update checks can run On launch (default), Weekly or Off, and Check for updates works at any time. A newer release shows an update banner and an update panel. Update now downloads the right file for the system, checks it, replaces the installed program and starts the new version. On Windows a small PowerShell helper does the swap; on Linux the tar.gz is unpacked and the program is replaced or installed to `~/.local/bin/noraway`; on the phone the APK opens Android's install screen. A failed check says why, never "up to date".
- **First-run tour**: four steps on the first start after Unlock & start; Skip tour hides it.
- **State**: `%APPDATA%\Noraway\noraway-state.json` on Windows and `~/.config/Noraway/noraway-state.json` on Linux (or under `$XDG_CONFIG_HOME`). If the new file does not exist, the first edition's file `%APPDATA%\NEAR\near-state.json` is read once. State files from older versions that still hold macro settings or the removed Input settings section load safely: those sections are ignored and all other settings are kept.

## Runs on Windows, Linux and Android

| Platform | What you get |
| --- | --- |
| Windows 10 and 11 (x64) | The full build: crosshair overlay, input monitor, mouse tests, Tools tab (quick launch, system snapshot, play time, hotkey cheat sheet, aim converter), optimizer with priority, helper app suspend, memory trim, power plan and network tweaks, tray and start-up. |
| Linux (x64, Wayland or X11) | The full desktop build. The crosshair overlay is preview only, the input monitor reads `/dev/input`, and the optimizer changes only Noraway's own priority. |
| Android 8.0 or newer | The phone app: crosshair presets, custom editor and overlay over other apps, Quick Settings tile, phone optimizer, tester and colour styles. |

The phone app uses the same 70 crosshair presets, 15 UI colour styles and two optional character looks from the same Rust core. The overlay needs the "Display over other apps" permission, and on Android 13 or newer a Quick Settings tile turns it on and off. The phone checks GitHub Releases for a new APK, and Update now opens Android's own install screen.

<table align="center">
  <tr>
    <td align="center"><img src="docs/android-crosshair.webp" width="170" alt="Crosshair tab in the Noraway Android app with a green plus crosshair in a live preview"><br><sub>Live crosshair preview</sub></td>
    <td align="center"><img src="docs/android-gallery.webp" width="170" alt="Presets gallery in the Noraway Android app, filtered to plus shapes, showing 7 of 70 presets"><br><sub>70 presets, search and filters</sub></td>
    <td align="center"><img src="docs/android-editor.webp" width="170" alt="Custom crosshair editor in the Noraway Android app with shape, colour swatches and sliders"><br><sub>Custom editor</sub></td>
    <td align="center"><img src="docs/android-themes.webp" width="170" alt="UI colour style list in the Noraway Android app with 15 colour styles, two character looks and Custom"><br><sub>15 colour styles, two character looks plus Custom</sub></td>
  </tr>
</table>

## Play fair

- A crosshair overlay can break the rules of competitive games and lead to a ban. Noraway draws a picture in its own window above the screen and does not promise that any overlay is undetectable.
- Noraway has no cheat features: it does not read game memory, inject code or DLLs, automate aiming, hide anything from anti-cheat or send keyboard or mouse input to other apps. It reads input through Raw Input or `/dev/input`.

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

It needs a Wayland or X11 desktop with xkbcommon, OpenGL and fontconfig. For the input monitor and mouse tests, add your user to the `input` group once:

```bash
sudo usermod -aG input $USER
```

Then log out and back in. The app shows a hint when `/dev/input` is not readable.

### Debian and Ubuntu

Open a terminal and paste:

```bash
curl -L -O https://github.com/nyancat135/noraway-rust/releases/latest/download/noraway_amd64.deb
sudo apt install ./noraway_amd64.deb
noraway
```

The package installs to `/usr/bin/noraway` with a desktop entry and lists its runtime packages. The `input` group steps above apply here too.

### Android

Download [Noraway-android-debug.apk](https://github.com/nyancat135/noraway-rust/releases/latest/download/Noraway-android-debug.apk) on the phone, or fetch it on a computer and copy it over:

```bash
curl -L -O https://github.com/nyancat135/noraway-rust/releases/latest/download/Noraway-android-debug.apk
```

Allow "Install unknown apps" for the browser or file manager when Android asks, tap the APK and install it. It needs Android 8.0 or newer. For the overlay, tap **Allow "Display over other apps"** and turn on Noraway in system settings. The APK is debug-signed; choose to install anyway if Android warns.

<details>
<summary>Other files in each release</summary>

Each release also keeps the same builds with the run number in the name: `Noraway-<run>-win-x64.exe`, `Noraway-<run>-win-x64.zip` (exe, README and LICENSE), `Noraway-<run>-linux-x64.tar.gz` and `noraway_0.3.<run>_amd64.deb`. See [all releases](https://github.com/nyancat135/noraway-rust/releases).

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

Noraway is made by nyancat135. It is the second edition of Noraway; the first edition was written in Electron and TypeScript. The UI uses the system fonts and no bundled font files. Libraries: GPUI and gpui_platform 0.3.0, the `windows` crate 0.62, serde and serde_json, each under its own open-source licence; see `Cargo.toml` and `Cargo.lock`.
