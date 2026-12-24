//! Settings › Updates (PLAN.md D37), and the word that one is ready.

use super::*;
use crate::update::{self, Found, Prefs, State};

fn redraw(ui: Ui) {
    let mut t = ui.update_tick;
    t += 1;
}

/// Redraw while a check, a download or an installation runs.
fn follow(ui: Ui, then: impl Fn() + 'static) {
    redraw(ui);
    spawn(async move {
        while update::busy() {
            sleep_ms(300).await;
            redraw(ui);
        }
        then();
    });
}

fn install(ui: Ui, f: &Found) {
    let mut sm = ui.update_msg;
    match update::allowed_to_install() {
        Ok(true) => {
            sm.set(None);
            update::install(ui.store(), f.clone());
            follow(ui, move || {
                // Windows: the setup is running, and can't replace Barley
                // while it is open
                if update::kind() == update::Kind::Setup && matches!(update::state(), State::Confirm(_)) {
                    close(ui, false);
                }
            });
        }
        // before the download: Android may close Barley when this is changed
        Ok(false) => sm.set(Some("Android asks first whether Barley may install apps. Allow it on the page that opened, come back here, and press the same button again.".into())),
        Err(e) => sm.set(Some(format!("Android's page for allowing this couldn't be opened: {e}"))),
    }
}

/// Close Barley (its notes saved first), and start it again if asked.
fn close(ui: Ui, again: bool) {
    ui.save_note_draft();
    if again {
        update::restart_after_closing();
    }
    if let Some(id) = try_consume_context::<std::sync::Arc<dyn dioxus_native::winit::window::Window>>().map(|w| w.id()) {
        dioxus_native::close_window(id);
    }
}

/// " beta" for a version not yet released to everyone.
pub(super) fn beta_label(f: &Found) -> &'static str {
    if f.beta { " beta" } else { "" }
}

fn set_beta(ui: Ui, on: bool) {
    let mut sm = ui.update_msg;
    sm.set(Prefs::change(&ui.store(), |p| p.beta = on).err());
    redraw(ui);
}

fn set_auto(ui: Ui, on: bool) {
    let mut sm = ui.update_msg;
    sm.set(Prefs::change(&ui.store(), |p| p.auto = on).err());
    redraw(ui);
    check_if_due(ui);
}

fn later_then(ui: Ui, f: &Found) {
    let mut sm = ui.update_msg;
    sm.set(update::not_now(&ui.store(), f).err());
    redraw(ui);
}

/// Look by itself, if the user turned that on and it is time, and say so
/// when there is something.
fn check_if_due(ui: Ui) {
    if update::check_if_due(ui.store()) {
        follow(ui, move || {
            if offered(ui).is_some() {
                let mut b = ui.update_bar;
                b.set(true);
            }
        });
    }
}

/// Says that an automatic check found an update, until the user answers.
pub(super) fn bar(ui: Ui) -> Element {
    let mut on = ui.update_bar;
    let Some(f) = (if on() { offered(ui) } else { None }) else { return rsx! {} };
    rsx! {
        div { class: "pickbar", id: "update-bar",
            span { class: "pick-label", "Barley {f.release.release.version}{beta_label(&f)} is available" }
            button {
                id: "update-see",
                class: "primary",
                onclick: move |_| {
                    settings_opened(ui);
                    let mut view = ui.view;
                    view.set(View::Settings);
                },
                "See it"
            }
            button { id: "update-bar-later", onclick: move |_| on.set(false), "Later" }
        }
    }
}

/// Settings is being opened: with an update waiting, that comes first.
pub(super) fn settings_opened(ui: Ui) {
    let (mut first, mut bar) = (ui.updates_first, ui.update_bar);
    let waiting = offered(ui).is_some();
    first.set(waiting);
    bar.set(false);
}

