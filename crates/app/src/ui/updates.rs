//! Update notice, update buttons, and the Windows administrator question.
//!
//! The update banner sits under the header on every screen. The start screen
//! and the Theme tab also show a full update panel. Update state is read from
//! GitHub Releases; a failed check says "could not check", never "up to date".

use std::sync::mpsc::{Receiver, Sender, TryRecvError};

use gpui::prelude::*;
use gpui::*;
use noraway_core::types::UpdateCheckMode;
use noraway_core::update::{RELEASES_PAGE, UpdateInfo, should_auto_check};

use crate::updater::{self, UpdaterEvent};

use super::theme::*;
use super::widgets::*;
use super::NorawayApp;

/// Windows can ask for admin rights. Other systems cannot raise game priority.
pub fn admin_supported() -> bool {
    cfg!(windows)
}

fn is_admin() -> bool {
    #[cfg(windows)]
    {
        crate::platform::win::elevate::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Windows error code when the person cancels the UAC question.
const ERROR_CANCELLED: u32 = 1223;
/// `ShellExecute` access-denied value, also returned when the person says No.
const SE_ERR_ACCESSDENIED: u32 = 5;

/// What happened to one Windows administrator question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdminOutcome {
    /// The person allowed it and the elevated copy is starting.
    Allowed,
    /// The person said No or closed the Windows question. This is not an error.
    Cancelled,
    /// Windows refused before showing the question (the text says why).
    Failed(String),
}

/// Map the answer of one "runas" request to an outcome. A cancel is a normal
/// answer, not an error: the app stays open as a normal user.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn admin_outcome(ok: bool, last_error: u32) -> AdminOutcome {
    if ok {
        AdminOutcome::Allowed
    } else if last_error == ERROR_CANCELLED || last_error == SE_ERR_ACCESSDENIED {
        AdminOutcome::Cancelled
    } else {
        AdminOutcome::Failed(format!(
            "Windows could not open the administrator question (error {last_error}). Noraway keeps running normally."
        ))
    }
}

#[cfg(windows)]
fn relaunch_as_admin() -> AdminOutcome {
    match crate::platform::win::elevate::relaunch_elevated() {
        Ok(attempt) => admin_outcome(attempt.ok, attempt.last_error),
        Err(msg) => AdminOutcome::Failed(msg),
    }
}

#[cfg(not(windows))]
fn relaunch_as_admin() -> AdminOutcome {
    AdminOutcome::Failed("Administrator rights are only used on Windows.".to_string())
}

#[derive(Clone, Debug)]
pub enum UpdatePhase {
    Idle,
    Checking,
    UpToDate(UpdateInfo),
    Available(UpdateInfo),
    Failed(String),
}

pub struct UpdateUi {
    pub phase: UpdatePhase,
    /// Download progress in bytes (done, total).
    pub download: Option<(u64, u64)>,
    pub banner_hidden: bool,
    pub error: Option<String>,
    pub applying: bool,
    tx: Sender<UpdaterEvent>,
    rx: Receiver<UpdaterEvent>,
}

impl UpdateUi {
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            phase: UpdatePhase::Idle,
            download: None,
            banner_hidden: false,
            error: None,
            applying: false,
            tx,
            rx,
        }
    }
}

/// One step after an administrator question is answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminStep {
    /// The elevated copy is starting: quit this copy normally.
    pub quit: bool,
    /// Plain text for the toast, when there is something to say.
    pub toast: Option<String>,
}

pub struct AdminUi {
    pub elevated: bool,
    pub declined: bool,
    pub error: Option<String>,
    /// True while the Windows administrator question is open.
    pub asking: bool,
    rx: Option<Receiver<AdminOutcome>>,
}

impl AdminUi {
    pub fn new() -> Self {
        Self {
            elevated: is_admin(),
            declined: false,
            error: None,
            asking: false,
            rx: None,
        }
    }

    /// True when a new question can start: not elevated and none open now.
    pub fn can_ask(&self) -> bool {
        !self.elevated && !self.asking
    }

