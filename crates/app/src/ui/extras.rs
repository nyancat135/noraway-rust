//! Profiles, backup files and tray/start-up settings on the Theme tab.
//!
//! * A profile is a named set of crosshair, theme and optimizer switches that
//!   loads with one click. One profile can be the Default profile for games
//!   without their own.
//! * Export writes one `.json` backup file with all Noraway settings, so the
//!   same file sets up a new PC. Import reads that file back.
//! * Close to tray, Start minimized and Start with Windows are Windows only.

use gpui::prelude::*;
use gpui::*;
use noraway_core::diagnostics::{DiagnosticsInput, build_report};
use noraway_core::profiles::{active_profile_name, delete_profile, load_profile, profile_summary, save_profile};
use noraway_core::transfer::{export_bundle, import_bundle};

use super::theme::*;
use super::widgets::*;
use super::{Field, FieldStyle, NorawayApp, Screen};

/// Folder where the save/open window starts.
fn dialog_dir() -> std::path::PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let docs = home.join("Documents");
    if docs.is_dir() {
        docs
    } else if home.is_dir() {
        home
    } else {
        std::env::temp_dir()
    }
}

impl NorawayApp {
    // ---------- profiles ----------

    /// Save the current settings under the typed name.
    pub fn save_named_profile(&mut self, cx: &mut Context<Self>) {
        let name = self.profile_draft.trim().to_string();
        if name.is_empty() {
            self.toast(cx, "Type a profile name first.");
            return;
        }
        save_profile(&mut self.state, &name);
        let saved = active_profile_name(&self.state).unwrap_or("Profile").to_string();
        self.profile_draft.clear();
        self.editing = None;
        self.after_change(cx);
        self.toast(cx, format!("Profile saved: {saved}."));
    }