/// Choose the release file and the download that came with it.
fn pick_files(ui: Ui) {
    let mut m = ui.update_msg;
    m.set(None);
    #[cfg(not(target_os = "android"))]
    off_thread(crate::picker::pick_update_blocking, move |files| {
        update::from_files(ui.store(), files);
        follow(ui, || ());
    });
    #[cfg(target_os = "android")]
    if let Err(e) = crate::picker::call_activity("pickUpdate", None) {
        m.set(Some(format!("The file picker could not be opened: {e}")));
    }
}

/// Android: `MainActivity` has copied the files chosen.
pub(super) fn picked(ui: Ui, r: Result<(), String>) {
    let (mut view, mut m) = (ui.view, ui.update_msg);
    view.set(View::Settings);
    match r {
        Ok(()) => {
            let files = std::fs::read_dir(update::picked_dir(&ui.store())).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
            update::from_files(ui.store(), files);
            follow(ui, || ());
        }
        Err(e) => m.set(Some(format!("The files could not be copied: {e}"))),
    }
}

/// When Barley opens: say if an update was undone, and from then on look for
/// one now and then if the user asked for that.
pub(super) fn on_open(ui: Ui) {
    let mut notice = ui.notice;
    if let Some(v) = update::went_back() {
        notice.set(Some(format!("Barley {v} didn't start on this computer, so the version before it is back.")));
        return;
    }
    if update::kind() != update::Kind::Program {
        update::clear_leftovers(&ui.store());
    }
    if update::config().is_none() {
        return;
    }
    // while it stays open too: a phone keeps apps open for days
    spawn(async move {
        loop {
            check_if_due(ui);
            sleep_ms(60_000).await;
        }
    });
}

/// An update found and not put off.
pub(super) fn offered(ui: Ui) -> Option<Found> {
    let _ = (ui.update_tick)();
    match update::state() {
        State::Available(f) if f.release.release.build != Prefs::load(&ui.store()).later => Some(f),
        _ => None,
    }
}