    /// Apply the answer to one administrator question. A cancel never sets an
    /// error and never quits: the app goes back to normal and stays open.
    pub fn finish(&mut self, outcome: AdminOutcome) -> AdminStep {
        self.asking = false;
        self.rx = None;
        match outcome {
            AdminOutcome::Allowed => {
                self.declined = false;
                self.error = None;
                AdminStep { quit: true, toast: None }
            }
            AdminOutcome::Cancelled => {
                self.declined = true;
                self.error = None;
                AdminStep {
                    quit: false,
                    toast: Some(
                        "Cancelled. Noraway keeps running normally; optimizer changes need administrator rights.".to_string(),
                    ),
                }
            }
            AdminOutcome::Failed(msg) => {
                self.declined = true;
                let toast = msg.clone();
                self.error = Some(msg);
                AdminStep { quit: false, toast: Some(toast) }
            }
        }
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fmt_bytes(n: u64) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 1024 {
        format!("{:.0} KB", n as f64 / 1024.0)
    } else {
        format!("{n} B")
    }
}

impl NorawayApp {
    /// Called once when the app starts. Checks GitHub only when the saved
    /// schedule allows it (on launch, once a week, or never).
    pub fn init_updates(&mut self, cx: &mut Context<Self>) {
        self.admin_ui = AdminUi::new();
        if should_auto_check(self.state.update_check, self.state.last_update_check_unix, now_unix()) {
            self.check_updates(cx);
        }
    }

    /// Re-read the current elevation state, so opening the app as administrator
    /// (or the token changing) is always shown correctly. Returns true on change.
    pub fn refresh_admin(&mut self) -> bool {
        if !admin_supported() {
            return false;
        }
        let elevated = is_admin();
        if elevated != self.admin_ui.elevated {
            self.admin_ui.elevated = elevated;
            if elevated {
                self.admin_ui.declined = false;
                self.admin_ui.error = None;
            }
            return true;
        }
        false
    }

    /// Some(true/false) when this system uses admin rights, None on other systems.
    pub fn admin_state(&self) -> Option<bool> {
        if admin_supported() {
            Some(self.admin_ui.elevated)
        } else {
            None
        }
    }

    /// One plain line about the last update check, for the diagnostics report.
    pub fn update_status_line(&self) -> String {
        match &self.update_ui.phase {
            UpdatePhase::Idle => "not checked yet".to_string(),
            UpdatePhase::Checking => "checking now".to_string(),
            UpdatePhase::UpToDate(info) => format!("up to date ({})", info.latest),
            UpdatePhase::Available(info) => format!("new version {} available (you have {})", info.latest, info.current),
            UpdatePhase::Failed(msg) => format!("could not check: {msg}"),
        }
    }

    /// Ask GitHub for the latest release. Manual checks always run.
    pub fn check_updates(&mut self, cx: &mut Context<Self>) {
        if matches!(self.update_ui.phase, UpdatePhase::Checking) || self.update_ui.download.is_some() || self.update_ui.applying {
            return;
        }
        self.update_ui.phase = UpdatePhase::Checking;
        self.update_ui.error = None;
        self.update_ui.banner_hidden = false;
        updater::spawn_check(updater::app_version().to_string(), self.update_ui.tx.clone());
        cx.notify();
    }