    /// Load a saved profile by id.
    pub fn load_named_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        if !load_profile(&mut self.state, id) {
            self.toast(cx, "That profile no longer exists.");
            return;
        }
        let name = active_profile_name(&self.state).unwrap_or("Profile").to_string();
        self.after_change(cx);
        // The profile also holds the optimizer switches: hand them to the watcher.
        self.sync_optimizers();
        self.toast(cx, format!("Profile loaded: {name}."));
    }

    /// Profiles card: list with Load and Delete, plus a name field and Save.
    pub fn profiles_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let active_id = self.state.active_profile_id.clone();
        let default_id = self.state.default_profile_id.clone();
        let entries: Vec<(String, String, String, bool, bool)> = self
            .state
            .profiles
            .iter()
            .map(|p| {
                (
                    p.id.clone(),
                    p.name.clone(),
                    profile_summary(p),
                    p.id == active_id,
                    p.id == default_id,
                )
            })
            .collect();

        let mut list = div().flex().flex_col().gap(px(8.)).w_full();
        if entries.is_empty() {
            list = list.child(note_box(
                "No saved profiles yet. Set up your crosshair and optimizer for a game, type a name below and press Save profile.",
                DIM,
            ));
        }
        for (id, name, summary, active, is_default) in entries {
            let load_id = id.clone();
            let delete_id = id.clone();
            let default_row_id = id.clone();
            let default_row_name = name.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("profile-row-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(c(INSET))
                    .border_1()
                    .border_color(if active { c(ACCENT) } else { c(BORDER_SOFT) })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .flex_1().min_w(px(0.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(name))
                                    .when(active, |d| d.child(badge("LOADED", ACCENT)))
                                    .when(is_default, |d| d.child(badge("DEFAULT", GOOD))),
                            )
                            .child(div().text_size(px(11.)).text_color(c(DIM)).child(summary)),
                    )
                    .child(
                        btn_small(
                            format!("profile-default-{id}"),
                            if is_default { "Default ✓" } else { "Set default" },
                            !is_default,
                        )
                        .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            let same = this.state.default_profile_id == default_row_id;
                            let id_now = default_row_id.clone();
                            let name_now = default_row_name.clone();
                            this.edit(cx, |s| {
                                if same {
                                    s.default_profile_id.clear();
                                } else {
                                    s.default_profile_id = id_now;
                                }
                            });
                            this.check_auto_profile(cx);
                            this.toast(
                                cx,
                                if same {
                                    "Default profile cleared.".to_string()
                                } else {
                                    format!("{name_now} is now the Default profile for games without one.")
                                },
                            );
                        })),
                    )
                    .child(
                        btn_small(format!("profile-load-{id}"), "Load", false).on_click(
                            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.load_named_profile(&load_id, cx);
                            }),
                        ),
                    )
                    .child(
                        btn_small(format!("profile-delete-{id}"), "Delete", true).on_click(
                            cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                if delete_profile(&mut this.state, &delete_id) {
                                    this.after_change(cx);
                                    this.toast(cx, "Profile deleted.");
                                }
                            }),
                        ),
                    ),
            );
        }

        let save = btn_primary("profile-save", "Save current as profile").on_click(
            cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.save_named_profile(cx);
            }),
        );

        card()
            .mb(px(16.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Profiles"))
                    .child(badge(
                        if self.state.profiles.is_empty() {
                            "NONE YET".to_string()
                        } else {
                            format!("{} SAVED", self.state.profiles.len())
                        },
                        ACCENT,
                    )),
            )
            .child(muted("A profile keeps your crosshair, theme and optimizer switches. Press Load to switch a whole game setup in one click. Mark one profile as Default: it loads for any running game that has no profile picked for it."))
            .child(list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1().min_w(px(0.0))
                            .child(self.field(cx, Field::ProfileDraft, FieldStyle::Input, "Profile name (for example Fortnite or Rocket League)")),
                    )
                    .child(save),
            )
            .child(div().text_size(px(11.)).text_color(c(DIM)).child("Saving with a name that already exists replaces that profile. The player name, mouse and tray settings stay the same on every profile."))
            .child(divider())
            .child(self.auto_profiles_block(cx))
            .into_any_element()
    }

    /// Small chips to pick the profile a game loads when it starts. "Default"
    /// means the game follows the Default profile (or nothing when none is set).
    pub fn profile_picker(&mut self, cx: &mut Context<Self>, key: &str, name: &str) -> Div {
        let mapped = self.state.game_profiles.get(key).cloned().unwrap_or_default();
        let profiles: Vec<(String, String)> = self
            .state
            .profiles
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect();
        let default_on = self.state.default_profile_id.clone();
        let default_name = profiles
            .iter()
            .find(|(id, _)| *id == default_on)
            .map(|(_, n)| n.clone());
        let default_label = match &default_name {
            Some(n) => format!("Default ({n})"),
            None => "Default".to_string(),
        };
        let mut chips = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0));
        let def_key = key.to_string();
        let def_name = name.to_string();
        chips = chips.child(
            btn_small(
                format!("game-profile-default-{key}"),
                default_label,
                !mapped.is_empty(),
            )
            .on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                let def_key = def_key.clone();
                let def_name = def_name.clone();
                let has_default = !this.state.default_profile_id.is_empty()
                    && this
                        .state
                        .profiles
                        .iter()
                        .any(|p| p.id == this.state.default_profile_id);
                this.edit(cx, |s| {
                    s.game_profiles.remove(&def_key);
                });
                this.check_auto_profile(cx);
                this.toast(
                    cx,
                    if has_default {
                        format!("{def_name} now follows the Default profile.")
                    } else {
                        format!("{def_name} has no own profile. Save a profile on the Theme tab and set it as Default, or pick a profile here.")
                    },
                );
            })),
        );
        for (pid, pname) in &profiles {
            let active = mapped == *pid;
            let pid_owned = pid.clone();
            let pname_owned = pname.clone();
            let map_key = key.to_string();
            let map_name = name.to_string();
            chips = chips.child(
                btn_small(format!("game-profile-{key}-{pid}"), pname.clone(), !active).on_click(
                    cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let pk = pid_owned.clone();
                        let mk = map_key.clone();
                        this.edit(cx, move |s| {
                            s.game_profiles.insert(mk, pk);
                        });
                        this.check_auto_profile(cx);
                        this.toast(cx, format!("{map_name} now loads the profile {pname_owned}."));
                    }),
                ),
            );
        }
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .w_full()
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(MUTED))
                    .child(format!("PROFILE · {}", name.to_uppercase())),
            )
            .child(div().flex_1().min_w(px(0.0)).child(chips))
    }

    /// Auto game profiles part of the Profiles card: one switch and one row per game.
    fn auto_profiles_block(&mut self, cx: &mut Context<Self>) -> Div {
        let auto_on = self.state.auto_profiles;
        let auto_toggle = toggle(
            "profiles-auto",
            "Load a game profile when the game starts",
            Some("Windows: when a supported game runs, Noraway loads the profile picked for it, or the Default profile when the game has none. When the game closes, it puts back the profile or the settings you had before. Noraway reads only the running process name.".into()),
            auto_on,
        )
        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
            let on = !this.state.auto_profiles;
            this.edit(cx, |s| s.auto_profiles = on);
            this.check_auto_profile(cx);
            this.toast(cx, if on { "Auto game profiles are on." } else { "Auto game profiles are off." });
        }));

        // List the common games, every game found installed on this PC and any
        // other game that already has a mapping.
        let mut shown: Vec<(String, String)> = Vec::new();
        for spec in noraway_core::games::CATALOG {
            if !spec.common && !self.state.game_profiles.contains_key(spec.key) {
                continue;
            }
            shown.push((spec.key.to_string(), spec.name.to_string()));
        }
        for info in &self.shared.games {
            if (info.installed.is_some() || info.manual) && !shown.iter().any(|(k, _)| k == &info.key) {
                shown.push((info.key.clone(), info.name.clone()));
            }
        }
        for game in &self.state.manual_games {
            if !shown.iter().any(|(k, _)| k == &game.key) {
                shown.push((game.key.clone(), game.name.clone()));
            }
        }
        for key in self.state.game_profiles.keys() {
            if !shown.iter().any(|(k, _)| k == key) {
                shown.push((key.clone(), noraway_core::games::name_for(key)));
            }
        }
        let mut rows = div().flex().flex_col().gap(px(9.0)).w_full();
        for (key, name) in shown {
            rows = rows.child(self.profile_picker(cx, &key, &name));
        }
        let note = if crate::platform::game_detection_supported() {
            "Common games and installed games found on this PC are listed here. Pick Default or a saved profile for each game. Noraway finds a running game by its process name only (read-only) and loads the profile picked for it. When the game has none, the Default profile loads, if one is set. Your saved profiles are not changed. If two games run, a running game with its own profile wins; when the games close, your earlier profile or settings come back. Noraway never touches game files, game configs, registry keys or anti-cheat."
        } else {
            "Game detection is in the Windows build only. On this system nothing switches by itself; Load works as before."
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(auto_toggle)
            .child(rows)
            .child(div().text_size(px(11.0)).text_color(c(DIM)).line_height(px(16.0)).child(note))
    }

    // ---------- backup file ----------

    /// Ask for a file name, then write the backup file there.
    pub fn export_backup(&mut self, cx: &mut Context<Self>) {
        let dir = dialog_dir();
        let rx = cx.prompt_for_new_path(&dir, Some("noraway-backup.json"));
        let text = export_bundle(&self.state);
        cx.spawn(async move |this, cx| {
            let result = rx.await;
            let _ = this.update(cx, |app, cx| match result {
                Ok(Ok(Some(path))) => {
                    let path = if path.extension().is_none() {
                        path.with_extension("json")
                    } else {
                        path
                    };
                    match std::fs::write(&path, text) {
                        Ok(()) => app.toast(cx, format!("Backup saved: {}", path.display())),
                        Err(e) => app.toast(cx, format!("Could not save the backup: {e}.")),
                    }
                }
                Ok(Ok(None)) | Err(_) => app.toast(cx, "Export cancelled."),
                Ok(Err(e)) => app.toast(cx, format!("Could not open the save window: {e}.")),
            });
        })
        .detach();
    }

    /// Ask for a backup file, then read it into the current settings.
    pub fn import_backup(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import backup".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = rx.await;
            let _ = this.update(cx, |app, cx| match result {
                Ok(Ok(Some(paths))) => {
                    let Some(path) = paths.first() else {
                        app.toast(cx, "Import cancelled.");
                        return;
                    };
                    match std::fs::read_to_string(path) {
                        Ok(text) => match import_bundle(&mut app.state, &text) {
                            Ok(summary) => {
                                app.after_change(cx);
                                // Send the imported hand-added games and switches to
                                // the watcher at once, so their cards and switches
                                // show as soon as the new game list lands.
                                app.sync_manual_games();
                                app.sync_optimizers();
                                // The backup may hold another tray and start-up choice.
                                if crate::platform::tray_supported() {
                                    let _ = crate::platform::set_autostart(app.state.tray.start_with_windows);
                                }
                                let manual_note = if summary.manual > 0 {
                                    format!(" ({} hand-added games)", summary.manual)
                                } else {
                                    String::new()
                                };
                                app.toast(cx, format!("Imported all settings from the backup{manual_note}."));
                            }
                            Err(msg) => app.toast(cx, msg),
                        },
                        Err(e) => app.toast(cx, format!("Could not read that file: {e}.")),
                    }
                }
                Ok(Ok(None)) | Err(_) => app.toast(cx, "Import cancelled."),
                Ok(Err(e)) => app.toast(cx, format!("Could not open the file window: {e}.")),
            });
        })
        .detach();
    }

    /// Backup card: Export and Import buttons.
    pub fn backup_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        card()
            .mb(px(16.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Backup file"))
                    .child(badge("JSON", ACCENT)),
            )
            .child(muted("Export saves all Noraway settings in one .json file: player name, mouse, crosshair, theme, optimizer switches, hand-added games, Tools settings, profiles with the Default profile and game picks, tray, auto game profiles, session log and update check. Import loads that file here, so the same file sets up a new PC. Older backups still import and keep the settings they do not hold. A bad file says why and changes nothing."))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        btn_primary("backup-export", "Export backup…").on_click(
                            cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.export_backup(cx);
                            }),
                        ),
                    )
                    .child(
                        btn_ghost("backup-import", "Import backup…").on_click(
                            cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.import_backup(cx);
                            }),
                        ),
                    ),
            )
            .child(div().text_size(px(11.)).text_color(c(DIM)).child("Imported profiles, game picks and switches work at once. No account and no server are used. Runtime-only values (crash-recovery records and the last update check time) stay on this PC."))
            .into_any_element()
    }

    // ---------- tray and start-up ----------

    /// Tray and start-up card (Windows only; other systems see a short note).
    pub fn tray_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !crate::platform::tray_supported() {
            return card()
                .mb(px(16.))
                .gap(px(10.))
                .child(h2("Tray and start-up"))
                .child(note_box(
                    "The tray icon, close to tray and Start with Windows are for the Windows app only. On this system Noraway starts as a normal window.",
                    DIM,
                ))
                .into_any_element();
        }

        let close_to_tray = self.state.tray.close_to_tray;
        let start_minimized = self.state.tray.start_minimized;
        let start_with_windows = self.state.tray.start_with_windows;

        card()
            .mb(px(16.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(h2("Tray and start-up"))
                    .child(badge("WINDOWS", ACCENT)),
            )
            .child(muted("The Noraway icon stays in the tray area next to the clock while the app runs. Left click the icon to open the window. Right click it for Open and Exit."))
            .child(
                toggle(
                    "tray-close",
                    "Close to tray",
                    Some("The window close button hides Noraway to the tray. Noraway keeps running. Pick Exit Noraway in the tray menu to quit.".into()),
                    close_to_tray,
                )
                .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let on = !this.state.tray.close_to_tray;
                    this.edit(cx, |s| s.tray.close_to_tray = on);
                    this.toast(
                        cx,
                        if on {
                            "Close button hides Noraway to the tray."
                        } else {
                            "Close button quits Noraway."
                        },
                    );
                })),
            )
            .child(
                toggle(
                    "tray-minimized",
                    "Start minimized",
                    Some("Noraway starts hidden in the tray. Click the tray icon to open the window.".into()),
                    start_minimized,
                )
                .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let on = !this.state.tray.start_minimized;
                    this.edit(cx, |s| s.tray.start_minimized = on);
                    this.toast(
                        cx,
                        if on {
                            "Noraway will start hidden in the tray."
                        } else {
                            "Noraway will start with its window open."
                        },
                    );
                })),
            )
            .child(
                toggle(
                    "tray-autostart",
                    "Start with Windows",
                    Some("Adds one value for Noraway to your Windows user Run key. Turning it off removes that value.".into()),
                    start_with_windows,
                )
                .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    let want = !this.state.tray.start_with_windows;
                    match crate::platform::set_autostart(want) {
                        Ok(()) => {
                            this.edit(cx, |s| s.tray.start_with_windows = want);
                            this.toast(
                                cx,
                                if want {
                                    "Noraway will start with Windows."
                                } else {
                                    "Noraway will not start with Windows."
                                },
                            );
                        }
                        Err(msg) => this.toast(cx, msg),
                    }
                })),
            )
            .child(div().text_size(px(11.)).text_color(c(DIM)).child("Start with Windows changes only the Noraway value in HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run. It does not touch game files or game settings."))
            .into_any_element()
    }

    // ---------- first-run tour ----------

    /// Four-step tour on the first start: choose a crosshair, try the
    /// optimizer, try the mouse tools and allow admin rights. Hidden after
    /// Finish or Skip.
    pub fn tour_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.state.started || self.state.first_run_tour_done {
            return div().into_any_element();
        }
        let step = self.tour_step.min(3);
        let (title, text, primary_label): (&'static str, &'static str, &'static str) = match step {
            0 => (
                "Choose a crosshair",
                "Open Crosshair, pick a preset or edit your own values, then turn the overlay on with the switch. On Windows the overlay key hides and shows the crosshair in game.",
                "Open Crosshair",
            ),
            1 => (
                "Set up the optimizer",
                "Open Optimizer to choose the games that get High priority while they run. Each game has its own switch. Nothing in a game folder or the registry is changed.",
                "Open Optimizer",
            ),
            2 => (
                "Mouse tools and input speed",
                "Open Mouse for the polling rate check and double-click test, and Noraway speed to raise the app timer precision and priority while you play.",
                "Open Mouse",
            ),
            _ => (
                "Allow admin rights (optional)",
                "On Windows, Noraway can ask for administrator rights to change game priority and the power plan. The crosshair, speed numbers, mouse tools and profiles work without admin rights.",
                "Finish tour",
            ),
        };
        let primary = btn_primary("tour-next", primary_label).on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| match step {
            0 => {
                this.screen = Screen::Crosshair;
                this.tour_step = 1;
                cx.notify();
            }
            1 => {
                this.screen = Screen::Optimizer;
                this.tour_step = 2;
                cx.notify();
            }
            2 => {
                this.screen = Screen::Mouse;
                this.tour_step = 3;
                cx.notify();
            }
            _ => {
                this.tour_step = 0;
                this.edit(cx, |s| s.first_run_tour_done = true);
                this.toast(cx, "Tour done. Every setting stays on its tab.");
            }
        }));
        let mut buttons = div().flex().items_center().gap(px(8.0));
        if step > 0 {
            buttons = buttons.child(
                btn_ghost("tour-back", "Back").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.tour_step = this.tour_step.saturating_sub(1);
                    cx.notify();
                })),
            );
        }
        buttons = buttons.child(primary);
        card()
            .mb(px(16.0))
            .border_color(ca(ACCENT, 0.55))
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(badge("FIRST STEPS", ACCENT))
                            .child(div().text_size(px(11.5)).text_color(c(MUTED)).child(format!("Step {} of 4", step + 1))),
                    )
                    .child(btn_small("tour-skip", "Skip tour", true).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        this.tour_step = 0;
                        this.edit(cx, |s| s.first_run_tour_done = true);
                        this.toast(cx, "Tour skipped. Every setting stays on its tab.");
                    }))),
            )
            .child(div().text_size(px(16.0)).font_weight(FontWeight::BOLD).child(title))
            .child(div().text_size(px(12.0)).text_color(c(MUTED)).line_height(px(18.0)).child(text))
            .child(buttons.child(div().text_size(px(11.0)).text_color(c(DIM)).child("You can change every setting later.")))
            .into_any_element()
    }

    // ---------- diagnostics ----------

    /// Plain-text report of the app and system facts that help with bug reports.
    pub fn diagnostics_report(&self) -> String {
        let version = crate::updater::app_version().to_string();
        let overlay_key = self.state.crosshair.overlay_hotkey.clone();
        let update = self.update_status_line();
        let state_path = noraway_core::state::state_file_path().display().to_string();
        let input_source = if self.shared.monitor.source.is_raw() { "Raw Input" } else { "not connected" };
        build_report(&DiagnosticsInput {
            version: &version,
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            admin: self.admin_state(),
            overlay_hotkey: &overlay_key,
            overlay_enabled: self.state.crosshair.enabled,
            input_source,
            devices: &self.shared.monitor.devices,
            update_status: &update,
            state_path: &state_path,
        })
    }

    /// Diagnostics card on the Theme tab with a Copy report button.
    pub fn diagnostics_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let report = self.diagnostics_report();
        let mut lines = div().flex().flex_col().gap(px(2.0));
        for line in report.lines() {
            let shown = if line.trim().is_empty() { " ".to_string() } else { line.to_string() };
            lines = lines.child(div().text_size(px(11.5)).text_color(c(MUTED)).child(shown));
        }
        card()
            .mb(px(16.0))
            .gap(px(12.0))
            .child(div().flex().items_center().justify_between().child(h2("Diagnostics")).child(badge("PLAIN TEXT", ACCENT)))
            .child(muted("A short plain-text report for bug reports: version, system, admin state, overlay state and key, input devices, update status and the state file path. It holds no player name and no game data."))
            .child(div().p(px(12.0)).rounded(px(12.0)).bg(c(INSET)).border_1().border_color(c(BORDER_SOFT)).child(lines))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(btn_primary("diag-copy", "Copy report").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        let text = this.diagnostics_report();
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        this.toast(cx, "Diagnostics report copied to the clipboard.");
                    }))),
            )
            .child(div().text_size(px(11.)).text_color(c(DIM)).child("Paste the report into a bug report or an issue. The report is made fresh each time this tab is drawn."))
            .into_any_element()
    }
}