pub(super) fn updates_settings(ui: Ui) -> Element {
    let _ = (ui.update_tick)();
    let config = update::config();
    let state = update::state();
    let store = ui.store();
    let prefs = Prefs::load(&store);
    let (auto, beta) = (prefs.auto, prefs.beta);
    let hold = if cfg!(target_os = "android") { " (press and hold the first to choose two)" } else { "" };
    let mb = |b: u64| format!("{:.0} MB", (b as f64 / 1e6).max(1.0));
    let build = config.as_ref().map_or_else(update::build, |c| c.build);
    rsx! {
        h3 { id: "updates", "Updates" }
        p { class: "plan-meta", id: "update-version", "This is Barley {update::version()} (build {build})." }
        if config.is_none() {
            p { class: "plan-meta", id: "update-none", "This copy doesn't look for updates by itself: get new versions where you got this one." }
        } else {
            match state {
                State::Idle | State::Newest | State::Failed(_) => rsx! {
                    if let State::Failed(e) = &state {
                        div { class: "note bad", id: "update-error", "{e}" }
                    }
                    if let State::Newest = &state {
                        div { class: "note", id: "update-newest", "You have the newest version." }
                    }
                    div { class: "group wrap",
                        button { id: "update-check", onclick: move |_| { let mut m = ui.update_msg; m.set(None); update::check(ui.store()); follow(ui, || ()); }, "Check for updates" }
                        button { id: "update-file", onclick: move |_| pick_files(ui), "Update from a file…" }
                    }
                },
                State::Checking => rsx! { p { class: "muted small", id: "update-progress", "Checking…" } },
                State::Available(f) => {
                    let r = f.release.release.clone();
                    let size = f.release.download(&update::platform()).map(|d| format!(", {}", mb(d.size))).unwrap_or_default();
                    let later = f.clone();
                    let f_file = f.file.is_some();
                    rsx! {
                        div { class: "note", id: "update-available",
                            div { b { "Barley {r.version}{beta_label(&f)} is available" } span { class: "muted small", " · build {r.build}, {r.published}{size}" } }
                            for line in r.notes.lines().filter(|l| !l.trim().is_empty()) {
                                div { class: "small", "{line}" }
                            }
                        }
                        div { class: "group wrap",
                            button { id: "update-install", onclick: move |_| install(ui, &f), if f_file { "Install" } else { "Download and install" } }
                            button { id: "update-later", onclick: move |_| later_then(ui, &later), "Not now" }
                        }
                    }
                }
                State::Downloading(file, size) => rsx! {
                    p { class: "muted small", id: "update-progress", if size == 0 { "Downloading…" } else { "Downloading… {mb(update::downloaded(&file))} of {mb(size)}" } }
                },
                State::Confirm(f) => {
                    let later = f.clone();
                    let v = f.release.release.version.clone();
                    let kind = update::kind();
                    let text = match kind {
                        update::Kind::Deb => format!("Barley {v} is checked and ready, and your system's software installer has opened it: install it there (it asks for your password). Then restart Barley. Your notes and library stay."),
                        update::Kind::Setup => format!("Barley {v} is checked and ready. Its setup has opened: Barley closes now so that it can be replaced. Your notes and library stay."),
                        _ => format!("Barley {v} is checked and ready. Android asks you to confirm: press Update there, and Barley closes while it is replaced. Your notes and library stay."),
                    };
                    rsx! {
                        div { class: "note", id: "update-confirm", "{text}" }
                        div { class: "group wrap",
                            button { id: "update-again", onclick: move |_| install(ui, &f), if kind == update::Kind::Setup { "Run the setup again" } else { "Open the installer again" } }
                            if kind == update::Kind::Deb {
                                button { id: "update-restart", onclick: move |_| close(ui, true), "Restart Barley now" }
                            }
                            button { id: "update-later", onclick: move |_| later_then(ui, &later), "Not now" }
                        }
                    }
                }
                State::Installing => rsx! { p { class: "muted small", id: "update-progress", "Checking and installing…" } },
                State::Installed(v) => rsx! {
                    div { class: "note", id: "update-installed",
                        if update::kind() == update::Kind::Deb {
                            "Barley {v} is installed. It runs when Barley next starts."
                        } else {
                            "Barley {v} is installed. It runs when Barley next starts. If it can't start, the version you have now comes back by itself."
                        }
                    }
                    div { class: "group wrap",
                        button { id: "update-restart", onclick: move |_| close(ui, true), "Restart Barley now" }
                    }
                },
            }
            if let Some(m) = ui.update_msg.read().clone() {
                div { class: "note", id: "update-msg", "{m}" }
            }
            div { class: "group update-auto",
                button {
                    id: "update-auto",
                    class: if auto { "tick on" } else { "tick" },
                    title: if auto { "On; tap to turn off" } else { "Off; tap to turn on" },
                    onclick: move |_| set_auto(ui, !auto),
                    if auto { "✓" } else { "" }
                }
                div { id: "update-auto-label", class: "update-auto-label", onclick: move |_| set_auto(ui, !auto), "Check for updates automatically and tell me" }
            }
            if config.as_ref().is_some_and(|c| c.beta_url.is_some()) {
                div { class: "group update-auto",
                    button {
                        id: "update-beta",
                        class: if beta { "tick on" } else { "tick" },
                        title: if beta { "On; tap to turn off" } else { "Off; tap to turn on" },
                        onclick: move |_| set_beta(ui, !beta),
                        if beta { "✓" } else { "" }
                    }
                    div { id: "update-beta-label", class: "update-auto-label", onclick: move |_| set_beta(ui, !beta), "Offer beta versions too" }
                }
                p { class: "plan-meta", "A beta is the next version before everyone gets it, to try it and tell us what goes wrong. It is signed by the Barley project like any other." }
            }
            p { class: "plan-meta", "Automatically means once a day while Barley is open. Checking shows GitHub this device's internet address, unless Tor is on in the Library. Nothing is installed until you say so, and only if the Barley project signed it." }
            p { class: "plan-meta", "Without internet: get barley.release and the download for this device from someone who has them, or on a USB stick, and choose both with “Update from a file”{hold}. They are checked the same way." }
        }
    }
}