    /// Read results from the background update thread.
    pub fn poll_updates(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        loop {
            match self.update_ui.rx.try_recv() {
                Ok(UpdaterEvent::Checked(result)) => {
                    match result {
                        Ok(info) => {
                            if info.available {
                                self.update_ui.phase = UpdatePhase::Available(info);
                                self.update_ui.banner_hidden = false;
                            } else {
                                self.update_ui.phase = UpdatePhase::UpToDate(info);
                            }
                        }
                        Err(msg) => {
                            self.update_ui.phase = UpdatePhase::Failed(msg);
                        }
                    }
                    // Remember when a check finished so the weekly schedule works.
                    self.edit(cx, |s| s.last_update_check_unix = now_unix());
                    changed = true;
                }
                Ok(UpdaterEvent::Progress { done, total }) => {
                    self.update_ui.download = Some((done, total));
                    changed = true;
                }
                Ok(UpdaterEvent::Ready { path }) => {
                    changed = true;
                    self.apply_update(path, cx);
                    break;
                }
                Ok(UpdaterEvent::Failed(msg)) => {
                    self.update_ui.download = None;
                    self.update_ui.applying = false;
                    self.update_ui.error = Some(msg.clone());
                    self.toast(cx, format!("Update failed: {msg}"));
                    changed = true;
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Start the download of the update file for this system.
    pub fn begin_update(&mut self, cx: &mut Context<Self>) {
        if self.update_ui.download.is_some() || self.update_ui.applying {
            return;
        }
        let asset = match &self.update_ui.phase {
            UpdatePhase::Available(info) => info.asset.clone(),
            _ => None,
        };
        let Some(asset) = asset else {
            self.update_ui.error = Some("This release has no update file for this system.".to_string());
            cx.notify();
            return;
        };
        self.update_ui.error = None;
        self.update_ui.banner_hidden = false;
        self.update_ui.download = Some((0, asset.size));
        updater::spawn_download(asset, self.update_ui.tx.clone());
        cx.notify();
    }

    /// The new program is ready on disk. Start the restart helper or the new
    /// program first, then put everything back and quit. If the start fails,
    /// the app stays open and shows the reason.
    fn apply_update(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        if self.update_ui.applying {
            return;
        }
        self.update_ui.applying = true;
        match updater::launch_restarted(&path) {
            Ok(()) => {
                self.shutdown();
                cx.quit();
            }
            Err(e) => {
                self.update_ui.applying = false;
                self.update_ui.download = None;
                self.update_ui.error = Some(e.clone());
                self.toast(cx, e);
                cx.notify();
            }
        }
    }

    // ---------- Windows administrator question ----------

    /// Open the normal Windows UAC prompt to restart Noraway as administrator.
    ///
    /// The prompt runs on a worker thread. The shell pumps Windows messages
    /// while the question is open; calling it in the click handler (inside the
    /// window's message handler) re-enters the app and crashes it. The answer
    /// is read in `poll_admin` on the normal poll loop.
    pub fn ask_admin(&mut self, cx: &mut Context<Self>) {
        if !admin_supported() || !self.admin_ui.can_ask() {
            return;
        }
        self.admin_ui.asking = true;
        self.admin_ui.declined = false;
        self.admin_ui.error = None;
        let (tx, rx) = std::sync::mpsc::channel::<AdminOutcome>();
        let spawned = std::thread::Builder::new()
            .name("noraway-admin".to_string())
            .spawn(move || {
                let _ = tx.send(relaunch_as_admin());
            });
        match spawned {
            Ok(_) => {
                self.admin_ui.rx = Some(rx);
                cx.notify();
            }
            Err(e) => {
                let step = self.admin_ui.finish(AdminOutcome::Failed(format!(
                    "Noraway could not start the administrator question ({e})."
                )));
                if let Some(text) = step.toast {
                    self.toast(cx, text);
                }
                cx.notify();
            }
        }
    }

    /// Read the answer of the Windows administrator question. Called from the
    /// poll loop, never from a window message handler.
    pub fn poll_admin(&mut self, cx: &mut Context<Self>) {
        let outcome = match self.admin_ui.rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(outcome)) => Some(outcome),
            Some(Err(TryRecvError::Disconnected)) => Some(AdminOutcome::Failed(
                "Windows did not answer the administrator question. Noraway keeps running normally.".to_string(),
            )),
            _ => None,
        };
        let Some(outcome) = outcome else {
            return;
        };
        let step = self.admin_ui.finish(outcome);
        if step.quit {
            // The elevated copy is starting. Put every optimizer change back
            // and quit this normal copy the same way the tray Exit does.
            self.shutdown();
            cx.quit();
            return;
        }
        if let Some(text) = step.toast {
            self.toast(cx, text);
        }
        cx.notify();
    }

    /// "Not now" in the in-app question. The app keeps running normally.
    pub fn decline_admin(&mut self, cx: &mut Context<Self>) {
        self.admin_ui.declined = true;
        self.toast(cx, "Noraway keeps running normally. Optimizer changes need admin rights.");
        cx.notify();
    }

    fn update_text(&self) -> (String, u32) {
        match &self.update_ui.phase {
            UpdatePhase::Idle => {
                let text = match self.state.update_check {
                    UpdateCheckMode::Launch => "Noraway checks GitHub for a new release when it starts. Press Check for updates to ask now.",
                    UpdateCheckMode::Weekly => "Noraway checks GitHub for a new release about once a week. Press Check for updates to ask now.",
                    UpdateCheckMode::Off => "Automatic update checks are off. Press Check for updates to ask GitHub now.",
                };
                (text.to_string(), MUTED)
            }
            UpdatePhase::Checking => ("Checking GitHub for the newest release…".to_string(), MUTED),
            UpdatePhase::UpToDate(info) => (format!("You are up to date. Version {} is the newest release.", info.latest), GOOD),
            UpdatePhase::Available(info) => {
                if let Some(err) = &self.update_ui.error {
                    (format!("Update failed: {err} You still have version {}. Press Update now to try again.", info.current), DANGER)
                } else if let Some((done, total)) = self.update_ui.download {
                    if self.update_ui.applying {
                        ("Update downloaded. Restarting into the new version…".to_string(), GOOD)
                    } else if total > 0 {
                        let pct = ((done as f64 / total as f64) * 100.0).clamp(0.0, 100.0);
                        (format!("Downloading version {}… {pct:.0}% ({done} of {total} bytes). Noraway restarts by itself when the download is done.", info.latest), ACCENT)
                    } else {
                        (format!("Downloading version {}… {} so far. Noraway restarts by itself when the download is done.", info.latest, fmt_bytes(done)), ACCENT)
                    }
                } else {
                    (format!("New version {} is available. You have {}. Press Update now: Noraway downloads it, installs it and starts the new version.", info.latest, info.current), WARN)
                }
            }
            UpdatePhase::Failed(msg) => (format!("Could not check for updates. {msg} Noraway is not claiming that you are up to date."), WARN),
        }
    }

    fn update_actions(&mut self, cx: &mut Context<Self>, id_prefix: &'static str) -> AnyElement {
        let checking = matches!(self.update_ui.phase, UpdatePhase::Checking);
        let available = matches!(self.update_ui.phase, UpdatePhase::Available(_));
        let busy = self.update_ui.download.is_some() || self.update_ui.applying;
        let check_label = if checking { "Checking…" } else { "Check for updates" };
        let mut row = div().flex().items_center().gap(px(8.0));
        row = row.child(
            btn_ghost(format!("{id_prefix}-check"), check_label).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                this.check_updates(cx);
                this.toast(cx, "Checking GitHub Releases for updates…");
            })),
        );
        if available {
            let label = if busy {
                if let Some((done, total)) = self.update_ui.download {
                    if total > 0 {
                        format!("Updating… {}%", ((done as f64 / total as f64) * 100.0).clamp(0.0, 100.0))
                    } else {
                        "Updating…".to_string()
                    }
                } else {
                    "Updating…".to_string()
                }
            } else if self.update_ui.error.is_some() {
                "Try update again".to_string()
            } else {
                "Update now".to_string()
            };
            row = row.child(
                btn_primary(format!("{id_prefix}-now"), label).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.begin_update(cx);
                })),
            );
        }
        row.into_any_element()
    }

    /// Full update panel for the start screen and the Theme tab.
    pub fn update_notice(&mut self, cx: &mut Context<Self>, id_prefix: &'static str) -> AnyElement {
        let (text, tone) = self.update_text();
        let actions = self.update_actions(cx, id_prefix);
        let version = updater::app_version();
        let _ = RELEASES_PAGE;
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(div().flex().items_center().gap(px(8.0)).child(h2("App update")).child(badge(format!("v{version}"), ACCENT)))
                    .child(div().text_size(px(11.0)).text_color(c(DIM)).child("GitHub Releases")),
            )
            .child(note_box(text, tone))
            .child(actions)
            .child(self.update_schedule_row(cx, id_prefix))
            .into_any_element()
    }

    /// Row with the automatic update check schedule: On launch, Weekly or Off.
    fn update_schedule_row(&mut self, cx: &mut Context<Self>, id_prefix: &'static str) -> AnyElement {
        let current = self.state.update_check;
        let mut seg = seg_group();
        for mode in UpdateCheckMode::ALL {
            seg = seg.child(
                seg_item(format!("{id_prefix}-sched-{}", mode.id()), mode.label(), mode == current).on_click(
                    cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                        if this.state.update_check == mode {
                            return;
                        }
                        this.edit(cx, |s| s.update_check = mode);
                        let msg = match mode {
                            UpdateCheckMode::Launch => "Automatic update checks: when Noraway starts.",
                            UpdateCheckMode::Weekly => "Automatic update checks: about once a week.",
                            UpdateCheckMode::Off => "Automatic update checks are off. The Check button still works.",
                        };
                        this.toast(cx, msg);
                        if matches!(this.update_ui.phase, UpdatePhase::Idle)
                            && should_auto_check(mode, this.state.last_update_check_unix, now_unix())
                        {
                            this.check_updates(cx);
                        }
                    }),
                ),
            );
        }
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(div().text_size(px(11.5)).text_color(c(MUTED)).child("Automatic update checks"))
            .child(seg)
            .into_any_element()
    }

    /// Update panel inside a card (Theme tab).
    pub fn update_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        card().mt(px(16.0)).child(self.update_notice(cx, "theme-update")).into_any_element()
    }

    /// Banner under the header on every screen while a new release is waiting.
    pub fn update_banner(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let UpdatePhase::Available(info) = &self.update_ui.phase else {
            return div().into_any_element();
        };
        if self.update_ui.banner_hidden && self.update_ui.download.is_none() && !self.update_ui.applying {
            return div().into_any_element();
        }
        let latest = info.latest.clone();
        let latest_for_toast = latest.clone();
        let current = info.current.clone();
        let (text, tone) = self.update_text();
        let busy = self.update_ui.download.is_some() || self.update_ui.applying;
        let mut buttons = div().flex().items_center().gap(px(8.0));
        if !busy {
            buttons = buttons.child(
                btn_primary("banner-update-now", "Update now").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.begin_update(cx);
                })),
            );
            buttons = buttons.child(
                btn_ghost("banner-update-later", "Later").on_click(cx.listener(move |this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.update_ui.banner_hidden = true;
                    this.toast(cx, format!("Update {latest_for_toast} is still on the Theme tab and the start screen."));
                    cx.notify();
                })),
            );
        }
        div()
            .id("update-banner")
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .mx(px(22.0))
            .mb(px(8.0))
            .px(px(16.0))
            .py(px(10.0))
            .rounded(px(14.0))
            .bg(ca(tone, 0.10))
            .border_1()
            .border_color(ca(tone, 0.38))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1().min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(badge("UPDATE AVAILABLE", tone))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::BOLD).child(format!("Noraway {latest} is ready — you have {current}"))),
                    )
                    .child(div().text_size(px(11.5)).text_color(c(MUTED)).line_height(px(16.0)).child(text)),
            )
            .child(buttons)
            .into_any_element()
    }

    fn admin_text(&self) -> (String, u32) {
        if self.admin_ui.elevated {
            ("Noraway is running as administrator. Optimizer changes can be applied.".to_string(), GOOD)
        } else if self.admin_ui.asking {
            (
                "Waiting for the Windows administrator question. Choose Yes or No in the Windows prompt. Noraway keeps running normally until you answer.".to_string(),
                WARN,
            )
        } else if let Some(err) = &self.admin_ui.error {
            (format!("{err} Optimizer changes need admin rights. Noraway keeps running normally."), WARN)
        } else if self.admin_ui.declined {
            ("You did not allow admin rights. Noraway keeps running normally, but optimizer changes need admin rights. Use Allow admin if you change your mind.".to_string(), WARN)
        } else {
            ("Noraway needs admin rights to apply optimizer changes — Allow / Cancel. Allow opens the normal Windows question. If you cancel, Noraway keeps running normally, but optimizer changes need admin.".to_string(), WARN)
        }
    }

    /// The administrator question and status. Used on the start screen, the
    /// Optimizer tab and the Theme tab. Empty on systems other than Windows.
    pub fn admin_notice(&mut self, cx: &mut Context<Self>, id_prefix: &'static str) -> AnyElement {
        if !admin_supported() {
            return div().into_any_element();
        }
        let (text, tone) = self.admin_text();
        let mut col = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(h2("Administrator rights"))
                    .child(badge(if self.admin_ui.elevated { "RUNNING AS ADMIN" } else { "ADMIN REQUIRED" }, tone)),
            )
            .child(note_box(text, tone));
        if !self.admin_ui.elevated {
            if self.admin_ui.asking {
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(badge("WAITING FOR WINDOWS", WARN))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(c(MUTED))
                                .child("The Windows administrator question is open. Noraway keeps running normally while it waits."),
                        ),
                );
            } else {
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            btn_primary(format!("{id_prefix}-admin-allow"), "Allow admin (Windows prompt)").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.ask_admin(cx);
                            })),
                        )
                        .child(
                            btn_ghost(format!("{id_prefix}-admin-cancel"), "Cancel").on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                                this.decline_admin(cx);
                            })),
                        ),
                );
            }
        }
        col.into_any_element()
    }

    /// Full card with the administrator question (Optimizer and Theme tabs).
    pub fn admin_card(&mut self, cx: &mut Context<Self>, id_prefix: &'static str) -> AnyElement {
        if !admin_supported() {
            return div().into_any_element();
        }
        card().child(self.admin_notice(cx, id_prefix)).into_any_element()
    }

    /// Small header badge. Shows admin state, and a quick update button.
    pub fn header_update_chip(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().flex().items_center().gap(px(6.0));
        if admin_supported() {
            if self.admin_ui.elevated {
                row = row.child(badge("ADMIN", GOOD));
            } else {
                let asking = self.admin_ui.asking;
                let chip = div()
                    .id("header-admin-chip")
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .bg(ca(WARN, 0.14))
                    .border_1()
                    .border_color(ca(WARN, 0.28))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(WARN))
                    .child(if asking { "WAITING FOR WINDOWS" } else { "ALLOW ADMIN" });
                row = row.child(if asking {
                    chip
                } else {
                    chip.cursor_pointer()
                        .hover(|s| s.bg(ca(WARN, 0.24)))
                        .on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                            this.ask_admin(cx);
                        }))
                });
            }
        }
        if let UpdatePhase::Available(info) = &self.update_ui.phase {
            let label = if self.update_ui.download.is_some() { "Updating…".to_string() } else { format!("Update {}", info.latest) };
            row = row.child(
                btn_small("header-update-chip", label, false).on_click(cx.listener(|this: &mut NorawayApp, _: &ClickEvent, _w, cx| {
                    this.begin_update(cx);
                })),
            );
        } else {
            row = row.child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(c(DIM)).child(format!("v{}", updater::app_version())));
        }
        row.into_any_element()
    }
}

#[cfg(test)]
mod admin_tests {
    // Name only the items used: `use super::*` would also pull in GPUI's own
    // `test` macro and shadow the built-in `#[test]` attribute.
    use super::{admin_outcome, AdminOutcome, AdminUi, ERROR_CANCELLED, SE_ERR_ACCESSDENIED};

    #[test]
    fn cancelled_uac_question_is_not_an_error_and_keeps_the_app_open() {
        let outcome = admin_outcome(false, ERROR_CANCELLED);
        assert_eq!(outcome, AdminOutcome::Cancelled);

        let mut admin = AdminUi::new();
        admin.asking = true;
        let step = admin.finish(outcome);
        assert!(!step.quit, "a cancel must not quit the app");
        assert!(!admin.elevated);
        assert!(admin.declined);
        assert!(admin.error.is_none(), "a cancel must not show an error");
        assert!(!admin.asking, "the waiting state must end after a cancel");
        let toast = step.toast.expect("a cancel shows a calm toast");
        assert!(toast.to_lowercase().contains("cancelled"));
        assert!(
            !toast.to_lowercase().contains("error"),
            "a cancel toast must not talk about an error: {toast}"
        );
        assert!(admin.can_ask(), "the person can press Allow admin again after a cancel");
    }

    #[test]
    fn access_denied_from_the_uac_question_counts_as_a_cancel() {
        assert_eq!(admin_outcome(false, SE_ERR_ACCESSDENIED), AdminOutcome::Cancelled);
    }

    #[test]
    fn allowed_uac_question_quits_the_normal_copy_with_no_error() {
        assert_eq!(admin_outcome(true, 0), AdminOutcome::Allowed);
        let mut admin = AdminUi::new();
        admin.asking = true;
        admin.declined = true;
        admin.error = Some("old text".to_string());
        let step = admin.finish(AdminOutcome::Allowed);
        assert!(step.quit, "an allowed question quits the normal copy");
        assert!(step.toast.is_none());
        assert!(!admin.asking);
        assert!(!admin.declined);
        assert!(admin.error.is_none());
    }

    #[test]
    fn failed_prompt_text_stays_in_the_app_and_never_quits() {
        let outcome = admin_outcome(false, 1155);
        match &outcome {
            AdminOutcome::Failed(msg) => assert!(msg.contains("error 1155"), "unexpected text: {msg}"),
            other => panic!("expected Failed, got {other:?}"),
        }
        let mut admin = AdminUi::new();
        admin.asking = true;
        let step = admin.finish(outcome);
        assert!(!step.quit);
        assert!(admin.declined);
        assert!(admin.error.as_deref().unwrap_or("").contains("error 1155"));
        assert!(step.toast.is_some());
        assert!(!admin.asking);
    }

    #[test]
    fn only_one_admin_question_can_be_open_at_a_time() {
        let mut admin = AdminUi::new();
        admin.elevated = false;
        assert!(admin.can_ask());
        admin.asking = true;
        assert!(!admin.can_ask(), "a second click must not open a second prompt");
        admin.asking = false;
        admin.elevated = true;
        assert!(!admin.can_ask(), "no prompt when already elevated");
    }
}
